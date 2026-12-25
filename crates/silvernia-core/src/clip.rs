#[cfg(target_os = "windows")]
pub fn write_clipboard(text: &str) -> bool {
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::Foundation::HANDLE;
    unsafe {
        if OpenClipboard(None).is_err() {
            return false;
        }
        let result = (|| {
            let _ = EmptyClipboard();
            let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = utf16.len() * 2;
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes).ok()?;
            let ptr = GlobalLock(hmem);
            if ptr.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(utf16.as_ptr() as *const u8, ptr as *mut u8, bytes);
            let _ = GlobalUnlock(hmem);
            SetClipboardData(13, HANDLE(hmem.0 as *mut _)).ok()?;
            Some(())
        })();
        let _ = CloseClipboard();
        result.is_some()
    }
}

#[cfg(not(target_os = "windows"))]
pub fn write_clipboard(_text: &str) -> bool {
    false
}
