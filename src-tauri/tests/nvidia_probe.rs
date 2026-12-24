//! Probes of the NVIDIA driver on this PC. Run with --ignored --nocapture.
//! Nothing here saves a change: one test sets values in a session it discards.
#![cfg(windows)]
use rankly_tweaks_lib::nvapi;

#[test]
#[ignore = "reads this PC's NVIDIA driver; run with --ignored"]
fn print_driver_settings() {
    let api = nvapi::load().expect("driver");
    let open = api.open().expect("session");
    for id in [
        0x007B_A09E,
        0x1057_EB71,
        0x00A8_79CF,
        0x1083_5002,
        0x0005_F543,
        0x1083_5000,
        0x10A8_79CF,
        0x1194_F158,
        0x00AC_8497,
        0x0064_B541,
        0x1075_D972,
        0x20D6_90F8,
    ] {
        println!(
            "0x{id:08X} {:?} => {:?} values {:X?}",
            api.setting_name(id),
            open.get(id),
            api.setting_values(id)
        );
    }
    for d in 1..=4 {
        println!("DISPLAY{d}: {:?}", api.vrr(&format!(r"\\.\DISPLAY{d}")));
    }
}

/// Lists the global profile so two runs can be compared: change one option in
/// NVIDIA's control panel between them to see exactly which settings it writes.
#[test]
#[ignore = "reads this PC's NVIDIA driver; run with --ignored"]
fn dump_global_profile() {
    let api = nvapi::load().expect("driver");
    let open = api.open().expect("session");
    let mut settings = open.list().expect("list");
    settings.sort_by_key(|s| s.id);
    for s in &settings {
        println!(
            "SETTING 0x{:08X} type={} location={} predefined={} value=0x{:08X} {}",
            s.id,
            s.kind,
            s.location,
            s.predefined,
            s.value,
            api.setting_name(s.id).unwrap_or_default()
        );
    }
    println!("TOTAL {}", settings.len());
}

/// Checks whether the public interface can write or read the two settings
/// NVIDIA's control panel stores for Low Latency Mode "Ultra". Changes are made
/// in a session that is never saved, so nothing reaches the driver.
#[test]
#[ignore = "opens an unsaved session on this PC's NVIDIA driver; run with --ignored"]
fn ultra_settings_through_the_public_interface() {
    let api = nvapi::load().expect("driver");
    let open = api.open().expect("session");
    for (id, value) in [(0x007B_A09Eu32, 1u32), (0x1083_5000, 1), (0x0005_F543, 2)] {
        println!("\nULTRA 0x{id:08X} before {:?}", open.get(id));
        println!("ULTRA 0x{id:08X} set({value}) {:?}", open.set(id, value));
        println!("ULTRA 0x{id:08X} after {:?}", open.get(id));
    }
    // The session is dropped here without save(): the driver's settings are untouched.
}
