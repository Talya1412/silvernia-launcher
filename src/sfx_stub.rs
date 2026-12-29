#![windows_subsystem = "windows"]

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, SetBkMode, SetTextColor, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DEFAULT_QUALITY, FF_DONTCARE, FW_NORMAL, HDC, HFONT, OUT_DEFAULT_PRECIS,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_PROGRESS_CLASS, INITCOMMONCONTROLSEX, PBM_SETPOS, PBM_SETRANGE32,
    PBS_SMOOTH, PROGRESS_CLASSW,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics,
    LoadCursorW, MessageBoxW, PeekMessageW, PostQuitMessage, RegisterClassW, SendMessageW,
    ShowWindow, TranslateMessage, IDC_ARROW, MB_ICONERROR, MB_OK, MSG, PM_REMOVE, SM_CXSCREEN,
    SM_CYSCREEN, SW_SHOW, WM_CLOSE, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_SYSMENU, WS_VISIBLE,
};

const SFX_MAGIC: &[u8; 8] = b"SP174SFX";
const TRAILER_LEN: u64 = 56; // 8 offset + 8 len + 32 sha256 + 8 magic

/// Bounds for SFX payload extraction: anti decompression-bomb / flooding caps.
const SFX_MAX_ENTRIES: usize = 20_000;
const SFX_MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB


// Oracle `isSymbolicLink` semantics: symlinks and junctions are NTFS name
// surrogates (Rust's `is_symlink` reports both on Windows) — cloud/dedup/WOF
// reparse points are NOT refused. The sfx stub is a standalone minimal binary
// that does not link silvernia-core, so it keeps its own copy.
fn is_reparse_point(p: &Path) -> bool {
    p.symlink_metadata()
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

fn localappdata_key() -> Option<String> {
    let val = std::env::var("LOCALAPPDATA").ok()?;
    if val.trim().is_empty() {
        return None;
    }
    let mut s = val.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    Some(s.to_lowercase())
}

/// Refuse to write through a symlink/junction anywhere along `p`'s ancestor
/// chain (inclusive): a planted reparse point in any parent — even several
/// levels up, or one whose target already contains the intermediate dirs —
/// must not redirect extraction outside the intended cache directory. The walk
/// stops AT %LOCALAPPDATA%: users legitimately relocate it with a junction,
/// and everything the stub writes lives beneath it.
fn reject_reparse_chain(p: &Path) -> Result<(), String> {
    let trusted = localappdata_key();
    let mut cur = Some(p);
    while let Some(c) = cur {
        if let Some(t) = trusted.as_ref() {
            let mut s = c.to_string_lossy().replace('\\', "/");
            while s.len() > 1 && s.ends_with('/') {
                s.pop();
            }
            if s.to_lowercase() == *t {
                break;
            }
        }
        if is_reparse_point(c) {
            return Err(format!("reparse point rejected in path: {}", p.display()));
        }
        cur = c.parent();
    }
    Ok(())
}

fn unpack_entry_guarded<R: Read>(
    entry: &mut tar::Entry<'_, R>,
    out_dir: &Path,
    total_bytes: &mut u64,
    max_bytes: u64,
) -> Result<(), String> {
    use std::path::Component;
    let et = entry.header().entry_type();
    let p = entry
        .path()
        .map_err(|e| format!("tar entry path unreadable: {}", e))?;
    if et.is_symlink() || et.is_hard_link() {
        return Err(format!(
            "tar symlink/hardlink entry rejected: {}",
            p.display()
        ));
    }
    if !et.is_file() && !et.is_dir() {
        return Err(format!(
            "unsupported tar entry type rejected: {}",
            p.display()
        ));
    }
    let mut rel = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(c) => rel.push(c),
            Component::CurDir => {}
            _ => return Err(format!("unsafe tar path rejected: {}", p.display())),
        }
    }
    if rel.as_os_str().is_empty() {
        return Ok(());
    }
    let dest = out_dir.join(&rel);
    reject_reparse_chain(&dest)?;
    if et.is_dir() {
        fs::create_dir_all(&dest).map_err(|e| format!("tar mkdir failed: {}", e))?;
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("tar mkdir failed: {}", e))?;
    }
    let remaining = max_bytes.saturating_sub(*total_bytes);
    let size = entry.header().size().map_err(|e| e.to_string())?;
    if size > remaining {
        return Err("tar unpacked-size limit exceeded".to_string());
    }
    let mut out_f = File::create(&dest).map_err(|e| format!("tar create failed: {}", e))?;
    let mut limited = (&mut *entry).take(remaining.saturating_add(1));
    let copied = io::copy(&mut limited, &mut out_f).map_err(|e| format!("tar write failed: {}", e))?;
    drop(out_f);
    if copied > remaining {
        let _ = fs::remove_file(&dest);
        return Err("tar unpacked-size limit exceeded".to_string());
    }
    *total_bytes = total_bytes.saturating_add(copied);
    Ok(())
}

fn unpack_tar_safe<R: Read>(
    reader: R,
    out_dir: &Path,
    max_entries: usize,
    max_bytes: u64,
) -> Result<(), String> {
    let mut ar = tar::Archive::new(reader);
    let mut count: usize = 0;
    let mut total_bytes: u64 = 0;
    let entries = ar.entries().map_err(|e| format!("tar read failed: {}", e))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("tar read failed: {}", e))?;
        count = count.saturating_add(1);
        if count > max_entries {
            return Err("tar max entries exceeded".to_string());
        }
        unpack_entry_guarded(&mut entry, out_dir, &mut total_bytes, max_bytes)?;
    }
    Ok(())
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn show_error(msg: &str) {
    let title = to_wide("Silvernia Launcher v1.7.6");
    let body = to_wide(msg);
    unsafe {
        MessageBoxW(
            HWND::default(),
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[derive(Debug)]
struct Trailer {
    offset: u64,
    len: u64,
    hash_hex12: String,
}

fn read_trailer(exe_path: &Path) -> Result<Trailer, String> {
    let mut f = File::open(exe_path).map_err(|e| format!("Cannot open launcher: {}", e))?;
    let total = f.metadata().map_err(|e| e.to_string())?.len();
    if total < TRAILER_LEN {
        return Err("Invalid single-EXE launcher (missing payload trailer).".into());
    }
    f.seek(SeekFrom::End(-(TRAILER_LEN as i64)))
        .map_err(|e| e.to_string())?;
    let mut buf = [0u8; 56];
    f.read_exact(&mut buf).map_err(|e| e.to_string())?;
    if &buf[48..56] != SFX_MAGIC {
        return Err("Invalid single-EXE payload signature.".into());
    }
    let offset = u64::from_le_bytes(buf[0..8].try_into().unwrap());
    let len = u64::from_le_bytes(buf[8..16].try_into().unwrap());
    if offset.checked_add(len).and_then(|s| s.checked_add(TRAILER_LEN)) != Some(total) {
        return Err("Corrupted single-EXE payload bounds.".into());
    }
    let mut hash_hex12 = String::with_capacity(12);
    for b in &buf[16..22] {
        use std::fmt::Write;
        let _ = write!(&mut hash_hex12, "{:02x}", b);
    }
    Ok(Trailer {
        offset,
        len,
        hash_hex12,
    })
}

struct ProgressReader<R> {
    inner: R,
    read_so_far: u64,
    total: u64,
    progress: Arc<AtomicU32>,
}

impl<R: Read> Read for ProgressReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read_so_far += n as u64;
        if let Some(pct) = self.read_so_far.saturating_mul(1000).checked_div(self.total) {
            self.progress.store(pct.min(1000) as u32, Ordering::Relaxed);
        }
        Ok(n)
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => LRESULT(0), // wait for extraction to complete cleanly
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(wparam.0 as *mut _);
            SetTextColor(hdc, COLORREF(0x006AB3D8)); // #D8B36A antique gold text
            SetBkMode(hdc, TRANSPARENT);
            let br = CreateSolidBrush(COLORREF(0x0017100D));
            LRESULT(br.0 as isize)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn extract_with_ui(exe_path: &Path, trailer: &Trailer, cache_dir: &Path) -> Result<(), String> {
    let progress = Arc::new(AtomicU32::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let result_slot: Arc<std::sync::Mutex<Result<(), String>>> =
        Arc::new(std::sync::Mutex::new(Ok(())));

    let p_worker = progress.clone();
    let d_worker = done.clone();
    let r_worker = result_slot.clone();
    let exe_owned = exe_path.to_path_buf();
    let cache_owned = cache_dir.to_path_buf();
    let offset = trailer.offset;
    let len = trailer.len;

    let worker = thread::spawn(move || {
        let res = (|| -> Result<(), String> {
            let parent = cache_owned.parent().unwrap_or(Path::new("."));
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            let tmp_dir = cache_owned.with_extension("tmp");
            if tmp_dir.exists() {
                let _ = fs::remove_dir_all(&tmp_dir);
            }
            fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;

            let mut f = File::open(&exe_owned).map_err(|e| e.to_string())?;
            f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            let limited = f.take(len);
            let preader = ProgressReader {
                inner: limited,
                read_so_far: 0,
                total: len,
                progress: p_worker.clone(),
            };
            let decoder = zstd::stream::read::Decoder::new(preader)
                .map_err(|e| format!("zstd decode error: {}", e))?;
            unpack_tar_safe(decoder, &tmp_dir, SFX_MAX_ENTRIES, SFX_MAX_UNPACKED)
                .map_err(|e| format!("Extraction failed: {}", e))?;

            if cache_owned.exists() {
                let _ = fs::remove_dir_all(&cache_owned);
            }
            fs::rename(&tmp_dir, &cache_owned)
                .map_err(|e| format!("Failed finalizing cache: {}", e))?;
            fs::write(cache_owned.join(".ready"), b"1.7.6-silvernia").map_err(|e| e.to_string())?;

            // Clean up old sfx-* cache versions
            if let Ok(entries) = fs::read_dir(parent) {
                let keep_name = cache_owned.file_name().map(|n| n.to_os_string());
                for e in entries.flatten() {
                    let p = e.path();
                    if p.file_name().map(|n| n.to_os_string()) == keep_name {
                        continue;
                    }
                    let md = match fs::symlink_metadata(&p) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    // Never delete through symlinks/junctions: a planted sfx-* reparse
                    // point would redirect remove_dir_all outside the cache root.
                    if md.file_type().is_symlink() || is_reparse_point(&p) {
                        continue;
                    }
                    if md.is_dir() {
                        if let Some(s) = p.file_name().and_then(|n| n.to_str()) {
                            if s.starts_with("sfx-") {
                                let _ = fs::remove_dir_all(&p);
                            }
                        }
                    }
                }
            }
            p_worker.store(1000, Ordering::Relaxed);
            Ok(())
        })();
        *r_worker.lock().unwrap() = res;
        d_worker.store(true, Ordering::Release);
    });

    // Show a compact, sleek native Win32 progress window while extracting (~1.5s first run)
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_PROGRESS_CLASS,
        };
        let _ = InitCommonControlsEx(&icc);

        let hinst: HINSTANCE = GetModuleHandleW(PCWSTR::null()).unwrap_or_default().into();
        let cls_name = to_wide("SilverniaSfxProgress");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(HINSTANCE::default(), IDC_ARROW).unwrap_or_default(),
            hbrBackground: CreateSolidBrush(COLORREF(0x0017100D)), // #0D1017 dark obsidian
            lpszClassName: PCWSTR(cls_name.as_ptr()),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let win_w = 430;
        let win_h = 132;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - win_w) / 2).max(0);
        let y = ((sh - win_h) / 2).max(0);

        let title = to_wide("Silvernia Launcher v1.7.6");
        let hwnd = CreateWindowExW(
            Default::default(),
            PCWSTR(cls_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            x,
            y,
            win_w,
            win_h,
            HWND::default(),
            None,
            hinst,
            None,
        )
        .unwrap_or_default();

        let font_name = to_wide("Segoe UI");
        let hfont: HFONT = CreateFontW(
            -15,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            DEFAULT_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            PCWSTR(font_name.as_ptr()),
        );

        let static_cls = to_wide("STATIC");
        let lbl_txt = to_wide("Preparing Silvernia Launcher v1.7.6 (first launch)...");
        let hlbl = CreateWindowExW(
            Default::default(),
            PCWSTR(static_cls.as_ptr()),
            PCWSTR(lbl_txt.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            20,
            18,
            380,
            24,
            hwnd,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if !hlbl.0.is_null() && !hfont.0.is_null() {
            SendMessageW(hlbl, WM_SETFONT, WPARAM(hfont.0 as usize), LPARAM(1));
        }

        let hbar = CreateWindowExW(
            Default::default(),
            PROGRESS_CLASSW,
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(PBS_SMOOTH),
            20,
            52,
            374,
            22,
            hwnd,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        if !hbar.0.is_null() {
            SendMessageW(hbar, PBM_SETRANGE32, WPARAM(0), LPARAM(1000));
        }

        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while !done.load(Ordering::Acquire) {
            while PeekMessageW(&mut msg, HWND::default(), 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !hbar.0.is_null() {
                let pos = progress.load(Ordering::Relaxed) as usize;
                SendMessageW(hbar, PBM_SETPOS, WPARAM(pos), LPARAM(0));
            }
            thread::sleep(Duration::from_millis(16));
        }
        if !hwnd.0.is_null() {
            let _ = DestroyWindow(hwnd);
        }
    }

    let _ = worker.join();
    let res = result_slot.lock().unwrap().clone();
    res
}

fn main() {
    let exe_path = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            show_error(&format!("Failed to locate launcher: {}", e));
            std::process::exit(1);
        }
    };

    let trailer = match read_trailer(&exe_path) {
        Ok(t) => t,
        Err(e) => {
            show_error(&e);
            std::process::exit(1);
        }
    };

    let cache_root = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("SilverniaLauncher-Cache");
    let cache_dir = cache_root.join(format!("sfx-{}", trailer.hash_hex12));
    let target_exe = cache_dir.join("SilverniaLauncher.exe");
    let ready_flag = cache_dir.join(".ready");

    if !ready_flag.is_file() || !target_exe.is_file() {
        if let Err(e) = extract_with_ui(&exe_path, &trailer, &cache_dir) {
            show_error(&format!("Failed to extract Silvernia Launcher: {}", e));
            std::process::exit(1);
        }
    }

    // Refuse to launch through a symlink/junction anywhere along the cache or
    // executable ancestor chain: a planted reparse point must not redirect the
    // extraction cache or substitute the launched binary.
    if reject_reparse_chain(&cache_root).is_err()
        || reject_reparse_chain(&cache_dir).is_err()
        || reject_reparse_chain(&ready_flag).is_err()
        || reject_reparse_chain(&target_exe).is_err()
    {
        show_error("Refusing to launch through a symlink or junction cache directory.");
        std::process::exit(1);
    }

    let pass_args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = Command::new(&target_exe)
        .args(&pass_args)
        .current_dir(&cache_dir)
        .spawn()
    {
        show_error(&format!("Failed to start SilverniaLauncher.exe: {}", e));
        std::process::exit(1);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn tdir(tag: &str) -> PathBuf {
        use std::sync::atomic::AtomicU64;
        static CTR: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "silvernia-sfx-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            CTR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn write_fixture(path: &Path, len: u64) {
        // 16-byte stub header + payload of `len` bytes + 56-byte trailer.
        let mut data = vec![0u8; 16];
        data.extend(std::iter::repeat_n(1u8, len as usize));
        let mut buf = [0u8; 56];
        buf[0..8].copy_from_slice(&16u64.to_le_bytes()); // offset
        buf[8..16].copy_from_slice(&len.to_le_bytes()); // len
        buf[16..22].copy_from_slice(&[0xde, 0xad, 0xbe, 0xef, 0x01, 0x23]);
        buf[48..56].copy_from_slice(SFX_MAGIC);
        data.extend_from_slice(&buf);
        fs::write(path, data).unwrap();
    }

    #[test]
    fn read_trailer_validates_magic_bounds_and_extracts_hash12() {
        let dir = tdir("trailer");

        // Too-short file (< 56 bytes)
        let short = dir.join("short.exe");
        fs::write(&short, vec![0u8; 10]).unwrap();
        let err = read_trailer(&short).unwrap_err();
        assert!(err.contains("missing payload trailer"), "short err: {}", err);

        // Bad magic (56 zero bytes)
        let badmagic = dir.join("badmagic.exe");
        fs::write(&badmagic, vec![0u8; 56]).unwrap();
        let err = read_trailer(&badmagic).unwrap_err();
        assert!(err.contains("payload signature"), "magic err: {}", err);

        // Valid layout
        let good = dir.join("good.exe");
        write_fixture(&good, 20);
        let t = read_trailer(&good).expect("valid trailer parses");
        assert_eq!(t.offset, 16);
        assert_eq!(t.len, 20);
        assert_eq!(t.hash_hex12, "deadbeef0123");

        // Corrupted bounds: len changed so offset+len+TRAILER_LEN != total
        let bad = dir.join("badbounds.exe");
        write_fixture(&bad, 21); // writes len=21 but file only matches len=21
        // rewrite with inconsistent len: write fixture for len=20 then patch len field to 21
        write_fixture(&bad, 20);
        let mut raw = fs::read(&bad).unwrap();
        let total = raw.len();
        // len field is at total-56+8
        raw[total - 56 + 8..total - 56 + 16].copy_from_slice(&21u64.to_le_bytes());
        fs::write(&bad, raw).unwrap();
        let err = read_trailer(&bad).unwrap_err();
        assert!(err.contains("bounds"), "bounds err: {}", err);

        // Overflow wrap-around: offset near u64::MAX makes naive offset+len+TRAILER_LEN
        // wrap back to `total`. Without checked_add this panics (debug) or bypasses
        // the bounds check (release). Must be rejected as corrupt bounds.
        let wrap = dir.join("wrap.exe");
        let mut wbuf = [0u8; 56];
        wbuf[0..8].copy_from_slice(&(u64::MAX - 55).to_le_bytes()); // offset
        wbuf[8..16].copy_from_slice(&56u64.to_le_bytes()); // len
        wbuf[48..56].copy_from_slice(SFX_MAGIC);
        fs::write(&wrap, wbuf).unwrap();
        let err = read_trailer(&wrap).unwrap_err();
        assert!(err.contains("bounds"), "overflow bounds err: {}", err);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn progress_reader_tracks_read_bytes_and_handles_zero_total() {
        let progress = Arc::new(AtomicU32::new(0));
        let mut pr = ProgressReader {
            inner: io::Cursor::new(vec![0u8; 100]),
            read_so_far: 0,
            total: 100,
            progress: progress.clone(),
        };
        let mut buf = [0u8; 25];
        let n = pr.read(&mut buf).unwrap();
        assert_eq!(n, 25);
        assert_eq!(progress.load(Ordering::Relaxed), 250);

        let mut rest = [0u8; 75];
        let n = pr.read(&mut rest).unwrap();
        assert_eq!(n, 75);
        assert_eq!(progress.load(Ordering::Relaxed), 1000);

        // Zero-total: no divide-by-zero, progress untouched
        let progress2 = Arc::new(AtomicU32::new(7));
        let mut pr2 = ProgressReader {
            inner: io::Cursor::new(vec![1u8; 10]),
            read_so_far: 0,
            total: 0,
            progress: progress2.clone(),
        };
        let mut b = [0u8; 10];
        let _ = pr2.read(&mut b).unwrap();
        assert_eq!(progress2.load(Ordering::Relaxed), 7);
    }

    fn build_tar_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut buf);
            for &(path, data) in entries {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_entry_type(tar::EntryType::Regular);
                h.set_cksum();
                b.append_data(&mut h, path, data).unwrap();
            }
            b.finish().unwrap();
        }
        buf
    }

    fn build_symlink_tar_bytes() -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut buf);
            let mut h = tar::Header::new_gnu();
            h.set_size(0);
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_cksum();
            b.append_data(&mut h, "evil-link", io::empty()).unwrap();
            b.finish().unwrap();
        }
        buf
    }

    #[test]
    fn unpack_tar_safe_rejects_symlink_and_enforces_limits() {
        let dir = tdir("tar_safe");

        // symlink rejected
        let out_a = dir.join("out_a");
        fs::create_dir_all(&out_a).unwrap();
        let err = unpack_tar_safe(
            io::Cursor::new(build_symlink_tar_bytes()),
            &out_a,
            SFX_MAX_ENTRIES,
            SFX_MAX_UNPACKED,
        )
        .unwrap_err();
        assert!(err.contains("symlink"), "symlink err: {}", err);

        // byte cap enforced, no partial file left behind
        let payload = vec![9u8; 64];
        let big = build_tar_bytes(&[("big.bin", &payload)]);
        let out_b = dir.join("out_b");
        fs::create_dir_all(&out_b).unwrap();
        let err = unpack_tar_safe(io::Cursor::new(big), &out_b, 10, 32).unwrap_err();
        assert!(err.contains("limit"), "byte cap err: {}", err);
        assert!(!out_b.join("big.bin").exists(), "partial file must be deleted");

        // entry cap enforced
        let three = build_tar_bytes(&[("a.txt", b"a"), ("b.txt", b"b"), ("c.txt", b"c")]);
        let out_d = dir.join("out_d");
        fs::create_dir_all(&out_d).unwrap();
        let err = unpack_tar_safe(io::Cursor::new(three), &out_d, 2, 1024).unwrap_err();
        assert!(err.contains("max entries"), "entry cap err: {}", err);

        // traversal paths rejected
        let mut evil = Vec::new();
        {
            let mut h = tar::Header::new_gnu();
            h.set_size(1);
            h.set_entry_type(tar::EntryType::Regular);
            h.as_mut_bytes()[0..13].copy_from_slice(b"../escape.txt");
            h.set_cksum();
            evil.extend_from_slice(h.as_bytes());
            evil.extend_from_slice(b"x");
            evil.extend(std::iter::repeat_n(0u8, 511));
            evil.extend(std::iter::repeat_n(0u8, 1024));
        }
        let out_e = dir.join("out_e");
        fs::create_dir_all(&out_e).unwrap();
        let err = unpack_tar_safe(io::Cursor::new(evil), &out_e, 10, 1024).unwrap_err();
        assert!(err.contains("unsafe tar path"), "traversal err: {}", err);

        // valid file unpacks byte-exact
        let good = build_tar_bytes(&[("a.txt", b"hello")]);
        let out_c = dir.join("out_c");
        fs::create_dir_all(&out_c).unwrap();
        unpack_tar_safe(io::Cursor::new(good), &out_c, 10, 1024).unwrap();
        assert_eq!(fs::read(out_c.join("a.txt")).unwrap(), b"hello");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_reparse_point_detects_junction_and_ignores_plain_dir() {
        let dir = tdir("reparse");
        let target = dir.join("real_target");
        fs::create_dir_all(&target).unwrap();
        assert!(!is_reparse_point(&target));

        #[cfg(windows)]
        {
            let link = dir.join("sfx-junction");
            let st = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&target)
                .output()
                .unwrap();
            if st.status.success() && link.exists() {
                assert!(
                    is_reparse_point(&link),
                    "junction must be detected via symlink_metadata"
                );
                let _ = fs::remove_dir(&link);
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
