use crate::config::app_data_dir;
use chrono::Local;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, CloseHandle, FILETIME, HANDLE, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken, SetPriorityClass,
    TerminateProcess, ABOVE_NORMAL_PRIORITY_CLASS, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_INFORMATION, PROCESS_TERMINATE,
};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MOVE, MOUSEINPUT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    SetForegroundWindow, SetWindowPos, ShowWindowAsync, HWND_NOTOPMOST, HWND_TOPMOST,
    SM_CXSCREEN, SM_CYSCREEN, SWP_ASYNCWINDOWPOS, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL,
};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

pub fn spawn_self_fast_launch(game_dir: &Path, launcher_exe: &Path) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = format!(
        "fast-launch --elevated --game-dir \"{}\" --launcher \"{}\"",
        game_dir.display(),
        launcher_exe.display()
    );
    if is_elevated() {
        run_fast_launch_worker(game_dir, launcher_exe)?;
        return Ok("FastLaunch completed.".into());
    }

    let verb = to_wide("runas");
    let file = to_wide(&exe.to_string_lossy());
    let params = to_wide(&args);
    unsafe {
        let res = ShellExecuteW(
            HWND::default(),
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR(params.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            return Err("UAC elevation was cancelled or failed.".into());
        }
    }
    Ok("FastLaunch started with Administrator privileges.".into())
}

pub fn launch_standard(launcher_exe: &Path) -> Result<String, String> {
    if !launcher_exe.is_file() {
        return Err(format!("Launcher not found: {}", launcher_exe.display()));
    }
    crate::viet_hoa::shell_launch(launcher_exe, launcher_exe.parent())
        .map_err(|e| format!("Failed to start Launcher: {}", e))?;
    Ok("Official Silver Palace Launcher started.".into())
}

fn find_pid_by_names(names_lower: &[&str]) -> Option<u32> {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                if names_lower.iter().any(|&t| t == name) {
                    found = Some(entry.th32ProcessID);
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

struct EnumCtx {
    target_pid: u32,
    found_hwnd: HWND,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.target_pid && IsWindowVisible(hwnd).as_bool() {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() && (r.right - r.left) > 200 && (r.bottom - r.top) > 120 {
            ctx.found_hwnd = hwnd;
            return BOOL(0);
        }
    }
    BOOL(1)
}

fn find_main_hwnd(pid: u32) -> Option<HWND> {
    let mut ctx = EnumCtx {
        target_pid: pid,
        found_hwnd: HWND::default(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_windows_cb), LPARAM(&mut ctx as *mut _ as isize));
    }
    if ctx.found_hwnd.0.is_null() {
        None
    } else {
        Some(ctx.found_hwnd)
    }
}

fn find_launcher_pid_and_hwnd() -> Option<(u32, HWND)> {
    for name in [
        "silverpalacelauncherglobal.exe",
        "silverpalacelauncher.exe",
        "launcher.exe",
    ] {
        if let Some(pid) = find_pid_by_names(&[name]) {
            if let Some(hwnd) = find_main_hwnd(pid) {
                return Some((pid, hwnd));
            }
        }
    }
    None
}

fn bring_to_front(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let _ = ShowWindowAsync(hwnd, SW_RESTORE);
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_ASYNCWINDOWPOS;
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        let _ = SetForegroundWindow(hwnd);
        thread::sleep(Duration::from_millis(120));
        let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
    }
}

fn click_screen(x: i32, y: i32) {
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN).max(1);
        let sh = GetSystemMetrics(SM_CYSCREEN).max(1);
        let ax = ((x as f64) * 65535.0 / ((sw - 1).max(1) as f64)).round() as i32;
        let ay = ((y as f64) * 65535.0 / ((sh - 1).max(1) as f64)).round() as i32;

        let make = |flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: ax,
                    dy: ay,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let sz = std::mem::size_of::<INPUT>() as i32;
        SendInput(&[make(MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE)], sz);
        thread::sleep(Duration::from_millis(45));
        SendInput(&[make(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_ABSOLUTE)], sz);
        thread::sleep(Duration::from_millis(55));
        SendInput(&[make(MOUSEEVENTF_LEFTUP | MOUSEEVENTF_ABSOLUTE)], sz);
    }
}

fn process_cpu_seconds(pid: u32) -> Option<f64> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut create = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let ok = GetProcessTimes(handle, &mut create, &mut exit, &mut kernel, &mut user).is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return None;
        }
        let k = ((kernel.dwHighDateTime as u64) << 32) | (kernel.dwLowDateTime as u64);
        let u = ((user.dwHighDateTime as u64) << 32) | (user.dwLowDateTime as u64);
        Some((k + u) as f64 / 10_000_000.0)
    }
}

fn kill_pid(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 1);
            let _ = CloseHandle(h);
        }
    }
}

fn boost_priority(pid: u32) -> bool {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
            let ok = SetPriorityClass(h, ABOVE_NORMAL_PRIORITY_CLASS).is_ok();
            let _ = CloseHandle(h);
            return ok;
        }
        false
    }
}

fn click_launcher_start(hwnd: HWND, log: &mut dyn FnMut(&str)) -> bool {
    bring_to_front(hwnd);
    thread::sleep(Duration::from_millis(250));

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut clicked = false;

        if let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
            for _ in 0..20 {
                if let Ok(root) = uia.ElementFromHandle(hwnd) {
                    if let Ok(cond) = uia.CreateTrueCondition() {
                        if let Ok(arr) = root.FindAll(TreeScope_Descendants, &cond) {
                            let len = arr.Length().unwrap_or(0);
                            for idx in 0..len {
                                if let Ok(el) = arr.GetElement(idx) {
                                    if let Ok(bstr) = el.CurrentName() {
                                        let nm = bstr.to_string();
                                        let trimmed = nm.trim();
                                        let is_start = matches!(
                                            trimmed,
                                            "Start Game" | "Play" | "Chơi" | "Bắt đầu" | "Launch" | "开始游戏"
                                        ) || trimmed.contains("Start Game")
                                            || trimmed.contains("开始游戏");
                                        if is_start {
                                            if let Ok(rect) = el.CurrentBoundingRectangle() {
                                                let w = rect.right - rect.left;
                                                let h = rect.bottom - rect.top;
                                                if w > 40 && h > 20 {
                                                    let cx = rect.left + w / 2;
                                                    let cy = rect.top + h / 2;
                                                    click_screen(cx, cy);
                                                    log(&format!(
                                                        "Clicked Launcher '{}' via native UIA at ({},{})",
                                                        trimmed, cx, cy
                                                    ));
                                                    clicked = true;
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if clicked {
                    break;
                }
                thread::sleep(Duration::from_millis(300));
            }
        }
        CoUninitialize();
        clicked
    }
}

fn sample_region_br(x: i32, y: i32, w: i32, h: i32) -> Option<(f64, f64)> {
    if w < 16 || h < 16 {
        return None;
    }
    unsafe {
        let hdc_screen = GetDC(HWND::default());
        if hdc_screen.is_invalid() {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm = CreateCompatibleBitmap(hdc_screen, w, h);
        let old = SelectObject(hdc_mem, hbm);
        let ok = BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, x, y, SRCCOPY).is_ok();

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let got = if ok {
            GetDIBits(
                hdc_mem,
                hbm,
                0,
                h as u32,
                Some(pixels.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);

        if got == 0 {
            return None;
        }

        let step_y = (h / 12).max(4) as usize;
        let step_x = (w / 16).max(4) as usize;
        let mut sum_r = 0.0f64;
        let mut sum_b = 0.0f64;
        let mut count = 0u32;
        for py in (0..h as usize).step_by(step_y) {
            for px in (0..w as usize).step_by(step_x) {
                let off = (py * (w as usize) + px) * 4;
                // BGRA layout
                sum_b += pixels[off] as f64;
                sum_r += pixels[off + 2] as f64;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        Some((sum_b / count as f64, sum_r / count as f64))
    }
}

fn is_title_screen_blue(hwnd: HWND) -> Option<(bool, f64, f64)> {
    let mut r = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut r).is_err() {
            return None;
        }
    }
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    if w < 640 || h < 480 {
        return Some((false, 0.0, 0.0));
    }

    let (b1, r1) = sample_region_br(
        r.left + (w as f64 * 0.28) as i32,
        r.top + (h as f64 * 0.18) as i32,
        (w as f64 * 0.44) as i32,
        (h as f64 * 0.20) as i32,
    )?;
    let (b2, r2) = sample_region_br(
        r.left + (w as f64 * 0.10) as i32,
        r.top + (h as f64 * 0.35) as i32,
        (w as f64 * 0.25) as i32,
        (h as f64 * 0.20) as i32,
    )?;

    let swirl_br = b1 - r1;
    let left_br = b2 - r2;
    let matched = b1 > 115.0 && swirl_br > 55.0 && b2 > 95.0 && left_br > 65.0;
    Some((matched, swirl_br, left_br))
}

/// Launch any enabled standalone companion tool mods (type == "tool") stored in
/// `%APPDATA%\SilverPalaceToolbox\silver-extra-mods.json`.
/// Running from inside the elevated FastLaunch worker gives utilities like SideKeys.exe
/// matching Administrator privileges (preventing Windows UIPI from blocking SendInput to
/// the elevated game window) with zero extra UAC prompts and zero game process injection.
fn launch_enabled_extra_tools(log: &mut dyn FnMut(&str)) {
    let Some(roaming) = dirs::data_dir() else {
        return;
    };
    let tb_dir = roaming.join("SilverPalaceToolbox");
    let cfg_path = tb_dir.join("silver-extra-mods.json");
    let Ok(raw) = fs::read_to_string(&cfg_path) else {
        return;
    };
    let clean = raw.trim_start_matches('\u{feff}');
    let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(clean) else {
        return;
    };
    let store_root = tb_dir.join("silver-extra-mods");
    for item in items {
        let is_tool = item.get("type").and_then(|v| v.as_str()) == Some("tool");
        let is_enabled = item.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
        if !is_tool || !is_enabled {
            continue;
        }
        let Some(id) = item.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(files) = item.get("files").and_then(|v| v.as_array()) else {
            continue;
        };
        for mf in files {
            if mf.get("targetKind").and_then(|v| v.as_str()) != Some("tool-exe") {
                continue;
            }
            let Some(rel) = mf.get("rel").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
                continue;
            };
            let mut exe_path = store_root.join(id);
            for part in rel.split(['/', '\\']) {
                if !part.is_empty() && part != "." && part != ".." {
                    exe_path.push(part);
                }
            }
            if !exe_path.is_file() {
                continue;
            }
            let Some(exe_name) = exe_path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let exe_low = exe_name.to_ascii_lowercase();
            if !exe_low.ends_with(".exe") {
                continue;
            }
            if let Some(pid) = find_pid_by_names(&[exe_low.as_str()]) {
                log(&format!(
                    "Companion tool {} already running (PID {}); skipping launch",
                    exe_name, pid
                ));
                continue;
            }
            let work_dir = exe_path.parent().unwrap_or(&store_root);
            match Command::new(&exe_path).current_dir(work_dir).spawn() {
                Ok(child) => log(&format!(
                    "Started companion tool {} (PID {}, Admin={})",
                    exe_name,
                    child.id(),
                    is_elevated()
                )),
                Err(e) => log(&format!(
                    "WARN: Failed starting companion tool {}: {}",
                    exe_path.display(),
                    e
                )),
            }
        }
    }
}

pub fn run_fast_launch_worker(game_dir: &Path, launcher_exe: &Path) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let log_dir = app_data_dir();
    let _ = fs::create_dir_all(&log_dir);
    let log_path = log_dir.join("FastLaunch.log");
    let _ = fs::write(
        &log_path,
        format!("=== Native Rust FastLaunch ({}) ===\r\n", Local::now().format("%Y-%m-%d %H:%M:%S")),
    );

    let start = Instant::now();
    let mut log = |msg: &str| {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = writeln!(f, "[{:.2}s] {}", start.elapsed().as_secs_f64(), msg);
        }
    };

    log(&format!(
        "GameDir={} | LauncherExe={} | Admin={}",
        game_dir.display(),
        launcher_exe.display(),
        is_elevated()
    ));

    // Clean stale UE backup logs
    let ue_logs = game_dir.join("SilverPalace").join("Saved").join("Logs");
    if let Ok(rd) = fs::read_dir(&ue_logs) {
        for e in rd.flatten() {
            let p = e.path();
            if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                if n.contains("-backup-") && n.ends_with(".log") {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }

    // Focus game immediately if already running
    if let Some(pid) = find_pid_by_names(&["silverpalaceclient-win64-shipping.exe"]) {
        if let Some(hwnd) = find_main_hwnd(pid) {
            launch_enabled_extra_tools(&mut log);
            bring_to_front(hwnd);
            log(&format!("Game already running (PID {}); focused", pid));
            return Ok(());
        }
    }

    // Start or locate official Launcher
    let mut launcher = find_launcher_pid_and_hwnd();
    if launcher.is_none() {
        if launcher_exe.is_file() {
            log(&format!("Starting {}", launcher_exe.display()));
            let _ = Command::new(launcher_exe)
                .current_dir(launcher_exe.parent().unwrap_or(Path::new(".")))
                .spawn();
        }
        for _ in 0..60 {
            thread::sleep(Duration::from_millis(300));
            launcher = find_launcher_pid_and_hwnd();
            if launcher.is_some() {
                break;
            }
        }
        thread::sleep(Duration::from_millis(900));
    }

    let Some((lpid, lhwnd)) = launcher else {
        log("ERROR: Official launcher window not found");
        return Err("Official launcher window not found.".into());
    };
    log(&format!("Launcher window ready (PID {})", lpid));

    // Launch with Detours startup-deadlock auto-recovery (up to 3 attempts)
    let mut game_pid_hwnd: Option<(u32, HWND)> = None;
    for attempt in 1..=3 {
        if !click_launcher_start(lhwnd, &mut log) {
            log(&format!("ERROR: Could not click Start Game (attempt {})", attempt));
            return Err("Could not click Start Game on official Launcher.".into());
        }
        let mut spawn_time: Option<Instant> = None;
        let mut last_cpu: f64 = -1.0;
        let mut stall_ticks = 0u32;
        let mut deadlocked = false;

        for _ in 0..100 {
            if let Some(pid) = find_pid_by_names(&["silverpalaceclient-win64-shipping.exe"]) {
                if spawn_time.is_none() {
                    spawn_time = Some(Instant::now());
                    log(&format!("Game spawned (PID {}, attempt {})", pid, attempt));
                }
                if let Some(hwnd) = find_main_hwnd(pid) {
                    log(&format!("Game window created (PID {})", pid));
                    game_pid_hwnd = Some((pid, hwnd));
                    break;
                }
                if spawn_time.unwrap().elapsed().as_secs_f64() >= 9.0 {
                    if let Some(cur_cpu) = process_cpu_seconds(pid) {
                        if last_cpu >= 0.0 && (cur_cpu - last_cpu) < 0.03 {
                            stall_ticks += 1;
                            if stall_ticks >= 10 {
                                log(&format!(
                                    "WARN: Detected startup hook deadlock (PID {}, CPU stuck at {:.2}s) -> retrying!",
                                    pid, cur_cpu
                                ));
                                kill_pid(pid);
                                thread::sleep(Duration::from_secs(2));
                                deadlocked = true;
                                break;
                            }
                        } else {
                            stall_ticks = 0;
                        }
                        last_cpu = cur_cpu;
                    }
                }
            }
            thread::sleep(Duration::from_millis(350));
        }

        if game_pid_hwnd.is_some() || !deadlocked {
            break;
        }
    }

    let Some((gpid, ghwnd)) = game_pid_hwnd else {
        log("ERROR: Game window did not appear");
        return Err("Game window did not appear.".into());
    };

    if boost_priority(gpid) {
        log("CPU priority set to AboveNormal");
    }
    unsafe {
        let _ = ShowWindowAsync(lhwnd, SW_MINIMIZE);
    }
    launch_enabled_extra_tools(&mut log);
    bring_to_front(ghwnd);

    // Poll for title screen blue swirl -> auto-click CLICK TO START
    let mut blue_hits = 0u32;
    for _ in 0..120 {
        if find_pid_by_names(&["silverpalaceclient-win64-shipping.exe"]).is_none() {
            log("Game exited early");
            return Ok(());
        }
        if let Some((is_blue, swirl_br, left_br)) = is_title_screen_blue(ghwnd) {
            if is_blue {
                blue_hits += 1;
                if blue_hits >= 2 {
                    log(&format!(
                        "Title screen ready (swirl B-R={:.1}, left B-R={:.1})",
                        swirl_br, left_br
                    ));
                    thread::sleep(Duration::from_millis(1200));
                    bring_to_front(ghwnd);

                    let mut rect = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(ghwnd, &mut rect);
                    }
                    let w = rect.right - rect.left;
                    let h = rect.bottom - rect.top;
                    let tx = rect.left + (w as f64 * 0.50) as i32;
                    let ty = rect.top + (h as f64 * 0.687) as i32;

                    for click_try in 1..=6 {
                        click_screen(tx, ty);
                        log(&format!(
                            "Auto-clicked CLICK TO START (attempt {}) at ({},{}) [{}x{}]",
                            click_try, tx, ty, w, h
                        ));
                        let mut left_title = false;
                        for _ in 0..6 {
                            thread::sleep(Duration::from_millis(350));
                            if let Some((still_blue, _, _)) = is_title_screen_blue(ghwnd) {
                                if !still_blue {
                                    left_title = true;
                                    break;
                                }
                            }
                        }
                        if left_title {
                            log("Title screen transitioned -> loading 3D world! FastLaunch complete.");
                            return Ok(());
                        }
                    }
                    break;
                }
            } else {
                blue_hits = 0;
            }
        }
        thread::sleep(Duration::from_millis(350));
    }

    Ok(())
}

// Keep PWSTR imported cleanly without unused warning if needed later
#[allow(dead_code)]
fn _unused_marker(_: PWSTR) {}
