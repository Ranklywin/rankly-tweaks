//! The refresh rate switch: a new rate is kept only on an explicit yes, and
//! every other outcome ends at the old rate. Uses monitors in memory only.
use rankly_tweaks_lib::catalog::{validate_tweak_ids, Tweak};
use rankly_tweaks_lib::display::{
    answer, ask, color_warning, run_trial, supervise, target_rate, Color, Displays, Helper, Screen,
    NOT_KEPT,
};
use rankly_tweaks_lib::engine::{Adapter, Engine};
use rankly_tweaks_lib::nvapi::Driver;
use rankly_tweaks_lib::ops::{operations_for, unavailable_reason, validate_backup_operations};
use rankly_tweaks_lib::scripts::build_write_script;
use rankly_tweaks_lib::system::{read_operations_with, write_operations_with, Purpose};
use serde_json::{json, Value};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ID: &str = "monitor-refresh-rate";
const MONITOR: &str =
    r"\\?\DISPLAY#TST0001#5&1a2b3c&0&UID4352#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
const SHORT: Duration = Duration::from_millis(40);

fn tweak() -> Tweak {
    validate_tweak_ids(&json!([ID])).unwrap().remove(0)
}

fn context(current: u32, highest: u32) -> Value {
    json!({"build": 19045, "display": {"monitor": MONITOR, "current": current, "highest": highest,
        "duplicated": false, "dynamic": false, "remote": false}})
}

fn operation(hz: u32) -> Value {
    json!({"type": "refresh-rate", "monitor": MONITOR, "value": hz})
}

/// A monitor in memory: the rate on screen now, and the saved one.
#[derive(Default)]
struct Panel {
    now: Mutex<u32>,
    saved: Mutex<u32>,
    refuses: Option<u32>,
    cannot_save: bool,
}

impl Panel {
    fn at(hz: u32) -> Self {
        Panel {
            now: Mutex::new(hz),
            saved: Mutex::new(hz),
            ..Default::default()
        }
    }
    fn state(&self) -> (u32, u32) {
        (*self.now.lock().unwrap(), *self.saved.lock().unwrap())
    }
}

impl Screen for Panel {
    fn current(&self) -> Option<u32> {
        Some(self.state().0)
    }
    fn preview(&self, hz: u32) -> Result<(), String> {
        if self.refuses == Some(hz) {
            return Err("Windows could not switch.".into());
        }
        *self.now.lock().unwrap() = hz;
        Ok(())
    }
    fn save(&self, hz: u32) -> Result<(), String> {
        if self.cannot_save {
            return Err("Windows did not save the refresh rate.".into());
        }
        *self.now.lock().unwrap() = hz;
        *self.saved.lock().unwrap() = hz;
        Ok(())
    }
    fn undo(&self) -> Result<(), String> {
        *self.now.lock().unwrap() = self.state().1;
        Ok(())
    }
}

#[test]
fn only_a_clearly_higher_rate_is_offered() {
    for (current, highest, expected) in [
        (60, 144, 144),
        (59, 60, 59),
        (143, 144, 143),
        (144, 150, 144),
        (240, 240, 240),
        (60, 75, 75),
        (200, 210, 200),
        (144, 60, 144),
    ] {
        assert_eq!(
            target_rate(current, highest),
            expected,
            "{current}/{highest}"
        );
    }
}

#[test]
fn a_trial_keeps_the_rate_only_after_an_explicit_keep() {
    let trial = |panel: &Panel, answer: Option<&str>, hang_up: bool| {
        let (sender, receiver) = channel();
        if let Some(answer) = answer {
            sender.send(answer.to_string()).unwrap();
        }
        let open = (!hang_up).then_some(sender);
        let mut said = Vec::new();
        let kept = run_trial(panel, 144, &receiver, SHORT, &mut |s| {
            said.push(s.to_string())
        });
        drop(open);
        (kept, said)
    };
    let panel = Panel::at(60);
    assert_eq!(
        trial(&panel, Some("keep"), false),
        (true, vec!["ready".into(), "kept".into()])
    );
    assert_eq!(panel.state(), (144, 144));

    // Silence, Rankly closing or crashing, and anything unexpected all switch back.
    for (answer, hang_up) in [
        (None, false),
        (None, true),
        (Some("keep?"), false),
        (Some(""), true),
    ] {
        let panel = Panel::at(60);
        let (kept, said) = trial(&panel, answer, hang_up);
        assert!(!kept);
        assert_eq!(said, ["ready", "undone"], "{answer:?} {hang_up}");
        assert_eq!(panel.state(), (60, 60), "{answer:?} {hang_up}");
    }

    let refuses = Panel {
        refuses: Some(144),
        ..Panel::at(60)
    };
    assert_eq!(
        trial(&refuses, Some("keep"), false).1,
        ["error Windows could not switch."]
    );
    assert_eq!(refuses.state(), (60, 60));

    let cannot_save = Panel {
        cannot_save: true,
        ..Panel::at(60)
    };
    let (kept, said) = trial(&cannot_save, Some("keep"), false);
    assert!(!kept);
    assert_eq!(said[1], "error Windows did not save the refresh rate.");
    assert_eq!(cannot_save.state(), (60, 60));
}

/// A helper process whose replies and effects are scripted.
struct Scripted<'a> {
    panel: &'a Panel,
    replies: Vec<Option<&'static str>>,
    switches_back: bool,
    kept: bool,
    stopped: bool,
}

impl Helper for Scripted<'_> {
    fn next(&mut self, _: Duration) -> Option<String> {
        let reply = self.replies.remove(0);
        if reply == Some("kept") {
            self.panel.save(144).unwrap();
        }
        reply.map(String::from)
    }
    fn keep(&mut self) {
        self.kept = true;
    }
    fn stop(&mut self) {
        self.stopped = true;
        if self.switches_back {
            self.panel.undo().unwrap();
        }
    }
}

#[test]
fn rankly_ends_at_the_old_rate_unless_the_new_one_was_kept() {
    // (rate on screen when the helper replies, replies, the user's answer, helper cleans up)
    type Case = (u32, Vec<Option<&'static str>>, bool, bool);
    let run = |(shown, replies, answer, switches_back): Case| {
        let panel = Panel::at(60);
        panel.preview(shown).unwrap();
        let mut helper = Scripted {
            panel: &panel,
            replies,
            switches_back,
            kept: false,
            stopped: false,
        };
        let result = supervise(&panel, &mut helper, 60, 144, &|| answer);
        assert!(helper.stopped);
        (result, helper.kept, panel.state())
    };
    assert_eq!(
        run((144, vec![Some("ready"), Some("kept")], true, false)),
        (Ok(()), true, (144, 144))
    );
    assert_eq!(
        run((144, vec![Some("ready")], false, true)),
        (Err(NOT_KEPT.into()), false, (60, 60))
    );
    // A helper that died leaves the switch back to Rankly itself.
    for replies in [
        vec![None],
        vec![Some("ready"), None],
        vec![Some("ready"), Some("undone")],
        vec![
            Some("ready"),
            Some("error Windows did not save the refresh rate."),
        ],
        vec![Some("error Windows could not switch.")],
    ] {
        let (result, _, state) = run((144, replies.clone(), true, false));
        assert!(result.is_err(), "{replies:?}");
        assert_eq!(state, (60, 60), "{replies:?}");
    }
    // A switch Windows ignored is never put to the user.
    let (result, kept, state) = run((60, vec![Some("ready")], true, true));
    assert_eq!(result, Err("Windows did not switch to 144 Hz.".into()));
    assert_eq!((kept, state), (false, (60, 60)));
}

#[test]
fn the_prompt_needs_a_yes_in_time() {
    // One test: the prompt slot is shared by the whole process.
    let reply = |keep: bool| {
        ask(
            || {
                answer(keep);
                true
            },
            Duration::from_secs(5),
        )
    };
    assert!(reply(true));
    assert!(!reply(false));
    let started = Instant::now();
    assert!(!ask(|| true, SHORT));
    assert!(started.elapsed() >= SHORT);
    // A prompt that could not be shown is a no, and late clicks do not carry over.
    assert!(!ask(|| false, Duration::from_secs(5)));
    answer(true);
    assert!(!ask(|| true, SHORT));
}

#[test]
fn color_losses_are_reported_only_when_windows_shows_one() {
    let color = |hdr, bits, encoding| {
        Some(Color {
            hdr,
            bits,
            encoding,
        })
    };
    let rgb = color(false, 10, 0);
    assert_eq!(color_warning(rgb, rgb), None);
    assert_eq!(color_warning(None, rgb), None);
    assert_eq!(color_warning(rgb, None), None);
    assert_eq!(color_warning(color(false, 8, 0), rgb), None);
    assert!(color_warning(color(true, 10, 0), rgb)
        .unwrap()
        .contains("HDR"));
    assert!(color_warning(rgb, color(false, 8, 0))
        .unwrap()
        .contains("10-bit to 8-bit"));
    assert!(color_warning(rgb, color(false, 10, 3))
        .unwrap()
        .contains("softer"));
    assert_eq!(
        color_warning(color(false, 10, 2), color(false, 10, 3)),
        None
    );
}

#[test]
fn the_switch_says_why_it_does_not_apply() {
    let reason = |context: &Value| unavailable_reason(&tweak(), context).unwrap();
    assert_eq!(reason(&context(60, 144)), "");
    assert_eq!(reason(&context(144, 144)), "");
    for (key, expected) in [
        ("remote", "Not available over Remote Desktop"),
        ("duplicated", "Main display is duplicated to another screen"),
        (
            "dynamic",
            "Windows already manages it with Dynamic refresh rate",
        ),
    ] {
        let mut c = context(60, 144);
        c["display"][key] = json!(true);
        assert_eq!(reason(&c), expected);
    }
    for (key, value) in [
        ("monitor", json!("")),
        ("monitor", json!(r"\\.\DISPLAY1")),
        ("current", Value::Null),
        ("highest", Value::Null),
        ("highest", json!(1)),
    ] {
        let mut c = context(60, 144);
        c["display"][key] = value;
        assert_eq!(
            reason(&c),
            "Display refresh rates could not be read",
            "{key}"
        );
    }
    assert_eq!(
        reason(&json!({"build": 19045})),
        "Display refresh rates could not be read"
    );
}

#[test]
fn only_valid_monitors_and_rates_can_be_written_or_restored() {
    assert_eq!(
        operations_for(&[tweak()], &context(60, 144)).unwrap(),
        vec![operation(144)]
    );
    assert!(build_write_script(&[operation(144)]).is_ok());
    for bad in [
        json!({"type": "refresh-rate", "monitor": r"\\.\DISPLAY1", "value": 144}),
        json!({"type": "refresh-rate", "monitor": format!("{MONITOR}\n"), "value": 144}),
        json!({"type": "refresh-rate", "monitor": MONITOR, "value": 0}),
        json!({"type": "refresh-rate", "monitor": MONITOR, "value": "144"}),
        json!({"type": "refresh-rate", "monitor": MONITOR}),
    ] {
        assert!(
            build_write_script(std::slice::from_ref(&bad)).is_err(),
            "{bad}"
        );
    }
    let backup = |before: u32, after: u32| {
        validate_backup_operations(
            &json!({"before": [operation(before)], "after": [operation(after)]}),
            &[tweak()],
        )
    };
    assert!(backup(60, 144).is_ok());
    assert!(backup(144, 60).is_err());
    assert!(backup(60, 60).is_err());
}

/// A PC with one monitor, using the app's real read and write paths.
#[derive(Clone)]
struct Pc(Arc<Desk>);
struct Desk {
    panel: Panel,
    highest: u32,
    keep: bool,
    unplugged: Mutex<bool>,
    trials: Mutex<u32>,
}

impl Pc {
    fn new(current: u32, highest: u32, keep: bool) -> Self {
        Pc(Arc::new(Desk {
            panel: Panel::at(current),
            highest,
            keep,
            unplugged: Mutex::new(false),
            trials: Mutex::new(0),
        }))
    }
    fn trials(&self) -> u32 {
        *self.0.trials.lock().unwrap()
    }
}

impl Displays for Desk {
    fn rate(&self, _: &str) -> Result<u32, String> {
        if *self.unplugged.lock().unwrap() {
            return Err("The monitor is not connected.".into());
        }
        Ok(self.panel.state().0)
    }
    fn try_rate(&self, _: &str, hz: u32) -> Result<(), String> {
        *self.trials.lock().unwrap() += 1;
        if self.keep {
            self.panel.save(hz)
        } else {
            Err(NOT_KEPT.into())
        }
    }
    fn set_rate(&self, monitor: &str, hz: u32) -> Result<(), String> {
        self.rate(monitor)?;
        self.panel.save(hz)
    }
}

impl Adapter for Pc {
    fn read(&self, ops: &[Value]) -> Result<Value, String> {
        read_operations_with(&no_powershell, &Driver, &*self.0, ops)
    }
    fn write(&self, ops: &[Value]) -> Result<(), String> {
        write_operations_with(&no_powershell, &Driver, &*self.0, ops, Purpose::Apply)
    }
    fn undo(&self, ops: &[Value]) -> Result<(), String> {
        write_operations_with(&no_powershell, &Driver, &*self.0, ops, Purpose::Undo)
    }
    fn resolve(&self, selected: &[Tweak]) -> Result<Vec<Value>, String> {
        operations_for(selected, &context(self.0.panel.state().0, self.0.highest))
    }
    fn unrestorable(&self, _: &Value) -> Option<&'static str> {
        self.0
            .unplugged
            .lock()
            .unwrap()
            .then_some("That monitor is not connected, so its refresh rate was left alone.")
    }
}

fn no_powershell(_: &str, _: Duration) -> Result<Value, String> {
    Err("no PowerShell expected".into())
}

struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn engine(pc: &Pc) -> (Engine, Dir) {
    let dir = Dir(std::env::temp_dir().join(format!("rankly-refresh-{}", uuid::Uuid::new_v4())));
    (Engine::new(&dir.0, Box::new(pc.clone())), dir)
}

#[test]
fn a_kept_rate_is_backed_up_and_restores_without_asking_again() {
    let pc = Pc::new(60, 144, true);
    let (engine, _dir) = engine(&pc);
    let entry = engine.apply(&json!([ID])).unwrap();
    assert_eq!(entry["status"], "applied");
    assert_eq!(entry["before"], json!([operation(60)]));
    assert_eq!(pc.0.panel.state(), (144, 144));
    assert_eq!(
        engine.apply(&json!([ID])).unwrap(),
        json!({"unchanged": true})
    );
    let restored = engine.restore(entry["id"].as_str().unwrap()).unwrap();
    assert_eq!(restored["status"], "restored");
    assert!(restored.get("message").is_none());
    assert_eq!(pc.0.panel.state(), (60, 60));
    assert_eq!(pc.trials(), 1);
}

#[test]
fn a_declined_rate_leaves_nothing_to_recover() {
    let pc = Pc::new(60, 144, false);
    let (engine, _dir) = engine(&pc);
    let error = engine.apply(&json!([ID])).unwrap_err();
    assert_eq!(
        error,
        format!("{NOT_KEPT} Previous values were restored and verified.")
    );
    assert_eq!(pc.0.panel.state(), (60, 60));
    assert_eq!(engine.history().unwrap()[0]["status"], "rolled-back");
    // It does not block the next change.
    assert!(engine.apply(&json!([ID])).unwrap_err().contains(NOT_KEPT));
    assert_eq!(pc.trials(), 2);
}

#[test]
fn an_unplugged_monitor_never_blocks_recovery() {
    let pc = Pc::new(60, 144, true);
    let (engine, _dir) = engine(&pc);
    let entry = engine.apply(&json!([ID])).unwrap();
    *pc.0.unplugged.lock().unwrap() = true;
    let restored = engine.restore(entry["id"].as_str().unwrap()).unwrap();
    assert_eq!(
        restored["message"],
        "That monitor is not connected, so its refresh rate was left alone."
    );
    assert_eq!(pc.0.panel.state(), (144, 144));
    let history = engine.history().unwrap();
    assert_eq!(history[0]["status"], "restored");
    assert!(history[0].get("message").is_none());
}

#[test]
fn the_rate_is_always_changed_on_its_own() {
    let pc = Pc::new(60, 144, true);
    let (engine, _dir) = engine(&pc);
    for ids in [
        json!([ID, "mouse-acceleration"]),
        json!(["nvidia-gsync-latency", ID]),
    ] {
        assert_eq!(
            engine.apply(&ids).unwrap_err(),
            "Change the refresh rate on its own."
        );
    }
    assert_eq!(pc.trials(), 0);
    assert!(engine.history().unwrap().is_empty());
}

/// Starts the real program the way the app does. The monitor does not exist, so
/// nothing can change; this covers the hidden start-up path and its pipes.
#[test]
#[cfg(windows)]
fn the_helper_program_answers_and_ends_without_opening_a_window() {
    use std::process::{Command, Stdio};
    let started = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_rankly-tweaks"))
        .args(["--display-trial", MONITOR, "144"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "error The monitor is not connected."
    );
    assert!(started.elapsed() < Duration::from_secs(15));
}

/// Read-only: prints what the switch sees on this PC.
#[test]
#[cfg(windows)]
#[ignore = "reads this PC's monitors; run with --ignored"]
fn print_the_main_monitor() {
    let display = rankly_tweaks_lib::display::probe();
    println!("{display:#}");
    let monitor = display["monitor"].as_str().unwrap();
    let hz = rankly_tweaks_lib::display::Monitors.rate(monitor).unwrap();
    assert_eq!(display["current"], hz);
    assert_eq!(rankly_tweaks_lib::display::unrestorable(monitor, hz), None);
    assert!(rankly_tweaks_lib::display::unrestorable(MONITOR, 60).is_some());
    println!(
        "saved and live rates match: {}",
        rankly_tweaks_lib::display::settled(monitor)
    );
}
