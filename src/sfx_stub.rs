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

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn show_error(msg: &str) {
    let title = to_wide("Silvernia Launcher v1.7.5");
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
    if offset + len + TRAILER_LEN != total {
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
        if self.total > 0 {
            let pct = ((self.read_so_far.saturating_mul(1000)) / self.total).min(1000) as u32;
            self.progress.store(pct, Ordering::Relaxed);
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
            let mut archive = tar::Archive::new(decoder);
            archive
                .unpack(&tmp_dir)
                .map_err(|e| format!("Extraction failed: {}", e))?;

            if cache_owned.exists() {
                let _ = fs::remove_dir_all(&cache_owned);
            }
            fs::rename(&tmp_dir, &cache_owned)
                .map_err(|e| format!("Failed finalizing cache: {}", e))?;
            fs::write(cache_owned.join(".ready"), b"1.7.5-silvernia").map_err(|e| e.to_string())?;

            // Clean up old sfx-* cache versions
            if let Ok(entries) = fs::read_dir(parent) {
                let keep_name = cache_owned.file_name().map(|n| n.to_os_string());
                for e in entries.flatten() {
                    let p = e.path();
                    if p.is_dir() && p.file_name().map(|n| n.to_os_string()) != keep_name {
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

        let title = to_wide("Silvernia Launcher v1.7.5");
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
        let lbl_txt = to_wide("Đang chuẩn bị Silvernia Launcher v1.7.5 (lần chạy đầu)...");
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
            show_error(&format!("Không thể giải nén Silvernia Launcher: {}", e));
            std::process::exit(1);
        }
    }

    let pass_args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = Command::new(&target_exe)
        .args(&pass_args)
        .current_dir(&cache_dir)
        .spawn()
    {
        show_error(&format!("Không thể khởi chạy SilverniaLauncher.exe: {}", e));
        std::process::exit(1);
    }
}
