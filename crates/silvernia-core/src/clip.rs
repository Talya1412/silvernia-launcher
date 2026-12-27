// Match the Electron handler's 8192 UTF-16 code unit limit.
#[cfg(any(windows, test))]
fn payload(text: &str) -> Option<Vec<u16>> {
    if text.is_empty() || text.len() > 8192 * 3 || text.contains('\0') {
        return None;
    }
    let mut units: Vec<_> = text.encode_utf16().take(8193).collect();
    if units.len() > 8192 {
        return None;
    }
    units.push(0);
    Some(units)
}

#[cfg(any(windows, test))]
fn acquire(mut open: impl FnMut() -> bool) -> bool {
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if open() {
            return true;
        }
    }
    false
}

#[cfg(target_os = "windows")]
/// The caller supplies the native main window handle, never a renderer-provided value.
pub fn write_clipboard(owner: isize, text: &str) -> bool {
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    // EmptyClipboard must have a valid owner before replacing existing data.
    let owner = HWND(owner as *mut _);
    if owner.is_invalid() {
        return false;
    }
    let Some(utf16) = payload(text) else {
        return false;
    };
    unsafe {
        // Prepare the entire payload before clearing the previous clipboard.
        let Ok(mem) = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(&utf16[..])) else {
            return false;
        };
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            let _ = GlobalFree(mem);
            return false;
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr.cast(), utf16.len());
        let _ = GlobalUnlock(mem);
        let written = if acquire(|| OpenClipboard(owner).is_ok()) {
            const CF_UNICODETEXT: u32 = 13;
            let ok =
                EmptyClipboard().is_ok() && SetClipboardData(CF_UNICODETEXT, HANDLE(mem.0)).is_ok();
            let _ = CloseClipboard();
            ok
        } else {
            false
        };
        // Ownership transfers to Windows only on success.
        if !written {
            let _ = GlobalFree(mem);
        }
        written
    }
}

#[cfg(not(target_os = "windows"))]
pub fn write_clipboard(_owner: isize, _text: &str) -> bool {
    false
}

/// Validate before calling a native writer. Electron uses JavaScript string
/// length (UTF-16 code units), not UTF-8 bytes or Rust scalar count.
pub fn write_clipboard_request(
    arg: Option<&serde_json::Value>,
    write: impl FnOnce(&str) -> bool,
) -> serde_json::Value {
    use serde_json::{json, Value};
    const MAX: usize = 8192;
    fn length_issue(origin: &str, small: bool) -> Value {
        let unit = if origin == "array" { "items" } else { "characters" };
        if small {
            json!({"origin":origin,"code":"too_small","minimum":1,"inclusive":true,
                   "path":[],"message":format!("Too small: expected {origin} to have >=1 {unit}")})
        } else {
            json!({"origin":origin,"code":"too_big","maximum":MAX,"inclusive":true,
                   "path":[],"message":format!("Too big: expected {origin} to have <=8192 {unit}")})
        }
    }
    fn invalid(issues: &[Value]) -> Value {
        // This is an ordinary qS error envelope. Do not use bridge rejection or
        // echo any supplied clipboard text into the response.
        let msg = serde_json::to_string_pretty(issues).expect("JSON validation issue");
        json!({"ok":false,"error":{"code":"io","message":{"zh":msg,"en":msg}}})
    }
    let text = match arg {
        Some(Value::String(text)) => text,
        other => {
            let ty = match other {
                None => "undefined",
                Some(Value::Null) => "null",
                Some(Value::Bool(_)) => "boolean",
                Some(Value::Number(_)) => "number",
                Some(Value::Array(_)) => "array",
                Some(Value::Object(_)) => "object",
                Some(Value::String(_)) => unreachable!(),
            };
            let mut issues = vec![json!({"expected":"string","code":"invalid_type",
                "path":[],"message":format!("Invalid input: expected string, received {ty}")})];
            // Zod's min/max also attach a length issue to an invalid array.
            if let Some(Value::Array(items)) = other {
                if items.is_empty() || items.len() > MAX {
                    issues.push(length_issue("array", items.is_empty()));
                }
            }
            return invalid(&issues);
        }
    };
    // Bound work on already oversize input and never allocate a UTF-16 copy.
    let units = text.encode_utf16().take(MAX + 1).count();
    if units == 0 || units > MAX {
        return invalid(&[length_issue("string", units == 0)]);
    }
    if write(text) {
        json!({"ok":true,"value":{"ok":true}})
    } else {
        // The current native adapter only gives us a boolean, not an OS error.
        json!({"ok":false,"error":{"code":"io","message":{"zh":"剪贴板写入失败。","en":"Không ghi được clipboard."}}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_path_roundtrips_with_one_terminator() {
        let path = r"L:\Trò chơi\银🌙\Launcher.exe";
        let mut units = payload(path).unwrap();
        assert_eq!(units.pop(), Some(0));
        assert_eq!(String::from_utf16(&units).unwrap(), path);
    }

    #[test]
    fn rejects_invalid_text_before_opening_the_clipboard() {
        assert!(!write_clipboard(0, "must not touch clipboard"));
        assert!(payload("").is_none());
        assert!(payload("prefix\0suffix").is_none());
        assert!(payload(&"🌙".repeat(4096)).is_some());
        assert!(payload(&"界".repeat(8192)).is_some());
        assert!(payload(&("🌙".repeat(4096) + "a")).is_none());
    }

    #[test]
    fn retries_only_while_busy_and_stops_after_five_attempts() {
        for (ready, expected) in [(1, 1), (3, 3), (5, 5), (6, 5)] {
            let mut attempts = 0;
            let opened = acquire(|| {
                attempts += 1;
                attempts == ready
            });
            assert_eq!(opened, ready <= 5);
            assert_eq!(attempts, expected);
        }
    }
}
