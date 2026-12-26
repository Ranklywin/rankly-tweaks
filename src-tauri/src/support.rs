//! Read-only checks for switches that only make sense on some PCs. Nothing here
//! writes: each value answers "does this PC have the thing this switch changes?"
use crate::catalog::CATALOG;
use serde_json::{json, Value};

/// Chrome's major version, from text such as `159.0.8154.113`.
pub fn major_version(text: &str) -> Option<u32> {
    text.trim().split('.').next()?.parse().ok()
}

/// Whether any Bluetooth device key (`{0000110b-...}_VID&...`) is for a service.
/// 110B is Audio Sink (headphones and speakers); 111E is Hands-Free (headset mic).
pub fn has_bluetooth_service(keys: &[String], uuid16: &str) -> bool {
    let prefix = format!("{{0000{uuid16}-0000-1000-8000-00805f9b34fb}}").to_lowercase();
    keys.iter().any(|k| k.to_lowercase().starts_with(&prefix))
}

/// An active, non-Bluetooth microphone or wired headset. `state` 1 is active;
/// form factors 4 and 5 are microphone and headset.
pub fn is_other_microphone(state: u32, enumerator: &str, form: u32) -> bool {
    state == 1 && matches!(form, 4 | 5) && !enumerator.to_lowercase().starts_with("bth")
}

/// True when Windows has no key remapping, or only the one Rankly writes.
pub fn windows_key_free(map: Option<&[u8]>, extended: bool, ours: &[u8]) -> bool {
    !extended && map.is_none_or(|m| m == ours)
}

/// The Scancode Map bytes written by the left Windows key switch.
pub fn windows_key_map() -> Vec<u8> {
    CATALOG
        .tweaks
        .iter()
        .find(|t| t.id == "windows-key-off")
        .and_then(|t| t.operations.as_ref()?.first()?.value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
        .collect()
}

/// `{1}.HDAUDIO\FUNC_01&VEN_10DE...` without the number Windows puts in front.
/// Only PC and monitor (HD Audio) devices use the driver's sleep timer.
pub fn hd_audio_instance(text: &str) -> Option<&str> {
    let instance = text.split_once("}.").map_or(text, |(_, rest)| rest);
    instance
        .to_uppercase()
        .starts_with(r"HDAUDIO\")
        .then_some(instance)
}

/// The registry key holding one sound device's driver settings.
fn audio_class_key(path: &str) -> Option<&str> {
    path.strip_prefix(r"HKLM:\")?
        .strip_suffix(r"\PowerSettings")
}

#[cfg(windows)]
mod native {
    use super::*;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::System::Power::{PowerGetActiveScheme, PowerReadACValueIndex};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, REG_BINARY, REG_DWORD, REG_SZ, RRF_RT_REG_BINARY,
        RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;

    const MACHINE: HKEY = HKEY_LOCAL_MACHINE;
    const USER: HKEY = HKEY_CURRENT_USER;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Reads a REG_SZ, REG_DWORD, or REG_BINARY value; anything else is None.
    fn read(root: HKEY, path: &str, name: &str) -> Option<(u32, Vec<u8>)> {
        let (path, name) = (wide(path), wide(name));
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_DWORD | RRF_RT_REG_BINARY;
        let (mut kind, mut size) = (0u32, 0u32);
        // SAFETY: NUL-terminated names; the first call only reports the size, and
        // the second fills a buffer of that size.
        unsafe {
            if RegGetValueW(
                root,
                path.as_ptr(),
                name.as_ptr(),
                flags,
                &mut kind,
                std::ptr::null_mut(),
                &mut size,
            ) != 0
            {
                return None;
            }
            let mut data = vec![0u8; size as usize];
            if RegGetValueW(
                root,
                path.as_ptr(),
                name.as_ptr(),
                flags,
                &mut kind,
                data.as_mut_ptr().cast(),
                &mut size,
            ) != 0
            {
                return None;
            }
            data.truncate(size as usize);
            Some((kind, data))
        }
    }

    fn dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
        let (kind, data) = read(root, path, name)?;
        (kind == REG_DWORD && data.len() == 4)
            .then(|| u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
    }

    fn text(root: HKEY, path: &str, name: &str) -> Option<String> {
        let (kind, data) = read(root, path, name)?;
        if kind != REG_SZ {
            return None;
        }
        let units: Vec<u16> = data
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|c| *c != 0)
            .collect();
        Some(String::from_utf16_lossy(&units))
    }

    struct Key(HKEY);
    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the handle was opened below and is closed once.
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn open(root: HKEY, path: &str) -> Option<Key> {
        let mut key: HKEY = std::ptr::null_mut();
        // SAFETY: a NUL-terminated path and a valid out-pointer.
        let status = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, KEY_READ, &mut key) };
        (status == 0).then_some(Key(key))
    }

    fn subkeys(root: HKEY, path: &str) -> Vec<String> {
        let Some(key) = open(root, path) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for index in 0..4096 {
            let mut name = [0u16; 256];
            let mut length = name.len() as u32;
            // SAFETY: key names are at most 255 characters; the buffer holds 256.
            let status = unsafe {
                RegEnumKeyExW(
                    key.0,
                    index,
                    name.as_mut_ptr(),
                    &mut length,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if status != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&name[..length as usize]));
        }
        out
    }

    fn chrome() -> Option<u32> {
        const APP: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\chrome.exe";
        const CLIENT: &str = r"Google\Update\Clients\{8A69D345-D564-463C-AFF1-A69D9E530F96}";
        if open(MACHINE, APP).is_none() && open(USER, APP).is_none() {
            return None;
        }
        text(MACHINE, &format!(r"SOFTWARE\WOW6432Node\{CLIENT}"), "pv")
            .or_else(|| text(USER, &format!(r"SOFTWARE\{CLIENT}"), "pv"))
            .or_else(|| text(USER, r"SOFTWARE\Google\Chrome\BLBeacon", "version"))
            .and_then(|v| major_version(&v))
    }

    /// The NVIDIA driver loads its filter hook when this per-user value, or the
    /// machine-wide one if there is no per-user value, says True.
    fn game_filters() -> bool {
        const PATH: &str = r"SOFTWARE\NVIDIA Corporation\Ansel";
        text(USER, PATH, "FreestyleEnabled")
            .or_else(|| text(MACHINE, PATH, "FreestyleEnabled"))
            .is_some_and(|v| v.eq_ignore_ascii_case("true"))
    }

    fn other_microphone() -> bool {
        const CAPTURE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture";
        subkeys(MACHINE, CAPTURE).iter().any(|id| {
            let device = format!(r"{CAPTURE}\{id}");
            let properties = format!(r"{device}\Properties");
            let state = dword(MACHINE, &device, "DeviceState");
            let enumerator = text(
                MACHINE,
                &properties,
                "{a45c254e-df1c-4efd-8020-67d146a850e0},24",
            );
            let form = dword(
                MACHINE,
                &properties,
                "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},0",
            );
            match (state, enumerator, form) {
                (Some(state), Some(enumerator), Some(form)) => {
                    is_other_microphone(state, &enumerator, form)
                }
                _ => false,
            }
        })
    }

    /// The hardware behind a saved sound-device path, or None once it is gone.
    pub fn audio_device(path: &str) -> Option<String> {
        text(MACHINE, audio_class_key(path)?, "MatchingDeviceId")
    }

    /// Active PC and monitor sound outputs whose driver has a plugged-in sleep timer.
    fn audio_idle() -> Vec<Value> {
        const RENDER: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render";
        const INSTANCE: &str = "{b3f8fa53-0004-438e-9003-51a46e139bfc},2";
        const CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class";
        let mut out: Vec<Value> = Vec::new();
        for id in subkeys(MACHINE, RENDER) {
            let endpoint = format!(r"{RENDER}\{id}");
            if dword(MACHINE, &endpoint, "DeviceState") != Some(1) {
                continue;
            }
            let found = (|| {
                let instance = text(MACHINE, &format!(r"{endpoint}\Properties"), INSTANCE)?;
                let instance = hd_audio_instance(&instance)?;
                let enumerated = format!(r"SYSTEM\CurrentControlSet\Enum\{instance}");
                let driver = text(MACHINE, &enumerated, "Driver")?.to_lowercase();
                let settings = format!(r"{CLASS}\{driver}\PowerSettings");
                let (kind, data) = read(MACHINE, &settings, crate::ops::AUDIO_IDLE_NAME)?;
                let (kind, value) = match kind {
                    REG_BINARY => ("Binary", json!(data)),
                    REG_DWORD => ("DWord", json!(u32::from_le_bytes(data.try_into().ok()?))),
                    _ => return None,
                };
                let path = format!(r"HKLM:\{settings}");
                let device = audio_device(&path)?;
                Some(json!({"path": path, "device": device, "kind": kind, "value": value}))
            })();
            // One device can offer several outputs.
            out.extend(found.filter(|d| !out.iter().any(|o| o["path"] == d["path"])));
        }
        out
    }

    /// The active power plan and its type: 0 power saver, 1 high performance, 2 balanced.
    fn active_plan() -> Option<(String, Option<u32>)> {
        const NO_SUBGROUP: GUID = GUID::from_u128(0xfea3413e_7e05_4911_9a71_700331f1c294);
        const PLAN_TYPE: GUID = GUID::from_u128(0x245d8541_3943_4422_b025_13a784f679b7);
        let mut active: *mut GUID = std::ptr::null_mut();
        // SAFETY: valid out-pointers; Windows allocates the plan ID and it is freed once.
        unsafe {
            if PowerGetActiveScheme(std::ptr::null_mut(), &mut active) != 0 || active.is_null() {
                return None;
            }
            let plan = *active;
            LocalFree(active.cast());
            let mut kind = 0u32;
            let status = PowerReadACValueIndex(
                std::ptr::null_mut(),
                &plan,
                &NO_SUBGROUP,
                &PLAN_TYPE,
                &mut kind,
            );
            Some((crate::wifi::guid_text(&plan), (status == 0).then_some(kind)))
        }
    }

    pub fn probe() -> Value {
        const KEYBOARD: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layout";
        const UPDATE: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU";
        let bluetooth = subkeys(MACHINE, r"SYSTEM\CurrentControlSet\Enum\BTHENUM");
        let map = read(MACHINE, KEYBOARD, "Scancode Map").map(|(kind, data)| {
            // A value of another type is somebody else's; never treat it as ours.
            if kind == REG_BINARY {
                data
            } else {
                Vec::new()
            }
        });
        let extended = read(MACHINE, KEYBOARD, "Scancode Map Ex").is_some();
        // SAFETY: a zero-length query only returns the number of loaded layouts.
        let layouts = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
        // Either policy makes Windows ignore active hours.
        let restart_policy = [
            "NoAutoRebootWithLoggedOnUsers",
            "AlwaysAutoRebootAtScheduledTime",
        ]
        .iter()
        .any(|name| dword(MACHINE, UPDATE, name) == Some(1));
        let plan = active_plan();
        json!({
            "plan": plan.as_ref().map(|p| &p.0),
            "planType": plan.as_ref().and_then(|p| p.1),
            "cacheDriver": open(MACHINE, r"SYSTEM\CurrentControlSet\Services\amd3dvcache").is_some(),
            "audioIdle": audio_idle(),
            "wifiBands": crate::wifi::bands(),
            "keyboardLayouts": layouts,
            "windowsKeyFree": windows_key_free(map.as_deref(), extended, &windows_key_map()),
            "chrome": chrome(),
            "crashHeap": dword(MACHINE, r"SOFTWARE\Microsoft\FTH", "Enabled").is_some(),
            "gameFilters": game_filters(),
            "bluetoothAudio": has_bluetooth_service(&bluetooth, "110b"),
            "bluetoothCalls": has_bluetooth_service(&bluetooth, "111e"),
            "otherMicrophone": other_microphone(),
            "updateRestartPolicy": restart_policy,
        })
    }

    /// False once a service was uninstalled, or is waiting for a restart to go.
    pub fn service_installed(name: &str) -> bool {
        let path = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
        open(MACHINE, &path).is_some() && dword(MACHINE, &path, "DeleteFlag") != Some(1)
    }
}

#[cfg(windows)]
pub use native::{audio_device, probe, service_installed};

#[cfg(not(windows))]
pub fn probe() -> Value {
    json!({})
}

#[cfg(not(windows))]
pub fn service_installed(_name: &str) -> bool {
    true
}

#[cfg(not(windows))]
pub fn audio_device(path: &str) -> Option<String> {
    audio_class_key(path).map(String::from)
}
