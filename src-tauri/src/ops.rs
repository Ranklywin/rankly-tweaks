//! Port of shared/operations.mjs and the small settings modules it used.
//! Behavior is pinned by tests/parity.rs against the original JavaScript.
use crate::catalog::{
    game_preference_recovery, RegSetting, Tweak, WifiSetting, CATALOG, GAME_GPU_ID,
};
use crate::display::{same_rate, target_rate};
use crate::js::{array, get, get_str, is_integer, js_len, js_string, json_eq, strict_eq, truthy};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

static GUID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[a-f\d]{8}(?:-[a-f\d]{4}){3}-[a-f\d]{12}$").unwrap());
static INTEL_WIFI: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^PCI\\VEN_8086&DEV_[0-9A-F]{4}(?:&|\\)").unwrap());
static WIFI_ID_CHARS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[a-z0-9_&\\.\-]+$").unwrap());
static SCALAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{1,10}$").unwrap());
static CONTROL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x00-\x1f]").unwrap());
static PRO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(Professional|Enterprise|Education|IoTEnterprise)").unwrap()
});
static X3D: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)X3D").unwrap());
/// Ryzen processors with extra cache on only one of two core groups. The 9950X3D2
/// has it on both, so it does not match.
static DUAL_X3D: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:(?:79|99)[05]0X3D|(?:7945|9955)HX3D)\b").unwrap());
/// The power settings of one sound device: Windows' MEDIA class and its number.
static AUDIO_IDLE_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\\{4d36e96c-e325-11ce-bfc1-08002be10318\}\\[0-9]{4}\\PowerSettings$").unwrap()
});
pub const AUDIO_IDLE_NAME: &str = "PerformanceIdleTime";
const BALANCED_PLAN: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
static DRIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[a-z]:\\").unwrap());
static EXE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.exe$").unwrap());
static BAD_PART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[\x00-\x1f<>:"/|?*]"#).unwrap());
static TRAILING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ .]$").unwrap());
static RESERVED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)").unwrap());

pub fn is_guid(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| GUID.is_match(s))
}

// --- Wi-Fi (shared/wifi-settings.mjs) ---------------------------------------------

fn scalar(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str)
        .is_some_and(|s| SCALAR.is_match(s) && s.parse::<u64>().is_ok_and(|n| n <= 4_294_967_295))
}

pub fn is_intel_wifi_id(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str)
        .is_some_and(|s| js_len(s) <= 512 && INTEL_WIFI.is_match(s) && WIFI_ID_CHARS.is_match(s))
}

pub fn wifi_label(v: Option<&Value>) -> String {
    v.and_then(Value::as_str)
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default()
}

pub fn valid_wifi_value(o: Option<&Value>) -> bool {
    let Some(o) = o else { return false };
    let Some(values) = array(get(o, "value")) else {
        return false;
    };
    let Some(label) = get_str(o, "label") else {
        return false;
    };
    values.len() == 1
        && scalar(values.first())
        && !label.trim().is_empty()
        && js_len(label) <= 128
        && !CONTROL.is_match(label)
}

/// Whether a driver label is the choice this switch sets, or another driver's name for it.
fn is_wifi_target(setting: &WifiSetting, label: Option<&Value>) -> bool {
    let label = wifi_label(label);
    std::iter::once(&setting.target)
        .chain(&setting.other_labels)
        .any(|t| t.trim().to_lowercase() == label)
}

pub fn wifi_target(setting: &WifiSetting, property: &Value) -> Option<Value> {
    if !truthy(Some(property))
        || !get_str(property, "keyword").is_some_and(|k| setting.has_keyword(k))
        || !is_intel_wifi_id(get(property, "deviceId"))
        || get(property, "available") != Some(&Value::Bool(true))
        || get(property, "up") != Some(&Value::Bool(true))
        || !valid_wifi_value(Some(property))
    {
        return None;
    }
    let choices = array(get(property, "choices"))?;
    if choices.len() < 2
        || choices.len() > 16
        || choices.iter().any(|c| {
            !truthy(Some(c))
                || !scalar(get(c, "value"))
                || !valid_wifi_value(Some(
                    &json!({"value":[get(c,"value")], "label": get(c,"label")}),
                ))
        })
    {
        return None;
    }
    let values: HashSet<String> = choices.iter().map(|c| js_string(get(c, "value"))).collect();
    let labels: HashSet<String> = choices
        .iter()
        .map(|c| wifi_label(get(c, "label")))
        .collect();
    if values.len() != choices.len() || labels.len() != choices.len() {
        return None;
    }
    let current = array(get(property, "value")).and_then(|v| v.first());
    if !choices.iter().any(|c| {
        strict_eq(get(c, "value"), current)
            && wifi_label(get(c, "label")) == wifi_label(get(property, "label"))
    }) {
        return None;
    }
    let label = get(property, "label");
    if !setting.from.is_empty()
        && !is_wifi_target(setting, label)
        && !setting
            .from
            .iter()
            .any(|f| f.trim().to_lowercase() == wifi_label(label))
    {
        return None;
    }
    choices
        .iter()
        .find(|c| is_wifi_target(setting, get(c, "label")))
        .cloned()
}

/// Why preferring 5 GHz would not help this PC right now, from wifi.rs. A PC that
/// already has the setting keeps showing it as on.
fn wifi_band_reason(t: &Tweak, context: &Value) -> &'static str {
    let Some(setting) = &t.wifi_setting else {
        return "";
    };
    let properties = array(get(context, "wifiProperties"));
    let adapters: Vec<&Value> = properties
        .into_iter()
        .flatten()
        .filter(|p| wifi_target(setting, p).is_some())
        .collect();
    if adapters
        .iter()
        .any(|p| is_wifi_target(setting, get(p, "label")))
    {
        return "";
    }
    let bands = get(context, "support").and_then(|s| get(s, "wifiBands"));
    let any = |state: &str| {
        adapters.iter().any(|p| {
            let id = get_str(p, "adapter").unwrap_or_default().to_lowercase();
            bands.and_then(|b| get_str(b, &id)) == Some(state)
        })
    };
    if any("slow") {
        ""
    } else if any("fast") {
        "Already on 5 GHz or 6 GHz Wi-Fi"
    } else if any("single") {
        "No strong 5 GHz signal from your Wi-Fi network"
    } else {
        "Windows did not share your Wi-Fi band. Location access may be off"
    }
}

// --- Sound devices ----------------------------------------------------------------

/// A sleep timer as drivers store it: four bytes, or a DWORD. Zero means never.
fn valid_audio_idle(o: &Value) -> bool {
    match get_str(o, "kind") {
        Some("Binary") => array(get(o, "value")).is_some_and(|b| {
            b.len() == 4 && b.iter().all(|v| v.as_u64().is_some_and(|n| n <= 255))
        }),
        Some("DWord") => nvidia_value(get(o, "value")).is_some(),
        _ => false,
    }
}

fn is_audio_idle(o: &Value) -> bool {
    get_str(o, "type") == Some("registry")
        && get_str(o, "name") == Some(AUDIO_IDLE_NAME)
        && get_str(o, "path").is_some_and(|p| AUDIO_IDLE_PATH.is_match(p))
}

fn audio_idle_off(kind: Option<&str>) -> Value {
    if kind == Some("DWord") {
        json!(0)
    } else {
        json!([0, 0, 0, 0])
    }
}

/// One change per active sound device that has a sleep timer, from support.rs.
/// `device` names the hardware, because Windows can reuse the number in the path.
fn audio_idle_operations(context: &Value) -> Vec<Value> {
    let devices = get(context, "support").and_then(|s| array(get(s, "audioIdle")));
    devices
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let o = obj(vec![
                ("type", json!("registry")),
                ("path", get(d, "path")?.clone()),
                ("name", json!(AUDIO_IDLE_NAME)),
                ("value", audio_idle_off(get_str(d, "kind"))),
                ("kind", get(d, "kind")?.clone()),
                ("device", get(d, "device")?.clone()),
            ]);
            (is_audio_idle(&o) && valid_audio_idle(d)).then_some(o)
        })
        .collect()
}

// --- Keyboard (shared/keyboard-settings.mjs) --------------------------------------

pub fn valid_shortcut_value(v: Option<&Value>) -> bool {
    is_integer(v)
        && v.and_then(Value::as_f64)
            .is_some_and(|f| [0.0, 4.0, 8.0, 12.0].contains(&f))
}

pub fn keyboard_availability(context: &Value) -> String {
    let Some(values) = array(get(context, "keyboardShortcuts")) else {
        return "Windows keyboard shortcut support could not be verified".into();
    };
    let verified = |name: &str| {
        values.iter().any(|s| {
            get_str(s, "name") == Some(name)
                && get(s, "available") == Some(&Value::Bool(true))
                && get(s, "active").is_some_and(Value::is_boolean)
                && valid_shortcut_value(get(s, "value"))
        })
    };
    if CATALOG.keyboard_shortcuts.iter().any(|n| !verified(n)) {
        return "Windows keyboard shortcut support could not be verified".into();
    }
    if values.iter().any(|s| {
        get_str(s, "name").is_some_and(|n| CATALOG.keyboard_shortcuts.iter().any(|k| k == n))
            && truthy(get(s, "active"))
    }) {
        return "Preserves active Sticky Keys, Toggle Keys, or Filter Keys".into();
    }
    String::new()
}

// --- Services (shared/aggressive.mjs) ---------------------------------------------

pub fn valid_service_value(v: Option<&Value>) -> bool {
    let Some(v) = v.filter(|v| truthy(Some(v))) else {
        return false;
    };
    let startup = get(v, "startup").and_then(Value::as_f64);
    let Some(delayed) = get(v, "delayed").filter(|d| truthy(Some(d))) else {
        return false;
    };
    let Some(exists) = get(delayed, "exists").and_then(Value::as_bool) else {
        return false;
    };
    startup.is_some_and(|s| [2.0, 3.0, 4.0].contains(&s))
        && get(v, "running").is_some_and(Value::is_boolean)
        && (!exists
            || (get_str(delayed, "kind") == Some("DWord")
                && get(delayed, "value")
                    .and_then(Value::as_f64)
                    .is_some_and(|d| d == 0.0 || d == 1.0)))
}

fn field<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(|v| get(v, k))
}

pub fn equal_service_value(expected: Option<&Value>, actual: Option<&Value>) -> bool {
    if !strict_eq(field(expected, "startup"), field(actual, "startup"))
        || !strict_eq(field(expected, "running"), field(actual, "running"))
    {
        return false;
    }
    let Some(ed) = field(expected, "delayed").filter(|d| truthy(Some(d))) else {
        return true;
    };
    let ad = field(actual, "delayed");
    if !strict_eq(get(ed, "exists"), ad.and_then(|d| get(d, "exists"))) {
        return false;
    }
    if !truthy(get(ed, "exists")) {
        return true;
    }
    strict_eq(get(ed, "kind"), ad.and_then(|d| get(d, "kind")))
        && strict_eq(get(ed, "value"), ad.and_then(|d| get(d, "value")))
}

// --- Game preferences (shared/game-preferences.mjs) -------------------------------

pub fn is_local_game_executable(v: Option<&Value>) -> bool {
    let Some(s) = v.and_then(Value::as_str) else {
        return false;
    };
    if js_len(s) > 16383 || !DRIVE.is_match(s) || !EXE.is_match(s) {
        return false;
    }
    let rest: String = s.chars().skip(3).collect();
    let parts: Vec<&str> = rest.split('\\').collect();
    !parts.is_empty()
        && parts.iter().all(|p| {
            !p.is_empty()
                && !BAD_PART.is_match(p)
                && !TRAILING.is_match(p)
                && *p != "."
                && *p != ".."
                && !RESERVED.is_match(p)
        })
}

pub fn game_preference_definition(path: &str) -> Tweak {
    let name = path.rsplit('\\').next().unwrap_or(path);
    Tweak {
        name: format!("{name} · High performance GPU"),
        game_path: Some(path.to_string()),
        operations: Some(vec![RegSetting {
            path: CATALOG.game_gpu_registry.clone(),
            name: path.to_string(),
            kind: "String".into(),
            value: json!("GpuPreference=2;"),
            transform: Some("semicolon".into()),
        }]),
        ..game_preference_recovery()
    }
}

fn is_game_preference_operation(o: &Value) -> bool {
    get_str(o, "type") == Some("registry")
        && get_str(o, "path") == Some(CATALOG.game_gpu_registry.as_str())
        && is_local_game_executable(get(o, "name"))
}

pub fn game_recovery_definitions(entry: &Value) -> Result<Option<Vec<Tweak>>, String> {
    let Some(ids) = array(get(entry, "ids")) else {
        return Ok(None);
    };
    if !ids.iter().any(|i| i.as_str() == Some(GAME_GPU_ID)) {
        return Ok(None);
    }
    let format_ok = get(entry, "format").and_then(Value::as_f64) == Some(2.0);
    if !format_ok || ids.len() != 1 || !is_local_game_executable(get(entry, "gamePath")) {
        return Err("The game preference backup has an invalid target.".into());
    }
    Ok(Some(vec![game_preference_definition(
        get_str(entry, "gamePath").unwrap_or_default(),
    )]))
}

// --- Security (shared/security-settings.mjs) --------------------------------------

fn security_availability(t: &Tweak, context: &Value) -> String {
    if t.hardware.as_deref() == Some("memory-integrity") {
        let mi = get(context, "memoryIntegrity");
        if truthy(mi.and_then(|m| get(m, "available"))) {
            return String::new();
        }
        let reason = mi.and_then(|m| get(m, "reason"));
        return if truthy(reason) {
            js_string(reason)
        } else {
            "Memory Integrity status unavailable".into()
        };
    }
    String::new()
}

pub fn security_tweak_state(t: &Tweak, state: Value, context: &Value) -> Value {
    if t.hardware.as_deref() == Some("memory-integrity") && truthy(get(&state, "available")) {
        let running = get(context, "memoryIntegrity")
            .and_then(|m| get(m, "running"))
            .and_then(Value::as_bool);
        let mut s = state.as_object().cloned().unwrap_or_default();
        match running {
            None => {
                s.insert("enabled".into(), json!(false));
                s.insert("available".into(), json!(false));
                s.insert(
                    "reason".into(),
                    json!("Memory Integrity status unavailable"),
                );
                return Value::Object(s);
            }
            Some(false) => {
                s.insert("enabled".into(), json!(true));
                s.insert("label".into(), json!("Off"));
                s.insert("reason".into(), json!("Memory Integrity is not running"));
                return Value::Object(s);
            }
            Some(true) if truthy(get(&state, "enabled")) => {
                s.insert("enabled".into(), json!(false));
                s.insert("pending".into(), json!(true));
                s.insert("label".into(), json!("Restart required"));
                s.insert(
                    "reason".into(),
                    json!("Change saved. Memory Integrity is still running until restart."),
                );
                return Value::Object(s);
            }
            _ => {}
        }
    }
    state
}

// --- Operations -------------------------------------------------------------------

fn power_key(o: &Value) -> String {
    format!(
        "{}/{}/{}",
        js_string(get(o, "scheme")),
        js_string(get(o, "subgroup")),
        js_string(get(o, "setting"))
    )
    .to_lowercase()
}

pub fn operation_key(o: &Value) -> Result<String, String> {
    Ok(match get_str(o, "type") {
        Some("wifi-property") => format!(
            "wifi-property/{}/{}/{}",
            js_string(get(o, "adapter")).to_lowercase(),
            js_string(get(o, "deviceId")).to_uppercase(),
            js_string(get(o, "keyword"))
        ),
        Some("keyboard-shortcut") => format!("keyboard-shortcut/{}", js_string(get(o, "name"))),
        Some("service") => format!("service/{}", js_string(get(o, "name"))),
        Some("power") => "power".into(),
        Some("power-setting") => format!("power-setting/{}", power_key(o)),
        Some("network") => format!(
            "network/{}/{}",
            js_string(get(o, "adapter")).to_lowercase(),
            js_string(get(o, "keyword"))
        ),
        Some("registry") => format!(
            "registry/{}/{}",
            js_string(get(o, "path")),
            js_string(get(o, "name"))
        ),
        Some("nvidia-setting") => format!("nvidia-setting/{}", js_string(get(o, "setting"))),
        Some("refresh-rate") => format!(
            "refresh-rate/{}",
            js_string(get(o, "monitor")).to_lowercase()
        ),
        _ => return Err("Unknown setting type.".into()),
    })
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

/// Several controls can own tokens in one semicolon-list value. Writing them as
/// separate operations would let the second write discard the first, so tokens
/// for the same value are combined into one read, backup, and write.
fn merge_shared_preferences(operations: Vec<Value>) -> Vec<Value> {
    let mut merged: Vec<Value> = Vec::new();
    for o in operations {
        let semicolon = get_str(&o, "type") == Some("registry")
            && get_str(&o, "transform") == Some("semicolon");
        if semicolon {
            if let Some(prior) = merged.iter_mut().find(|m| {
                get_str(m, "type") == Some("registry")
                    && get_str(m, "transform") == Some("semicolon")
                    && get(m, "path") == get(&o, "path")
                    && get(m, "name") == get(&o, "name")
            }) {
                let combined = format!(
                    "{};{}",
                    js_string(get(prior, "value")),
                    js_string(get(&o, "value"))
                );
                let tokens: Vec<&str> = combined.split(';').filter(|t| !t.is_empty()).collect();
                prior["value"] = json!(format!("{};", tokens.join(";")));
                continue;
            }
        }
        merged.push(o);
    }
    merged
}

pub fn operations_for(selected: &[Tweak], context: &Value) -> Result<Vec<Value>, String> {
    Ok(merge_shared_preferences(raw_operations_for(
        selected, context,
    )?))
}

fn raw_operations_for(selected: &[Tweak], context: &Value) -> Result<Vec<Value>, String> {
    let scheme: Option<Value> = selected
        .iter()
        .find_map(|t| t.power.clone().filter(|p| !p.is_empty()).map(Value::String))
        .or_else(|| get(context, "scheme").filter(|s| truthy(Some(s))).cloned());
    let mut out = Vec::new();
    for t in selected {
        if let Some(setting) = &t.wifi_setting {
            let properties: &[Value] = array(get(context, "wifiProperties"))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for p in properties {
                let Some(target) = wifi_target(setting, p) else {
                    continue;
                };
                if !is_guid(get(p, "adapter")) {
                    continue;
                }
                let adapter = get_str(p, "adapter").unwrap_or_default().to_lowercase();
                let same = properties
                    .iter()
                    .filter(|other| {
                        js_string(get(other, "adapter")).to_lowercase() == adapter
                            && strict_eq(get(other, "keyword"), get(p, "keyword"))
                    })
                    .count();
                if same != 1 {
                    continue;
                }
                out.push(obj(vec![
                    ("type", json!("wifi-property")),
                    ("adapter", get(p, "adapter").cloned().unwrap_or(Value::Null)),
                    (
                        "deviceId",
                        get(p, "deviceId").cloned().unwrap_or(Value::Null),
                    ),
                    ("keyword", get(p, "keyword").cloned().unwrap_or(Value::Null)),
                    (
                        "value",
                        json!([get(&target, "value").cloned().unwrap_or(Value::Null)]),
                    ),
                    (
                        "label",
                        get(&target, "label").cloned().unwrap_or(Value::Null),
                    ),
                    ("requireUp", json!(true)),
                ]));
            }
            continue;
        }
        if let Some(names) = &t.keyboard_shortcuts {
            if keyboard_availability(context).is_empty() {
                for name in names {
                    out.push(obj(vec![
                        ("type", json!("keyboard-shortcut")),
                        ("name", json!(name)),
                        ("value", json!(0)),
                    ]));
                }
            }
            continue;
        }
        if let Some(services) = &t.services {
            let available = array(get(context, "services"));
            for name in services {
                if available.is_some_and(|list| {
                    list.iter().any(|s| {
                        get_str(s, "name") == Some(name.as_str()) && truthy(get(s, "available"))
                    })
                }) {
                    out.push(obj(vec![
                        ("type", json!("service")),
                        ("name", json!(name)),
                        ("value", json!({"startup": 4, "running": false})),
                    ]));
                }
            }
            continue;
        }
        if let Some(power) = &t.power {
            out.push(obj(vec![("type", json!("power")), ("value", json!(power))]));
            continue;
        }
        if let Some(settings) = &t.power_settings {
            if !is_guid(scheme.as_ref()) {
                return Err("Read the active power plan before choosing power controls.".into());
            }
            let values = array(get(context, "powerValues"));
            // Efficiency Class 1 settings only mean something on hybrid CPUs.
            let hybrid = truthy(get(context, "hybrid"));
            let settings: Vec<&crate::catalog::PowerSetting> =
                settings.iter().filter(|s| hybrid || !s.hybrid).collect();
            let mut supported = Vec::new();
            for s in &settings {
                let o = obj(vec![
                    ("type", json!("power-setting")),
                    ("scheme", scheme.clone().unwrap_or(Value::Null)),
                    ("subgroup", json!(s.subgroup)),
                    ("setting", json!(s.setting)),
                    ("value", s.value.clone()),
                ]);
                if values.is_some_and(|list| {
                    list.iter()
                        .any(|v| power_key(v) == power_key(&o) && truthy(get(v, "available")))
                }) {
                    supported.push(o);
                }
            }
            if !(t.require_all_power_settings && supported.len() != settings.len()) {
                out.extend(supported);
            }
            continue;
        }
        if let Some(settings) = &t.network_settings {
            let properties: &[Value] = array(get(context, "networkProperties"))
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let mut adapters: Vec<Value> = Vec::new();
            for p in properties {
                let a = get(p, "adapter").cloned().unwrap_or(Value::Null);
                if !adapters.contains(&a) {
                    adapters.push(a);
                }
            }
            for adapter in adapters {
                let supported = |s: &crate::catalog::NetworkSetting| {
                    properties.iter().any(|p| {
                        get(p, "adapter").cloned().unwrap_or(Value::Null) == adapter
                            && get_str(p, "keyword") == Some(s.keyword.as_str())
                            && s.value.iter().all(|v| {
                                array(get(p, "validValues")).is_some_and(|valid| {
                                    valid.iter().any(|x| x.as_str() == Some(v))
                                })
                            })
                    })
                };
                if settings.iter().any(|s| s.required && !supported(s)) {
                    continue;
                }
                for s in settings.iter().filter(|s| supported(s)) {
                    out.push(obj(vec![
                        ("type", json!("network")),
                        ("adapter", adapter.clone()),
                        ("keyword", json!(s.keyword)),
                        ("value", json!(s.value)),
                    ]));
                }
            }
            continue;
        }
        if let Some(settings) = &t.nvidia_settings {
            out.extend(nvidia_operations(settings, context));
            continue;
        }
        if t.refresh_rate {
            out.extend(refresh_operation(context));
            continue;
        }
        if t.audio_idle {
            out.extend(audio_idle_operations(context));
            continue;
        }
        for r in t.operations.iter().flatten() {
            let mut pairs = vec![
                ("type", json!("registry")),
                ("path", json!(r.path)),
                ("name", json!(r.name)),
            ];
            if t.game_preference {
                pairs.push(("kind", json!(r.kind)));
                pairs.push(("value", r.value.clone()));
            } else {
                pairs.push(("value", r.value.clone()));
                pairs.push(("kind", json!(r.kind)));
            }
            if let Some(tf) = &r.transform {
                pairs.push(("transform", json!(tf)));
            }
            out.push(obj(pairs));
        }
    }
    Ok(out)
}

/// NVIDIA global-profile changes, all or nothing: a control whose frame cap
/// cannot be computed (no usable refresh rate) resolves to no operations.
fn nvidia_operations(settings: &[crate::catalog::NvidiaSetting], context: &Value) -> Vec<Value> {
    let nvidia = get(context, "nvidia");
    if !truthy(nvidia.and_then(|n| get(n, "available"))) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for s in settings {
        let value = match &s.value {
            Value::String(kind) if kind == "refresh-cap" => {
                match nvidia
                    .and_then(|n| get(n, "frameCap"))
                    .and_then(Value::as_u64)
                {
                    Some(cap) if (1..=1023).contains(&cap) => json!(cap),
                    _ => return Vec::new(),
                }
            }
            Value::Number(n) if n.as_u64().is_some_and(|v| v <= u32::MAX as u64) => {
                Value::Number(n.clone())
            }
            _ => return Vec::new(),
        };
        out.push(obj(vec![
            ("type", json!("nvidia-setting")),
            ("setting", json!(s.setting)),
            ("value", value),
        ]));
    }
    out
}

fn refresh_operation(context: &Value) -> Option<Value> {
    let display = get(context, "display")?;
    let monitor = get(display, "monitor").filter(|m| valid_monitor(Some(m)))?;
    let current = refresh_value(get(display, "current"))?;
    let highest = refresh_value(get(display, "highest"))?;
    Some(obj(vec![
        ("type", json!("refresh-rate")),
        ("monitor", monitor.clone()),
        ("value", json!(target_rate(current, highest))),
    ]))
}

/// A whole refresh rate a monitor could plausibly run at.
fn refresh_value(v: Option<&Value>) -> Option<u32> {
    nvidia_value(v).filter(|hz| (20..=2000).contains(hz))
}

/// Windows' own identifier for one monitor on one port.
fn valid_monitor(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| {
        s.len() <= 256 && s.to_uppercase().starts_with(r"\\?\DISPLAY#") && !CONTROL.is_match(s)
    })
}

/// Why the main monitor's rate should be left alone, from display.rs.
fn display_reason(context: &Value) -> &'static str {
    let display = get(context, "display");
    let yes = |k: &str| truthy(display.and_then(|d| get(d, k)));
    if yes("remote") {
        "Not available over Remote Desktop"
    } else if yes("duplicated") {
        "Main display is duplicated to another screen"
    } else if yes("dynamic") {
        "Windows already manages it with Dynamic refresh rate"
    } else if refresh_operation(context).is_none() {
        "Display refresh rates could not be read"
    } else {
        ""
    }
}

fn nvidia_value(v: Option<&Value>) -> Option<u32> {
    v.and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
}

/// Why a switch does not apply to this PC, from the native read-only checks in
/// support.rs. Anything that could not be read counts as unsupported.
fn support_reason(hw: Option<&str>, support: Option<&Value>) -> &'static str {
    let value = |k: &str| support.and_then(|s| get(s, k));
    let yes = |k: &str| value(k) == Some(&Value::Bool(true));
    let no = |k: &str| value(k) == Some(&Value::Bool(false));
    let number = |k: &str| value(k).and_then(Value::as_u64).unwrap_or(0);
    match hw {
        Some("keyboard-layouts") if number("keyboardLayouts") < 2 => {
            "Only one keyboard layout is installed"
        }
        Some("windows-key") if !yes("windowsKeyFree") => "Preserves your existing key remapping",
        Some("chrome") if number("chrome") < 126 => "Chrome 126 or newer was not detected",
        Some("crash-heap") if !yes("crashHeap") => "Windows does not expose this setting",
        Some("bluetooth-audio") if !yes("bluetoothAudio") => {
            "No paired Bluetooth headphones or speakers"
        }
        Some("bluetooth-calls") if !yes("bluetoothCalls") => {
            "No paired Bluetooth headset with a microphone"
        }
        Some("bluetooth-calls") if !yes("otherMicrophone") => {
            "Needs another microphone, such as a USB or laptop mic"
        }
        Some("update-restarts") if !no("updateRestartPolicy") => {
            "Another Windows Update policy already controls restarts"
        }
        Some("audio-idle")
            if array(value("audioIdle")).is_none_or(|devices| devices.is_empty()) =>
        {
            "No active monitor, TV, or PC audio device with a sleep timer"
        }
        _ => "",
    }
}

/// Core parking on two-group X3D processors needs AMD's driver and a Balanced plan.
fn dual_x3d_reason(cpu: &str, support: Option<&Value>) -> &'static str {
    const BALANCED_TYPE: u64 = 2;
    let value = |k: &str| support.and_then(|s| get(s, k));
    if !DUAL_X3D.is_match(cpu) {
        return "Requires a 12- or 16-core Ryzen X3D processor";
    }
    if value("cacheDriver") != Some(&Value::Bool(true)) {
        return "Install the AMD chipset driver first";
    }
    if value("plan").and_then(Value::as_str) == Some(BALANCED_PLAN) {
        return "";
    }
    match value("planType").and_then(Value::as_u64) {
        // AMD and PC makers ship their own Balanced plans; those work too.
        Some(BALANCED_TYPE) => "Your power plan is already a Balanced type",
        Some(_) => "",
        None => "Your power plan type could not be read",
    }
}

pub fn unavailable_reason(t: &Tweak, context: &Value) -> Result<String, String> {
    let security = security_availability(t, context);
    if !security.is_empty() {
        return Ok(security);
    }
    if let Some(min) = t.min_build.filter(|m| *m != 0.0) {
        let build = get(context, "build");
        if !is_integer(build) || build.and_then(Value::as_f64).unwrap_or(0.0) < min {
            return Ok(if min >= 26100.0 {
                "Requires Windows 11 24H2 or newer"
            } else if min >= 22621.0 {
                "Requires Windows 11 22H2 or newer"
            } else if min >= 22000.0 {
                "Requires Windows 11"
            } else {
                "Requires a newer Windows version"
            }
            .into());
        }
    }
    if t.refresh_rate {
        return Ok(display_reason(context).into());
    }
    if t.keyboard_shortcuts.is_some() {
        let reason = keyboard_availability(context);
        if !reason.is_empty() {
            return Ok(reason);
        }
    }
    let single = std::slice::from_ref(t);
    if t.wifi_setting.is_some() && operations_for(single, context)?.is_empty() {
        return Ok("No connected Intel Wi-Fi adapter with verified driver choices (English labels required)".into());
    }
    if t.hardware.as_deref() == Some("wifi-band") {
        let reason = wifi_band_reason(t, context);
        if !reason.is_empty() {
            return Ok(reason.into());
        }
    }
    let edition = get(context, "edition");
    let edition = if truthy(edition) {
        js_string(edition)
    } else {
        String::new()
    };
    if t.pro_only && !PRO.is_match(&edition) {
        return Ok("Requires Windows Pro, Enterprise, or Education".into());
    }
    let hw = t.hardware.as_deref();
    let flag = |k: &str| truthy(get(context, k));
    if hw == Some("browser") && !flag("browser") {
        return Ok("Edge or Chrome was not detected".into());
    }
    if hw == Some("onedrive") && !flag("onedrive") {
        return Ok("OneDrive was not detected".into());
    }
    let missing = support_reason(hw, get(context, "support"));
    if !missing.is_empty() {
        return Ok(missing.into());
    }
    if t.services.is_some() && operations_for(single, context)?.is_empty() {
        return Ok(match hw {
            Some("network-suite") => {
                "Killer, Intel Connectivity Performance Suite, or SmartByte was not detected"
            }
            Some("intel-usage") => "Intel Computing Improvement Program was not detected",
            _ => "No available optional services",
        }
        .into());
    }
    let checks = [
        ("hags", "hags", "GPU scheduling support was not detected"),
        ("vrr", "vrr", "Requires a WDDM 2.6 or newer graphics driver"),
        ("wifi", "wifi", "No Wi-Fi adapter detected"),
        ("hdd", "hdd", "No mechanical hard drive detected"),
        (
            "nvme",
            "nvme",
            "No active Microsoft NVMe storage controller detected",
        ),
        (
            "ahci",
            "ahci",
            "No active Microsoft SATA AHCI controller detected",
        ),
    ];
    for (name, key, reason) in checks {
        if hw == Some(name) && !flag(key) {
            return Ok(reason.into());
        }
    }
    let nvidia = |k: &str| truthy(get(context, "nvidia").and_then(|n| get(n, k)));
    if hw.is_some_and(|h| h == "nvidia" || h.starts_with("nvidia-")) && !nvidia("available") {
        return Ok("No NVIDIA graphics driver detected".into());
    }
    if hw == Some("nvidia-filters")
        && !truthy(get(context, "support").and_then(|s| get(s, "gameFilters")))
    {
        return Ok("Game Filters are already off in the NVIDIA app".into());
    }
    // Forcing V-Sync off would undo the G-SYNC setup, so an unreadable state counts as on.
    if hw == Some("nvidia-no-vrr") {
        if !nvidia("display") {
            return Ok("Main display is not connected to the NVIDIA GPU".into());
        }
        match get(context, "nvidia").and_then(|n| get(n, "vrrOn")) {
            Some(Value::Bool(false)) => {}
            Some(Value::Bool(true)) => {
                return Ok("G-SYNC is on. Use G-SYNC low-latency setup instead".into())
            }
            _ => return Ok("G-SYNC status could not be read".into()),
        }
    }
    if hw == Some("nvidia-vrr") && !nvidia("vrrOn") {
        return Ok("Turn on G-SYNC for your main display in the NVIDIA app first".into());
    }
    // The refresh-rate override only helps a fixed-refresh display on the NVIDIA
    // GPU that offers more than 60 Hz; with G-SYNC on the driver already does this.
    if hw == Some("nvidia-fixed-refresh") {
        if !nvidia("display") {
            return Ok("Main display is not connected to the NVIDIA GPU".into());
        }
        if nvidia("vrrOn") {
            return Ok("G-SYNC already uses your highest refresh rate".into());
        }
        let highest = get(context, "nvidia")
            .and_then(|n| get(n, "maxRefresh"))
            .and_then(Value::as_u64);
        match highest {
            None => return Ok("Display refresh rates could not be read".into()),
            Some(hz) if hz <= 60 => {
                return Ok("Main display has no refresh rate above 60 Hz".into())
            }
            Some(_) => {}
        }
    }
    if hw == Some("hybrid-cpu") && !flag("hybrid") {
        return Ok("Requires a CPU with performance and efficiency cores".into());
    }
    let cpu = get(context, "cpu");
    let cpu = if truthy(cpu) {
        js_string(cpu)
    } else {
        String::new()
    };
    if hw == Some("non-x3d") && X3D.is_match(&cpu) {
        return Ok("Preserves Ryzen X3D core scheduling".into());
    }
    if hw == Some("non-dual-x3d") && DUAL_X3D.is_match(&cpu) {
        return Ok(
            "Your Ryzen X3D needs the Balanced plan to keep games on its faster cores".into(),
        );
    }
    if hw == Some("dual-x3d") {
        let reason = dual_x3d_reason(&cpu, get(context, "support"));
        if !reason.is_empty() {
            return Ok(reason.into());
        }
    }
    if let Some(power) = &t.power {
        let included = match get(context, "plans") {
            Some(Value::Array(plans)) => plans.iter().any(|p| p.as_str() == Some(power.as_str())),
            Some(Value::String(s)) => s.contains(power.as_str()),
            _ => false,
        };
        if !included {
            return Ok("Power plan unavailable on this PC".into());
        }
    }
    if operations_for(single, context)?.is_empty() {
        return Ok(if t.network_settings.is_some() {
            "No supported active Ethernet adapter"
        } else {
            "Not exposed by your hardware"
        }
        .into());
    }
    Ok(String::new())
}

pub fn materialize_operations(
    operations: &[Value],
    before: &[Value],
) -> Result<Vec<Value>, String> {
    if operations.len() != before.len() {
        return Err("Incomplete settings snapshot.".into());
    }
    let mut out = Vec::with_capacity(operations.len());
    for (o, b) in operations.iter().zip(before) {
        if operation_key(o)? != operation_key(b)? {
            return Err("Settings snapshot does not match the requested changes.".into());
        }
        match get_str(o, "type") {
            Some("wifi-property") => {
                if get(b, "available") != Some(&Value::Bool(true))
                    || get(b, "up") != Some(&Value::Bool(true))
                    || !valid_wifi_value(Some(b))
                {
                    return Err("The Wi-Fi adapter or its restorable setting is no longer available. Scan again.".into());
                }
                let wanted = array(get(o, "value")).and_then(|v| v.first());
                let found = array(get(b, "choices")).is_some_and(|choices| {
                    choices.iter().any(|c| {
                        strict_eq(get(c, "value"), wanted)
                            && wifi_label(get(c, "label")) == wifi_label(get(o, "label"))
                    })
                });
                if !found {
                    return Err("Wi-Fi driver choices changed. Scan again before applying.".into());
                }
                out.push(o.clone());
            }
            Some("keyboard-shortcut") => {
                if get(b, "available") != Some(&Value::Bool(true))
                    || get(b, "active") != Some(&Value::Bool(false))
                    || !valid_shortcut_value(get(b, "value"))
                {
                    return Err("Keyboard shortcut support changed or an accessibility feature is active. Scan again before applying.".into());
                }
                out.push(o.clone());
            }
            Some("service") => {
                if !valid_service_value(get(b, "value")) {
                    return Err("Unsupported service snapshot.".into());
                }
                let mut result = o.clone();
                let mut value = get(o, "value")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                value.insert(
                    "delayed".into(),
                    get(b, "value")
                        .and_then(|v| get(v, "delayed"))
                        .cloned()
                        .unwrap_or(Value::Null),
                );
                result["value"] = Value::Object(value);
                out.push(result);
            }
            Some("registry") => {
                let mut result = o.as_object().cloned().unwrap_or_default();
                let transform = result.shift_remove("transform");
                if truthy(transform.as_ref()) {
                    if transform.as_ref().and_then(Value::as_str) != Some("semicolon") {
                        return Err("Unknown preference transformation.".into());
                    }
                    let exists = truthy(get(b, "exists"));
                    if exists && get_str(b, "kind") != Some("String") {
                        return Err(
                            "The existing graphics preference is not a supported string.".into(),
                        );
                    }
                    let previous = if exists { get(b, "value") } else { None };
                    let previous = match (exists, previous) {
                        (false, _) => String::new(),
                        (true, Some(Value::String(s))) => s.clone(),
                        _ => {
                            return Err("The existing graphics preference could not be read.".into())
                        }
                    };
                    let changes_text = js_string(get(o, "value"));
                    let changes: Vec<&str> =
                        changes_text.split(';').filter(|s| !s.is_empty()).collect();
                    let keys: HashSet<&str> = changes
                        .iter()
                        .map(|c| c.split('=').next().unwrap_or_default())
                        .collect();
                    let kept: Vec<&str> = previous
                        .split(';')
                        .filter(|v| {
                            !v.is_empty() && !keys.contains(v.split('=').next().unwrap_or_default())
                        })
                        .collect();
                    let combined: Vec<&str> = kept.into_iter().chain(changes).collect();
                    result.insert("value".into(), json!(format!("{};", combined.join(";"))));
                }
                result.insert("exists".into(), json!(true));
                out.push(Value::Object(result));
            }
            Some("nvidia-setting") => {
                if get(b, "available") == Some(&Value::Bool(false)) {
                    return Err("The NVIDIA driver setting is no longer available.".into());
                }
                let mut result = o.clone();
                result["exists"] = json!(true);
                out.push(result);
            }
            _ => {
                if get(b, "available") == Some(&Value::Bool(false)) {
                    return Err("A selected device or power setting is no longer available.".into());
                }
                out.push(o.clone());
            }
        }
    }
    Ok(out)
}

pub fn equal_operations(expected: &[Value], actual: &Value) -> Result<bool, String> {
    let Some(actual) = actual.as_array() else {
        return Ok(false);
    };
    if expected.len() != actual.len() {
        return Ok(false);
    }
    for (e, a) in expected.iter().zip(actual) {
        if !truthy(Some(a))
            || operation_key(e)? != operation_key(a)?
            || get(a, "available") == Some(&Value::Bool(false))
        {
            return Ok(false);
        }
        let ok = match get_str(e, "type") {
            Some("wifi-property") => {
                valid_wifi_value(Some(e))
                    && valid_wifi_value(Some(a))
                    && strict_eq(
                        array(get(e, "value")).and_then(|v| v.first()),
                        array(get(a, "value")).and_then(|v| v.first()),
                    )
                    && wifi_label(get(e, "label")) == wifi_label(get(a, "label"))
            }
            Some("service") => equal_service_value(get(e, "value"), get(a, "value")),
            Some("power") => a
                .get("value")
                .and_then(Value::as_str)
                .is_some_and(|av| js_string(get(e, "value")).to_lowercase() == av.to_lowercase()),
            Some("registry") => {
                if get(e, "exists") == Some(&Value::Bool(false)) {
                    get(a, "exists") == Some(&Value::Bool(false))
                } else if !truthy(get(a, "exists")) || !strict_eq(get(a, "kind"), get(e, "kind")) {
                    false
                } else if get_str(e, "transform") == Some("semicolon") {
                    let actual_text = js_string(get(a, "value"));
                    let mut tokens: std::collections::HashMap<&str, &str> =
                        std::collections::HashMap::new();
                    for token in actual_text.split(';').filter(|t| !t.is_empty()) {
                        tokens.insert(token.split('=').next().unwrap_or_default(), token);
                    }
                    let expected_text = js_string(get(e, "value"));
                    expected_text
                        .split(';')
                        .filter(|t| !t.is_empty())
                        .all(|token| {
                            tokens.get(token.split('=').next().unwrap_or_default()) == Some(&token)
                        })
                } else {
                    json_eq(get(e, "value"), get(a, "value"))
                }
            }
            // A setting without a user value means "driver default" on both sides.
            Some("nvidia-setting") => {
                if get(e, "exists") == Some(&Value::Bool(false)) {
                    get(a, "exists") == Some(&Value::Bool(false))
                } else {
                    get(a, "exists") == Some(&Value::Bool(true))
                        && nvidia_value(get(e, "value")).is_some()
                        && nvidia_value(get(e, "value")) == nvidia_value(get(a, "value"))
                }
            }
            Some("refresh-rate") => {
                match (
                    refresh_value(get(e, "value")),
                    refresh_value(get(a, "value")),
                ) {
                    (Some(e), Some(a)) => same_rate(e, a),
                    _ => false,
                }
            }
            _ => json_eq(get(e, "value"), get(a, "value")),
        };
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Services restore in the opposite order they were stopped, so a service comes
/// back before the ones that need it. Other settings keep their order.
pub fn restore_order(operations: &[Value]) -> Vec<Value> {
    let is_service = |o: &&Value| get_str(o, "type") == Some("service");
    let mut services = operations.iter().filter(is_service).rev();
    operations
        .iter()
        .map(|o| {
            if is_service(&o) {
                services.next().unwrap_or(o).clone()
            } else {
                o.clone()
            }
        })
        .collect()
}

/// Like `equal_operations`, but a Manual service that was stopped may already be
/// running again: Windows or its parent app starts those on demand.
pub fn matches_restored(original: &[Value], current: &Value) -> Result<bool, String> {
    let Some(mut actual) = current.as_array().cloned() else {
        return Ok(false);
    };
    for (o, a) in original.iter().zip(actual.iter_mut()) {
        let on_demand = get_str(o, "type") == Some("service")
            && get(o, "value").is_some_and(|v| {
                get(v, "startup").and_then(Value::as_f64) == Some(3.0)
                    && get(v, "running") == Some(&Value::Bool(false))
            });
        if on_demand && a.get("value").is_some_and(Value::is_object) {
            a["value"]["running"] = json!(false);
        }
    }
    equal_operations(original, &Value::Array(actual))
}

/// Definitions used when no specific tweak list applies: everything that may
/// appear in a backup, including per-game GPU preferences from older versions.
pub fn default_definitions() -> Vec<Tweak> {
    let mut defs = CATALOG.recovery_tweaks.clone();
    defs.push(game_preference_recovery());
    defs
}

pub fn allowed_operation(o: &Value, definitions: &[Tweak]) -> bool {
    match get_str(o, "type") {
        Some("wifi-property") => {
            is_guid(get(o, "adapter"))
                && is_intel_wifi_id(get(o, "deviceId"))
                && definitions.iter().any(|t| {
                    t.wifi_setting
                        .as_ref()
                        .is_some_and(|w| get_str(o, "keyword").is_some_and(|k| w.has_keyword(k)))
                })
        }
        Some("keyboard-shortcut") => definitions.iter().any(|t| {
            t.keyboard_shortcuts
                .as_ref()
                .is_some_and(|k| get_str(o, "name").is_some_and(|n| k.iter().any(|x| x == n)))
        }),
        Some("service") => definitions.iter().any(|t| {
            t.services
                .as_ref()
                .is_some_and(|s| get_str(o, "name").is_some_and(|n| s.iter().any(|x| x == n)))
        }),
        Some("power") => {
            is_guid(get(o, "value"))
                && definitions
                    .iter()
                    .any(|t| t.power.as_ref().is_some_and(|p| !p.is_empty()))
        }
        Some("power-setting") => {
            is_guid(get(o, "scheme"))
                && definitions.iter().any(|t| {
                    t.power_settings.as_ref().is_some_and(|list| {
                        list.iter().any(|s| {
                            get_str(o, "subgroup") == Some(s.subgroup.as_str())
                                && get_str(o, "setting") == Some(s.setting.as_str())
                        })
                    })
                })
        }
        Some("network") => {
            is_guid(get(o, "adapter"))
                && definitions.iter().any(|t| {
                    t.network_settings.as_ref().is_some_and(|list| {
                        list.iter()
                            .any(|s| get_str(o, "keyword") == Some(s.keyword.as_str()))
                    })
                })
        }
        Some("registry") => definitions.iter().any(|t| {
            if t.game_preference {
                is_game_preference_operation(o)
                    && t.game_path
                        .as_ref()
                        .is_none_or(|p| get_str(o, "name") == Some(p.as_str()))
            } else if t.audio_idle {
                is_audio_idle(o)
            } else {
                t.operations.as_ref().is_some_and(|list| {
                    list.iter().any(|s| {
                        get_str(o, "path") == Some(s.path.as_str())
                            && get_str(o, "name") == Some(s.name.as_str())
                    })
                })
            }
        }),
        // Only the listed DWORD settings; a user value must be a valid DWORD.
        Some("nvidia-setting") => {
            let setting = nvidia_value(get(o, "setting"));
            let value_ok = get(o, "exists") == Some(&Value::Bool(false))
                || nvidia_value(get(o, "value")).is_some();
            setting.is_some()
                && value_ok
                && definitions.iter().any(|t| {
                    t.nvidia_settings
                        .as_ref()
                        .is_some_and(|list| list.iter().any(|s| Some(s.setting) == setting))
                })
        }
        Some("refresh-rate") => {
            valid_monitor(get(o, "monitor"))
                && refresh_value(get(o, "value")).is_some()
                && definitions.iter().any(|t| t.refresh_rate)
        }
        _ => false,
    }
}

pub fn validate_backup_operations(entry: &Value, definitions: &[Tweak]) -> Result<(), String> {
    let empty = Vec::new();
    let before = array(get(entry, "before")).unwrap_or(&empty);
    let after = array(get(entry, "after")).unwrap_or(&empty);
    if before.is_empty() || before.len() != after.len() {
        return Err("The backup is incomplete.".into());
    }
    let keys = before
        .iter()
        .map(operation_key)
        .collect::<Result<Vec<_>, _>>()?;
    if keys.iter().collect::<HashSet<_>>().len() != keys.len() {
        return Err("The backup contains duplicate settings.".into());
    }
    for (i, key) in keys.iter().enumerate() {
        if *key != operation_key(&after[i])?
            || !allowed_operation(&before[i], definitions)
            || !allowed_operation(&after[i], definitions)
        {
            return Err("The backup does not match its original tweak definitions.".into());
        }
    }
    if definitions.iter().any(|t| {
        !before
            .iter()
            .any(|o| allowed_operation(o, std::slice::from_ref(t)))
    }) {
        return Err("The backup is missing a selected tweak.".into());
    }
    for t in definitions {
        let only = std::slice::from_ref(t);
        if let Some(setting) = &t.wifi_setting {
            for original in before.iter().filter(|o| allowed_operation(o, only)) {
                let key = operation_key(original)?;
                let mut changed = None;
                for o in after {
                    if operation_key(o)? == key {
                        changed = Some(o);
                        break;
                    }
                }
                let target = wifi_target(setting, original);
                let bad = match (target, changed) {
                    (Some(target), Some(changed)) => {
                        original
                            .as_object()
                            .is_some_and(|m| m.contains_key("requireUp"))
                            || !valid_wifi_value(Some(changed))
                            || !strict_eq(
                                array(get(changed, "value")).and_then(|v| v.first()),
                                get(&target, "value"),
                            )
                            || !is_wifi_target(setting, get(changed, "label"))
                            || get(changed, "requireUp") != Some(&Value::Bool(true))
                            || truthy(get(changed, "transform"))
                    }
                    _ => true,
                };
                if bad {
                    return Err("The Wi-Fi backup contains an unexpected change.".into());
                }
            }
        }
        if let Some(names) = &t.keyboard_shortcuts {
            let original: Vec<&Value> = before
                .iter()
                .filter(|o| allowed_operation(o, only))
                .collect();
            let changed: Vec<&Value> = after
                .iter()
                .filter(|o| allowed_operation(o, only))
                .collect();
            if original.len() != names.len()
                || names.iter().any(|n| {
                    !original
                        .iter()
                        .any(|o| get_str(o, "name") == Some(n.as_str()))
                })
            {
                return Err("The backup is missing part of the keyboard shortcut control.".into());
            }
            if original.iter().any(|o| {
                get(o, "available") != Some(&Value::Bool(true))
                    || get(o, "active") != Some(&Value::Bool(false))
                    || !valid_shortcut_value(get(o, "value"))
            }) || changed.iter().any(|o| {
                !strict_eq(get(o, "value"), Some(&json!(0))) || truthy(get(o, "transform"))
            }) {
                return Err("The keyboard shortcut backup contains an unexpected change.".into());
            }
        }
        if t.require_all_power_settings {
            let settings: Vec<&Value> = before
                .iter()
                .filter(|o| allowed_operation(o, only))
                .collect();
            let list = t.power_settings.as_deref().unwrap_or_default();
            let schemes: HashSet<String> = settings
                .iter()
                .map(|o| js_string(get(o, "scheme")).to_lowercase())
                .collect();
            if settings.len() != list.len()
                || schemes.len() != 1
                || list.iter().any(|s| {
                    !settings.iter().any(|o| {
                        get_str(o, "subgroup") == Some(s.subgroup.as_str())
                            && get_str(o, "setting") == Some(s.setting.as_str())
                    })
                })
            {
                return Err("The backup is missing part of a power control.".into());
            }
        }
        // Every NVIDIA setting of the control is backed up, and each change is
        // exactly the catalog value (or a frame cap inside the limiter's range).
        if let Some(settings) = &t.nvidia_settings {
            for s in settings {
                let find = |list: &[Value]| {
                    list.iter()
                        .find(|o| {
                            get_str(o, "type") == Some("nvidia-setting")
                                && nvidia_value(get(o, "setting")) == Some(s.setting)
                        })
                        .cloned()
                };
                let (Some(original), Some(changed)) = (find(before), find(after)) else {
                    return Err("The backup is missing part of an NVIDIA control.".into());
                };
                let original_ok = match get(&original, "exists") {
                    Some(Value::Bool(false)) => true,
                    Some(Value::Bool(true)) => nvidia_value(get(&original, "value")).is_some(),
                    _ => false,
                };
                let target_ok = match &s.value {
                    Value::String(kind) if kind == "refresh-cap" => {
                        nvidia_value(get(&changed, "value"))
                            .is_some_and(|v| (1..=1023).contains(&v))
                    }
                    v => {
                        nvidia_value(Some(v)).is_some()
                            && nvidia_value(Some(v)) == nvidia_value(get(&changed, "value"))
                    }
                };
                if !original_ok
                    || !target_ok
                    || get(&changed, "exists") != Some(&Value::Bool(true))
                    || truthy(get(&changed, "transform"))
                {
                    return Err("The NVIDIA backup contains an unexpected change.".into());
                }
            }
        }
        if t.audio_idle {
            for original in before.iter().filter(|o| allowed_operation(o, only)) {
                let key = operation_key(original)?;
                let changed = after
                    .iter()
                    .find(|o| operation_key(o).is_ok_and(|k| k == key));
                let device = get_str(original, "device").filter(|d| !d.is_empty());
                let ok = device.is_some()
                    && get(original, "exists") == Some(&Value::Bool(true))
                    && valid_audio_idle(original)
                    && changed.is_some_and(|c| {
                        get_str(c, "device") == device
                            && get_str(c, "kind") == get_str(original, "kind")
                            && get(c, "value") == Some(&audio_idle_off(get_str(c, "kind")))
                            && !truthy(get(c, "transform"))
                    });
                if !ok {
                    return Err("The sound device backup contains an unexpected change.".into());
                }
            }
        }
        if t.refresh_rate {
            let rate = |list: &[Value]| {
                list.iter()
                    .find(|o| get_str(o, "type") == Some("refresh-rate"))
                    .and_then(|o| refresh_value(get(o, "value")))
            };
            if rate(after) <= rate(before) {
                return Err("The refresh rate backup contains an unexpected change.".into());
            }
        }
        if t.operations.as_ref().is_some_and(|list| {
            list.iter().any(|s| {
                !before.iter().any(|o| {
                    get_str(o, "type") == Some("registry")
                        && get_str(o, "path") == Some(s.path.as_str())
                        && get_str(o, "name") == Some(s.name.as_str())
                })
            })
        }) {
            return Err("The backup is missing part of a grouped tweak.".into());
        }
        if t.hardware.as_deref() == Some("memory-integrity") {
            let originals: Vec<Value> = before
                .iter()
                .filter(|o| allowed_operation(o, only))
                .cloned()
                .collect();
            let expected = materialize_operations(&operations_for(only, &json!({}))?, &originals)?;
            let changed: Vec<Value> = after
                .iter()
                .filter(|o| allowed_operation(o, only))
                .cloned()
                .collect();
            if !equal_operations(&expected, &Value::Array(changed))? {
                return Err("The Memory Integrity backup contains an unexpected change.".into());
            }
        }
        if let Some(services) = &t.services {
            for o in after.iter().filter(|o| {
                get_str(o, "type") == Some("service")
                    && get_str(o, "name").is_some_and(|n| services.iter().any(|s| s == n))
            }) {
                let key = operation_key(o)?;
                let mut original = None;
                for b in before {
                    if operation_key(b)? == key {
                        original = Some(b);
                        break;
                    }
                }
                let value = original.and_then(|b| get(b, "value"));
                let ok = valid_service_value(value) && {
                    let mut expected = value
                        .and_then(Value::as_object)
                        .cloned()
                        .unwrap_or_default();
                    expected.insert("startup".into(), json!(4));
                    expected.insert("running".into(), json!(false));
                    equal_service_value(Some(&Value::Object(expected)), get(o, "value"))
                };
                if !ok {
                    return Err("The service backup contains an unexpected change.".into());
                }
            }
        }
        if t.game_preference {
            let game_path_matches = match (get(entry, "gamePath"), &t.game_path) {
                (Some(Value::String(a)), Some(b)) => a == b,
                (None, None) => true,
                _ => false,
            };
            if definitions.len() != 1 || before.len() != 1 || !game_path_matches {
                return Err(
                    "The game preference backup does not match its saved executable.".into(),
                );
            }
            let expected = materialize_operations(&operations_for(only, &json!({}))?, before)?;
            if !equal_operations(&expected, &Value::Array(after.clone()))?
                || after.iter().any(|o| truthy(get(o, "transform")))
            {
                return Err("The game preference backup contains an unexpected change.".into());
            }
        }
    }
    Ok(())
}
