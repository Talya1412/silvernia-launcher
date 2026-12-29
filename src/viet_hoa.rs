use crate::config::app_data_dir;
use crate::detect::is_process_running;
use crate::patchers::sha256_file;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_symlink_or_reparse(p: &Path) -> bool {
    silvernia_core::mods::is_reparse_point(p)
}

/// Refuse to write into or through a junction/symlink anywhere along `p`'s
/// ancestor chain (inclusive): a planted reparse point must not redirect copies.
fn reject_reparse_chain(p: &Path) -> Result<(), String> {
    if silvernia_core::mods::has_reparse_ancestor_or_target(p) {
        return Err(format!("Refusing to access reparse point: {}", p.display()));
    }
    Ok(())
}

/// Copy a ViMod payload file refusing symlink/reparse sources and any
/// junctioned destination or destination ancestor.
fn safe_copy_vimod_file(src: &Path, dst: &Path) -> Result<(), String> {
    if is_symlink_or_reparse(src) {
        return Err(format!("Refusing to copy symlink/reparse source: {}", src.display()));
    }
    reject_reparse_chain(dst)?;
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::copy(src, dst).map_err(|e| e.to_string())?;
    Ok(())
}

/// Launch a Windows executable via `ShellExecuteExW` so binaries requiring UAC
/// elevation (e.g., `silverpalace-vi-tools.exe` or setup installers) trigger
/// the standard UAC prompt instead of failing with `ERROR_ELEVATION_REQUIRED`
/// (os error 740), and without inheriting stdout/stderr pipes.
pub fn shell_launch(exe: &Path, work_dir: Option<&Path>) -> Result<(), String> {
    // test hook: SLN_HELPER_RECORD=<file> records the launch as a JSON line instead
    // of shell-executing - harness copies must never start the real vi-tools app,
    // installer, or trigger a UAC prompt. Both sides run this same binary, so the
    // hook is symmetric.
    if let Some(log) = silvernia_core::testenv::var("SLN_HELPER_RECORD") {
        {
            fn jesc(t: &str) -> String {
                let mut out = String::with_capacity(t.len() + 2);
                for c in t.chars() {
                    match c {
                        '"' => out.push('"'),
                        '\\' => out.push_str("\\\\"),
                        c if (c as u32) < 0x20 => out.push(' '),
                        c => out.push(c),
                    }
                }
                out
            }
            let cwd = work_dir.map(|d| format!("\"{}\"", jesc(&d.to_string_lossy()))).unwrap_or_else(|| "null".to_string());
            let line = format!("{{\"op\":\"shell_launch\",\"exe\":\"{}\",\"cwd\":{}}}\n", jesc(&exe.to_string_lossy()), cwd);
            use std::io::Write as _;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
                let _ = f.write_all(line.as_bytes());
            }
            return Ok(());
        }
    }
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = to_wide("open");
    let file = to_wide(&exe.to_string_lossy());
    let dir_w = work_dir.map(|d| to_wide(&d.to_string_lossy()));
    let dir_ptr = dir_w
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or(PCWSTR::null());

    unsafe {
        let com_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI,
            hwnd: HWND::default(),
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR::null(),
            lpDirectory: dir_ptr,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let res = ShellExecuteExW(&mut sei);
        if com_init.is_ok() {
            CoUninitialize();
        }
        res.map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                "UAC elevation was cancelled by user.".to_string()
            } else {
                format!("Failed to launch {}: {}", exe.display(), e)
            }
        })
    }
}

/// Launch a Windows executable hidden via `ShellExecuteExW` with parameters
/// and wait for completion (used for headless elevated CLI builds such as
/// `silverpalace-vi-tools.exe --build-mod ...`).
pub fn shell_launch_wait_hidden(
    exe: &Path,
    params: &str,
    work_dir: Option<&Path>,
    timeout_ms: u32,
) -> Result<u32, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, HWND, WAIT_OBJECT_0};
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb = to_wide("open");
    let file = to_wide(&exe.to_string_lossy());
    let params_w = to_wide(params);
    let dir_w = work_dir.map(|d| to_wide(&d.to_string_lossy()));
    let dir_ptr = dir_w
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or(PCWSTR::null());

    unsafe {
        let com_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOCLOSEPROCESS,
            hwnd: HWND::default(),
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params_w.as_ptr()),
            lpDirectory: dir_ptr,
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let res = ShellExecuteExW(&mut sei);
        if com_init.is_ok() {
            CoUninitialize();
        }
        res.map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                "Đã hủy cấp quyền UAC.".to_string()
            } else {
                format!("Không thể chạy {}: {}", exe.display(), e)
            }
        })?;

        let hproc = sei.hProcess;
        if hproc.is_invalid() || hproc.0.is_null() {
            return Ok(0);
        }
        let wait = WaitForSingleObject(hproc, timeout_ms);
        let mut exit_code: u32 = 0;
        let _ = GetExitCodeProcess(hproc, &mut exit_code);
        let _ = CloseHandle(hproc);
        if wait != WAIT_OBJECT_0 {
            return Err("Quá thời gian đóng gói gói Việt hóa (timeout 60s).".into());
        }
        Ok(exit_code)
    }
}

pub const VI_TOOLS_MANIFEST_URL: &str = "https://assets.silverpalacetools.com/vi-tools/manifest.json";
pub const VIMOD_PAK_NAME: &str = "pakchunk99999-ViMod-WindowsClient_99_P.pak";
pub const VIMOD_DLL_NAME: &str = "xinput1_4.dll";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ViModConfig {
    #[serde(rename = "hasViTools")]
    pub has_vitools: bool,
    #[serde(rename = "installedInGame")]
    pub installed_in_game: bool,
    #[serde(rename = "viVersion")]
    pub vi_version: String,
    #[serde(rename = "uidHide")]
    pub uid_hide: bool,
    #[serde(rename = "uidReplace")]
    pub uid_replace: bool,
    #[serde(rename = "uidText")]
    pub uid_text: String,
    #[serde(rename = "fontKind")]
    pub font_kind: String,
    #[serde(rename = "fontId")]
    pub font_id: String,
    #[serde(rename = "fontPath")]
    pub font_path: String,
    #[serde(rename = "fontSizePct")]
    pub font_size_pct: u32,
}


/// Harness-isolatable %LOCALAPPDATA%: in testing/debug builds the
/// SLN_TEST_LOCALAPPDATA (or LOCALAPPDATA) override wins so the write harness
/// can sandbox SilverPalaceViTools state; release builds always use the real
/// known folder (dirs ignores the env var on Windows).
fn vi_data_local_dir() -> Option<std::path::PathBuf> {
    #[cfg(debug_assertions)]
    {
        if let Some(v) = silvernia_core::testenv::var("SLN_TEST_LOCALAPPDATA") {
            if !v.is_empty() {
                return Some(std::path::PathBuf::from(v));
            }
        }
        if let Ok(v) = std::env::var("LOCALAPPDATA") {
            if !v.is_empty() {
                return Some(std::path::PathBuf::from(v));
            }
        }
    }
    dirs::data_local_dir()
}

fn vitools_config_path() -> Option<PathBuf> {
    Some(vi_data_local_dir()?.join("SilverPalaceViTools").join("config.json"))
}

pub fn read_vi_config(game_dir: Option<&Path>) -> ViModConfig {
    let installed_in_game = game_dir
        .map(|g| {
            let w64 = g.join("SilverPalace").join("Binaries").join("Win64");
            w64.join(VIMOD_PAK_NAME).is_file() && w64.join(VIMOD_DLL_NAME).is_file()
        })
        .unwrap_or(false);

    let mut out = ViModConfig {
        has_vitools: find_vitools_exe().is_some(),
        installed_in_game,
        vi_version: String::new(),
        uid_hide: true,
        uid_replace: false,
        uid_text: String::new(),
        font_kind: "stock".into(),
        font_id: "be-vietnam-pro".into(),
        font_path: String::new(),
        font_size_pct: 100,
    };

    if let Some(cfg_p) = vitools_config_path() {
        if let Ok(raw) = fs::read_to_string(&cfg_p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(b) = v.get("uid_in_game").and_then(|x| x.as_bool()) {
                    out.uid_hide = b;
                }
                if let Some(b) = v.get("uid_replace").and_then(|x| x.as_bool()) {
                    out.uid_replace = b;
                }
                if let Some(s) = v.get("uid_text").and_then(|x| x.as_str()) {
                    out.uid_text = s.to_string();
                }
                if let Some(ver) = v
                    .get("update")
                    .and_then(|u| u.get("translation_version"))
                    .and_then(|x| x.as_str())
                {
                    out.vi_version = ver.to_string();
                }
                if let Some(gf) = v.get("game_font") {
                    if let Some(def) = gf.get("default") {
                        if let Some(k) = def.get("kind").and_then(|x| x.as_str()) {
                            out.font_kind = k.to_string();
                        }
                        if let Some(id) = def.get("id").and_then(|x| x.as_str()) {
                            if !id.is_empty() {
                                out.font_id = id.to_string();
                            }
                        }
                        if let Some(p) = def.get("path").and_then(|x| x.as_str()) {
                            out.font_path = p.to_string();
                        }
                    }
                    if let Some(sz) = gf.get("size_pct").and_then(|x| x.as_u64()) {
                        out.font_size_pct = (sz as u32).clamp(80, 130);
                    }
                }
            }
        }
    }
    out
}

/// Strict read of the ViTools config: missing file yields an empty object,
/// but an existing file that cannot be read or parsed is an error — it is
/// never silently replaced, which would destroy user settings and secrets.
pub fn read_vitools_config_strict(cfg_p: &Path) -> Result<serde_json::Value, String> {
    reject_reparse_chain(cfg_p)?;
    match fs::read_to_string(cfg_p) {
        Ok(s) => serde_json::from_str(&s)
            .map_err(|_| "Tệp cấu hình SilverPalaceViTools/config.json không hợp lệ — không ghi đè.".to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::json!({})),
        Err(e) => Err(format!("Không đọc được cấu hình SilverPalaceViTools: {e}")),
    }
}

/// Merge a new font choice into the existing game_font object: unknown keys
/// are kept, a custom serif that differs from the previous default is kept,
/// weight is kept (or defaults to 0), default/size_pct are updated.
pub fn merge_game_font(
    existing: Option<&serde_json::Value>,
    font_choice: &serde_json::Value,
    size_pct: u32,
) -> Result<serde_json::Value, String> {
    let mut gf_val = existing.cloned().unwrap_or_else(|| serde_json::json!({}));
    if !gf_val.is_object() {
        return Err("Mục game_font trong cấu hình không hợp lệ — không ghi đè.".into());
    }
    let old_default = gf_val.get("default").cloned();
    let gf = gf_val.as_object_mut().unwrap();
    let serif_matches_old_default = match (gf.get("serif"), &old_default) {
        (None, _) => true,
        (Some(serif), Some(old)) => serif == old,
        (Some(_), None) => false,
    };
    if serif_matches_old_default {
        gf.insert("serif".into(), font_choice.clone());
    }
    gf.insert("default".into(), font_choice.clone());
    gf.insert("size_pct".into(), serde_json::json!(size_pct));
    gf.entry("weight".to_string()).or_insert(serde_json::json!(0));
    Ok(gf_val)
}

#[cfg(test)]
mod vi_config_tests {
    use super::*;

    fn stock() -> serde_json::Value {
        serde_json::json!({ "kind": "stock" })
    }

    #[test]
    fn strict_read_refuses_malformed_but_allows_missing() {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_nanos()).unwrap_or(0);
        let d = std::env::temp_dir().join(format!("sln-vh-{}-{}", std::process::id(), nanos));
        fs::create_dir_all(&d).unwrap();
        let p = d.join("config.json");
        // missing -> empty object
        assert_eq!(read_vitools_config_strict(&p).unwrap(), serde_json::json!({}));
        // malformed -> error, never empty fallback
        fs::write(&p, "{not json").unwrap();
        assert!(read_vitools_config_strict(&p).is_err());
        // valid non-object -> parses but is not an object; apply rejects later.
        // here we only require that valid JSON is returned as parsed
        fs::write(&p, "{\"a\":1}").unwrap();
        assert_eq!(read_vitools_config_strict(&p).unwrap(), serde_json::json!({"a": 1}));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn merge_font_fresh_sets_all() {
        let choice = serde_json::json!({ "kind": "bundled", "id": "be-vietnam-pro" });
        let out = merge_game_font(None, &choice, 110).unwrap();
        assert_eq!(out.get("default").unwrap(), &choice);
        assert_eq!(out.get("serif").unwrap(), &choice);
        assert_eq!(out.get("size_pct").unwrap(), &serde_json::json!(110));
        assert_eq!(out.get("weight").unwrap(), &serde_json::json!(0));
    }

    #[test]
    fn merge_font_preserves_unknown_and_weight() {
        let existing = serde_json::json!({
            "default": { "kind": "stock" },
            "serif": { "kind": "stock" },
            "weight": 2,
            "custom_key": { "nested": true }
        });
        let out = merge_game_font(Some(&existing), &stock(), 100).unwrap();
        assert_eq!(out.get("weight").unwrap(), &serde_json::json!(2));
        assert_eq!(out.pointer("/custom_key/nested").unwrap(), &serde_json::json!(true));
    }

    #[test]
    fn merge_font_custom_serif_survives() {
        let custom_serif = serde_json::json!({ "kind": "file", "path": "C:/fonts/serif.ttf" });
        let existing = serde_json::json!({
            "default": { "kind": "stock" },
            "serif": custom_serif
        });
        let out = merge_game_font(Some(&existing), &stock(), 100).unwrap();
        // serif differs from the old default -> kept
        assert_eq!(out.get("serif").unwrap(), &custom_serif);
        // but if serif equals the old default it follows the new default
        let existing2 = serde_json::json!({
            "default": { "kind": "stock" },
            "serif": { "kind": "stock" }
        });
        let newchoice = serde_json::json!({ "kind": "bundled", "id": "x" });
        let out2 = merge_game_font(Some(&existing2), &newchoice, 100).unwrap();
        assert_eq!(out2.get("serif").unwrap(), &newchoice);
    }

    #[test]
    fn merge_font_non_object_rejected() {
        let existing = serde_json::json!([1, 2]);
        assert!(merge_game_font(Some(&existing), &stock(), 100).is_err());
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_vi_config(
    game_dir: &Path,
    uid_hide: bool,
    uid_replace: bool,
    uid_text: &str,
    font_kind: &str,
    font_id: &str,
    font_path: &str,
    font_size_pct: u32,
) -> Result<String, String> {
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Hãy đóng game Silver Palace trước khi cập nhật Font / Ẩn UID.".into());
    }
    let cfg_p = vitools_config_path().ok_or("Không xác định được thư mục AppData\\Local.")?;
    if let Some(parent) = cfg_p.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut root = read_vitools_config_strict(&cfg_p)?;
    let Some(obj) = root.as_object_mut() else {
        return Err("Tệp cấu hình SilverPalaceViTools/config.json không hợp lệ.".into());
    };

    let clean_uid_text = uid_text.trim();
    let eff_uid_hide = uid_hide || uid_replace;
    let eff_footer = if uid_replace && !clean_uid_text.is_empty() {
        clean_uid_text
    } else {
        ""
    };
    let eff_size = font_size_pct.clamp(80, 130);
    let font_choice = match font_kind {
        "bundled" => serde_json::json!({ "kind": "bundled", "id": if font_id.is_empty() { "be-vietnam-pro" } else { font_id } }),
        "file" if !font_path.trim().is_empty() => serde_json::json!({ "kind": "file", "path": font_path.trim() }),
        _ => serde_json::json!({ "kind": "stock" }),
    };
    let gf_val = merge_game_font(obj.get("game_font"), &font_choice, eff_size)?;

    obj.insert("game_dir".into(), serde_json::json!(game_dir.to_string_lossy()));
    obj.insert("uid_in_game".into(), serde_json::json!(eff_uid_hide));
    obj.insert("uid_replace".into(), serde_json::json!(uid_replace));
    obj.insert("uid_text".into(), serde_json::json!(clean_uid_text));
    obj.insert("game_font".into(), gf_val.clone());
    // NOTE: the *_installed markers are only written after the build and copy
    // succeed — a failed run must leave the previous markers untouched.

    let serialized = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    crate::config::safe_write_file(&cfg_p, serialized.as_bytes())?;

    let Some(vt_exe) = find_vitools_exe() else {
        return Err("Đã lưu cấu hình nhưng chưa cài gói dữ liệu SilverPalaceTools. Hãy bấm «Tải bộ cài mới» trước để tạo gói ViMod.".into());
    };

    // Build exact headless CLI flags for silverpalace-vi-tools.exe --build-mod
    let mut parts: Vec<String> = vec!["--build-mod".into()];
    if font_kind == "bundled" || (font_kind == "file" && !font_path.trim().is_empty()) {
        parts.push("--with-game-fonts".into());
    }
    if uid_replace && !clean_uid_text.is_empty() {
        let safe = clean_uid_text.replace('"', "");
        parts.push(format!("--hide-uid-footer=\"{}\"", safe));
    } else if uid_hide {
        parts.push("--hide-uid-footer".into());
    }
    let param_str = parts.join(" ");

    let code = shell_launch_wait_hidden(&vt_exe, &param_str, vt_exe.parent(), 60_000)?;
    if code != 0 {
        return Err(format!("Đóng gói ViMod thất bại (mã thoát {}).", code));
    }

    let Some(built_dir) = vitools_mod_build_win64() else {
        return Err("Không tìm thấy gói pakchunk99999-ViMod sau khi dựng lại.".into());
    };
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    reject_reparse_chain(&win64)?;
    fs::create_dir_all(&win64).map_err(|e| e.to_string())?;
    for dst in [win64.join(VIMOD_PAK_NAME), win64.join(VIMOD_DLL_NAME)] {
        if let Ok(md) = fs::symlink_metadata(&dst) {
            if md.file_type().is_symlink() || crate::config::is_reparse_point_cfg(&dst) {
                return Err(format!("Refusing to overwrite symlink: {}", dst.display()));
            }
        }
    }
    safe_copy_vimod_file(&built_dir.join(VIMOD_PAK_NAME), &win64.join(VIMOD_PAK_NAME))
        .map_err(|e| format!("Không chép được ViMod PAK vào game: {}", e))?;
    safe_copy_vimod_file(&built_dir.join(VIMOD_DLL_NAME), &win64.join(VIMOD_DLL_NAME))
        .map_err(|e| format!("Không chép được xinput1_4.dll vào game: {}", e))?;

    let stash = manager_vimod_stash_dir();
    if reject_reparse_chain(&stash).is_ok() {
        let _ = fs::create_dir_all(&stash);
        let _ = safe_copy_vimod_file(&built_dir.join(VIMOD_PAK_NAME), &stash.join(VIMOD_PAK_NAME));
        let _ = safe_copy_vimod_file(&built_dir.join(VIMOD_DLL_NAME), &stash.join(VIMOD_DLL_NAME));
    }

    // Build + copy succeeded — now it is safe to record the installed markers.
    // Before this point any failure left the previous markers untouched.
    if cfg_p.is_file() {
        let mut cur = read_vitools_config_strict(&cfg_p)?;
        let o = cur.as_object_mut().ok_or("Cấu hình ViTools không hợp lệ")?;
        o.insert("uid_hide_installed".into(), serde_json::json!(eff_uid_hide));
        o.insert("uid_footer_installed".into(), serde_json::json!(eff_footer));
        o.insert("game_font_installed".into(), gf_val.clone());
        let out = serde_json::to_string_pretty(&cur).map_err(|e| e.to_string())?;
        crate::config::safe_write_file(&cfg_p, out.as_bytes())?;
    }

    let uid_desc = if uid_replace && !clean_uid_text.is_empty() {
        format!("Đổi UID → «{}»", clean_uid_text)
    } else if uid_hide {
        "Ẩn UID".into()
    } else {
        "Hiện UID gốc".into()
    };
    let font_desc = match font_kind {
        "bundled" => format!("Font {} ({}%)", font_id, eff_size),
        "file" => format!("Font tùy chọn ({}%)", eff_size),
        _ => format!("Font gốc ({}%)", eff_size),
    };
    Ok(format!("Đã dựng lại & áp dụng ViMod ({} · {}).", uid_desc, font_desc))
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ViModStatus {
    pub installed_in_game: bool,
    pub pak_sha256_short: String,
    pub local_version: String,
    pub local_strings: u64,
    pub has_cached_build: bool,
    pub has_vitools_app: bool,
    pub vitools_exe: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteManifest {
    pub app: ViRemoteApp,
    pub translation: ViRemoteTranslation,
    pub installer: ViRemoteInstaller,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteApp {
    pub version: String,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteTranslation {
    pub version: String,
    pub game_version: String,
    pub string_count: u64,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteInstaller {
    pub name: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
}

pub fn find_vitools_exe() -> Option<PathBuf> {
    let p = vi_data_local_dir()?
        .join("Programs")
        .join("SilverPalaceTools Viet Hoa")
        .join("silverpalace-vi-tools.exe");
    if p.is_file() { Some(p) } else { None }
}

fn vitools_mod_build_win64() -> Option<PathBuf> {
    let p = vi_data_local_dir()?
        .join("SilverPalaceViTools")
        .join("mod_build")
        .join("SilverPalace")
        .join("Binaries")
        .join("Win64");
    if p.join(VIMOD_PAK_NAME).is_file() && p.join(VIMOD_DLL_NAME).is_file() {
        Some(p)
    } else {
        None
    }
}

fn manager_vimod_stash_dir() -> PathBuf {
    app_data_dir().join("vimod_stash")
}

fn cached_vimod_source_dir() -> Option<PathBuf> {
    if let Some(p) = vitools_mod_build_win64() {
        return Some(p);
    }
    let stash = manager_vimod_stash_dir();
    if stash.join(VIMOD_PAK_NAME).is_file() && stash.join(VIMOD_DLL_NAME).is_file() {
        return Some(stash);
    }
    None
}

pub fn detect_vimod_status(game_dir: &Path) -> ViModStatus {
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    let pak = win64.join(VIMOD_PAK_NAME);
    let dll = win64.join(VIMOD_DLL_NAME);
    let installed_in_game = pak.is_file() && dll.is_file();

    let pak_sha256_short = if installed_in_game {
        sha256_file(&pak)
            .map(|h| h[..12.min(h.len())].to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };

    let mut local_version = String::new();
    let mut local_strings = 0u64;
    if let Some(local) = vi_data_local_dir() {
        let cfg_p = local.join("SilverPalaceViTools").join("config.json");
        if let Ok(raw) = fs::read_to_string(cfg_p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(ver) = v
                    .get("update")
                    .and_then(|u| u.get("translation_version"))
                    .and_then(|s| s.as_str())
                {
                    local_version = ver.to_string();
                }
            }
        }
        let man_p = local
            .join("SilverPalaceViTools")
            .join("mod_build")
            .join("mod_manifest.json");
        if let Ok(raw) = fs::read_to_string(man_p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(n) = v.get("total_strings").and_then(|x| x.as_u64()) {
                    local_strings = n;
                }
            }
        }
    }

    let exe = find_vitools_exe();
    ViModStatus {
        installed_in_game,
        pak_sha256_short,
        local_version,
        local_strings,
        has_cached_build: cached_vimod_source_dir().is_some(),
        has_vitools_app: exe.is_some(),
        vitools_exe: exe.map(|p| p.to_string_lossy().to_string()),
    }
}

pub fn fetch_remote_manifest() -> Result<ViRemoteManifest, String> {
    let agent = ureq::Agent::new_with_defaults();
    let mut resp = agent
        .get(VI_TOOLS_MANIFEST_URL)
        .header("User-Agent", "SilverniaLauncher/1.7.6")
        .call()
        .map_err(|e| format!("Failed to reach silverpalacetools.com: {}", e))?;
    resp.body_mut()
        .read_json::<ViRemoteManifest>()
        .map_err(|e| format!("Invalid manifest JSON: {}", e))
}

pub fn enable_or_install_vimod(game_dir: &Path) -> Result<String, String> {
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Silver Palace is currently running. Please close the game first.".into());
    }
    let Some(src_dir) = cached_vimod_source_dir() else {
        return download_and_run_vitools_setup();
    };
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    reject_reparse_chain(&win64)?;
    fs::create_dir_all(&win64).map_err(|e| e.to_string())?;
    safe_copy_vimod_file(&src_dir.join(VIMOD_PAK_NAME), &win64.join(VIMOD_PAK_NAME))
        .map_err(|e| format!("Failed copying ViMod PAK: {}", e))?;
    safe_copy_vimod_file(&src_dir.join(VIMOD_DLL_NAME), &win64.join(VIMOD_DLL_NAME))
        .map_err(|e| format!("Failed copying ViMod loader DLL: {}", e))?;
    Ok("Vietnamese translation (ViMod) enabled in game.".into())
}

pub fn disable_vimod(game_dir: &Path) -> Result<String, String> {
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Silver Palace is currently running. Please close the game first.".into());
    }
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    reject_reparse_chain(&win64)?;
    let pak = win64.join(VIMOD_PAK_NAME);
    let dll = win64.join(VIMOD_DLL_NAME);
    let stash = manager_vimod_stash_dir();
    reject_reparse_chain(&stash)?;
    fs::create_dir_all(&stash).map_err(|e| e.to_string())?;

    if pak.is_file() {
        let _ = safe_copy_vimod_file(&pak, &stash.join(VIMOD_PAK_NAME));
        fs::remove_file(&pak).map_err(|e| e.to_string())?;
    }
    if dll.is_file() {
        let _ = safe_copy_vimod_file(&dll, &stash.join(VIMOD_DLL_NAME));
        fs::remove_file(&dll).map_err(|e| e.to_string())?;
    }
    let log = win64.join("vimod_loader.log");
    if log.is_file() {
        let _ = fs::remove_file(log);
    }
    Ok("Vietnamese translation disabled (cached locally for instant re-enable).".into())
}

pub fn launch_vitools_app() -> Result<String, String> {
    let Some(exe) = find_vitools_exe() else {
        return Err("SilverPalaceTools Viet Hoa is not installed yet.".into());
    };
    shell_launch(&exe, exe.parent())
        .map_err(|e| format!("Failed to launch SilverPalaceTools: {}", e))?;
    Ok("Launched SilverPalaceTools Viet Hoa.".into())
}

pub fn download_and_run_vitools_setup() -> Result<String, String> {
    let manifest = fetch_remote_manifest()?;
    let cache = app_data_dir().join("cache");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let dst = cache.join(&manifest.installer.name);

    let need_dl = !dst.is_file()
        || sha256_file(&dst)
            .map(|h| !h.eq_ignore_ascii_case(&manifest.installer.sha256))
            .unwrap_or(true);

    if need_dl {
        let tmp = dst.with_extension("part");
        let agent = ureq::Agent::new_with_defaults();
        let resp = agent
            .get(&manifest.installer.url)
            .header("User-Agent", "SilverniaLauncher/1.7.6")
            .call()
            .map_err(|e| format!("Download failed: {}", e))?;
        let mut reader = resp.into_body().into_reader();
        let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
        let mut hasher = sha2::Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            hasher.update(&buf[..n]);
        }
        drop(out);
        let got_bytes = hasher.finalize();
        let mut got = String::with_capacity(64);
        for b in got_bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut got, "{:02x}", b);
        }
        if !got.eq_ignore_ascii_case(&manifest.installer.sha256) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("SHA-256 mismatch for {}", manifest.installer.name));
        }
        fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    }

    shell_launch(&dst, dst.parent())
        .map_err(|e| format!("Failed to launch setup: {}", e))?;
    Ok(format!(
        "Launched {} (v{}, verified SHA-256).",
        manifest.installer.name, manifest.app.version
    ))
}


#[cfg(test)]
mod tests {
    use super::*;

    fn tdir(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CTR: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "silvernia-vh-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            CTR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn detect_vimod_status_tracks_installed_files_and_sha256_prefix() {
        let dir = tdir("vimod");
        let st = detect_vimod_status(&dir);
        assert!(!st.installed_in_game);
        assert!(st.pak_sha256_short.is_empty());

        let win64 = dir.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();
        std::fs::write(win64.join(VIMOD_PAK_NAME), b"vimod-pak-bytes").unwrap();
        let st = detect_vimod_status(&dir);
        assert!(!st.installed_in_game, "dll missing -> not installed");
        assert!(st.pak_sha256_short.is_empty());

        std::fs::write(win64.join(VIMOD_DLL_NAME), b"dll-bytes").unwrap();
        let st = detect_vimod_status(&dir);
        assert!(st.installed_in_game);
        assert_eq!(st.pak_sha256_short.len(), 12);
        let full = sha256_file(&win64.join(VIMOD_PAK_NAME)).unwrap();
        assert_eq!(st.pak_sha256_short, full[..12]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_vi_config_detects_installed_in_game_and_clamps_font_size() {
        assert!(!read_vi_config(None).installed_in_game);

        let dir = tdir("vicfg");
        let c0 = read_vi_config(Some(&dir));
        assert!(!c0.installed_in_game);
        assert!((80..=130).contains(&c0.font_size_pct));
        assert!(!c0.font_kind.is_empty());
        assert!(!c0.font_id.is_empty());

        let win64 = dir.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();
        std::fs::write(win64.join(VIMOD_PAK_NAME), b"x").unwrap();
        std::fs::write(win64.join(VIMOD_DLL_NAME), b"x").unwrap();
        assert!(read_vi_config(Some(&dir)).installed_in_game);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
