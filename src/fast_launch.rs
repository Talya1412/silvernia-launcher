use crate::config::{app_data_dir, ini_get, ini_merge_section, load_prefs, sanitize_launch_args};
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
    GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
    QueryFullProcessImageNameW, SetPriorityClass, TerminateProcess, ABOVE_NORMAL_PRIORITY_CLASS,
    HIGH_PRIORITY_CLASS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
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
    EnumWindows, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SetForegroundWindow, SetWindowPos, ShowWindowAsync, HWND_NOTOPMOST,
    HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_ASYNCWINDOWPOS, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_MINIMIZE, SW_RESTORE, SW_SHOWNORMAL,
};

const STILL_ACTIVE_CODE: u32 = 259;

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

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy)]
struct StartBtnCache {
    w: i32,
    h: i32,
    rx: f64,
    ry: f64,
}

fn has_reparse_in_chain(p: &Path) -> bool {
    let mut cur = Some(p);
    while let Some(c) = cur {
        let is_sym = fs::symlink_metadata(c).map(|m| m.file_type().is_symlink()).unwrap_or(false);
        if is_sym || crate::config::is_reparse_point_cfg(c) {
            return true;
        }
        cur = c.parent();
    }
    false
}

fn btn_cache_path() -> std::path::PathBuf {
    app_data_dir().join("start_btn_cache.json")
}

fn load_btn_cache() -> Option<StartBtnCache> {
    let raw = fs::read_to_string(btn_cache_path()).ok()?;
    let c: StartBtnCache = serde_json::from_str(&raw).ok()?;
    if c.w > 200 && c.h > 120 && c.rx > 0.0 && c.rx < 1.0 && c.ry > 0.0 && c.ry < 1.0 {
        Some(c)
    } else {
        None
    }
}

fn save_btn_cache(hwnd: HWND, cx: i32, cy: i32) {
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
        return;
    }
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    if w <= 200 || h <= 120 {
        return;
    }
    let rx = (cx - r.left) as f64 / w as f64;
    let ry = (cy - r.top) as f64 / h as f64;
    if rx <= 0.0 || rx >= 1.0 || ry <= 0.0 || ry >= 1.0 {
        return;
    }
    let c = StartBtnCache { w, h, rx, ry };
    let path = btn_cache_path();
    if let Some(p) = path.parent() {
        let _ = fs::create_dir_all(p);
    }
    if let Ok(body) = serde_json::to_string(&c) {
        let _ = crate::config::safe_write_file(&path, body.as_bytes());
    }
}

fn try_click_cached_start(hwnd: HWND, log: &mut dyn FnMut(&str)) -> bool {
    let Some(c) = load_btn_cache() else {
        return false;
    };
    let mut r = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
        return false;
    }
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    if (w - c.w).abs() > 8 || (h - c.h).abs() > 8 {
        return false;
    }
    bring_to_front(hwnd);
    let cx = r.left + (w as f64 * c.rx).round() as i32;
    let cy = r.top + (h as f64 * c.ry).round() as i32;
    click_screen(cx, cy);
    log(&format!(
        "Fast-clicked cached Launcher Start at ({},{}) [{}x{}]",
        cx, cy, w, h
    ));
    true
}

fn update_ue4ss_scanner_threads(content: &str, threads: usize) -> (String, bool) {
    let target_val = threads.to_string();
    let sep = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let mut found = false;
    let mut changed = false;
    let mut lines: Vec<String> = content.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    for line in &mut lines {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().eq_ignore_ascii_case("SigScannerNumThreads") {
                found = true;
                let cur = v.trim();
                if cur != target_val {
                    let eq_pad = if line.contains(" = ") { " = " } else { "=" };
                    *line = format!("{}{}{}", k.trim(), eq_pad, target_val);
                    changed = true;
                }
                break;
            }
        }
    }
    if found {
        (lines.join(sep), changed)
    } else {
        (
            ini_merge_section(content, "Threads", &[("SigScannerNumThreads", target_val)]),
            true,
        )
    }
}

/// Apply safe, non-destructive boot optimizations right before game launch:
/// 1. Re-apply UE5.4 FastBoot CVars in Engine.ini (Silver Palace resets Engine.ini to 97B on exit).
///    Skipped when `<game_dir>/.sp-no-fastboot` exists.
/// 2. Set ReShade.ini SkipLoadingDisabledEffects=1 & PresetTransitionDuration=0 (avoids compiling
///    599 unused .fx shaders during D3D12 init). Sets NoReloadOnInit=1 only when PresetPath is Disabled.ini.
/// 3. Scale UE4SS SigScannerNumThreads to logical CPU count (clamped 8..=24) to cut pattern-scan time.
pub(crate) fn apply_boot_tuning(game_dir: &Path, log: &mut dyn FnMut(&str)) {
    let no_fastboot = game_dir.join(".sp-no-fastboot").is_file();
    if !no_fastboot {
        let engine_ini = game_dir
            .join("SilverPalace")
            .join("Saved")
            .join("Config")
            .join("WindowsClient")
            .join("Engine.ini");
        if let Some(parent) = engine_ini.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let orig = fs::read_to_string(&engine_ini).unwrap_or_default();
        let mut next = ini_merge_section(
            &orig,
            "/Script/Engine.RendererSettings",
            &[
                ("r.ShaderPipelineCache.StartupMode", "3".into()),
                ("r.ShaderPipelineCache.BatchTime", "16.0".into()),
                ("r.ShaderPipelineCache.BackgroundBatchTime", "2.0".into()),
                ("r.CreateShadersOnLoad", "0".into()),
                ("gc.TimeBetweenPurgingPendingKillObjects", "60".into()),
            ],
        );
        next = ini_merge_section(
            &next,
            "/Script/Engine.StreamingSettings",
            &[
                ("s.AsyncLoadingThreadEnabled", "1".into()),
                ("s.AsyncLoadingUseFullTimeLimit", "1".into()),
                ("s.AsyncLoadingTimeLimit", "15.0".into()),
                ("s.PriorityAsyncLoadingExtraTime", "30.0".into()),
                ("s.UseBackgroundLevelStreaming", "1".into()),
                ("s.LevelStreamingActorsUpdateTimeLimit", "10.0".into()),
                ("s.LevelStreamingComponentsRegistrationGranularity", "25".into()),
            ],
        );
        if next != orig {
            match crate::config::safe_write_file(&engine_ini, next.as_bytes()) {
                Ok(_) => log("Boot tuning: re-applied UE5.4 FastBoot CVars to Engine.ini"),
                Err(e) => log(&format!("WARN: Failed writing Engine.ini: {}", e)),
            }
        }
    }

    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    let reshade_ini = win64.join("ReShade.ini");
    if reshade_ini.is_file() {
        if let Ok(orig) = fs::read_to_string(&reshade_ini) {
            let preset = ini_get(&orig, "GENERAL", "PresetPath").unwrap_or_default();
            let preset_low = preset.trim().to_ascii_lowercase();
            let is_disabled = preset_low.is_empty()
                || preset_low.ends_with("disabled.ini")
                || preset_low == "disabled.ini";
            let no_reload = if is_disabled { "1" } else { "0" };
            let next = ini_merge_section(
                &orig,
                "GENERAL",
                &[
                    ("SkipLoadingDisabledEffects", "1".into()),
                    ("NoReloadOnInit", no_reload.into()),
                    ("PresetTransitionDuration", "0".into()),
                ],
            );
            if next != orig {
                match crate::config::safe_write_file(&reshade_ini, next.as_bytes()) {
                    Ok(_) => log(&format!(
                        "Boot tuning: ReShade SkipLoadingDisabledEffects=1, NoReloadOnInit={}, PresetTransitionDuration=0",
                        no_reload
                    )),
                    Err(e) => log(&format!("WARN: Failed writing ReShade.ini: {}", e)),
                }
            }
        }
    }

    let ue4ss_ini = win64.join("ue4ss").join("UE4SS-settings.ini");
    if ue4ss_ini.is_file() {
        if let Ok(orig) = fs::read_to_string(&ue4ss_ini) {
            let target_threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(8)
                .saturating_sub(2)
                .clamp(8, 24);
            let (next, changed) = update_ue4ss_scanner_threads(&orig, target_threads);
            if changed {
                match crate::config::safe_write_file(&ue4ss_ini, next.as_bytes()) {
                    Ok(_) => log(&format!(
                        "Boot tuning: UE4SS SigScannerNumThreads={}",
                        target_threads
                    )),
                    Err(e) => log(&format!("WARN: Failed writing UE4SS-settings.ini: {}", e)),
                }
            }
        }
    }

    persist_or_restore_gfx_configs(&win64, log);
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct GfxPersist {
    reshade_sections: std::collections::BTreeMap<String, Vec<(String, String)>>,
    mfg_ada_ini: Option<String>,
}

fn gfx_persist_path() -> std::path::PathBuf {
    app_data_dir().join("gfx_persist.json")
}

fn extract_ini_section_pairs(content: &str, section: &str) -> Vec<(String, String)> {
    let mut in_sec = false;
    let mut pairs = Vec::new();
    for raw in content.lines() {
        let t = raw.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if t.starts_with('[') && t.ends_with(']') {
            in_sec = t[1..t.len() - 1].eq_ignore_ascii_case(section);
            continue;
        }
        if in_sec {
            if let Some((k, v)) = t.split_once('=') {
                pairs.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }
    pairs
}

/// Persist user's ReShade DLSS5/MFG sections & MFGAdaUnlock.ini across game launches,
/// and restore them automatically if a game update wipes them.
pub(crate) fn persist_or_restore_gfx_configs_at(
    win64: &Path,
    store_path: &Path,
    log: &mut dyn FnMut(&str),
) {
    let mut saved: GfxPersist = fs::read_to_string(store_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut dirty = false;

    let tracked_sections = ["RenoDX.DLSS5", "RenoDX.MFGUnlock"];
    let rs_path = win64.join("ReShade.ini");
    if rs_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&rs_path) {
            let mut next = raw.clone();
            let mut restored_any = false;
            for sec in tracked_sections {
                let live_pairs = extract_ini_section_pairs(&next, sec);
                if live_pairs.is_empty() {
                    if let Some(prev) = saved.reshade_sections.get(sec) {
                        if !prev.is_empty() {
                            let borrowed: Vec<(&str, String)> = prev
                                .iter()
                                .map(|(k, v)| (k.as_str(), v.clone()))
                                .collect();
                            next = ini_merge_section(&next, sec, &borrowed);
                            restored_any = true;
                        }
                    }
                } else {
                    if saved.reshade_sections.get(sec) != Some(&live_pairs) {
                        saved.reshade_sections.insert(sec.to_string(), live_pairs);
                        dirty = true;
                    }
                }
            }
            if restored_any
                && next != raw
                && crate::config::safe_write_file(&rs_path, next.as_bytes()).is_ok()
            {
                log("Boot tuning: restored wiped ReShade [RenoDX.DLSS5/MFGUnlock] settings");
            }
        }
    }

    let mfg_path = win64.join("MFGAdaUnlock.ini");
    if mfg_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&mfg_path) {
            if raw.contains("[Panel]") && saved.mfg_ada_ini.as_deref() != Some(raw.as_str()) {
                saved.mfg_ada_ini = Some(raw);
                dirty = true;
            }
        }
    } else if let Some(prev_mfg) = saved.mfg_ada_ini.as_deref() {
        if crate::config::safe_write_file(&mfg_path, prev_mfg.as_bytes()).is_ok() {
            log("Boot tuning: restored missing MFGAdaUnlock.ini from persist cache");
        }
    }

    if dirty {
        if let Some(p) = store_path.parent() {
            let _ = fs::create_dir_all(p);
        }
        if let Ok(json) = serde_json::to_string_pretty(&saved) {
            let _ = crate::config::safe_write_file(store_path, json.as_bytes());
        }
    }
}

fn persist_or_restore_gfx_configs(win64: &Path, log: &mut dyn FnMut(&str)) {
    persist_or_restore_gfx_configs_at(win64, &gfx_persist_path(), log);
}

pub fn launch_standard(launcher_exe: &Path) -> Result<String, String> {
    if !launcher_exe.is_file() {
        return Err(format!("Launcher not found: {}", launcher_exe.display()));
    }
    crate::viet_hoa::shell_launch(launcher_exe, launcher_exe.parent())
        .map_err(|e| format!("Failed to start Launcher: {}", e))?;
    Ok("Official Silver Palace Launcher started.".into())
}

fn find_all_pids_by_names(names_lower: &[&str]) -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                if names_lower.iter().any(|&t| t == name) {
                    out.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn find_pid_by_names(names_lower: &[&str]) -> Option<u32> {
    find_all_pids_by_names(names_lower).into_iter().next()
}

fn process_is_alive(pid: u32) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code).is_ok();
        let _ = CloseHandle(handle);
        ok && code == STILL_ACTIVE_CODE
    }
}

struct EnumCtx {
    target_pid: u32,
    include_minimized: bool,
    found_hwnd: HWND,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam.0 as *mut EnumCtx);
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == ctx.target_pid && IsWindowVisible(hwnd).as_bool() {
        if ctx.include_minimized && IsIconic(hwnd).as_bool() {
            ctx.found_hwnd = hwnd;
            return BOOL(0);
        }
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() && (r.right - r.left) > 200 && (r.bottom - r.top) > 120 {
            ctx.found_hwnd = hwnd;
            return BOOL(0);
        }
    }
    BOOL(1)
}

fn find_main_hwnd_opt(pid: u32, include_minimized: bool) -> Option<HWND> {
    let mut ctx = EnumCtx {
        target_pid: pid,
        include_minimized,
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

fn find_main_hwnd(pid: u32) -> Option<HWND> {
    find_main_hwnd_opt(pid, false)
}

fn normalize_exe_path(path: &str) -> String {
    let s = path.trim().replace('/', "\\");
    let stripped = s.strip_prefix("\\\\?\\").unwrap_or(&s);
    stripped.to_lowercase()
}

fn process_image_path(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn launcher_image_matches(actual: Option<&str>, expected_exe: &Path, candidate_name: &str) -> bool {
    let is_generic = candidate_name.eq_ignore_ascii_case("launcher.exe");
    let exp_norm = normalize_exe_path(&expected_exe.to_string_lossy());
    let Some(act) = actual else {
        return !is_generic;
    };
    let act_norm = normalize_exe_path(act);
    if !exp_norm.is_empty() && act_norm == exp_norm {
        return true;
    }
    if is_generic {
        return false;
    }
    if exp_norm.is_empty() {
        return true;
    }
    if let Some(parent) = expected_exe.parent() {
        let parent_norm = normalize_exe_path(&parent.to_string_lossy());
        if !parent_norm.is_empty() {
            let prefix = if parent_norm.ends_with('\\') {
                parent_norm
            } else {
                format!("{}\\", parent_norm)
            };
            return act_norm.starts_with(&prefix);
        }
    }
    false
}

fn find_launcher_pid_and_hwnd(include_minimized: bool, expected_exe: &Path) -> Option<(u32, HWND)> {
    for name in [
        "silverpalacelauncherglobal.exe",
        "silverpalacelauncher.exe",
        "launcher.exe",
    ] {
        for pid in find_all_pids_by_names(&[name]) {
            let img = process_image_path(pid);
            if !launcher_image_matches(img.as_deref(), expected_exe, name) {
                continue;
            }
            if let Some(hwnd) = find_main_hwnd_opt(pid, include_minimized) {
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
        thread::sleep(Duration::from_millis(15));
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
        thread::sleep(Duration::from_millis(6));
        SendInput(&[make(MOUSEEVENTF_LEFTDOWN | MOUSEEVENTF_ABSOLUTE)], sz);
        thread::sleep(Duration::from_millis(12));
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

fn boost_priority(pid: u32, high: bool) -> bool {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
            let cls = if high {
                HIGH_PRIORITY_CLASS
            } else {
                ABOVE_NORMAL_PRIORITY_CLASS
            };
            let ok = SetPriorityClass(h, cls).is_ok();
            let _ = CloseHandle(h);
            return ok;
        }
        false
    }
}

fn click_launcher_start(hwnd: HWND, max_polls: u32, log: &mut dyn FnMut(&str)) -> bool {
    bring_to_front(hwnd);

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut clicked = false;

        if let Ok(uia) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
            for _ in 0..max_polls {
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
                                            let enabled = el
                                                .CurrentIsEnabled()
                                                .map(|b| b.as_bool())
                                                .unwrap_or(true);
                                            if !enabled {
                                                continue;
                                            }
                                            if let Ok(rect) = el.CurrentBoundingRectangle() {
                                                let w = rect.right - rect.left;
                                                let h = rect.bottom - rect.top;
                                                if w > 40 && h > 20 {
                                                    let cx = rect.left + w / 2;
                                                    let cy = rect.top + h / 2;
                                                    click_screen(cx, cy);
                                                    save_btn_cache(hwnd, cx, cy);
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
                thread::sleep(Duration::from_millis(40));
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

fn title_matches_enter(b1: f64, r1: f64, b2: f64, r2: f64) -> bool {
    b1 > 115.0 && (b1 - r1) > 55.0 && b2 > 95.0 && (b2 - r2) > 65.0
}

fn title_matches_stay(b1: f64, r1: f64, b2: f64, r2: f64) -> bool {
    // Hysteresis: gold swirl animation pulses (b1-r1) down to ~45-53 while left stays deep blue (~70-116)
    b1 > 110.0 && (b1 - r1) > 25.0 && b2 > 90.0 && (b2 - r2) > 40.0
}

fn is_title_screen_blue(hwnd: HWND, stay: bool) -> Option<(bool, f64, f64)> {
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
    let matched = if stay {
        title_matches_stay(b1, r1, b2, r2)
    } else {
        title_matches_enter(b1, r1, b2, r2)
    };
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

/// Terminate any stalled windowless `SilverPalaceClient-Win64-Shipping.exe` ghost processes
/// left over from an earlier session (UE5 + Ray Tracing + ACE exit hang).
/// Returns `Some((pid, hwnd))` if a live, visible game window is already running.
fn check_or_clean_existing_game(log: &mut dyn FnMut(&str)) -> Option<(u32, HWND)> {
    let pids = find_all_pids_by_names(&["silverpalaceclient-win64-shipping.exe"]);
    if pids.is_empty() {
        return None;
    }
    for &pid in &pids {
        if let Some(hwnd) = find_main_hwnd_opt(pid, true) {
            return Some((pid, hwnd));
        }
    }
    // Every running shipping process has NO window — check if CPU is stalled (ghost zombie)
    let cpu0: Vec<(u32, f64)> = pids
        .iter()
        .filter_map(|&pid| process_cpu_seconds(pid).map(|c| (pid, c)))
        .collect();
    thread::sleep(Duration::from_millis(200));
    let mut cleaned = false;
    for (pid, c0) in cpu0 {
        if find_main_hwnd_opt(pid, true).is_some() {
            continue;
        }
        let c1 = process_cpu_seconds(pid).unwrap_or(c0);
        if (c1 - c0) < 0.05 {
            log(&format!(
                "Pre-launch hygiene: terminating stalled windowless ghost PID {} (CPU {:.2}s -> {:.2}s)",
                pid, c0, c1
            ));
            kill_pid(pid);
            cleaned = true;
        }
    }
    if cleaned {
        for shell_pid in find_all_pids_by_names(&["silverpalaceclient.exe"]) {
            if find_main_hwnd_opt(shell_pid, true).is_none() {
                kill_pid(shell_pid);
            }
        }
        thread::sleep(Duration::from_millis(150));
    }
    None
}

/// Lightweight zero-CPU exit watchdog (inspired by SipaNoLauncher's OS exit cleanup):
/// stays quiet while Silver Palace has a window; once the window closes, if the process lingers
/// windowless with stalled CPU for 4s (or 25s max), terminates the zombie process so RAM is freed
/// and the next launch starts immediately.
fn watch_game_exit_and_clean_ghost(gpid: u32, log: &mut dyn FnMut(&str)) {
    log(&format!(
        "Exit watchdog armed for PID {} (monitors windowless hang after exit)",
        gpid
    ));
    let mut windowless_since: Option<Instant> = None;
    let mut last_cpu: f64 = -1.0;
    let mut stall_secs: u32 = 0;

    while process_is_alive(gpid) {
        if find_main_hwnd_opt(gpid, true).is_some() {
            windowless_since = None;
            last_cpu = -1.0;
            stall_secs = 0;
            thread::sleep(Duration::from_secs(2));
            continue;
        }

        let since = *windowless_since.get_or_insert_with(Instant::now);
        if let Some(cur_cpu) = process_cpu_seconds(gpid) {
            if last_cpu >= 0.0 && (cur_cpu - last_cpu) < 0.05 {
                stall_secs += 1;
            } else {
                stall_secs = 0;
            }
            last_cpu = cur_cpu;
        } else {
            break;
        }

        if stall_secs >= 4 || since.elapsed() >= Duration::from_secs(25) {
            log(&format!(
                "Watchdog: game window closed but PID {} lingered windowless (stalled {}s, elapsed {:.1}s) -> terminating ghost process",
                gpid,
                stall_secs,
                since.elapsed().as_secs_f64()
            ));
            kill_pid(gpid);
            for shell_pid in find_all_pids_by_names(&["silverpalaceclient.exe"]) {
                if find_main_hwnd_opt(shell_pid, true).is_none() {
                    kill_pid(shell_pid);
                }
            }
            return;
        }

        thread::sleep(Duration::from_secs(1));
    }
    log(&format!("Watchdog: game PID {} exited cleanly.", gpid));
}

pub fn run_fast_launch_worker(game_dir: &Path, launcher_exe: &Path) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let log_dir = app_data_dir();
    if !crate::config::is_reparse_point_cfg(&log_dir) {
        let _ = fs::create_dir_all(&log_dir);
    }
    let log_path = log_dir.join("FastLaunch.log");
    let _ = crate::config::safe_write_file(
        &log_path,
        format!("=== Native Rust FastLaunch v3 ({}) ===\r\n", Local::now().format("%Y-%m-%d %H:%M:%S")).as_bytes(),
    );

    let start = Instant::now();
    let mut log = |msg: &str| {
        if has_reparse_in_chain(&log_path) {
            return;
        }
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

    // Focus live game immediately, or clean stale windowless ghost process from prior session
    if let Some((pid, hwnd)) = check_or_clean_existing_game(&mut log) {
        launch_enabled_extra_tools(&mut log);
        bring_to_front(hwnd);
        log(&format!("Game already running (PID {}); focused", pid));
        return Ok(());
    }

    // Re-apply UE5 FastBoot, ReShade skip-disabled-effects & UE4SS thread tuning before boot (<1ms)
    apply_boot_tuning(game_dir, &mut log);

    // Start or locate official Launcher (including minimized windows!)
    let mut launcher = find_launcher_pid_and_hwnd(true, launcher_exe);
    let spawned_launcher = launcher.is_none();
    let extra_args = sanitize_launch_args(&load_prefs().launch_args);
    if !extra_args.is_empty() {
        log(&format!("Configured launch args: {}", extra_args.join(" ")));
    }
    if spawned_launcher && launcher_exe.is_file() {
        log(&format!("Starting {}", launcher_exe.display()));
        let mut cmd = Command::new(launcher_exe);
        cmd.current_dir(launcher_exe.parent().unwrap_or(Path::new(".")));
        if !extra_args.is_empty() {
            cmd.args(&extra_args);
        }
        let _ = cmd.spawn();
    }

    // Clean stale UE backup logs while official Launcher is initializing (zero critical-path delay)
    let ue_logs = game_dir.join("SilverPalace").join("Saved").join("Logs");
    if !has_reparse_in_chain(&ue_logs) {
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
    }

    if launcher.is_none() {
        for _ in 0..900 {
            launcher = find_launcher_pid_and_hwnd(true, launcher_exe);
            if launcher.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    let Some((lpid, lhwnd)) = launcher else {
        log("ERROR: Official launcher window not found");
        return Err("Official launcher window not found.".into());
    };
    let _ = boost_priority(lpid, false);
    let limg = process_image_path(lpid).unwrap_or_else(|| "unknown".into());
    log(&format!(
        "Launcher window ready (PID {}, exe={}, priority boosted)",
        lpid, limg
    ));

    // Launch with cached instant click -> UIA fallback + Detours startup-deadlock auto-recovery
    let mut game_pid_hwnd: Option<(u32, HWND)> = None;
    let mut tools_started = false;
    let mut tried_cached_click = false;
    for attempt in 1..=3 {
        if attempt == 1 && !tried_cached_click {
            tried_cached_click = true;
            if try_click_cached_start(lhwnd, &mut log) {
                let wait_start = Instant::now();
                let mut spawned_early = false;
                while wait_start.elapsed() < Duration::from_millis(1100) {
                    if find_pid_by_names(&["silverpalaceclient-win64-shipping.exe"]).is_some() {
                        spawned_early = true;
                        break;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
                if !spawned_early && !click_launcher_start(lhwnd, 80, &mut log) {
                    log("ERROR: Cached click missed and UIA Start Game not found");
                    return Err("Could not click Start Game on official Launcher.".into());
                }
            } else if !click_launcher_start(lhwnd, 80, &mut log) {
                log(&format!("ERROR: Could not click Start Game (attempt {})", attempt));
                return Err("Could not click Start Game on official Launcher.".into());
            }
        } else if !click_launcher_start(lhwnd, 80, &mut log) {
            log(&format!("ERROR: Could not click Start Game (attempt {})", attempt));
            return Err("Could not click Start Game on official Launcher.".into());
        }
        let mut last_click_at = Instant::now();
        let mut reclicks = 0u32;
        let mut spawn_time: Option<Instant> = None;
        let mut last_cpu: f64 = -1.0;
        let mut stall_ticks = 0u32;
        let mut deadlocked = false;

        for _ in 0..1400 {
            if let Some(pid) = find_pid_by_names(&["silverpalaceclient-win64-shipping.exe"]) {
                if spawn_time.is_none() {
                    spawn_time = Some(Instant::now());
                    // High priority during boot only; lowered back to AboveNormal once title transitions
                    let boosted = boost_priority(pid, true);
                    unsafe {
                        let _ = ShowWindowAsync(lhwnd, SW_MINIMIZE);
                    }
                    log(&format!(
                        "Game spawned (PID {}, attempt {}, HighBoot={}); Launcher minimized immediately",
                        pid, attempt, boosted
                    ));
                    if !tools_started {
                        launch_enabled_extra_tools(&mut log);
                        tools_started = true;
                    }
                }
                if let Some(hwnd) = find_main_hwnd(pid) {
                    log(&format!("Game window created (PID {})", pid));
                    game_pid_hwnd = Some((pid, hwnd));
                    break;
                }
                if spawn_time.unwrap().elapsed().as_secs_f64() >= 6.0 {
                    if let Some(cur_cpu) = process_cpu_seconds(pid) {
                        if last_cpu >= 0.0 && (cur_cpu - last_cpu) < 0.03 {
                            stall_ticks += 1;
                            if stall_ticks >= 48 {
                                log(&format!(
                                    "WARN: Detected startup hook deadlock (PID {}, CPU stuck at {:.2}s) -> retrying!",
                                    pid, cur_cpu
                                ));
                                kill_pid(pid);
                                thread::sleep(Duration::from_millis(500));
                                deadlocked = true;
                                break;
                            }
                        } else {
                            stall_ticks = 0;
                        }
                        last_cpu = cur_cpu;
                    }
                }
            } else if reclicks < 5 && last_click_at.elapsed() >= Duration::from_millis(1200) {
                reclicks += 1;
                log(&format!(
                    "Game not spawned after 1.2s -> re-clicking Launcher Start (retry {})",
                    reclicks
                ));
                let _ = click_launcher_start(lhwnd, 15, &mut log);
                last_click_at = Instant::now();
            }
            thread::sleep(Duration::from_millis(25));
        }

        if game_pid_hwnd.is_some() || !deadlocked {
            break;
        }
    }

    let Some((gpid, ghwnd)) = game_pid_hwnd else {
        log("ERROR: Game window did not appear");
        return Err("Game window did not appear.".into());
    };

    if !tools_started {
        launch_enabled_extra_tools(&mut log);
    }
    bring_to_front(ghwnd);

    // Poll for title screen blue swirl -> auto-click CLICK TO START as fast as physically possible
    let mut blue_hits = 0u32;
    for _ in 0..1200 {
        if !process_is_alive(gpid) {
            log("Game exited early");
            return Ok(());
        }
        if let Some((is_blue, swirl_br, left_br)) = is_title_screen_blue(ghwnd, false) {
            if is_blue {
                blue_hits += 1;
                if blue_hits >= 2 {
                    log(&format!(
                        "Title screen ready (swirl B-R={:.1}, left B-R={:.1})",
                        swirl_br, left_br
                    ));
                    thread::sleep(Duration::from_millis(40));
                    bring_to_front(ghwnd);

                    let mut rect = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(ghwnd, &mut rect);
                    }
                    let w = rect.right - rect.left;
                    let h = rect.bottom - rect.top;
                    let tx = rect.left + (w as f64 * 0.50) as i32;
                    let ty = rect.top + (h as f64 * 0.687) as i32;

                    for click_try in 1..=16 {
                        if click_try % 4 == 1 {
                            bring_to_front(ghwnd);
                        }
                        click_screen(tx, ty);
                        log(&format!(
                            "Auto-clicked CLICK TO START (attempt {}) at ({},{}) [{}x{}]",
                            click_try, tx, ty, w, h
                        ));
                        let mut left_title = false;
                        let mut away_streak = 0u32;
                        for _ in 0..6 {
                            thread::sleep(Duration::from_millis(80));
                            if let Some((still_blue, _, _)) = is_title_screen_blue(ghwnd, true) {
                                if !still_blue {
                                    away_streak += 1;
                                    if away_streak >= 3 {
                                        left_title = true;
                                        break;
                                    }
                                } else {
                                    away_streak = 0;
                                }
                            }
                        }
                        if left_title {
                            log("Title screen transitioned -> loading 3D world! FastLaunch v3 complete.");
                            break;
                        }
                    }
                    break;
                }
            } else {
                blue_hits = 0;
            }
        }
        thread::sleep(Duration::from_millis(35));
    }

    // Restore AboveNormal priority after boot burst so system/audio stay smooth in-game
    let _ = boost_priority(gpid, false);

    // Stay quietly in background (~0% CPU) to clean any windowless ghost process when the user closes the game
    if process_is_alive(gpid) {
        watch_game_exit_and_clean_ghost(gpid, &mut log);
    }

    Ok(())
}

// Keep PWSTR imported cleanly without unused warning if needed later
#[allow(dead_code)]
fn _unused_marker(_: PWSTR) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_wide_appends_null_terminator() {
        let w = to_wide("AB");
        assert_eq!(w, vec![65u16, 66u16, 0u16]);
    }

    #[test]
    fn current_process_reports_alive() {
        let pid = std::process::id();
        assert!(process_is_alive(pid));
        assert!(!process_is_alive(u32::MAX - 3));
    }

    #[test]
    fn boot_tuning_preserves_existing_ini_and_skips_disabled_effects() {
        let tmp = std::env::temp_dir().join(format!("sp-fastboot-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let cfg = tmp.join("SilverPalace/Saved/Config/WindowsClient");
        let w64 = tmp.join("SilverPalace/Binaries/Win64");
        let ue4ss = w64.join("ue4ss");
        fs::create_dir_all(&cfg).unwrap();
        fs::create_dir_all(&ue4ss).unwrap();
        fs::write(
            cfg.join("Engine.ini"),
            "[/Script/Engine.RendererSettings]\r\nr.Streamline.DLSSG.Load=1\r\nr.D3D12.MaxFrameLatency=1\r\n",
        )
        .unwrap();
        fs::write(
            w64.join("ReShade.ini"),
            "[GENERAL]\r\nPresetPath=.\\DLSS5-XeFG-ReShade\\Presets\\Disabled.ini\r\nSkipLoadingDisabledEffects=0\r\nNoReloadOnInit=0\r\nPresetTransitionDuration=1000\r\n[RenoDX.DLSS5]\r\nNRToggleKey=35\r\n",
        )
        .unwrap();
        fs::write(
            ue4ss.join("UE4SS-settings.ini"),
            "[Threads]\r\nSigScannerNumThreads = 8\r\n",
        )
        .unwrap();

        let mut logs = Vec::new();
        apply_boot_tuning(&tmp, &mut |m| logs.push(m.to_string()));

        let eng = fs::read_to_string(cfg.join("Engine.ini")).unwrap();
        assert!(eng.contains("r.Streamline.DLSSG.Load=1"));
        assert!(eng.contains("r.D3D12.MaxFrameLatency=1"));
        assert!(eng.contains("r.ShaderPipelineCache.StartupMode=3"));
        assert!(eng.contains("r.ShaderPipelineCache.BatchTime=16.0"));
        assert!(eng.contains("s.AsyncLoadingThreadEnabled=1"));
        assert!(eng.contains("s.AsyncLoadingTimeLimit=15.0"));

        let rs = fs::read_to_string(w64.join("ReShade.ini")).unwrap();
        assert!(rs.contains("SkipLoadingDisabledEffects=1"));
        assert!(rs.contains("NoReloadOnInit=1"));
        assert!(rs.contains("PresetTransitionDuration=0"));
        assert!(rs.contains("NRToggleKey=35"));

        // Non-Disabled preset must keep NoReloadOnInit=0 so user's chosen preset loads automatically
        fs::write(
            w64.join("ReShade.ini"),
            "[GENERAL]\r\nPresetPath=.\\DLSS5-XeFG-ReShade\\Presets\\Bright Anime.ini\r\nSkipLoadingDisabledEffects=1\r\nNoReloadOnInit=1\r\n",
        )
        .unwrap();
        apply_boot_tuning(&tmp, &mut |_| {});
        let rs2 = fs::read_to_string(w64.join("ReShade.ini")).unwrap();
        assert!(rs2.contains("NoReloadOnInit=0"));
        assert!(rs2.contains("SkipLoadingDisabledEffects=1"));

        let u = fs::read_to_string(ue4ss.join("UE4SS-settings.ini")).unwrap();
        let expected_threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(8)
            .saturating_sub(2)
            .clamp(8, 24);
        assert!(u.contains(&format!("SigScannerNumThreads = {}", expected_threads)));

        // Respect .sp-no-fastboot marker
        fs::write(cfg.join("Engine.ini"), "[/Script/Engine.RendererSettings]\r\nr.Streamline.DLSSG.Load=1\r\n").unwrap();
        fs::write(tmp.join(".sp-no-fastboot"), "").unwrap();
        apply_boot_tuning(&tmp, &mut |_| {});
        let eng2 = fs::read_to_string(cfg.join("Engine.ini")).unwrap();
        assert!(!eng2.contains("s.AsyncLoadingThreadEnabled=1"));

        let _ = fs::remove_file(cfg.join("Engine.ini"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn gfx_persist_saves_and_restores_wiped_sections() {
        let tmp = std::env::temp_dir().join(format!("sp-gfx-persist-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let store = tmp.join("gfx_persist.json");
        let rs = tmp.join("ReShade.ini");
        let mfg = tmp.join("MFGAdaUnlock.ini");
        fs::write(
            &rs,
            "[GENERAL]\r\nPresetPath=Disabled.ini\r\n[RenoDX.DLSS5]\r\nNRPasses=2\r\nNRToggleKey=35\r\n[RenoDX.MFGUnlock]\r\nForceMultiplier=6\r\n",
        )
        .unwrap();
        fs::write(&mfg, "[Panel]\r\nWindow=1\r\n").unwrap();

        // First run saves sections
        persist_or_restore_gfx_configs_at(&tmp, &store, &mut |_| {});
        assert!(store.is_file());

        // Simulate game update wiping [RenoDX.DLSS5] & deleting MFGAdaUnlock.ini
        fs::write(&rs, "[GENERAL]\r\nPresetPath=Disabled.ini\r\n").unwrap();
        fs::remove_file(&mfg).unwrap();

        persist_or_restore_gfx_configs_at(&tmp, &store, &mut |_| {});
        let restored = fs::read_to_string(&rs).unwrap();
        assert!(restored.contains("NRPasses=2"));
        assert!(restored.contains("NRToggleKey=35"));
        assert!(restored.contains("ForceMultiplier=6"));
        assert_eq!(fs::read_to_string(&mfg).unwrap(), "[Panel]\r\nWindow=1\r\n");

        // Verify sanitize_launch_args strips shell metacharacters and non-flag tokens
        let args = crate::config::sanitize_launch_args("-dx11 -windowed foo &&evil; |bad -LOG");
        assert_eq!(args, vec!["-dx11", "-windowed", "-LOG"]);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn title_hysteresis_handles_gold_swirl_pulse() {
        // Measured live title screen frames (blue swirl vs gold swirl pulse)
        assert!(title_matches_enter(167.1, 75.0, 140.0, 24.1));
        assert!(title_matches_stay(167.1, 75.0, 140.0, 24.1));
        // Gold swirl dips (b1-r1) to 51-54; stay must remain true so FastLaunch keeps clicking
        assert!(!title_matches_enter(165.4, 111.6, 117.7, 48.0));
        assert!(title_matches_stay(165.4, 111.6, 117.7, 48.0));
        assert!(title_matches_stay(159.1, 107.8, 120.3, 46.8));
        // Loading black screen & warm 3D world must exit both enter and stay
        assert!(!title_matches_stay(10.0, 10.0, 12.0, 12.0));
        assert!(!title_matches_stay(120.0, 115.0, 95.0, 90.0));
    }

    #[test]
    fn launcher_match_ignores_unrelated_launcher_exe() {
        let expected = Path::new(r"D:\SilverPalaceLauncherGlobal\Launcher.exe");
        // Foreign Launcher.exe (e.g. from another app) or unreadable path must be rejected
        assert!(!launcher_image_matches(
            Some(r"C:\Users\hoang\AppData\Local\rustyfiles\Launcher.exe"),
            expected,
            "launcher.exe"
        ));
        assert!(!launcher_image_matches(None, expected, "launcher.exe"));
        assert!(!launcher_image_matches(
            Some(r"D:\SilverPalaceLauncherGlobal\Launcher.exe"),
            Path::new(""),
            "launcher.exe"
        ));
        // Exact path match (case-insensitive, slash-normalized, extended-length prefix) passes
        assert!(launcher_image_matches(
            Some(r"\\?\d:/silverpalacelauncherglobal/Launcher.exe"),
            expected,
            "launcher.exe"
        ));
        // Versioned SilverPalaceLauncherGlobal.exe under the same root passes
        assert!(launcher_image_matches(
            Some(r"D:\SilverPalaceLauncherGlobal\1.2.8.2345\SilverPalaceLauncherGlobal.exe"),
            expected,
            "silverpalacelauncherglobal.exe"
        ));
        // Unrelated directory even with specific name is rejected when expected_exe is known
        assert!(!launcher_image_matches(
            Some(r"C:\Other\SilverPalaceLauncherGlobal.exe"),
            expected,
            "silverpalacelauncherglobal.exe"
        ));
        // Prefix boundary: sibling directory must not match
        assert!(!launcher_image_matches(
            Some(r"D:\SilverPalaceLauncherGlobal2\SilverPalaceLauncherGlobal.exe"),
            expected,
            "silverpalacelauncherglobal.exe"
        ));
    }
}
