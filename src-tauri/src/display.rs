//! The main monitor's refresh rate. A new rate is only tried at first: nothing
//! is saved until the user chooses Keep. The try runs in a second copy of this
//! program that switches back by itself when it hears nothing, or when Rankly
//! closes or crashes. Resolution, HDR, and other monitors are never changed.
use crate::win::highest_refresh_rate;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// How long the user has to answer, and the helper's own later deadline in case
/// Rankly itself stops responding.
pub const ANSWER_SECONDS: u64 = 15;
const HELPER_LIMIT: Duration = Duration::from_secs(ANSWER_SECONDS + 8);
const HELPER_ARGUMENT: &str = "--display-trial";
pub const NOT_KEPT: &str = "The new refresh rate was not kept.";

/// Windows can report 59 for 60 Hz and 143 for 144 Hz.
pub fn same_rate(a: u32, b: u32) -> bool {
    a.abs_diff(b) <= 1
}

/// The highest rate when it is clearly better (at least 10 Hz and 10%, the same
/// rule as the checkup); otherwise the current rate, meaning nothing to change.
pub fn target_rate(current: u32, highest: u32) -> u32 {
    if highest >= current + 10 && highest * 10 >= current * 11 {
        highest
    } else {
        current
    }
}

/// What the picture looks like at the current mode, to spot what a rate costs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub hdr: bool,
    pub bits: u32,
    /// 0 RGB, 1 YCbCr 4:4:4, 2 YCbCr 4:2:2, 3 YCbCr 4:2:0.
    pub encoding: u32,
}

/// Some cables and ports cannot carry full color at the top rate.
pub fn color_warning(before: Option<Color>, after: Option<Color>) -> Option<String> {
    let (before, after) = (before?, after?);
    if before.hdr && !after.hdr {
        return Some("HDR turns off at this rate.".into());
    }
    if after.bits < before.bits {
        return Some(format!(
            "Color drops from {}-bit to {}-bit at this rate.",
            before.bits, after.bits
        ));
    }
    if before.encoding <= 1 && matches!(after.encoding, 2 | 3) {
        return Some("Text and fine color detail look softer at this rate.".into());
    }
    None
}

/// One monitor's rate controls.
pub trait Screen {
    fn current(&self) -> Option<u32>;
    /// Switches without saving.
    fn preview(&self, hz: u32) -> Result<(), String>;
    /// Switches and saves the rate for this monitor.
    fn save(&self, hz: u32) -> Result<(), String>;
    /// Returns to the saved mode.
    fn undo(&self) -> Result<(), String>;
}

/// The helper's whole job. It keeps the rate only after an explicit "keep";
/// silence, a closed pipe, or anything else switches back.
pub fn run_trial(
    screen: &dyn Screen,
    hz: u32,
    answers: &Receiver<String>,
    limit: Duration,
    say: &mut dyn FnMut(&str),
) -> bool {
    if let Err(error) = screen.preview(hz) {
        let _ = screen.undo();
        say(&format!("error {error}"));
        return false;
    }
    say("ready");
    if !matches!(answers.recv_timeout(limit), Ok(answer) if answer == "keep") {
        let _ = screen.undo();
        say("undone");
        return false;
    }
    match screen.save(hz) {
        Ok(()) => {
            say("kept");
            true
        }
        Err(error) => {
            let _ = screen.undo();
            say(&format!("error {error}"));
            false
        }
    }
}

/// The running helper process, as Rankly sees it.
pub trait Helper {
    /// The helper's next line, or None if it ended or took too long.
    fn next(&mut self, limit: Duration) -> Option<String>;
    fn keep(&mut self);
    /// Closes the helper's input, which makes it switch back, and waits for it to end.
    fn stop(&mut self);
}

/// Tries a rate with the helper and asks the user. Every path that is not an
/// explicit Keep ends with the previous rate, even if the helper died.
pub fn supervise(
    screen: &dyn Screen,
    helper: &mut dyn Helper,
    previous: u32,
    hz: u32,
    ask: &dyn Fn() -> bool,
) -> Result<(), String> {
    let outcome = (|helper: &mut dyn Helper| {
        match helper.next(Duration::from_secs(15)).as_deref() {
            Some("ready") => {}
            Some(line) => return Err(line.strip_prefix("error ").unwrap_or(NOT_KEPT).to_string()),
            None => return Err("The refresh rate could not be tested safely.".into()),
        }
        if !screen.current().is_some_and(|now| same_rate(now, hz)) {
            return Err(format!("Windows did not switch to {hz} Hz."));
        }
        if !ask() {
            return Err(NOT_KEPT.to_string());
        }
        helper.keep();
        match helper.next(Duration::from_secs(10)).as_deref() {
            Some("kept") => Ok(()),
            Some(line) => Err(line.strip_prefix("error ").unwrap_or(NOT_KEPT).to_string()),
            None => Err("Windows could not save the new refresh rate.".into()),
        }
    })(helper);
    helper.stop();
    if outcome.is_err() && !screen.current().is_some_and(|now| same_rate(now, previous)) {
        // The helper should have done this already; never rely on it alone.
        let _ = screen.undo();
        if !screen.current().is_some_and(|now| same_rate(now, previous)) {
            let _ = screen.save(previous);
        }
    }
    outcome
}

/// Shows the question in the interface; false if it could not be shown.
pub type Show = dyn Fn(Value) -> bool + Send + Sync;
static SHOW: OnceLock<Box<Show>> = OnceLock::new();
static ANSWER: Mutex<Option<Sender<bool>>> = Mutex::new(None);

pub fn set_prompt(show: Box<Show>) {
    let _ = SHOW.set(show);
}

/// Asks and waits. Only a Keep that arrives in time returns true.
pub fn ask(show: impl FnOnce() -> bool, limit: Duration) -> bool {
    let (sender, receiver) = channel();
    let slot = || ANSWER.lock().unwrap_or_else(|e| e.into_inner());
    *slot() = Some(sender);
    let keep = show() && receiver.recv_timeout(limit) == Ok(true);
    *slot() = None;
    keep
}

/// The user's click. Ignored when nothing is being asked.
pub fn answer(keep: bool) {
    let waiting = ANSWER.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(sender) = waiting {
        let _ = sender.send(keep);
    }
}

/// Refresh rates by monitor device path, so tests can use monitors in memory.
pub trait Displays {
    fn rate(&self, monitor: &str) -> Result<u32, String>;
    /// Tries a rate and saves it only if the user keeps it.
    fn try_rate(&self, monitor: &str, hz: u32) -> Result<(), String>;
    /// Returns to a rate this monitor already used.
    fn set_rate(&self, monitor: &str, hz: u32) -> Result<(), String>;
}

/// The real monitors.
pub struct Monitors;

#[cfg(windows)]
mod native {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::time::Instant;
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
        DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
        DISPLAYCONFIG_TARGET_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS, QDC_VIRTUAL_REFRESH_RATE_AWARE,
    };
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, LUID};
    use windows_sys::Win32::Graphics::Gdi::{
        ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_TEST, CDS_UPDATEREGISTRY, DEVMODEW,
        DISP_CHANGE_SUCCESSFUL, DM_BITSPERPEL, DM_DISPLAYFLAGS, DM_DISPLAYFREQUENCY, DM_INTERLACED,
        DM_PELSHEIGHT, DM_PELSWIDTH, ENUM_CURRENT_SETTINGS, ENUM_REGISTRY_SETTINGS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};

    /// Windows 11 Dynamic Refresh Rate is active on this path (wingdi.h).
    const DISPLAYCONFIG_PATH_BOOST_REFRESH_RATE: u32 = 0x10;

    /// An attached monitor and the display device that currently drives it.
    #[derive(Clone)]
    struct Monitor {
        path: String,
        device: String,
        adapter: LUID,
        target: u32,
        duplicated: bool,
        dynamic: bool,
    }

    fn text(units: &[u16]) -> String {
        let end = units.iter().position(|c| *c == 0).unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end])
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn header<T>(kind: i32, adapter: LUID, id: u32) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
        DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: kind,
            size: std::mem::size_of::<T>() as u32,
            adapterId: adapter,
            id,
        }
    }

    fn active_paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
        // Windows 10 rejects the refresh-rate flag; it has no Dynamic Refresh Rate either.
        for flags in [
            QDC_ONLY_ACTIVE_PATHS | QDC_VIRTUAL_REFRESH_RATE_AWARE,
            QDC_ONLY_ACTIVE_PATHS,
        ] {
            for _ in 0..4 {
                let (mut paths, mut modes) = (0u32, 0u32);
                // SAFETY: buffers are sized by the preceding call and hold zeroed plain data.
                unsafe {
                    if GetDisplayConfigBufferSizes(flags, &mut paths, &mut modes) != 0 {
                        break;
                    }
                    let mut path_list: Vec<DISPLAYCONFIG_PATH_INFO> =
                        vec![std::mem::zeroed(); paths as usize];
                    let mut mode_list: Vec<DISPLAYCONFIG_MODE_INFO> =
                        vec![std::mem::zeroed(); modes as usize];
                    match QueryDisplayConfig(
                        flags,
                        &mut paths,
                        path_list.as_mut_ptr(),
                        &mut modes,
                        mode_list.as_mut_ptr(),
                        std::ptr::null_mut(),
                    ) {
                        0 => {
                            path_list.truncate(paths as usize);
                            return path_list;
                        }
                        // The layout changed between the two calls.
                        ERROR_INSUFFICIENT_BUFFER => continue,
                        _ => break,
                    }
                }
            }
        }
        Vec::new()
    }

    fn monitors() -> Vec<Monitor> {
        let paths = active_paths();
        let source = |p: &DISPLAYCONFIG_PATH_INFO| (luid(p.sourceInfo.adapterId), p.sourceInfo.id);
        paths
            .iter()
            .filter_map(|p| {
                let mut device = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                    header: header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(
                        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                        p.sourceInfo.adapterId,
                        p.sourceInfo.id,
                    ),
                    viewGdiDeviceName: [0; 32],
                };
                // SAFETY: both packets start with a header holding their exact type and size.
                unsafe {
                    if DisplayConfigGetDeviceInfo(&mut device.header) != 0 {
                        return None;
                    }
                    let mut name: DISPLAYCONFIG_TARGET_DEVICE_NAME = std::mem::zeroed();
                    name.header = header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(
                        DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                        p.targetInfo.adapterId,
                        p.targetInfo.id,
                    );
                    if DisplayConfigGetDeviceInfo(&mut name.header) != 0 {
                        return None;
                    }
                    Some(Monitor {
                        path: text(&name.monitorDevicePath),
                        device: text(&device.viewGdiDeviceName),
                        adapter: p.targetInfo.adapterId,
                        target: p.targetInfo.id,
                        duplicated: paths.iter().filter(|o| source(o) == source(p)).count() > 1,
                        dynamic: p.flags & DISPLAYCONFIG_PATH_BOOST_REFRESH_RATE != 0,
                    })
                }
            })
            .collect()
    }

    fn luid(value: LUID) -> (u32, i32) {
        (value.LowPart, value.HighPart)
    }

    fn find(path: &str) -> Result<Monitor, String> {
        monitors()
            .into_iter()
            .find(|m| m.path.eq_ignore_ascii_case(path))
            .ok_or_else(|| "The monitor is not connected.".into())
    }

    impl Monitor {
        fn mode(&self, index: u32) -> Option<DEVMODEW> {
            // SAFETY: a zeroed DEVMODEW with its size set, and a NUL-terminated device name.
            unsafe {
                let mut mode: DEVMODEW = std::mem::zeroed();
                mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
                (EnumDisplaySettingsW(wide(&self.device).as_ptr(), index, &mut mode) != 0)
                    .then_some(mode)
            }
        }

        fn live(&self) -> Option<DEVMODEW> {
            self.mode(ENUM_CURRENT_SETTINGS)
        }

        /// Progressive modes at the current resolution and color depth.
        fn choices(&self) -> Vec<DEVMODEW> {
            let Some(now) = self.live() else {
                return Vec::new();
            };
            (0..4096)
                .map_while(|i| self.mode(i))
                .filter(|m| {
                    m.dmPelsWidth == now.dmPelsWidth
                        && m.dmPelsHeight == now.dmPelsHeight
                        && m.dmBitsPerPel == now.dmBitsPerPel
                        && !interlaced(m)
                })
                .collect()
        }

        fn choice(&self, hz: u32) -> Option<DEVMODEW> {
            let choices = self.choices();
            choices
                .iter()
                .find(|m| m.dmDisplayFrequency == hz)
                .or_else(|| choices.iter().find(|m| same_rate(m.dmDisplayFrequency, hz)))
                .copied()
        }

        /// Checks a mode with the driver, then switches to it.
        fn switch(&self, hz: u32, flags: u32) -> Result<(), String> {
            let mut mode = self.choice(hz).ok_or_else(|| {
                format!("The monitor no longer offers {hz} Hz at this resolution.")
            })?;
            mode.dmFields = DM_PELSWIDTH
                | DM_PELSHEIGHT
                | DM_BITSPERPEL
                | DM_DISPLAYFLAGS
                | DM_DISPLAYFREQUENCY;
            for step in [CDS_TEST, flags] {
                // SAFETY: a mode this display listed, and a NUL-terminated device name.
                let status = unsafe {
                    ChangeDisplaySettingsExW(
                        wide(&self.device).as_ptr(),
                        &mode,
                        std::ptr::null_mut(),
                        step,
                        std::ptr::null(),
                    )
                };
                if status != DISP_CHANGE_SUCCESSFUL {
                    return Err(format!("Windows could not switch to {hz} Hz ({status})."));
                }
            }
            Ok(())
        }

        /// The desktop runs its saved mode. A game in exclusive fullscreen uses its
        /// own, and saving that one would be wrong.
        fn settled(&self) -> bool {
            let size = |m: &DEVMODEW| (m.dmPelsWidth, m.dmPelsHeight);
            match (self.live(), self.mode(ENUM_REGISTRY_SETTINGS)) {
                (Some(live), Some(saved)) => {
                    size(&live) == size(&saved)
                        && same_rate(live.dmDisplayFrequency, saved.dmDisplayFrequency)
                }
                _ => false,
            }
        }

        fn color(&self) -> Option<Color> {
            // SAFETY: the packet starts with a header holding its exact type and size.
            unsafe {
                let mut info: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = std::mem::zeroed();
                info.header = header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(
                    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                    self.adapter,
                    self.target,
                );
                (DisplayConfigGetDeviceInfo(&mut info.header) == 0).then_some(Color {
                    hdr: info.Anonymous.value & 2 != 0,
                    bits: info.bitsPerColorChannel,
                    encoding: info.colorEncoding as u32,
                })
            }
        }
    }

    fn interlaced(mode: &DEVMODEW) -> bool {
        // SAFETY: display modes use the display member of this union.
        unsafe { mode.Anonymous2.dmDisplayFlags & DM_INTERLACED != 0 }
    }

    impl Screen for Monitor {
        fn current(&self) -> Option<u32> {
            self.live().map(|m| m.dmDisplayFrequency)
        }
        fn preview(&self, hz: u32) -> Result<(), String> {
            self.switch(hz, 0)
        }
        fn save(&self, hz: u32) -> Result<(), String> {
            self.switch(hz, CDS_UPDATEREGISTRY)?;
            let saved = self
                .mode(ENUM_REGISTRY_SETTINGS)
                .map(|m| m.dmDisplayFrequency);
            if saved.is_some_and(|s| same_rate(s, hz)) {
                Ok(())
            } else {
                Err("Windows did not save the refresh rate.".into())
            }
        }
        fn undo(&self) -> Result<(), String> {
            // SAFETY: a null mode with no flags is the documented return to the saved mode.
            let status = unsafe {
                ChangeDisplaySettingsExW(
                    wide(&self.device).as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null(),
                )
            };
            if status == DISP_CHANGE_SUCCESSFUL {
                Ok(())
            } else {
                Err(format!(
                    "Windows could not return to the saved mode ({status})."
                ))
            }
        }
    }

    /// The main monitor for support checks. Read-only.
    pub fn probe() -> Value {
        // SAFETY: a plain metric read.
        let remote = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;
        let Some((device, _)) = crate::win::primary_display() else {
            return json!({"remote": remote});
        };
        let Some(monitor) = monitors().into_iter().find(|m| m.device == device) else {
            return json!({"remote": remote});
        };
        let current = monitor.live().map(|m| m.dmDisplayFrequency);
        let highest = monitor.live().and_then(|now| {
            let size = (now.dmPelsWidth, now.dmPelsHeight);
            let rates = monitor.choices();
            highest_refresh_rate(
                size,
                rates
                    .iter()
                    .map(|m| (m.dmPelsWidth, m.dmPelsHeight, m.dmDisplayFrequency, false)),
            )
        });
        json!({
            "monitor": monitor.path,
            "current": current,
            "highest": highest,
            "duplicated": monitor.duplicated,
            "dynamic": monitor.dynamic,
            "remote": remote,
        })
    }

    /// True when a monitor runs its saved mode, so a trial can start. Read-only.
    pub fn settled(path: &str) -> bool {
        find(path).is_ok_and(|m| m.settled())
    }

    /// Why a saved rate cannot be put back here, if it cannot. A failed or
    /// remote read is not proof that the monitor is gone, so the backup is kept.
    pub fn unrestorable(path: &str, hz: u32) -> Option<&'static str> {
        // SAFETY: a plain metric read.
        if unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0 || monitors().is_empty() {
            return None;
        }
        match find(path) {
            Err(_) => Some("That monitor is not connected, so its refresh rate was left alone."),
            Ok(m) if m.choice(hz).is_none() => {
                Some("That monitor no longer offers its old refresh rate, so it was left alone.")
            }
            Ok(_) => None,
        }
    }

    struct Process {
        child: Child,
        input: Option<ChildStdin>,
        lines: Receiver<String>,
    }

    /// Sends each line until the stream ends; the receiver then sees it closed.
    fn read_lines(stream: impl std::io::Read + Send + 'static) -> Receiver<String> {
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                if sender.send(line.trim().to_string()).is_err() {
                    break;
                }
            }
        });
        receiver
    }

    impl Process {
        fn start(path: &str, hz: u32) -> Result<Self, String> {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let program = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut child = Command::new(program)
                .args([HELPER_ARGUMENT, path, &hz.to_string()])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|_| "The refresh rate could not be tested safely.".to_string())?;
            let output = child.stdout.take().ok_or("No helper output.")?;
            Ok(Self {
                input: child.stdin.take(),
                lines: read_lines(output),
                child,
            })
        }
    }

    impl Helper for Process {
        fn next(&mut self, limit: Duration) -> Option<String> {
            self.lines.recv_timeout(limit).ok()
        }
        fn keep(&mut self) {
            if let Some(input) = self.input.as_mut() {
                let _ = input.write_all(b"keep\n").and_then(|()| input.flush());
            }
        }
        fn stop(&mut self) {
            self.input = None;
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                if !matches!(self.child.try_wait(), Ok(None)) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// Runs the trial when this process was started as the helper.
    pub fn helper(arguments: &[String]) -> bool {
        let [_, flag, path, hz] = arguments else {
            return false;
        };
        if flag != HELPER_ARGUMENT {
            return false;
        }
        let mut say = |line: &str| {
            // A closed pipe means Rankly is gone; switching back matters more.
            let mut out = std::io::stdout();
            let _ = writeln!(out, "{line}").and_then(|()| out.flush());
        };
        match (find(path), hz.parse::<u32>()) {
            (Ok(monitor), Ok(hz)) => {
                let answers = read_lines(std::io::stdin());
                run_trial(&monitor, hz, &answers, HELPER_LIMIT, &mut say);
            }
            _ => say("error The monitor is not connected."),
        }
        true
    }

    impl Displays for Monitors {
        fn rate(&self, path: &str) -> Result<u32, String> {
            find(path)?
                .current()
                .ok_or_else(|| "The refresh rate could not be read.".into())
        }

        fn try_rate(&self, path: &str, hz: u32) -> Result<(), String> {
            let monitor = find(path)?;
            let live = monitor
                .live()
                .ok_or("The refresh rate could not be read.")?;
            if !monitor.settled() {
                return Err("Close fullscreen games, then try again.".into());
            }
            let show = SHOW
                .get()
                .ok_or("Open Rankly to change the refresh rate.")?;
            let previous = live.dmDisplayFrequency;
            let before = monitor.color();
            let mut helper = Process::start(path, hz)?;
            supervise(&monitor, &mut helper, previous, hz, &|| {
                let question = json!({
                    "hz": hz,
                    "previous": previous,
                    "seconds": ANSWER_SECONDS,
                    "warning": color_warning(before, monitor.color()),
                });
                ask(|| show(question), Duration::from_secs(ANSWER_SECONDS))
            })
        }

        fn set_rate(&self, path: &str, hz: u32) -> Result<(), String> {
            let monitor = find(path)?;
            let at = |index: u32| {
                monitor
                    .mode(index)
                    .is_some_and(|m| same_rate(m.dmDisplayFrequency, hz))
            };
            if at(ENUM_CURRENT_SETTINGS) && at(ENUM_REGISTRY_SETTINGS) {
                return Ok(());
            }
            monitor.save(hz)
        }
    }
}

#[cfg(windows)]
pub use native::{helper, probe, settled, unrestorable};

#[cfg(not(windows))]
mod other {
    use super::*;
    const WINDOWS_ONLY: &str = "This feature requires Windows.";
    pub fn helper(_arguments: &[String]) -> bool {
        false
    }
    pub fn probe() -> Value {
        json!({})
    }
    pub fn settled(_path: &str) -> bool {
        false
    }
    pub fn unrestorable(_path: &str, _hz: u32) -> Option<&'static str> {
        None
    }
    impl Displays for Monitors {
        fn rate(&self, _: &str) -> Result<u32, String> {
            Err(WINDOWS_ONLY.into())
        }
        fn try_rate(&self, _: &str, _: u32) -> Result<(), String> {
            Err(WINDOWS_ONLY.into())
        }
        fn set_rate(&self, _: &str, _: u32) -> Result<(), String> {
            Err(WINDOWS_ONLY.into())
        }
    }
}

#[cfg(not(windows))]
pub use other::{helper, probe, settled, unrestorable};
