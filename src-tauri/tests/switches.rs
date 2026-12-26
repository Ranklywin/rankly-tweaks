//! The switches added after the December 2026 research pass: exact values,
//! support checks, and full apply/restore cycles against in-memory systems.
use rankly_tweaks_lib::catalog::{service_names, validate_tweak_ids, Tweak, CATALOG};
use rankly_tweaks_lib::engine::{Adapter, Engine};
use rankly_tweaks_lib::ops::*;
use rankly_tweaks_lib::scripts::{build_write_script, capabilities_script};
use rankly_tweaks_lib::support::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const SCHEME: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const USB: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const USB_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
const USB3_LINK: &str = "d4e98f31-5ffe-4ce1-be31-1b38b384c009";
const BUTTONS: &str = "4f971e89-eebd-4455-a8de-9e59040e7347";
const POWER_BUTTON: &str = "7648efa3-dd9c-4e3e-b566-50f929386280";
const SLEEP_BUTTON: &str = "96996bc0-ad50-47ec-923b-6f41874dd9eb";
const ADAPTER: &str = "11111111-2222-3333-4444-555555555555";
const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const NVIDIA_AUDIO: &str = r"HDAUDIO\FUNC_01&VEN_10DE&DEV_00A5";
/// Preferred Band choices, as the Intel drivers included with Windows name them.
const BANDS: [&str; 3] = [
    "1. No Preference",
    "2. Prefer 2.4GHz band",
    "3. Prefer 5GHz band",
];
const VSYNC: u32 = 0x00A8_79CF;
const GAME_FILTERS: u32 = 0x1075_D972;

fn tweak(id: &str) -> Tweak {
    validate_tweak_ids(&json!([id])).unwrap().remove(0)
}

fn power_value(subgroup: &str, setting: &str, value: u32) -> Value {
    json!({"scheme": SCHEME, "subgroup": subgroup, "setting": setting, "value": value, "available": true})
}

/// A PC where every new switch applies.
fn full() -> Value {
    json!({
        "build": 26200, "edition": "Professional", "admin": true, "scheme": SCHEME,
        "powerValues": [
            power_value(USB, USB_SUSPEND, 1), power_value(USB, USB3_LINK, 2),
            power_value(BUTTONS, POWER_BUTTON, 3), power_value(BUTTONS, SLEEP_BUTTON, 1),
        ],
        "services": service_names().iter().map(|n| json!({"name": n, "available": true})).collect::<Vec<_>>(),
        "cpu": "AMD Ryzen 9 9950X3D 16-Core Processor",
        "plans": [SCHEME, HIGH_PERFORMANCE],
        "wifiProperties": [
            wifi("BgScanGlobalBlocking", &["Never", "On Good RSSI", "Always"]),
            wifi("RoamingPreferredBandType", &BANDS),
        ],
        "nvidia": {"available": true, "display": true, "vrrOn": false},
        "support": {"keyboardLayouts": 2, "windowsKeyFree": true, "chrome": 159, "crashHeap": true,
            "gameFilters": true, "bluetoothAudio": true, "bluetoothCalls": true, "otherMicrophone": true,
            "updateRestartPolicy": false,
            "plan": HIGH_PERFORMANCE, "planType": 1, "cacheDriver": true,
            "wifiBands": {ADAPTER: "slow"},
            "audioIdle": [sound("0000", "Binary", json!([4, 0, 0, 0]))]},
    })
}

/// A sound device as support.rs reports it.
fn sound(number: &str, kind: &str, value: Value) -> Value {
    json!({"path": sound_path(number), "device": NVIDIA_AUDIO, "kind": kind, "value": value})
}

fn sound_path(number: &str) -> String {
    format!(
        r"HKLM:\SYSTEM\CurrentControlSet\Control\Class\{{4d36e96c-e325-11ce-bfc1-08002be10318}}\{number}\PowerSettings"
    )
}

fn wifi(keyword: &str, labels: &[&str]) -> Value {
    let choices: Vec<Value> = labels
        .iter()
        .enumerate()
        .map(|(i, l)| json!({"value": i.to_string(), "label": l}))
        .collect();
    json!({"type": "wifi-property", "adapter": ADAPTER, "deviceId": "PCI\\VEN_8086&DEV_2723&SUBSYS_00848086&REV_1A\\4&1",
        "keyword": keyword, "value": ["0"], "label": labels[0], "choices": choices, "available": true, "up": true})
}

fn with(mut context: Value, path: &str, value: Value) -> Value {
    *context.pointer_mut(path).expect(path) = value;
    context
}

fn reason(id: &str, context: &Value) -> String {
    unavailable_reason(&tweak(id), context).unwrap()
}

const NEW: [&str; 19] = [
    "voice-ducking-off",
    "power-button-guard",
    "bluetooth-aac-off",
    "bluetooth-stereo",
    "layout-switch-off",
    "windows-key-off",
    "nvidia-vsync-off",
    "nvidia-filters-off",
    "overlay-freeze-fix",
    "wifi-scan-spikes",
    "network-suite-off",
    "update-hours",
    "driver-updates-off",
    "crash-slowdown-off",
    "chrome-memory-saver",
    "x3d-balanced",
    "wifi-5ghz",
    "intel-usage-off",
    "monitor-sound-awake",
];

#[test]
fn every_new_switch_is_offered_on_a_pc_that_supports_it() {
    for id in NEW {
        assert_eq!(reason(id, &full()), "", "{id}");
        assert!(
            !operations_for(&[tweak(id)], &full()).unwrap().is_empty(),
            "{id}"
        );
    }
}

/// Registry path, value name, value, and type.
type Setting<'a> = (&'a str, &'a str, Value, &'a str);

#[test]
fn registry_switches_write_the_documented_values() {
    let wanted: [(&str, &[Setting]); 9] = [
        (
            "voice-ducking-off",
            &[(
                r"HKCU:\Software\Microsoft\Multimedia\Audio",
                "UserDuckingPreference",
                json!(3),
                "DWord",
            )],
        ),
        (
            "bluetooth-aac-off",
            &[(
                r"HKLM:\SYSTEM\CurrentControlSet\Services\BthA2dp\Parameters",
                "BluetoothAacEnable",
                json!(0),
                "DWord",
            )],
        ),
        (
            "layout-switch-off",
            &[
                (
                    r"HKCU:\Keyboard Layout\Toggle",
                    "Hotkey",
                    json!("3"),
                    "String",
                ),
                (
                    r"HKCU:\Keyboard Layout\Toggle",
                    "Language Hotkey",
                    json!("3"),
                    "String",
                ),
                (
                    r"HKCU:\Keyboard Layout\Toggle",
                    "Layout Hotkey",
                    json!("3"),
                    "String",
                ),
            ],
        ),
        (
            "windows-key-off",
            &[(
                r"HKLM:\SYSTEM\CurrentControlSet\Control\Keyboard Layout",
                "Scancode Map",
                json!([0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0x5B, 0xE0, 0, 0, 0, 0]),
                "Binary",
            )],
        ),
        (
            "overlay-freeze-fix",
            &[(
                r"HKLM:\SOFTWARE\Microsoft\Windows\Dwm",
                "OverlayMinFPS",
                json!(0),
                "DWord",
            )],
        ),
        (
            "update-hours",
            &[
                (
                    r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
                    "SetActiveHours",
                    json!(1),
                    "DWord",
                ),
                (
                    r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
                    "ActiveHoursStart",
                    json!(9),
                    "DWord",
                ),
                (
                    r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
                    "ActiveHoursEnd",
                    json!(3),
                    "DWord",
                ),
            ],
        ),
        (
            "driver-updates-off",
            &[(
                r"HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate",
                "ExcludeWUDriversInQualityUpdate",
                json!(1),
                "DWord",
            )],
        ),
        (
            "crash-slowdown-off",
            &[(
                r"HKLM:\SOFTWARE\Microsoft\FTH",
                "Enabled",
                json!(0),
                "DWord",
            )],
        ),
        (
            "chrome-memory-saver",
            &[
                (
                    r"HKLM:\SOFTWARE\Policies\Google\Chrome",
                    "HighEfficiencyModeEnabled",
                    json!(1),
                    "DWord",
                ),
                (
                    r"HKLM:\SOFTWARE\Policies\Google\Chrome",
                    "MemorySaverModeSavings",
                    json!(2),
                    "DWord",
                ),
            ],
        ),
    ];
    for (id, settings) in wanted {
        let t = tweak(id);
        let expected: Vec<Value> = settings
            .iter()
            .map(|(path, name, value, kind)| json!({"type":"registry","path":path,"name":name,"value":value,"kind":kind}))
            .collect();
        assert_eq!(
            operations_for(std::slice::from_ref(&t), &full()).unwrap(),
            expected,
            "{id}"
        );
        // Anything outside the user's own hive, and its Policies branch, needs administrator.
        assert!(
            t.admin || settings.iter().all(|s| s.0.starts_with("HKCU:")),
            "{id}"
        );
    }
}

#[test]
fn unsupported_pcs_get_a_reason_and_no_change() {
    let cases = [
        (
            "layout-switch-off",
            "/support/keyboardLayouts",
            json!(1),
            "Only one keyboard layout is installed",
        ),
        (
            "windows-key-off",
            "/support/windowsKeyFree",
            json!(false),
            "Preserves your existing key remapping",
        ),
        (
            "chrome-memory-saver",
            "/support/chrome",
            json!(125),
            "Chrome 126 or newer was not detected",
        ),
        (
            "chrome-memory-saver",
            "/support/chrome",
            Value::Null,
            "Chrome 126 or newer was not detected",
        ),
        (
            "crash-slowdown-off",
            "/support/crashHeap",
            json!(false),
            "Windows does not expose this setting",
        ),
        (
            "bluetooth-aac-off",
            "/support/bluetoothAudio",
            json!(false),
            "No paired Bluetooth headphones or speakers",
        ),
        (
            "bluetooth-aac-off",
            "/build",
            json!(19045),
            "Requires Windows 11",
        ),
        (
            "bluetooth-stereo",
            "/support/bluetoothCalls",
            json!(false),
            "No paired Bluetooth headset with a microphone",
        ),
        (
            "bluetooth-stereo",
            "/support/otherMicrophone",
            json!(false),
            "Needs another microphone, such as a USB or laptop mic",
        ),
        (
            "overlay-freeze-fix",
            "/build",
            json!(22631),
            "Requires Windows 11 24H2 or newer",
        ),
        (
            "update-hours",
            "/support/updateRestartPolicy",
            json!(true),
            "Another Windows Update policy already controls restarts",
        ),
        (
            "update-hours",
            "/edition",
            json!("Core"),
            "Requires Windows Pro, Enterprise, or Education",
        ),
        (
            "driver-updates-off",
            "/edition",
            json!("Core"),
            "Requires Windows Pro, Enterprise, or Education",
        ),
        (
            "nvidia-filters-off",
            "/support/gameFilters",
            json!(false),
            "Game Filters are already off in the NVIDIA app",
        ),
        (
            "nvidia-filters-off",
            "/nvidia/available",
            json!(false),
            "No NVIDIA graphics driver detected",
        ),
        (
            "nvidia-vsync-off",
            "/nvidia/available",
            json!(false),
            "No NVIDIA graphics driver detected",
        ),
        (
            "nvidia-vsync-off",
            "/nvidia/display",
            json!(false),
            "Main display is not connected to the NVIDIA GPU",
        ),
        (
            "nvidia-vsync-off",
            "/nvidia/vrrOn",
            json!(true),
            "G-SYNC is on. Use G-SYNC low-latency setup instead",
        ),
        (
            "nvidia-vsync-off",
            "/nvidia/vrrOn",
            Value::Null,
            "G-SYNC status could not be read",
        ),
        (
            "network-suite-off",
            "/services",
            json!([{"name": "WSearch", "available": true}]),
            "Killer, Intel Connectivity Performance Suite, or SmartByte was not detected",
        ),
        (
            "power-button-guard",
            "/powerValues",
            json!([power_value(BUTTONS, POWER_BUTTON, 3)]),
            "Not exposed by your hardware",
        ),
        (
            "x3d-balanced",
            "/cpu",
            json!("AMD Ryzen 7 9800X3D 8-Core Processor"),
            "Requires a 12- or 16-core Ryzen X3D processor",
        ),
        (
            "x3d-balanced",
            "/support/cacheDriver",
            json!(false),
            "Install the AMD chipset driver first",
        ),
        (
            "x3d-balanced",
            "/support/planType",
            json!(2),
            "Your power plan is already a Balanced type",
        ),
        (
            "x3d-balanced",
            "/support/planType",
            Value::Null,
            "Your power plan type could not be read",
        ),
        (
            "x3d-balanced",
            "/plans",
            json!([HIGH_PERFORMANCE]),
            "Power plan unavailable on this PC",
        ),
        (
            "wifi-5ghz",
            "/support/wifiBands",
            json!({ADAPTER: "fast"}),
            "Already on 5 GHz or 6 GHz Wi-Fi",
        ),
        (
            "wifi-5ghz",
            "/support/wifiBands",
            json!({ADAPTER: "single"}),
            "No strong 5 GHz signal from your Wi-Fi network",
        ),
        (
            "wifi-5ghz",
            "/support/wifiBands",
            json!({}),
            "Windows did not share your Wi-Fi band. Location access may be off",
        ),
        (
            "intel-usage-off",
            "/services",
            json!([{"name": "WSearch", "available": true}]),
            "Intel Computing Improvement Program was not detected",
        ),
        (
            "monitor-sound-awake",
            "/support/audioIdle",
            json!([]),
            "No active monitor, TV, or PC audio device with a sleep timer",
        ),
    ];
    for (id, path, value, expected) in cases {
        assert_eq!(
            reason(id, &with(full(), path, value)),
            expected,
            "{id} {path}"
        );
    }
    // Checks that could not run at all never enable a hardware-specific switch.
    let mut unread = full();
    unread.as_object_mut().unwrap().shift_remove("support");
    for id in [
        "layout-switch-off",
        "windows-key-off",
        "chrome-memory-saver",
        "crash-slowdown-off",
        "bluetooth-aac-off",
        "bluetooth-stereo",
        "update-hours",
        "nvidia-filters-off",
        "x3d-balanced",
        "wifi-5ghz",
        "monitor-sound-awake",
    ] {
        assert_ne!(reason(id, &unread), "", "{id}");
    }
}

#[test]
fn vsync_switches_can_never_be_offered_together() {
    for vrr in [json!(true), json!(false), Value::Null] {
        let mut context = with(full(), "/nvidia/vrrOn", vrr);
        context["nvidia"]["frameCap"] = json!(224);
        assert!(
            !reason("nvidia-vsync-off", &context).is_empty()
                || !reason("nvidia-gsync-latency", &context).is_empty()
        );
    }
}

#[test]
fn no_two_library_switches_write_the_same_setting() {
    let mut owners: HashMap<String, &str> = HashMap::new();
    for t in &CATALOG.tweaks {
        let mut keys: Vec<String> = t
            .operations
            .iter()
            .flatten()
            // Semicolon lists are merged token by token.
            .filter(|r| r.transform.is_none())
            .map(|r| format!("{}|{}", r.path, r.name).to_lowercase())
            .collect();
        keys.extend(t.services.iter().flatten().cloned());
        keys.extend(t.power_settings.iter().flatten().map(|s| s.setting.clone()));
        keys.extend(
            t.nvidia_settings
                .iter()
                .flatten()
                // Two V-Sync switches share one setting; the test above keeps them apart.
                .filter(|s| s.setting != VSYNC)
                .map(|s| s.setting.to_string()),
        );
        for key in keys {
            if let Some(other) = owners.insert(key.clone(), &t.id) {
                panic!("{key} is written by both {other} and {}", t.id);
            }
        }
    }
}

#[test]
fn existing_switches_gained_settings_without_breaking_old_backups() {
    let usb = tweak("usb-stability");
    let op = |setting: &str| json!({"type":"power-setting","scheme":SCHEME,"subgroup":USB,"setting":setting,"value":0});
    assert_eq!(
        operations_for(std::slice::from_ref(&usb), &full()).unwrap(),
        vec![op(USB_SUSPEND), op(USB3_LINK)]
    );
    // Plans without the USB 3 setting keep the original behavior.
    let older = with(
        full(),
        "/powerValues",
        json!([power_value(USB, USB_SUSPEND, 1)]),
    );
    assert_eq!(
        operations_for(std::slice::from_ref(&usb), &older).unwrap(),
        vec![op(USB_SUSPEND)]
    );
    let mut original = op(USB_SUSPEND);
    original["value"] = json!(1);
    validate_backup_operations(
        &json!({"before":[original],"after":[op(USB_SUSPEND)]}),
        &[usb],
    )
    .unwrap();

    // An older Intel driver: no *EEE, only Intel's own keyword.
    let property = |keyword: &str| json!({"adapter": ADAPTER, "keyword": keyword, "value": ["1"], "validValues": ["0", "1"]});
    let intel = json!({"networkProperties": [property("*RSS"), property("EEELinkAdvertisement"), property("ReduceSpeedOnPowerDown")]});
    let written: Vec<String> = operations_for(&[tweak("ethernet-optimization")], &intel)
        .unwrap()
        .iter()
        .map(|o| {
            format!(
                "{}={}",
                o["keyword"].as_str().unwrap(),
                o["value"][0].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(written, ["EEELinkAdvertisement=0", "*RSS=1"]);
}

#[test]
fn wifi_scan_fix_follows_the_driver_labels() {
    let ops = operations_for(&[tweak("wifi-scan-spikes")], &full()).unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0]["value"], json!(["1"]));
    assert_eq!(ops[0]["label"], "On Good RSSI");
    // Newer drivers hide the property, and other wording is never guessed.
    for properties in [
        json!([]),
        json!([wifi(
            "BgScanGlobalBlocking",
            &["Never", "Sometimes", "Always"]
        )]),
        json!([wifi("MIMOPowerSaveMode", &["Auto SMPS", "No SMPS"])]),
    ] {
        assert_eq!(
            reason("wifi-scan-spikes", &with(full(), "/wifiProperties", properties)),
            "No connected Intel Wi-Fi adapter with verified driver choices (English labels required)"
        );
    }
}

#[test]
fn hardware_checks_read_windows_data_correctly() {
    assert_eq!(major_version("159.0.8154.113"), Some(159));
    assert_eq!(major_version(""), None);
    let keys: Vec<String> = [
        "{0000110B-0000-1000-8000-00805F9B34FB}_VID&0001004c_PID&200e",
        "Dev_A1B2C3D4E5F6",
    ]
    .map(String::from)
    .into();
    assert!(has_bluetooth_service(&keys, "110b"));
    assert!(!has_bluetooth_service(&keys, "111e"));
    // A paired phone is an audio source and a call gateway, not a headset.
    let phone: Vec<String> = [
        "{0000110a-0000-1000-8000-00805f9b34fb}_LOCALMFG&0000",
        "{0000111f-0000-1000-8000-00805f9b34fb}_LOCALMFG&0000",
    ]
    .map(String::from)
    .into();
    assert!(!has_bluetooth_service(&phone, "110b") && !has_bluetooth_service(&phone, "111e"));

    assert!(is_other_microphone(1, "USB", 4));
    assert!(is_other_microphone(1, "HDAUDIO", 5));
    assert!(!is_other_microphone(1, "BTHHFENUM", 5)); // the headset itself
    assert!(!is_other_microphone(8, "USB", 4)); // unplugged
    assert!(!is_other_microphone(1, "HDAUDIO", 10)); // Stereo Mix and similar

    let ours = windows_key_map();
    assert_eq!(ours.len(), 20);
    assert!(windows_key_free(None, false, &ours));
    assert!(windows_key_free(Some(&ours), false, &ours));
    assert!(!windows_key_free(Some(&ours[..12]), false, &ours));
    assert!(!windows_key_free(None, true, &ours));
}

#[test]
fn only_listed_services_can_be_written() {
    let service = |name: &str| json!({"type":"service","name":name,"value":{"startup":4,"running":false,"delayed":{"exists":false}}});
    for name in service_names() {
        assert!(build_write_script(&[service(&name)]).is_ok(), "{name}");
        assert!(
            capabilities_script().contains(&format!("'{name}'")),
            "{name}"
        );
    }
    for name in [
        "WinDefend",
        "wuauserv",
        "Audiosrv",
        "INTCCoSvc",
        "SmbCoSvc",
        "BthA2dp",
    ] {
        assert!(build_write_script(&[service(name)]).is_err(), "{name}");
    }
}

/// Services, registry values, power settings, and NVIDIA settings in memory.
#[derive(Clone, Default)]
struct Pc {
    values: Arc<Mutex<HashMap<String, Value>>>,
    writes: Arc<Mutex<Vec<Vec<String>>>>,
    gone: Arc<Mutex<Vec<String>>>,
    context: Value,
}

impl Pc {
    fn new(context: Value, initial: Vec<Value>) -> Self {
        let pc = Pc {
            context,
            ..Default::default()
        };
        pc.store(&initial);
        pc
    }
    fn store(&self, ops: &[Value]) {
        let mut values = self.values.lock().unwrap();
        for o in ops {
            let key = operation_key(o).unwrap();
            // The Wi-Fi driver keeps listing its choices after a write.
            match values.get_mut(&key) {
                Some(stored) if o["type"] == "wifi-property" => {
                    stored["value"] = o["value"].clone();
                    stored["label"] = o["label"].clone();
                }
                _ => {
                    values.insert(key, o.clone());
                }
            }
        }
    }
    fn service(&self, name: &str) -> Value {
        self.values.lock().unwrap()[&format!("service/{name}")]["value"].clone()
    }
}

impl Adapter for Pc {
    fn read(&self, ops: &[Value]) -> Result<Value, String> {
        let values = self.values.lock().unwrap();
        ops.iter()
            .map(|o| {
                if self.unrestorable(o).is_some() {
                    return Err("Cannot find any service with that name.".into());
                }
                Ok(values.get(&operation_key(o)?).cloned().unwrap_or_else(|| {
                    let mut missing = o.clone();
                    let m = missing.as_object_mut().unwrap();
                    m.shift_remove("value");
                    m.shift_remove("kind");
                    m.insert("exists".into(), json!(false));
                    missing
                }))
            })
            .collect::<Result<Vec<_>, String>>()
            .map(Value::Array)
    }
    fn write(&self, ops: &[Value]) -> Result<(), String> {
        build_write_script(ops)?;
        if ops.iter().any(|o| self.unrestorable(o).is_some()) {
            return Err("Cannot find any service with that name.".into());
        }
        let names = ops.iter().map(|o| operation_key(o).unwrap()).collect();
        self.writes.lock().unwrap().push(names);
        self.store(ops);
        Ok(())
    }
    fn resolve(&self, selected: &[Tweak]) -> Result<Vec<Value>, String> {
        for t in selected {
            let reason = unavailable_reason(t, &self.context)?;
            if !reason.is_empty() {
                return Err(reason);
            }
        }
        operations_for(selected, &self.context)
    }
    fn unrestorable(&self, o: &Value) -> Option<&'static str> {
        let gone = o["type"] == "service"
            && self
                .gone
                .lock()
                .unwrap()
                .iter()
                .any(|n| o["name"] == n.as_str());
        gone.then_some("Skipped.")
    }
}

struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn temp() -> Dir {
    Dir(std::env::temp_dir().join(format!("rankly-switches-{}", uuid::Uuid::new_v4())))
}

fn service(name: &str, startup: u32, running: bool) -> Value {
    json!({"type":"service","name":name,"value":{"startup":startup,"running":running,"delayed":{"exists":false}}})
}

/// Starting values for one switch: everything a fresh PC would hold.
fn fresh(id: &str) -> Vec<Value> {
    operations_for(&[tweak(id)], &full())
        .unwrap()
        .into_iter()
        .filter_map(|o| match o["type"].as_str().unwrap() {
            "service" => Some(service(o["name"].as_str().unwrap(), 2, true)),
            "power-setting" => {
                let mut o = o;
                o["value"] = json!(1);
                Some(o)
            }
            "wifi-property" => full()["wifiProperties"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["keyword"] == o["keyword"])
                .cloned(),
            "power" => Some(json!({"type":"power","value":HIGH_PERFORMANCE})),
            _ if id == "monitor-sound-awake" => {
                let mut o = o;
                o["exists"] = json!(true);
                o["value"] = json!([4, 0, 0, 0]);
                Some(o)
            }
            // Crash protection is the one registry value Windows ships with.
            _ if id == "crash-slowdown-off" => Some(
                json!({"type":"registry","path":o["path"],"name":o["name"],"exists":true,"value":1,"kind":"DWord"}),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn every_new_switch_turns_on_and_fully_back_off() {
    for id in NEW {
        let dir = temp();
        let pc = Pc::new(full(), fresh(id));
        let ops = operations_for(&[tweak(id)], &full()).unwrap();
        let before = pc.read(&ops).unwrap();
        let engine = Engine::new(&dir.0, Box::new(pc.clone()));
        let entry = engine
            .apply(&json!([id]))
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(entry["status"], "applied", "{id}");
        assert!(
            equal_operations(&ops, &pc.read(&ops).unwrap()).unwrap(),
            "{id}"
        );
        assert_eq!(
            engine.apply(&json!([id])).unwrap(),
            json!({"unchanged": true}),
            "{id}"
        );
        engine
            .restore(entry["id"].as_str().unwrap())
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            equal_operations(before.as_array().unwrap(), &pc.read(&ops).unwrap()).unwrap(),
            "{id}"
        );
    }
}

#[test]
fn nvidia_switches_write_the_header_values() {
    assert_eq!(
        operations_for(&[tweak("nvidia-vsync-off")], &full()).unwrap(),
        vec![json!({"type":"nvidia-setting","setting":VSYNC,"value":0x0841_6747})]
    );
    assert_eq!(
        operations_for(&[tweak("nvidia-filters-off")], &full()).unwrap(),
        vec![json!({"type":"nvidia-setting","setting":GAME_FILTERS,"value":0})]
    );
}

fn killer_only() -> Value {
    with(
        full(),
        "/services",
        json!([{"name":"Killer Analytics Service","available":true},{"name":"Killer Network Service","available":true}]),
    )
}

#[test]
fn network_suite_stops_helpers_first_and_starts_them_last() {
    let dir = temp();
    let pc = Pc::new(
        killer_only(),
        vec![
            service("Killer Analytics Service", 3, false),
            service("Killer Network Service", 2, true),
        ],
    );
    let engine = Engine::new(&dir.0, Box::new(pc.clone()));
    let entry = engine.apply(&json!(["network-suite-off"])).unwrap();
    assert_eq!(pc.service("Killer Network Service")["startup"], 4);
    engine.restore(entry["id"].as_str().unwrap()).unwrap();
    let writes = pc.writes.lock().unwrap().clone();
    let (helper, main) = (
        "service/Killer Analytics Service".to_string(),
        "service/Killer Network Service".to_string(),
    );
    assert_eq!(writes[0], [helper.clone(), main.clone()]);
    assert_eq!(writes[1], [main, helper]);
    assert_eq!(pc.service("Killer Network Service")["running"], true);
}

#[test]
fn uninstalled_software_never_blocks_recovery() {
    let dir = temp();
    let pc = Pc::new(
        killer_only(),
        vec![
            service("Killer Analytics Service", 2, true),
            service("Killer Network Service", 2, true),
        ],
    );
    let engine = Engine::new(&dir.0, Box::new(pc.clone()));
    let first = engine.apply(&json!(["network-suite-off"])).unwrap();
    pc.gone
        .lock()
        .unwrap()
        .push("Killer Network Service".into());
    // The part that still exists is restored and verified.
    let done = engine.restore(first["id"].as_str().unwrap()).unwrap();
    assert_eq!(done["status"], "restored");
    assert_eq!(pc.service("Killer Analytics Service")["startup"], 2);

    // With everything uninstalled there is nothing to write, and older backups unlock.
    let dir = temp();
    let pc = Pc::new(killer_only(), pc_services());
    let engine = Engine::new(&dir.0, Box::new(pc.clone()));
    let older = engine.apply(&json!(["voice-ducking-off"])).unwrap();
    let newer = engine.apply(&json!(["network-suite-off"])).unwrap();
    pc.gone.lock().unwrap().extend([
        "Killer Network Service".into(),
        "Killer Analytics Service".into(),
    ]);
    assert_eq!(
        engine.restore(newer["id"].as_str().unwrap()).unwrap()["status"],
        "restored"
    );
    assert_eq!(
        engine.restore(older["id"].as_str().unwrap()).unwrap()["status"],
        "restored"
    );
}

fn pc_services() -> Vec<Value> {
    vec![
        service("Killer Analytics Service", 2, true),
        service("Killer Network Service", 2, true),
    ]
}

#[test]
fn on_demand_services_may_be_running_again_after_a_restore() {
    let manual = [service("BTAGService", 3, false)];
    assert!(matches_restored(&manual, &json!([service("BTAGService", 3, true)])).unwrap());
    // The startup type still has to match, and so does an Automatic service's state.
    assert!(!matches_restored(&manual, &json!([service("BTAGService", 4, true)])).unwrap());
    let automatic = [service("Killer Network Service", 2, true)];
    assert!(!matches_restored(
        &automatic,
        &json!([service("Killer Network Service", 2, false)])
    )
    .unwrap());
    assert!(!matches_restored(&manual, &Value::Null).unwrap());
}

#[test]
fn x3d_processors_are_only_ever_offered_the_plan_that_parks_cores() {
    for (cpu, dual) in [
        ("AMD Ryzen 9 7900X3D 12-Core Processor", true),
        ("AMD Ryzen 9 7950X3D 16-Core Processor", true),
        ("AMD Ryzen 9 9900X3D 12-Core Processor", true),
        ("AMD Ryzen 9 9950X3D 16-Core Processor", true),
        ("AMD Ryzen 9 7945HX3D with Radeon Graphics", true),
        ("AMD Ryzen 9 9955HX3D 16-Core Processor", true),
        // Extra cache on both core groups, or only one group.
        ("AMD Ryzen 9 9950X3D2 16-Core Processor", false),
        ("AMD Ryzen 7 7800X3D 8-Core Processor", false),
        ("AMD Ryzen 7 9800X3D 8-Core Processor", false),
        ("AMD Ryzen 5 7600X3D 6-Core Processor", false),
        ("AMD Ryzen 9 9950X 16-Core Processor", false),
        ("11th Gen Intel(R) Core(TM) i9-11900K @ 3.50GHz", false),
    ] {
        let context = with(full(), "/cpu", json!(cpu));
        assert_eq!(reason("x3d-balanced", &context).is_empty(), dual, "{cpu}");
        assert_eq!(
            reason("high-performance", &context).is_empty(),
            !dual,
            "{cpu}"
        );
    }
    // Once Balanced is active the switch reads as on instead of disappearing.
    let mut applied = with(full(), "/support/plan", json!(SCHEME));
    applied["support"]["planType"] = json!(2);
    assert_eq!(reason("x3d-balanced", &applied), "");
    // High performance applied by an older version can still be undone.
    let plan = |id: &str| json!({"type":"power","value":id});
    validate_backup_operations(
        &json!({"before":[plan(SCHEME)],"after":[plan(HIGH_PERFORMANCE)]}),
        &[tweak("high-performance")],
    )
    .unwrap();
}

#[test]
fn balanced_can_be_applied_with_other_power_switches() {
    let ops = operations_for(&[tweak("x3d-balanced"), tweak("usb-stability")], &full()).unwrap();
    assert_eq!(ops[0], json!({"type":"power","value":SCHEME}));
    assert!(ops[1..].iter().all(|o| o["scheme"] == SCHEME));
    assert_eq!(ops.len(), 3);
}

#[test]
fn five_ghz_switch_never_replaces_a_band_somebody_picked() {
    let band = |labels: &[&str], current: usize| {
        let mut p = wifi("RoamingPreferredBandType", labels);
        p["value"] = json!([current.to_string()]);
        p["label"] = json!(labels[current]);
        with(full(), "/wifiProperties", json!([p]))
    };
    let target = |context: &Value| {
        operations_for(&[tweak("wifi-5ghz")], context)
            .unwrap()
            .first()
            .map(|o| (o["value"][0].clone(), o["label"].clone()))
    };
    assert_eq!(
        target(&band(&BANDS, 0)),
        Some((json!("2"), json!("3. Prefer 5GHz band")))
    );
    // Older and newer drivers word or number the choices differently.
    let older = [
        "1. No Preference",
        "2. Prefer 2.4GHz band",
        "3. Prefer 5.2GHz band",
    ];
    assert_eq!(target(&band(&older, 0)).unwrap().0, "2");
    let newer = [
        "1. No Preference",
        "2. Prefer 2.4GHz band",
        "3. Prefer 5GHz band",
        "4. Prefer 6GHz band",
    ];
    assert_eq!(target(&band(&newer, 0)).unwrap().0, "2");
    for chosen in [1, 3] {
        assert_eq!(target(&band(&newer, chosen)), None);
        assert!(!reason("wifi-5ghz", &band(&newer, chosen)).is_empty());
    }
    // Already set: shown as on, whatever band the PC is using now.
    let applied = with(
        band(&BANDS, 2),
        "/support/wifiBands",
        json!({ADAPTER: "fast"}),
    );
    assert_eq!(reason("wifi-5ghz", &applied), "");
}

#[test]
fn uapsd_switch_works_with_the_name_intel_drivers_use() {
    let choices = ["Enabled", "Disabled"];
    for keyword in ["uAPSDSupport", "uAPSD"] {
        let context = with(full(), "/wifiProperties", json!([wifi(keyword, &choices)]));
        assert_eq!(reason("wifi-uapsd", &context), "", "{keyword}");
        let after = operations_for(&[tweak("wifi-uapsd")], &context).unwrap();
        assert_eq!(after[0]["keyword"], keyword);
        // Backups made under either name restore.
        validate_backup_operations(
            &json!({"before":[wifi(keyword, &choices)],"after":after}),
            &[tweak("wifi-uapsd")],
        )
        .unwrap();
        assert!(capabilities_script().contains(&format!("'{keyword}'")));
    }
}

#[test]
fn wifi_band_check_only_flags_a_strong_faster_signal() {
    use rankly_tweaks_lib::wifi::{band_state, Radio};
    let radio = |id: u8, name: &str, khz: u32, dbm: i32| Radio {
        bssid: [id; 6],
        ssid: name.as_bytes().to_vec(),
        khz,
        dbm,
    };
    let home = radio(1, "Home", 2_437_000, -50);
    let state = |others: &[Radio], me: u8| {
        let mut all = vec![home.clone()];
        all.extend_from_slice(others);
        band_state([me; 6], &all)
    };
    assert_eq!(state(&[radio(2, "Home", 5_180_000, -60)], 1), Some("slow"));
    assert_eq!(
        state(&[radio(2, "Home", 5_180_000, -82)], 1),
        Some("single")
    ); // too weak
    assert_eq!(
        state(&[radio(2, "Guest", 5_180_000, -40)], 1),
        Some("single")
    ); // another network
    assert_eq!(
        state(&[radio(2, "Home", 5_975_000, -40)], 1),
        Some("single")
    ); // 6 GHz only
    assert_eq!(state(&[radio(2, "Home", 5_180_000, -60)], 2), Some("fast"));
    assert_eq!(state(&[radio(2, "Home", 5_975_000, -60)], 2), Some("fast"));
    assert_eq!(state(&[], 9), None); // the connected radio is not listed
                                     // Two hidden networks share an empty name without being the same network.
    let hidden = [radio(1, "", 2_437_000, -50), radio(2, "", 5_180_000, -40)];
    assert_eq!(band_state([1; 6], &hidden), Some("single"));
}

#[test]
fn sound_switch_only_touches_the_plugged_in_timer_of_sound_devices() {
    let context = with(
        full(),
        "/support/audioIdle",
        json!([
            sound("0000", "Binary", json!([4, 0, 0, 0])),
            sound("0003", "DWord", json!(30)),
        ]),
    );
    let ops = operations_for(&[tweak("monitor-sound-awake")], &context).unwrap();
    assert_eq!(
        ops,
        vec![
            json!({"type":"registry","path":sound_path("0000"),"name":"PerformanceIdleTime",
                "value":[0,0,0,0],"kind":"Binary","device":NVIDIA_AUDIO}),
            json!({"type":"registry","path":sound_path("0003"),"name":"PerformanceIdleTime",
                "value":0,"kind":"DWord","device":NVIDIA_AUDIO}),
        ]
    );
    assert!(build_write_script(&ops).is_ok());
    // Nothing next to it can be written: other classes, other values, or odd paths.
    let write = |path: String, name: &str| {
        build_write_script(&[json!({"type":"registry","path":path,"name":name,
            "value":[0,0,0,0],"kind":"Binary","exists":true})])
    };
    for (path, name) in [
        (sound_path("0000"), "IdlePowerState"),
        (sound_path("0000"), "ConservationIdleTime"),
        (sound_path("00000"), "PerformanceIdleTime"),
        (sound_path(r"0000\..\0001"), "PerformanceIdleTime"),
        (
            sound_path("0000").replace("4d36e96c", "4d36e968"),
            "PerformanceIdleTime",
        ),
    ] {
        assert!(write(path.clone(), name).is_err(), "{path} {name}");
    }

    let original = |device: Value, value: Value| {
        let mut o = ops[0].clone();
        o["exists"] = json!(true);
        o["device"] = device;
        o["value"] = value;
        o
    };
    let check = |before: Value, after: Value| {
        validate_backup_operations(
            &json!({"before":[before],"after":[after]}),
            &[tweak("monitor-sound-awake")],
        )
    };
    let off = original(json!(NVIDIA_AUDIO), json!([0, 0, 0, 0]));
    let on = original(json!(NVIDIA_AUDIO), json!([4, 0, 0, 0]));
    check(on.clone(), off.clone()).unwrap();
    // No hardware name, different hardware, or a value Rankly never writes.
    assert!(check(original(Value::Null, json!([4, 0, 0, 0])), off.clone()).is_err());
    assert!(check(
        original(json!("HDAUDIO\\X"), json!([4, 0, 0, 0])),
        off.clone()
    )
    .is_err());
    assert!(check(original(json!(NVIDIA_AUDIO), json!([4])), off).is_err());
    assert!(check(on.clone(), on).is_err());

    assert_eq!(
        hd_audio_instance(r"{1}.HDAUDIO\FUNC_01&VEN_10DE\5&1"),
        Some(r"HDAUDIO\FUNC_01&VEN_10DE\5&1")
    );
    assert_eq!(
        hd_audio_instance(r"{1}.USB\VID_0ECB&PID_2069&MI_00\8&2"),
        None
    );
}

#[test]
fn intel_reporting_stops_helpers_first() {
    let written: Vec<Value> = operations_for(&[tweak("intel-usage-off")], &full())
        .unwrap()
        .iter()
        .map(|o| o["name"].clone())
        .collect();
    assert_eq!(
        written,
        [
            "Intel(R) SUR QC SAM",
            "USER_ESRV_SVC_QUEENCREEK",
            "SystemUsageReportSvc_QUEENCREEK",
            "ESRV_SVC_QUEENCREEK"
        ]
    );
}
