//! Windows reads and the real adapters (port of electron/windows.mjs and capabilities.mjs).
use crate::apps::AppAdapter;
use crate::catalog::{Tweak, CATALOG};
use crate::display::{Displays, Monitors};
use crate::engine::Adapter;
use crate::js::{get, get_str, truthy};
use crate::ops::{equal_operations, operations_for, security_tweak_state, unavailable_reason};
use crate::ps;
use crate::scripts;
use serde_json::{json, Map, Value};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub type Runner = dyn Fn(&str, Duration) -> Result<Value, String> + Send + Sync;

static GRAPHICS: OnceLock<Value> = OnceLock::new();

fn graphics_support(run: &Runner) -> Value {
    GRAPHICS
        .get_or_init(|| {
            let report = std::env::temp_dir()
                .join(format!("rankly-capabilities-{}.xml", uuid::Uuid::new_v4()));
            run(
                &scripts::graphics_script(&report.to_string_lossy()),
                Duration::from_secs(30),
            )
            .unwrap_or(Value::Bool(false))
        })
        .clone()
}

/// Reads everything support checks need. Nothing changes during discovery.
pub fn capabilities(run: &Runner) -> Result<Value, String> {
    let (main, graphics) = std::thread::scope(|s| {
        let graphics = s.spawn(|| graphics_support(run));
        let main = run(&scripts::capabilities_script(), ps::DEFAULT_TIMEOUT);
        (main, graphics.join().unwrap_or(Value::Bool(false)))
    });
    let mut context = main?
        .as_object()
        .cloned()
        .ok_or("Windows returned an unreadable response. No success was assumed.")?;
    let hags = graphics == Value::Bool(true) || get(&graphics, "hags") == Some(&Value::Bool(true));
    let vrr = get(&graphics, "wddm")
        .and_then(Value::as_f64)
        .is_some_and(|w| w >= 206.0);
    context.insert("hags".into(), json!(hags));
    context.insert("vrr".into(), json!(vrr));
    let display = crate::win::primary_display();
    let mut nvidia = crate::nvapi::probe(display.as_ref().map(|d| d.0.as_str()));
    if let Some(highest) = display
        .as_ref()
        .and_then(|d| crate::win::display_max_refresh(&d.0))
    {
        nvidia["maxRefresh"] = json!(highest);
    }
    if let Some(cap) = display.and_then(|d| crate::win::gsync_frame_cap(d.1)) {
        nvidia["frameCap"] = json!(cap);
    }
    context.insert("nvidia".into(), nvidia);
    context.insert("hybrid".into(), json!(crate::win::hybrid_cpu()));
    context.insert("support".into(), crate::support::probe());
    context.insert("display".into(), crate::display::probe());
    Ok(Value::Object(context))
}

fn is_nvidia(o: &Value) -> bool {
    get_str(o, "type") == Some("nvidia-setting")
}

fn is_display(o: &Value) -> bool {
    get_str(o, "type") == Some("refresh-rate")
}

/// Undoing puts saved values straight back; only a new refresh rate needs a trial.
#[derive(Clone, Copy, PartialEq)]
pub enum Purpose {
    Apply,
    Undo,
}

fn nvidia_id(o: &Value) -> Result<u32, String> {
    get(o, "setting")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| "Invalid NVIDIA setting.".to_string())
}

pub fn read_operations(run: &Runner, operations: &[Value]) -> Result<Value, String> {
    read_operations_with(run, &crate::nvapi::Driver, &Monitors, operations)
}

/// Reads PowerShell-backed settings in one script, NVIDIA settings through the
/// driver, and refresh rates through Windows, in the original order.
pub fn read_operations_with(
    run: &Runner,
    drs: &dyn crate::nvapi::Drs,
    displays: &dyn Displays,
    operations: &[Value],
) -> Result<Value, String> {
    type Indexed<'a> = Vec<(usize, &'a Value)>;
    let (rates, others): (Indexed, Indexed) = operations
        .iter()
        .enumerate()
        .partition(|(_, o)| is_display(o));
    let (nvidia, windows): (Indexed, Indexed) = others.into_iter().partition(|(_, o)| is_nvidia(o));
    let mut out = vec![Value::Null; operations.len()];
    for (i, o) in rates {
        let monitor = get_str(o, "monitor").unwrap_or_default();
        // An unplugged monitor must not hide every other setting.
        out[i] = match displays.rate(monitor) {
            Ok(hz) => json!({"type": "refresh-rate", "monitor": monitor, "value": hz}),
            Err(_) => json!({"type": "refresh-rate", "monitor": monitor, "available": false}),
        };
    }
    if !windows.is_empty() {
        let list: Vec<Value> = windows.iter().map(|(_, o)| (*o).clone()).collect();
        let read = run(&scripts::build_read_script(&list)?, ps::DEFAULT_TIMEOUT)?;
        let read = read
            .as_array()
            .filter(|r| r.len() == list.len())
            .ok_or("Windows returned an incomplete settings snapshot.")?;
        for ((i, o), value) in windows.iter().zip(read) {
            out[*i] = value.clone();
            // Sound devices are saved by hardware name, not only by their number.
            if get_str(o, "device").is_some() {
                let path = get_str(o, "path").unwrap_or_default();
                out[*i]["device"] = json!(crate::support::audio_device(path));
            }
        }
    }
    if !nvidia.is_empty() {
        let ids = nvidia
            .iter()
            .map(|(_, o)| nvidia_id(o))
            .collect::<Result<Vec<_>, _>>()?;
        let snapshots = drs.read(&ids)?;
        for ((i, _), s) in nvidia.iter().zip(snapshots) {
            out[*i] = if s.exists {
                json!({"type": "nvidia-setting", "setting": s.id, "exists": true, "value": s.value})
            } else {
                json!({"type": "nvidia-setting", "setting": s.id, "exists": false})
            };
        }
    }
    Ok(Value::Array(out))
}

pub fn write_operations(
    run: &Runner,
    operations: &[Value],
    purpose: Purpose,
) -> Result<(), String> {
    write_operations_with(run, &crate::nvapi::Driver, &Monitors, operations, purpose)
}

pub fn write_operations_with(
    run: &Runner,
    drs: &dyn crate::nvapi::Drs,
    displays: &dyn Displays,
    operations: &[Value],
    purpose: Purpose,
) -> Result<(), String> {
    // Validate the whole batch first, including NVIDIA values and refresh rates.
    scripts::build_write_script(operations)?;
    let (rates, others): (Vec<&Value>, Vec<&Value>) =
        operations.iter().partition(|o| is_display(o));
    let (nvidia, windows): (Vec<&Value>, Vec<&Value>) =
        others.into_iter().partition(|o| is_nvidia(o));
    for o in rates {
        let monitor = get_str(o, "monitor").unwrap_or_default();
        let hz = get(o, "value")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("Invalid refresh rate.")?;
        match purpose {
            Purpose::Apply => displays.try_rate(monitor, hz)?,
            Purpose::Undo => displays.set_rate(monitor, hz)?,
        }
    }
    if !windows.is_empty() {
        let list: Vec<Value> = windows.into_iter().cloned().collect();
        // Each service may take up to 15 seconds to change state.
        let services = list
            .iter()
            .filter(|o| get(o, "type") == Some(&json!("service")))
            .count() as u64;
        let timeout = if services > 0 {
            Duration::from_secs((30 + 20 * services).max(90))
        } else {
            ps::DEFAULT_TIMEOUT
        };
        run(&scripts::build_write_script(&list)?, timeout)?;
    }
    if !nvidia.is_empty() {
        let changes = nvidia
            .iter()
            .map(|o| {
                let id = nvidia_id(o)?;
                if get(o, "exists") == Some(&Value::Bool(false)) {
                    Ok((id, None))
                } else {
                    let v = get(o, "value")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok())
                        .ok_or("Invalid NVIDIA value.")?;
                    Ok((id, Some(v)))
                }
            })
            .collect::<Result<Vec<_>, String>>()?;
        drs.write(&changes)?;
    }
    Ok(())
}

pub fn resolve_operations(run: &Runner, selected: &[Tweak]) -> Result<Vec<Value>, String> {
    let context = capabilities(run)?;
    // Validate against the same destination plan that operations_for will write.
    let mut target = context.clone();
    if let Some(power) = selected.iter().find_map(|t| t.power.clone()) {
        target["scheme"] = json!(power);
    }
    for t in selected {
        let reason = unavailable_reason(t, &target)?;
        if !reason.is_empty() {
            return Err(format!("{}: {reason}.", t.name));
        }
        if t.admin && !truthy(get(&context, "admin")) {
            return Err("Open Rankly as administrator to apply system tweaks.".into());
        }
    }
    let operations = operations_for(selected, &context)?;
    if operations.is_empty() {
        return Err("No supported changes were found.".into());
    }
    Ok(operations)
}

fn state(enabled: bool, available: bool, reason: Option<&str>, current: Value) -> Value {
    let mut s = Map::new();
    s.insert("enabled".into(), json!(enabled));
    s.insert("available".into(), json!(available));
    if let Some(r) = reason {
        s.insert("reason".into(), json!(r));
    }
    s.insert("current".into(), current);
    Value::Object(s)
}

/// Reports each tweak's support and whether it is already configured.
pub fn scan_settings(run: &Runner) -> Result<Value, String> {
    let context = capabilities(run)?;
    let mut states = Map::new();
    let mut supported: Vec<&Tweak> = Vec::new();
    for t in &CATALOG.tweaks {
        let reason = unavailable_reason(t, &context)?;
        if !reason.is_empty() {
            states.insert(t.id.clone(), state(false, false, Some(&reason), json!([])));
        } else {
            supported.push(t);
        }
    }
    let mut groups = Vec::new();
    for t in &supported {
        groups.push(operations_for(std::slice::from_ref(*t), &context)?);
    }
    let all: Vec<Value> = groups.iter().flatten().cloned().collect();
    let combined = (|| -> Result<Vec<(String, Value)>, String> {
        let actual = read_operations(run, &all)?
            .as_array()
            .cloned()
            .ok_or("Unreadable")?;
        let mut offset = 0;
        let mut out = Vec::new();
        for (t, expected) in supported.iter().zip(&groups) {
            let end = (offset + expected.len()).min(actual.len());
            let current = Value::Array(actual[offset.min(end)..end].to_vec());
            offset += expected.len();
            out.push((
                t.id.clone(),
                state(equal_operations(expected, &current)?, true, None, current),
            ));
        }
        Ok(out)
    })();
    match combined {
        Ok(results) => {
            for (id, value) in results {
                states.insert(id, value);
            }
        }
        Err(_) => {
            // Per-control reads keep one missing driver or inaccessible setting from hiding the library.
            for (t, expected) in supported.iter().zip(&groups) {
                let result = read_operations(run, expected)
                    .and_then(|current| Ok((equal_operations(expected, &current)?, current)));
                let value = match result {
                    Ok((enabled, current)) => state(enabled, true, None, current),
                    Err(_) => state(
                        false,
                        false,
                        Some("Windows could not read this setting"),
                        json!([]),
                    ),
                };
                states.insert(t.id.clone(), value);
            }
        }
    }
    for t in &CATALOG.tweaks {
        let current = states.shift_remove(&t.id).unwrap_or(Value::Null);
        states.insert(t.id.clone(), security_tweak_state(t, current, &context));
    }
    Ok(Value::Object(states))
}

static SYSTEM_CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);

pub fn system_info(run: &Runner, force: bool) -> Result<Value, String> {
    if !force {
        if let Some((at, value)) = SYSTEM_CACHE.lock().unwrap().as_ref() {
            if at.elapsed() < Duration::from_secs(30) {
                return Ok(value.clone());
            }
        }
    }
    let mut detected = run(scripts::SYSTEM, ps::DEFAULT_TIMEOUT)?
        .as_object()
        .cloned()
        .ok_or("Windows returned an unreadable response. No success was assumed.")?;
    detected.insert("platform".into(), json!("win32"));
    detected.insert("appVersion".into(), json!(CATALOG.version));
    let value = Value::Object(detected);
    *SYSTEM_CACHE.lock().unwrap() = Some((Instant::now(), value.clone()));
    Ok(value)
}

pub fn ping(run: &Runner, target: &str) -> Result<Value, String> {
    run(&scripts::ping_script(target)?, Duration::from_secs(20))
}

/// Raw hardware snapshot; the interface turns it into checkup findings.
pub fn checkup(run: &Runner) -> Result<Value, String> {
    run(scripts::CHECKUP, Duration::from_secs(30))
}

pub fn powershell(script: &str, timeout: Duration) -> Result<Value, String> {
    ps::run(script, timeout)
}

pub struct WindowsAdapter;

impl Adapter for WindowsAdapter {
    fn read(&self, operations: &[Value]) -> Result<Value, String> {
        read_operations(&powershell, operations)
    }
    fn write(&self, operations: &[Value]) -> Result<(), String> {
        write_operations(&powershell, operations, Purpose::Apply)
    }
    fn undo(&self, operations: &[Value]) -> Result<(), String> {
        write_operations(&powershell, operations, Purpose::Undo)
    }
    fn resolve(&self, selected: &[Tweak]) -> Result<Vec<Value>, String> {
        resolve_operations(&powershell, selected)
    }
    fn unrestorable(&self, operation: &Value) -> Option<&'static str> {
        match get_str(operation, "type")? {
            "service" => (!crate::support::service_installed(get_str(operation, "name")?))
                .then_some("Software that was uninstalled since then was skipped."),
            "registry" => {
                let saved = get_str(operation, "device")?;
                (crate::support::audio_device(get_str(operation, "path")?).as_deref()
                    != Some(saved))
                .then_some("A sound device that was removed since then was skipped.")
            }
            "refresh-rate" => crate::display::unrestorable(
                get_str(operation, "monitor")?,
                u32::try_from(get(operation, "value")?.as_u64()?).ok()?,
            ),
            _ => None,
        }
    }
}

pub struct WindowsApps;

impl AppAdapter for WindowsApps {
    fn list(&self) -> Result<Value, String> {
        powershell(&scripts::app_snapshot_script(), ps::DEFAULT_TIMEOUT)
    }
    fn close(&self, processes: &[Value]) -> Result<Value, String> {
        powershell(
            &scripts::close_apps_script(processes)?,
            Duration::from_secs(60),
        )
    }
}
