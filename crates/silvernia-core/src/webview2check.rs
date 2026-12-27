//! WebView2 runtime presence check (P5): missing or old runtime must produce a
//! clear native message with the download link — never a silent download, never
//! a bare crash. Uses the documented registry probe exactly like WebView2's own
//! bootstrapper does.

#[cfg(target_os = "windows")]
pub fn runtime_present() -> bool {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE, KEY_READ,
    };
    use windows::core::HSTRING;
    // the official evergreen runtime client guid
    const KEYS: [&str; 2] = [
        "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        "SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ];
    for sub in KEYS {
        unsafe {
            let mut key = std::mem::zeroed();
            let path = HSTRING::from(sub);
            if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &path, 0, KEY_READ, &mut key).is_ok() {
                let mut size: u32 = 0;
                let name = HSTRING::from("pv");
                let rc = RegQueryValueExW(key, &name, None, None, None, Some(&mut size));
                if rc.is_ok() && size > 2 {
                    let mut buf = vec![0u8; size as usize];
                    if RegQueryValueExW(key, &name, None, None, Some(buf.as_mut_ptr()), Some(&mut size)).is_ok() {
                        let text = String::from_utf16_lossy(std::slice::from_raw_parts(buf.as_ptr() as *const u16, (size as usize) / 2));
                        let _ = RegCloseKey(key);
                        // pv "0.0.0.0" means not actually installed
                        if !text.trim_start_matches('\0').trim_end_matches('\0').is_empty()
                            && !text.starts_with("0.0.0.0")
                        {
                            return true;
                        }
                    }
                }
                let _ = RegCloseKey(key);
            }
        }
    }
    false
}

#[cfg(not(target_os = "windows"))]
pub fn runtime_present() -> bool {
    true
}

/// Show the native error and return false when the runtime is absent. Safe to
/// call before any webview creation; a no-op when the runtime exists.
#[cfg(target_os = "windows")]
pub fn ensure_or_message() -> bool {
    if runtime_present() {
        return true;
    }
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    use windows::core::HSTRING;
    let text = HSTRING::from(
        "Silvernia Launcher needs Microsoft WebView2 Runtime, which is not installed on this machine.\n\n\
         Please install it from https://developer.microsoft.com/microsoft-edge/webview2/ and start the launcher again.\n\n\
         Silvernia Launcher cần Microsoft WebView2 Runtime. Hãy cài từ https://developer.microsoft.com/microsoft-edge/webview2/ rồi mở lại.",
    );
    let title = HSTRING::from("Silvernia Launcher — WebView2 Runtime missing");
    unsafe {
        let _ = MessageBoxW(None, &text, &title, MB_OK | MB_ICONERROR);
    }
    false
}

#[cfg(not(target_os = "windows"))]
pub fn ensure_or_message() -> bool {
    true
}
