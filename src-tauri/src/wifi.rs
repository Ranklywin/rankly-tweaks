//! Read-only check for the 5 GHz switch: is this PC on 2.4 GHz while the same
//! network is also in range on 5 GHz? Nothing here connects, scans, or writes.
use serde_json::{json, Value};

/// One access point radio Windows can currently see.
#[derive(Clone, Debug, PartialEq)]
pub struct Radio {
    pub bssid: [u8; 6],
    pub ssid: Vec<u8>,
    pub khz: u32,
    pub dbm: i32,
}

/// Weaker 5 GHz signals than this tend to be slower than 2.4 GHz, not faster.
const STRONG_DBM: i32 = -70;

/// "slow": on 2.4 GHz with a strong 5 GHz signal from the same network.
/// "single": on 2.4 GHz without one. "fast": already on 5 or 6 GHz.
pub fn band_state(connected: [u8; 6], radios: &[Radio]) -> Option<&'static str> {
    let current = radios.iter().find(|r| r.bssid == connected)?;
    if current.khz >= 3_000_000 {
        return Some("fast");
    }
    let faster = !current.ssid.is_empty()
        && radios.iter().any(|r| {
            r.ssid == current.ssid
                && (5_150_000..=5_895_000).contains(&r.khz)
                && r.dbm >= STRONG_DBM
        });
    Some(if faster { "slow" } else { "single" })
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{addr_of, null, null_mut};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{FreeLibrary, HANDLE, HMODULE};
    use windows_sys::Win32::NetworkManagement::WiFi::{
        dot11_BSS_type_any, wlan_interface_state_connected, wlan_intf_opcode_current_connection,
        DOT11_SSID, WLAN_BSS_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST,
    };
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };

    type Open = unsafe extern "system" fn(u32, *const c_void, *mut u32, *mut HANDLE) -> u32;
    type Close = unsafe extern "system" fn(HANDLE, *const c_void) -> u32;
    type Interfaces =
        unsafe extern "system" fn(HANDLE, *const c_void, *mut *mut WLAN_INTERFACE_INFO_LIST) -> u32;
    type Query = unsafe extern "system" fn(
        HANDLE,
        *const GUID,
        i32,
        *const c_void,
        *mut u32,
        *mut *mut c_void,
        *mut i32,
    ) -> u32;
    type Networks = unsafe extern "system" fn(
        HANDLE,
        *const GUID,
        *const DOT11_SSID,
        i32,
        i32,
        *const c_void,
        *mut *mut WLAN_BSS_LIST,
    ) -> u32;
    type Free = unsafe extern "system" fn(*const c_void);

    /// Loaded on demand: some trimmed-down Windows installs have no Wi-Fi library,
    /// and that must not stop Rankly from starting.
    struct Library(HMODULE);
    impl Drop for Library {
        fn drop(&mut self) {
            // SAFETY: the module was loaded below and is released once.
            unsafe { FreeLibrary(self.0) };
        }
    }

    /// Memory Windows allocated for one answer.
    struct Answer<T>(*mut T, Free);
    impl<T> Drop for Answer<T> {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the pointer came from a WLAN call and is freed once.
                unsafe { (self.1)(self.0.cast()) };
            }
        }
    }

    struct Session(HANDLE, Close);
    impl Drop for Session {
        fn drop(&mut self) {
            // SAFETY: the handle was opened below and is closed once.
            unsafe { (self.1)(self.0, null()) };
        }
    }

    pub fn guid_text(g: &GUID) -> String {
        let d = g.data4;
        format!(
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
        )
    }

    fn ssid(raw: DOT11_SSID) -> Vec<u8> {
        let length = (raw.uSSIDLength as usize).min(raw.ucSSID.len());
        raw.ucSSID[..length].to_vec()
    }

    /// The band state of every connected Wi-Fi adapter, by adapter ID. Adapters
    /// Windows gives no answer for are left out.
    pub fn bands() -> Value {
        read().unwrap_or_else(|| json!({}))
    }

    fn read() -> Option<Value> {
        let name: Vec<u16> = "wlanapi.dll\0".encode_utf16().collect();
        // SAFETY: a NUL-terminated name, searched for in System32 only.
        let module =
            unsafe { LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if module.is_null() {
            return None;
        }
        let library = Library(module);
        macro_rules! find {
            ($name:literal, $kind:ty) => {{
                // SAFETY: a NUL-terminated export name; the type matches wlanapi.h.
                let address =
                    unsafe { GetProcAddress(library.0, concat!($name, "\0").as_ptr().cast()) }?;
                unsafe {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(address)
                }
            }};
        }
        let open = find!("WlanOpenHandle", Open);
        let close = find!("WlanCloseHandle", Close);
        let interfaces = find!("WlanEnumInterfaces", Interfaces);
        let query = find!("WlanQueryInterface", Query);
        let networks = find!("WlanGetNetworkBssList", Networks);
        let free = find!("WlanFreeMemory", Free);

        let (mut version, mut handle): (u32, HANDLE) = (0, null_mut());
        // SAFETY: valid out-pointers. Fails cleanly when the Wi-Fi service is stopped.
        if unsafe { open(2, null(), &mut version, &mut handle) } != 0 {
            return None;
        }
        let session = Session(handle, close);
        let mut list: *mut WLAN_INTERFACE_INFO_LIST = null_mut();
        // SAFETY: an open handle and a valid out-pointer.
        let status = unsafe { interfaces(session.0, null(), &mut list) };
        let list = Answer(list, free);
        if status != 0 || list.0.is_null() {
            return None;
        }
        // SAFETY: Windows returns this many entries after the header.
        let entries = unsafe {
            std::slice::from_raw_parts(
                addr_of!((*list.0).InterfaceInfo)
                    .cast::<windows_sys::Win32::NetworkManagement::WiFi::WLAN_INTERFACE_INFO>(),
                (*list.0).dwNumberOfItems as usize,
            )
        };
        let mut out = json!({});
        for entry in entries {
            if entry.isState != wlan_interface_state_connected {
                continue;
            }
            let id = entry.InterfaceGuid;
            let (mut size, mut data): (u32, *mut c_void) = (0, null_mut());
            // SAFETY: an open handle, a valid interface ID, and valid out-pointers.
            let status = unsafe {
                query(
                    session.0,
                    &id,
                    wlan_intf_opcode_current_connection,
                    null(),
                    &mut size,
                    &mut data,
                    null_mut(),
                )
            };
            let data = Answer(data.cast::<WLAN_CONNECTION_ATTRIBUTES>(), free);
            if status != 0
                || data.0.is_null()
                || (size as usize) < std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>()
            {
                continue;
            }
            // SAFETY: the size was checked above; the field is a plain byte array.
            let connected = unsafe {
                addr_of!((*data.0).wlanAssociationAttributes.dot11Bssid).read_unaligned()
            };
            let mut found: *mut WLAN_BSS_LIST = null_mut();
            // SAFETY: as above; no SSID means every network in range.
            let status = unsafe {
                networks(
                    session.0,
                    &id,
                    null(),
                    dot11_BSS_type_any,
                    0,
                    null(),
                    &mut found,
                )
            };
            let found = Answer(found, free);
            if status != 0 || found.0.is_null() {
                continue;
            }
            // SAFETY: Windows returns this many entries after the header. Only plain
            // integer fields are read, never the whole struct.
            let radios: Vec<Radio> = unsafe {
                let first = addr_of!((*found.0).wlanBssEntries)
                    .cast::<windows_sys::Win32::NetworkManagement::WiFi::WLAN_BSS_ENTRY>();
                (0..(*found.0).dwNumberOfItems as usize)
                    .map(|i| {
                        let radio = first.add(i);
                        Radio {
                            bssid: addr_of!((*radio).dot11Bssid).read_unaligned(),
                            ssid: ssid(addr_of!((*radio).dot11Ssid).read_unaligned()),
                            khz: addr_of!((*radio).ulChCenterFrequency).read_unaligned(),
                            dbm: addr_of!((*radio).lRssi).read_unaligned(),
                        }
                    })
                    .collect()
            };
            if let Some(state) = band_state(connected, &radios) {
                out[guid_text(&id)] = json!(state);
            }
        }
        Some(out)
    }
}

#[cfg(windows)]
pub use native::{bands, guid_text};

#[cfg(not(windows))]
pub fn bands() -> Value {
    json!({})
}
