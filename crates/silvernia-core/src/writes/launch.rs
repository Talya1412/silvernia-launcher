//! `MS.launch` / `MS.fastLaunch` — verbatim port of the Electron orchestration.
//!
//! Scope notes (see P1P2_STATE.md): the deep pre-launch mod-check (`dS`/`tS`/`iS`)
//! gates are ported through their entry conditions; for a game without the
//! mod-loader/hot-reload markers — the state harness fixtures exercise — they are
//! inert no-ops, matching what Electron's `dS`/`tS` produce for such games
//! (empty result, no writes). The open-gate internals (settings rewrite +
//! signature repair in `launch`) are follow-up work; the gate evaluation itself
//! is verbatim, so a dlss5-installed game currently skips that block where
//! Electron would run it (documented deviation).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::gfx::dlss5::P;

#[path = "launch_guard.rs"]
mod guard;

pub type PR<T> = Result<T, P>;

pub const GAME_RUNNING: (&str, &str) = ("游戏已经在运行。", "Game đang chạy rồi.");
pub const NO_LAUNCHER: (&str, &str) = (
    "未找到匹配的官方启动器，请在首页点击「选择启动器」，选择官方启动器目录里的 Launcher.exe。",
    "Hãy chọn Launcher.exe chính thức của bản game này ở trang Chơi.",
);
pub const GAME_SWITCHED: (&str, &str) = ("游戏已切换，请重新启动。", "Lựa chọn game đã thay đổi. Hãy thử lại.");

/// `Wt` — TapTap detection from the game root path / identity platform.
pub struct TapTap {
    pub app_id: String,
    pub url: String,
    pub client_exe: Option<PathBuf>,
}

pub fn wt(root: &str, platform: &str) -> Option<TapTap> {
    // /^(.+?[\\/]TapTap)[\\/]PC Games[\\/](\d+)(?:[\\/]|$)/i — manual scan:
    // find "…/TapTap/PC Games/<digits>(/|$)" case-insensitively.
    let lower = root.to_lowercase();
    let mut caps: Option<(String, String)> = None;
    for (idx, _) in lower.match_indices("pc games") {
        let before = &root[..idx];
        let btrim = before.trim_end_matches(['\\', '/']);
        if btrim.to_lowercase().ends_with("taptap") {
            let after = &root[idx + "pc games".len()..];
            let a = after.trim_start_matches(['\\', '/']);
            let digits: String = a.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                let rest = &a[digits.len()..];
                if rest.is_empty() || rest.starts_with('\\') || rest.starts_with('/') {
                    caps = Some((btrim.to_string(), digits));
                    break;
                }
            }
        }
    }
    if !(platform.eq_ignore_ascii_case("taptap") || caps.is_some()) {
        return None;
    }
    let (prefix, digits) = match caps {
        Some((p, d)) => (Some(p), d),
        None => (None, "754910".to_string()),
    };
    let app_id = digits;
    Some(TapTap {
        url: format!(
            "taptap://taptap.com/app?app_id={}&auto_launch=true&ch_src=desktop---&game_type=pc&platform=pc",
            app_id
        ),
        client_exe: prefix.map(|p| PathBuf::from(p).join("TapTap.exe")),
        app_id,
    })
}

/// The pieces the dispatch supplies — mirrors the deps MS pulls from context.
pub struct LaunchCtx<'a> {
    pub game_root: String,
    /// identity platform ("taptap" triggers the Wt path)
    pub platform: String,
    pub bin_dir: PathBuf,
    /// the already-validated launcher exe (memo/launcher resolution upstream)
    pub launcher_exe: Option<String>,
    pub frame_source: String,
    pub resources_dir: Option<PathBuf>,
    pub host: &'a dyn crate::host::Host,
    /// UI lang for the is() merge (Electron `this.lang`)
    pub lang: String,
    /// active-tier profile for the is() merge (Electron `this.profile`)
    pub profile: super::gfx::settings::Profile,
    /// memo signatureRestored flag (Electron `config.memo(root).signatureRestored`)
    pub signature_restored: bool,
    /// `ed` launch args — `{token, action}` for the mod-repair confirmation flow
    /// (Electron `ed.optional().parse(r)`), None for a plain launch.
    pub mw: Option<&'a Value>,
    /// userData root — modStorage (silver-mod-paths) lives under it
    pub user_data: std::path::PathBuf,
    /// injected game-running probe (`RealRunning` in production, `FakeRunning` in tests)
    pub game_running: &'a dyn crate::mods::GameRunning,
    /// verbatim `applyReShadeSignature(false)` closure wired by the dispatch around
    /// the real InstallCtx — internally emits progress/log events exactly like
    /// Electron and never throws (the outer `.catch` in Electron is a safety net).
    pub signfix_apply: Option<&'a dyn Fn()>,
}

#[derive(Debug)]
pub struct LaunchOutcome {
    pub result: Value,
    /// ordered (zh, vi) log lines — the dispatch emits them through filter_events.
    pub logs: Vec<(String, String)>,
}

/// Electron emits log events eagerly, so a launch that fails after logging
/// still shows those lines (the apply-restart flow relies on it: the mod-loader
/// check failure line appears before the summary). Rust batch-collects logs,
/// so a failing launch must carry the lines collected up to the failure.
#[derive(Debug)]
pub struct LaunchError {
    pub err: P,
    pub logs: Vec<(String, String)>,
}

impl LaunchError {
    fn bare(err: P) -> Self {
        LaunchError { err, logs: Vec::new() }
    }
}

impl From<P> for LaunchError {
    fn from(err: P) -> Self {
        LaunchError::bare(err)
    }
}

fn perr(code: &'static str, texts: (&str, &str)) -> P {
    P::new(code, texts.0, texts.1)
}

/// The verbatim powershell Start-Process shim (`DB`) pieces:
/// exe, args (with the utf16le-base64 EncodedCommand), env additions.
pub fn db_shim_parts(target_exe: &str) -> (String, Vec<String>, Vec<(String, String)>) {
    let script = [
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; [Console]::OutputEncoding = [Text.Encoding]::UTF8",
        "try { Start-Process -FilePath $env:SP_START_EXE -WorkingDirectory $env:SP_START_DIR; exit 0 }",
        "catch { $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }; [Console]::Out.Write([string]$e.HResult + \" \" + $e.Message); if ($e.NativeErrorCode -eq 1223) { exit 3 } else { exit 2 } }",
    ]
    .join("\n");
    let utf16le: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    use base64::Engine as _;
    let enc = base64::engine::general_purpose::STANDARD.encode(utf16le);
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let ps = format!("{}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe", windir);
    let dir = Path::new(target_exe)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    (
        ps,
        vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-EncodedCommand".into(),
            enc,
        ],
        vec![
            ("SP_START_EXE".to_string(), target_exe.to_string()),
            ("SP_START_DIR".to_string(), dir),
        ],
    )
}

/// `iI` — enumerate library mod items: folders with direct pak-file sets are
/// items in the root scope; folders without direct files contribute one level of
/// subfolders. File sets come from `We` (pak/ucas/utoc only) filtered by `vi`.
fn ii_enumerate(library: &Path) -> Vec<(String, String, Vec<std::path::PathBuf>)> {
    let mut out = Vec::new();
    let exts = ["pak", "ucas", "utoc"];
    let collect = |dir: &Path| -> Vec<std::path::PathBuf> {
        let mut v = vec![];
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_file() {
                    if let Some(x) = p.extension().and_then(|x| x.to_str()) {
                        if exts.contains(&x.to_lowercase().as_str()) {
                            v.push(p);
                        }
                    }
                }
            }
        }
        v.sort();
        v
    };
    // `vi` — valid set: 1-3 files, unique extensions, includes .pak, one stem.
    let vi = |files: &[std::path::PathBuf]| -> bool {
        if files.is_empty() || files.len() > 3 {
            return false;
        }
        let exts: Vec<String> = files.iter().map(|f| f.extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase()).collect();
        if !exts.contains(&"pak".to_string()) {
            return false;
        }
        let mut uniq = exts.clone();
        uniq.sort();
        uniq.dedup();
        if uniq.len() != exts.len() {
            return false;
        }
        let stems: std::collections::HashSet<String> = files
            .iter()
            .map(|f| format!("{}/{}", f.parent().unwrap_or(Path::new("")).to_string_lossy(), f.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_lowercase()))
            .collect();
        stems.len() == 1
    };
    let Ok(rd) = std::fs::read_dir(library) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let direct = collect(&p);
        if vi(&direct) {
            out.push((String::new(), name, direct));
        } else if direct.is_empty() {
            if let Ok(rd2) = std::fs::read_dir(&p) {
                for e2 in rd2.flatten() {
                    let p2 = e2.path();
                    if p2.is_dir() {
                        let sub = collect(&p2);
                        if vi(&sub) {
                            out.push((name.clone(), e2.file_name().to_string_lossy().to_string(), sub));
                        }
                    }
                }
            }
        }
    }
    out
}


/// `w.stat` dev/ino pair on win32 — volume serial + file index, matching the
/// node/libuv semantics Electron compares for hardlink identity.
#[cfg(target_os = "windows")]
fn dev_ino(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS};
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let h = CreateFileW(
            windows::core::PCWSTR(wide.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        ).ok()?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        let ok = GetFileInformationByHandle(h, &mut info).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return None;
        }
        let index = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
        Some((info.dwVolumeSerialNumber as u64, index))
    }
}

#[cfg(not(target_os = "windows"))]
fn dev_ino(_path: &Path) -> Option<(u64, u64)> {
    None
}

/// `tA` — sha256 hex of file contents, None when missing/not a file.
fn ta_hash(path: &Path) -> Option<String> {
    crate::mods::ti::sha256_file(path)
}

/// `lA` — walk the path components and refuse reparse points (Electron throws
/// invalid-path on symlinked mods paths). Validation only; returns nothing.
fn la_validate(path: &Path) -> Result<(), String> {
    let mut cur = PathBuf::new();
    for comp in path.components() {
        cur.push(comp.as_os_str());
        if let Ok(md) = std::fs::symlink_metadata(&cur) {
            if md.file_type().is_symlink() || crate::mods::is_reparse_point(&cur) {
                return Err(format!("{} is a reparse point", cur.display()));
            }
        }
    }
    Ok(())
}

/// js String(number) for the scan-list timestamps/sizes: integers print without
/// fraction, everything else shortest-roundtrip.
fn js_num_str(f: f64) -> String {
    if f.fract() == 0.0 && f.is_finite() && f.abs() < 1e21 {
        format!("{}", f as i64)
    } else {
        format!("{}", f)
    }
}

fn mtime_ms_str(path: &Path) -> String {
    let ms = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0);
    js_num_str(ms)
}

/// `FM` — the pre-launch deployment verification scan. Ports the bookkeeping
/// half verbatim: scan library items against the deployed Paks tree, maintain
/// the `.enabled` item set in silver-mod-paths, and compute missing/conflict
/// labels. The repair-copy half (hardlink redeploy) is follow-up work; when no
/// files are missing the two halves coincide exactly.
pub fn fm_scan(root: &Path, bin_dir: &Path, project_dir: &Path, user_data: &Path, mw: Option<&Value>) -> Result<Value, super::gfx::dlss5::P> {
    fm_scan_with(root, bin_dir, project_dir, user_data, mw, &crate::mods::RealGameRunning)
}

pub fn fm_scan_with(
    root: &Path,
    _bin_dir: &Path,
    project_dir: &Path,
    user_data: &Path,
    mw: Option<&Value>,
    game_running: &dyn crate::mods::GameRunning,
) -> Result<Value, super::gfx::dlss5::P> {
    use crate::mods::modpaths as mp;
    type P = super::gfx::dlss5::P;
    // library: modStorage redirect (`<hash>.json` holds a path string) or Zn default
    let state_file = mp::game_file(user_data, root);
    let library = std::fs::read_to_string(&state_file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_str().map(std::path::PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(format!("{}.ToolboxMods", root.to_string_lossy())));
    let hot = crate::deploy::ye_hot_reload(root);
    let target = crate::mods::ti::TiGame::new(root).deployed_root(hot);

    let enabled_path = PathBuf::from(format!("{}.enabled", state_file.to_string_lossy()));
    let lib_key = mp::de_hash(&mp::resolve_str(&library).to_lowercase());
    let mut prior: Vec<String> = vec![];
    if let Some(v) = std::fs::read_to_string(&enabled_path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        if v.get("library").and_then(|x| x.as_str()) == Some(lib_key.as_str()) {
            if let Some(arr) = v.get("items").and_then(|x| x.as_array()) {
                prior = arr.iter().filter_map(|x| x.as_str().map(|x| x.to_string())).collect();
            }
        }
    }
    let mut items: std::collections::HashSet<String> = prior.iter().cloned().collect();
    let mut missing: Vec<String> = Vec::new();
    let mut conflicts: Vec<String> = Vec::new();
    let mut seen_stems: std::collections::HashSet<String> = std::collections::HashSet::new();
    // `I` — missing file entries for the repair walk; `c` — same-size entries whose
    // dev/ino differ (link broken); `scan_list` — the `l` token material.
    let mut missing_entries: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    let mut c_entries: Vec<(PathBuf, PathBuf, String)> = Vec::new();
    let mut scan_list: Vec<String> = Vec::new();

    for (folder, name, files) in ii_enumerate(&library) {
        let Some(first) = files.first() else { continue };
        let stem = first.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
        let key = mp::item_key(&name, &stem);
        let deployed_dir = if folder.is_empty() { target.join(&name) } else { target.join(&folder).join(&name) };
        let is_dir = deployed_dir.is_dir();
        let mut entries: std::collections::HashMap<String, std::path::PathBuf> = std::collections::HashMap::new();
        if is_dir {
            if let Ok(rd) = std::fs::read_dir(&deployed_dir) {
                for e in rd.flatten() {
                    entries.insert(e.file_name().to_string_lossy().to_lowercase(), e.path());
                }
            }
        }
        let lib_names: Vec<String> = files.iter().map(|f| f.file_name().and_then(|x| x.to_str()).unwrap_or("").to_lowercase()).collect();
        // `.pak.disabled` marker - untrack
        if entries.contains_key(&format!("{}.pak.disabled", stem.to_lowercase())) {
            items.remove(&key);
            continue;
        }
        // `_spP` — single-pak mods may live in the SpLocalContent plugin instead
        let sp_p = if files.len() == 1 && lib_names[0].ends_with(".pak") {
            let bn = files[0].file_name().and_then(|x| x.to_str()).unwrap_or("");
            let p = project_dir.join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient").join(bn);
            if p.is_file() { Some(p) } else { None }
        } else {
            None
        };
        let any_deployed = lib_names.iter().any(|n| entries.contains_key(n));
        if !items.contains(&key) && !any_deployed && sp_p.is_none() {
            continue;
        }
        if sp_p.is_some() {
            items.insert(key);
            seen_stems.insert(stem.to_lowercase());
            continue;
        }
        let x = if folder.is_empty() { name.clone() } else { format!("{}/{}", folder, name) };
        // extra foreign pak files in the deployed dir
        let extra = entries.iter().any(|(n, p2)| {
            let base = n.strip_suffix(".disabled").unwrap_or(n);
            (base.ends_with(".pak") || base.ends_with(".utoc") || base.ends_with(".ucas")) && p2.is_file() && !lib_names.contains(n)
        });
        if seen_stems.contains(&stem.to_lowercase()) || (!is_dir && deployed_dir.symlink_metadata().is_ok()) || extra || files.len() == 2 {
            conflicts.push(x.clone());
            continue;
        }
        seen_stems.insert(stem.to_lowercase());
        items.insert(key);
        for v in &files {
            let bn = v.file_name().and_then(|x| x.to_str()).unwrap_or("").to_string();
            let label = format!("{}/{}", x, bn);
            let sz = std::fs::metadata(v).map(|m| m.len()).unwrap_or(0);
            scan_list.push(label.clone());
            scan_list.push(sz.to_string());
            scan_list.push(mtime_ms_str(v));
            if sz == 0 {
                conflicts.push(label);
                continue;
            }
            let lower = bn.to_lowercase();
            if !entries.contains_key(&lower) {
                missing_entries.push((v.clone(), deployed_dir.join(&bn), label));
                continue;
            }
            let dep = entries.get(&lower).unwrap();
            let dep_sz = std::fs::metadata(dep).map(|m| m.len()).unwrap_or(0);
            if dep_sz != sz {
                conflicts.push(label);
            } else {
                // same size: hardlink identity via dev/ino — a mismatch is a re-copy
                // candidate (`c`), only escalating to conflict when missing files
                // exist in the same dir and the content hash differs.
                let a_ino = dev_ino(v);
                let b_ino = dev_ino(dep);
                if a_ino.is_some() && b_ino.is_some() && a_ino != b_ino {
                    c_entries.push((v.clone(), dep.clone(), label));
                }
            }
        }
    }

    // `.enabled` write — verbatim change-only persistence, sorted item keys
    let mut sorted: Vec<String> = items.iter().cloned().collect();
    sorted.sort();
    if sorted != prior {
        mp::write_json_atomic(&enabled_path, &json!({"library": lib_key, "items": sorted}));
    }

    if missing_entries.is_empty() && conflicts.is_empty() {
        return Ok(json!({}));
    }
    if !missing_entries.is_empty() {
        let dirs: std::collections::HashSet<PathBuf> = missing_entries
            .iter()
            .filter_map(|(_, t, _)| t.parent().map(|p| p.to_path_buf()))
            .collect();
        for (source, tgt, label) in &c_entries {
            let in_dir = tgt.parent().map(|p| dirs.contains(p)).unwrap_or(false);
            if in_dir && ta_hash(source).is_some() && ta_hash(source) != ta_hash(tgt) {
                conflicts.push(label.clone());
            }
        }
    }
    for (_, _, label) in &missing_entries {
        missing.push(label.clone());
    }
    // token memoization: sha256 of the JSON scan state — the renderer round-trips
    // it so the repair only runs against the exact state the user was warned about.
    let token_material = json!([
        mp::resolve_str(root),
        mp::resolve_str(&library),
        mp::resolve_str(&target),
        scan_list,
        missing,
        conflicts,
    ]);
    let token = mp::de_hash(&serde_json::to_string(&token_material).unwrap_or_default());
    let mw_token = mw.and_then(|v| v.get("token")).and_then(|v| v.as_str()).unwrap_or("");
    let mw_action = mw.and_then(|v| v.get("action")).and_then(|v| v.as_str()).unwrap_or("");
    let mw_present = mw.is_some();
    let token_matches = mw_present && mw_token == token;
    // `if(s?.token!==Q || s.action==="repair"&&r.length) return {modWarning...}`
    if !token_matches || (mw_action == "repair" && !conflicts.is_empty()) {
        return Ok(json!({"modWarning": {"token": token, "missing": missing, "conflicts": conflicts}}));
    }
    if mw_action == "skip" {
        return Ok(json!({}));
    }
    // repair half — `await RI(a)` game-running refusal, then hardlink redeploy with
    // copy fallback + hash verification + reverse-order rollback on failure.
    if game_running.running() {
        return Err(P::new(
            "game-running",
            "请先完全退出《白银之城》，再修改这些文件。",
            "Hãy thoát hẳn Silver Palace trước khi sửa các tệp này.",
        ));
    }
    let mut ordered = missing_entries.clone();
    ordered.sort_by_key(|(_, t, _)| {
        if t.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("pak")).unwrap_or(false) { 1 } else { 0 }
    });
    let mut done: Vec<PathBuf> = Vec::new();
    let repair_result: Result<(), String> = (|| {
        for (source, tgt, _) in &ordered {
            if let Some(dir) = tgt.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            la_validate(tgt)?;
            match std::fs::hard_link(source, tgt) {
                Ok(()) => done.push(tgt.clone()),
                Err(e) => {
                    if tgt.exists() {
                        return Err(format!("Error: {}", e));
                    }
                    std::fs::copy(source, tgt).map_err(|e2| format!("Error: {}", e2))?;
                    done.push(tgt.clone());
                    if ta_hash(source) != ta_hash(tgt) {
                        return Err("Error: Copy verification failed".to_string());
                    }
                }
            }
        }
        Ok(())
    })();
    if let Err(err) = repair_result {
        let mut rollback_failed = false;
        for f in done.iter().rev() {
            if std::fs::remove_file(f).is_err() {
                rollback_failed = true;
            }
        }
        let (zh, en) = if rollback_failed {
            ("部分文件未能回退，请检查 Mod 目录。", "Rollback incomplete. Check the Mods folder. ")
        } else {
            ("修复失败，已撤销本次新增的文件。", "Repair failed. Added files were rolled back. ")
        };
        return Err(P::new("io", format!("{}{}", zh, err), format!("{}{}", en, err)));
    }
    Ok(json!({"repaired": done.len()}))
}

/// `dS` pre-launch mod check — gated on the loader marker exactly like Electron
/// (`za(binDir/Ar(ve))`): without loader state the scan does not run at all.
pub fn ds_modcheck(root: &Path, bin_dir: &Path, project_dir: &Path, user_data: &Path, mw: Option<&Value>) -> Result<Value, super::gfx::dlss5::P> {
    ds_modcheck_with(root, bin_dir, project_dir, user_data, mw, &crate::mods::RealGameRunning)
}

pub fn ds_modcheck_with(
    root: &Path,
    bin_dir: &Path,
    project_dir: &Path,
    user_data: &Path,
    mw: Option<&Value>,
    game_running: &dyn crate::mods::GameRunning,
) -> Result<Value, super::gfx::dlss5::P> {
    let ve = bin_dir.join("ue4ss").join("Mods").join("AutoReload").join("installed-by-toolbox.json").is_file();
    let separated = crate::writes::separation::separated(root);
    let loader_dir = bin_dir.join(if ve && !separated { "ModLoader" } else { "Everlight" });
    if crate::deploy::za_marker(&loader_dir).is_none() {
        return Ok(json!({}));
    }
    // `LA(n, ..., i)` — the scan+repair runs under the game operation lock;
    // acquisition failure propagates exactly like Electron's LA.
    let _lock = super::gfx::orch::GameLock::acquire(bin_dir)?;
    fm_scan_with(root, bin_dir, project_dir, user_data, mw, game_running)
}

/// `DB` verdict — verbatim exit-code semantics, factored for unit tests:
/// code 0 → Ok; 3 → cancelled (UAC declined); anything else → io error carrying
/// the trimmed output capped at 200 chars, or `exit <code>` when output is empty.
pub fn db_verdict(code: i32, out: &str) -> PR<()> {
    if code == 0 {
        return Ok(());
    }
    if code == 3 {
        return Err(P::new(
            "cancelled",
            "已取消管理员权限确认，程序没有启动。",
            "Bạn đã hủy hộp cấp quyền Quản trị viên nên thao tác chưa chạy.",
        ));
    }
    let trimmed = out.trim();
    let capped: String = trimmed.chars().take(200).collect();
    let detail = if capped.is_empty() { format!("exit {}", code) } else { capped };
    Err(P::new("io", format!("无法启动：{}", detail), format!("Could not start: {}", detail)))
}

/// `deps.start ?? DB` — the powershell Start-Process shim through Host.
fn start_via_shim(lcx: &LaunchCtx, exe: &str) -> PR<()> {
    let (ps, args, env) = db_shim_parts(exe);
    let req = crate::host::SpawnCaptureRequest { exe: ps, args, env, timeout_ms: 30000 };
    match lcx.host.spawn_capture(&req) {
        Ok(o) => db_verdict(o.code, &o.stdout),
        Err(e) => Err(P::new(
            "io",
            format!("无法启动：{}", host_err_text(&e)),
            format!("Could not start: {}", host_err_text(&e)),
        )),
    }
}

fn host_err_text(e: &crate::host::HostError) -> String {
    match e {
        crate::host::HostError::Failed(m) => m.clone(),
        _ => "spawn failed".to_string(),
    }
}

/// `checkModLoader` — tS scan + verbatim consume (main_full): repaired/changed
/// logs with CRLF-joined file lists; changed + embedded-payload-present throws
/// integrity; the catch logs the failure line and rethrows (Electron `if(...,Oi())throw e`).
/// iS is a structural no-op — verified inert for loader states the fixtures cover.
fn check_mod_loader(lcx: &LaunchCtx, logs: &mut Vec<(String, String)>) -> Result<(), P> {
    let Some(resources) = lcx.resources_dir.as_ref() else { return Ok(()) };
    let silver = resources.join("silver");
    let root = Path::new(&lcx.game_root);
    let result = (|| -> Result<(), P> {
        let scan = match super::loader::ts_scan(root, &lcx.bin_dir, &silver) {
            Ok(scan) => scan,
            Err(io) => {
                // electron: the repair io error propagates out of tS into
                // checkModLoader's log-and-rethrow catch.
                return Err(P::new("io", io.clone(), io));
            }
        };
        let joined = scan
            .files
            .iter()
            .map(|f| f.to_string_lossy().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        if scan.state == "repaired" {
            logs.push((
                format!("Mod 加载器有文件缺失或是旧版本，已在启动前补齐或更新：\n{}", joined),
                format!("Một số tệp trình nạp mod còn thiếu hoặc cũ đã được tự động cập nhật trước khi mở game:\n{}", joined),
            ));
        } else if scan.state == "separated-conflict" {
            logs.push((
                format!("独立 Mod 文件夹的加载器状态不兼容，未修复或覆盖。请先在 Silvernia 中恢复默认 Mod 文件夹：\n{}", joined),
                format!("The separate mod folder loader state is incompatible. Nothing was repaired or overwritten; restore the default mod folder in Silvernia first:\n{}", joined),
            ));
            return Err(P::new(
                "separated-loader",
                "正在使用独立 Mod 文件夹。请先恢复默认 Mod 文件夹，再修复或更改 Mod 加载器。",
                "The separate mod folder is active. Restore the default mod folder before repairing or changing the mod loader.",
            ));
        } else if scan.state == "changed" {
            logs.push((
                format!("Mod 组件缺失或已变化，未覆盖。请检查「Mod 启动与设置」和以下文件。\n{}", joined),
                format!("Một số thành phần mod bị thiếu hoặc đã thay đổi. Hãy kiểm tra mục Khởi chạy & cài đặt cùng các tệp sau:\n{}", joined),
            ));
            // `Oi()` — the embedded payload exists in every production build
            return Err(P::new(
                "integrity",
                "Mod 加载器组件不完整，请检查「Mod 启动与设置」。",
                "Thành phần trình nạp mod chưa đầy đủ. Hãy kiểm tra Khởi chạy & cài đặt.",
            ));
        }
        // ---- iS port: re-apply the loader-enabled state before launch ----
        // oracle: skip when the loader is not deployed, or when the hot-reload
        // state is already as desired AND the anti-dither marker exists.
        // Otherwise run the tI {action:"loader",enabled:true} path — which is
        // where a foreign/mismatched UE4SS surfaces as a `conflict` refusal.
        is_reapply_loader(lcx, &silver)?;
        Ok(())
    })();
    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            logs.push((
                format!("启动前检查 Mod 加载器失败：{}", e.zh),
                format!("Không kiểm tra được trình nạp mod trước khi mở game: {}", e.en),
            ));
            Err(e)
        }
    }
}

/// Port of electron `iS` (offset 1450239): decide whether the loader enable
/// path must re-run at launch, and run it. `tI {action:"loader",enabled:true}`
/// is `install_loader` with the user's auto-reload pref; errors propagate into
/// checkModLoader's catch exactly like the oracle (log + rethrow).
fn is_reapply_loader(lcx: &LaunchCtx, silver: &Path) -> Result<(), P> {
    let root = Path::new(&lcx.game_root);
    let bin = Path::new(&lcx.bin_dir);
    if crate::writes::separation::separated(root) {
        return Ok(());
    }
    // Ue(t, bin, resources) with install=undefined — the same status-only
    // deployed predicate ts_scan gates on (marker-validated, hot-aware), not a
    // bare directory-exists check.
    let deployed = crate::deploy::ue_deploy(root, bin, silver, None).unwrap_or(false);
    if !deployed {
        return Ok(());
    }
    // autoReloadEnabled — the shared modpaths reader (default true), same as
    // every other consumer.
    let gl = crate::game::GameLayout {
        root: root.to_path_buf(),
        exe: root.join("SilverPalaceClient.exe"),
        bin_dir: bin.to_path_buf(),
        launcher: None,
    };
    let mctx = crate::readers::Ctx { user_data: lcx.user_data.clone(), game: Some(gl) };
    let pref = crate::mods_scan::auto_reload_enabled(&mctx);
    // Ye — hot reload record present; Ai — autoreload status
    let hot = crate::mods::everlight::hot_enabled(root).unwrap_or(false);
    let ai = crate::deploy::ai_status(bin);
    // Oi() — bundled payload exists in production — folded to true here, same
    // as the ts_scan integrity branch above.
    let hot_cond = pref && (!hot || ai != Some("enabled"));
    let anti_dither_marker = root.join(".sp-anti-dither-added").exists();
    if !hot_cond && anti_dither_marker {
        return Ok(());
    }
    // tI loader enable: mkdir the deployed pak dir through the shared layout
    // resolver (hot => AuroraMods, otherwise SilverPalaceMods), then install_loader.
    let layout = crate::mods::plan::GameLayout2 {
        root: root.to_path_buf(),
        bin_dir: bin.to_path_buf(),
    };
    let dir = crate::mods::ti::TiGame::new(root).deployed_root(hot);
    let _ = std::fs::create_dir_all(&dir);
    let clock = crate::mods::SystemClock;
    let run = crate::mods::library::tx_run_for(&lcx.user_data, &layout, lcx.game_running, &clock);
    let res = crate::mods::everlight::Resources { root: silver.to_path_buf() };
    crate::mods::everlight::install_loader(&run, root, &res, pref).map_err(|e| {
        let msg = format!("{}", e);
        // preserve coded errors (conflict/integrity/...) — the oracle rethrows
        // the original p() so the launch panel shows the coded refusal.
        match &e {
            crate::mods::ModsError::Coded { code, zh, en } => P::new(Box::leak(code.clone().into_boxed_str()), zh.clone(), en.clone()),
            _ => P::new("io", msg.clone(), msg),
        }
    })?;
    // K(): bundled anti-dither injection — failure non-fatal (oracle warns only).
    // handled inside install_loader's enable flow where applicable.
    Ok(())
}

/// Electron `Nt` — parse "vk,ctrl,shift,alt" (Wl regex, tolerant whitespace,
/// trailing groups optional). Returns None when vk absent or > 255.
fn nt_parse_key(text: &str) -> Option<(u32, bool, bool, bool)> {
    let re = text.trim();
    if re.is_empty() {
        return None;
    }
    let mut parts = re.split(',');
    let vk: u32 = parts.next()?.trim().parse().ok()?;
    if vk > 255 {
        return None;
    }
    let bit = |p: Option<&str>| p.map(|x| x.trim() == "1").unwrap_or(false);
    Some((vk, bit(parts.next()), bit(parts.next()), bit(parts.next())))
}

/// Electron `mt` — format a parsed keybinding; default em-dash when vk <= 0.
fn mt_format(key: Option<(u32, bool, bool, bool)>) -> String {
    let Some((vk, ctrl, shift, alt)) = key else { return "\u{2014}".into() };
    if vk == 0 {
        return "\u{2014}".into();
    }
    let base = if (65..=90).contains(&vk) || (48..=57).contains(&vk) {
        char::from_u32(vk).map(|c| c.to_string()).unwrap_or_default()
    } else if (112..=135).contains(&vk) {
        format!("F{}", vk - 111)
    } else if (96..=105).contains(&vk) {
        format!("Num{}", vk - 96)
    } else {
        let name = match vk {
            8 => "Backspace", 9 => "Tab", 13 => "Enter", 19 => "Pause", 20 => "CapsLock",
            27 => "Esc", 32 => "Space", 33 => "PageUp", 34 => "PageDown", 35 => "End",
            36 => "Home", 37 => "\u{2190}", 38 => "\u{2191}", 39 => "\u{2192}", 40 => "\u{2193}",
            44 => "PrintScreen", 45 => "Insert", 46 => "Delete", 144 => "NumLock",
            145 => "ScrollLock", 186 => ";", 187 => "=", 188 => ",", 189 => "-",
            190 => ".", 191 => "/", 192 => "`", 219 => "[", 220 => "\\", 221 => "]", 222 => "'",
            _ => "",
        };
        if name.is_empty() { format!("#{}", vk) } else { name.to_string() }
    };
    format!("{}{}{}{}", if ctrl { "Ctrl+" } else { "" }, if shift { "Shift+" } else { "" }, if alt { "Alt+" } else { "" }, base)
}

/// `Nt((await nt(o)).panelKey)` then `mt(...)` — the post-launch panel key.
fn mt_format_panel_key(bin_dir: &std::path::Path) -> String {
    let obj = super::gfx::settings::nt_read(bin_dir);
    let raw = obj.get("panelKey").and_then(|v| v.as_str()).unwrap_or("");
    mt_format(nt_parse_key(raw))
}

/// `MS.launch` / `MS.fastLaunch` orchestration. `fast` selects the variant;
/// the two share the prelude verbatim and diverge in the final spawn block.
pub fn launch(lcx: &LaunchCtx, fast: bool) -> Result<LaunchOutcome, LaunchError> {
    launch_with_hooks(lcx, fast, || {}, &|_| {})
}

/// Keep the dispatch prelude (queue, tools, overlays) behind the same guard as
/// the game itself. The repair-only route must not run any of those tasks.
pub fn launch_with_hooks(
    lcx: &LaunchCtx,
    fast: bool,
    prelude: impl FnOnce(),
    stage: &dyn Fn(&str),
) -> Result<LaunchOutcome, LaunchError> {
    let mut logs: Vec<(String, String)> = Vec::new();

    // if (await Ie(this.deps.processes)) throw game-running
    if lcx.game_running.running() {
        return Err(LaunchError { err: perr("game-running", GAME_RUNNING), logs: std::mem::take(&mut logs) });
    }
    let tap = wt(&lcx.game_root, &lcx.platform);
    let launcher = lcx.launcher_exe.clone();
    if tap.is_none() && launcher.is_none() {
        return Err(LaunchError { err: perr("invalid-path", NO_LAUNCHER), logs: std::mem::take(&mut logs) });
    }
    stage("files");
    if let Some(out) = guard::check(lcx, fast, stage)? {
        return Ok(out);
    }
    // Fall back before applying settings or consuming a mod repair decision.
    let helper = lcx.resources_dir.as_ref()
        .filter(|_| fast && tap.is_none())
        .map(|r| r.join("silver").join("bin").join("sp-helper.exe"))
        .filter(|h| h.is_file());
    let fast = helper.is_some();
    stage("mods");
    prelude();

    // dS mod check — modWarning early return / repaired log
    let project_dir = Path::new(&lcx.game_root).join("SilverPalace");
    let decision = lcx.mw.filter(|v| matches!(v["action"].as_str(), Some("repair" | "skip")));
    let ds = ds_modcheck_with(Path::new(&lcx.game_root), &lcx.bin_dir, &project_dir, &lcx.user_data, decision, lcx.game_running)?;
    if let Some(mw) = ds.get("modWarning") {
        let missing = mw.get("missing").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let conflicts = mw.get("conflicts").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let names: Vec<String> = missing
            .iter()
            .chain(conflicts.iter())
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        logs.push((
            format!("启动前检查发现 Mod 缺件或冲突。{}", names.join("、")),
            format!("Phát hiện tệp mod thiếu hoặc xung đột: {}", names.join(", ")),
        ));
        return Ok(LaunchOutcome {
            result: json!({"panelKey": "", "modWarning": mw.clone()}),
            logs,
        });
    }
    if let Some(rep) = ds.get("repaired").and_then(|v| v.as_u64()) {
        if rep > 0 {
            logs.push((
                format!("已从原件库补齐 {} 个 Mod 文件。", rep),
                if fast {
                    format!("Đã khôi phục {} tệp Mod bị thiếu từ thư viện.", rep)
                } else {
                    format!("Đã bổ sung {} tệp mod còn thiếu từ thư viện.", rep)
                },
            ));
        }
    }

    // `_n(frameSource) && dlss5 status === "installed"` — gate evaluation verbatim.
    stage("settings");
    let frame_dlss5 = lcx.frame_source == "dlss5";
    let installed = crate::status::dlss5_status(&lcx.bin_dir) == "installed";
    let gate = frame_dlss5 && installed;
    if gate {
        if fast {
            // fastLaunch variant: settings write only when ReShade.ini is MISSING
            // (verbatim inversion), no LA lock; signature when unrestored.
            if !lcx.bin_dir.join("ReShade.ini").is_file() {
                let obj = super::gfx::settings::nt_read(&lcx.bin_dir);
                if let Err(c) = super::gfx::settings::is_write(&lcx.bin_dir, &obj, &lcx.lang, &lcx.profile) {
                    logs.push((
                        format!("启动前写入设置失败：{}", c.zh),
                        format!("Không lưu được thiết lập trước khi mở game. {}", c.zh),
                    ));
                }
            }
            if !lcx.signature_restored {
                if let Some(f) = lcx.signfix_apply {
                    f();
                }
            }
        } else {
            // launch variant: LA-wrapped settings write unconditionally, then
            // ensureAddon, then LA-wrapped signature — errors logged verbatim.
            let obj = super::gfx::settings::nt_read(&lcx.bin_dir);
            let write_result = match super::gfx::orch::GameLock::acquire(&lcx.bin_dir) {
                Ok(lock) => {
                    let r = super::gfx::settings::is_write(&lcx.bin_dir, &obj, &lcx.lang, &lcx.profile);
                    lock.release();
                    r
                }
                Err(e) => Err(e),
            };
            if let Err(c) = write_result {
                logs.push((
                    format!("启动前写入设置失败：{}", c.zh),
                    format!("Không ghi được thiết lập trước khi mở game: {}", c.zh),
                ));
            }
            // ensureAddon: electron passes <resources>/addons/azur-filters.addon64 —
            // a path absent from BOTH sides' resources (the file present is
            // sp-filters.addon64). ja() therefore fails inertly and Electron's
            // .catch(()=>{}) swallows it: byte-parity is the no-op; the gate
            // conjuncts (not running, library/Qe) are ported for the ordering.
            if !lcx.game_running.running() {
                let dead_addon = lcx.resources_dir.as_ref().map(|r| r.join("addons").join("azur-filters.addon64"));
                if let Some(addon) = dead_addon.as_ref() {
                    let _ = super::gfx::filters::ja(&lcx.bin_dir, Some(addon));
                }
            }
            if let Some(f) = lcx.signfix_apply {
                f();
            }
        }
    }

    stage(if fast { "fast" } else { "launcher" });
    if let Some(helper) = helper {
        // await Promise.all([consolidateInGameOverlays(n).catch(()=>{}), checkModLoader(root).catch(()=>{})])
        crate::writes::gfx::mfg6x::consolidate_ingame_overlays(&lcx.bin_dir);
        if let Err(e) = check_mod_loader(lcx, &mut logs) {
            if e.code == "separated-loader" {
                return Err(LaunchError { err: e, logs: std::mem::take(&mut logs) });
            }
        }
        // spawn detached exactly like Electron (stdio ignore + unref). The helper
        // is the same binary on both harness sides and is the safe boundary:
        // SLN_HELPER_RECORD makes it record-and-exit instead of touching the game.
        let lx = launcher.clone().unwrap_or_default();
        let _ = std::process::Command::new(&helper)
            .args(["fast-launch", "--game-dir", &lcx.game_root, "--launcher", &lx])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        logs.push((
            format!("已通过原生 Rust 快速直进游戏（FastLaunch v3）：{}", lx),
            format!("Đang vào game siêu nhanh (Rust FastLaunch v3 + Ghost Watchdog): {}", lx),
        ));
        let panel_key = if gate { mt_format_panel_key(&lcx.bin_dir) } else { String::new() };
        let mut out = json!({"panelKey": panel_key, "fastLaunch": true});
        if let Some(rep) = ds.get("repaired").and_then(|v| v.as_u64()) {
            if rep > 0 {
                out.as_object_mut().unwrap().insert("repaired".into(), json!(rep));
            }
        }
        return Ok(LaunchOutcome { result: out, logs });
    }

    // normal launch: checkModLoader propagates (Electron `await` is not catch-wrapped).
    // Electron already emitted every log line collected so far (logging is eager
    // there), so the error carries them for the dispatch to replay in order.
    if let Err(e) = check_mod_loader(lcx, &mut logs) {
        return Err(LaunchError { err: e, logs: std::mem::take(&mut logs) });
    }
    if let Some(t) = tap {
        match lcx.host.open_url(&t.url) {
            Ok(()) => {
                logs.push((
                    format!("已通过 TapTap 平台启动《白银之城》（应用 ID {}）。", t.app_id),
                    format!("Đang mở Silver Palace qua TapTap (mã ứng dụng {}).", t.app_id),
                ));
            }
            Err(_) => {
                let mut fell_back = false;
                if let Some(ce) = &t.client_exe {
                    if ce.is_file() {
                        start_via_shim(lcx, &ce.to_string_lossy())?;
                        logs.push((
                            format!("已打开 TapTap 客户端，请在 TapTap 中点「开始游戏」：{}", ce.display()),
                            format!("Đã mở TapTap — hãy nhấn Chơi trong đó: {}", ce.display()),
                        ));
                        fell_back = true;
                    }
                }
                if !fell_back {
                    return Err(LaunchError {
                        err: perr(
                            "invalid-path",
                            ("无法打开 TapTap，请检查客户端安装。", "Không mở được TapTap. Hãy kiểm tra lại ứng dụng TapTap."),
                        ),
                        logs: std::mem::take(&mut logs),
                    });
                }
            }
        }
    } else if let Some(lx) = launcher {
        start_via_shim(lcx, &lx)?;
        logs.push((
            format!("已打开官方启动器，请在启动器里点「开始游戏」：{}", lx),
            format!("Đã mở trình khởi chạy chính thức — hãy nhấn Chơi trong đó: {}", lx),
        ));
    }
    // `const r = Nt((await nt(o)).panelKey); return {panelKey: _n(a)&&I ? mt(r) : "", ...s}`
    let panel_key = if gate { mt_format_panel_key(&lcx.bin_dir) } else { String::new() };
    let mut result = json!({"panelKey": panel_key});
    if let Some(obj) = ds.as_object() {
        for (k, v) in obj {
            result.as_object_mut().unwrap().insert(k.clone(), v.clone());
        }
    }
    Ok(LaunchOutcome { result, logs })
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host as _;

    #[test]
    fn db_verdict_success() {
        assert!(db_verdict(0, "").is_ok());
        assert!(db_verdict(0, "anything").is_ok());
    }

    #[test]
    fn db_verdict_cancelled_is_verbatim() {
        let e = db_verdict(3, "whatever").unwrap_err();
        assert_eq!(e.code, "cancelled");
        assert_eq!(e.zh, "已取消管理员权限确认，程序没有启动。");
        assert_eq!(e.en, "Bạn đã hủy hộp cấp quyền Quản trị viên nên thao tác chưa chạy.");
    }

    #[test]
    fn db_verdict_io_carries_trimmed_output() {
        let e = db_verdict(2, "  some failure text  ").unwrap_err();
        assert_eq!(e.code, "io");
        assert_eq!(e.zh, "无法启动：some failure text");
        assert_eq!(e.en, "Could not start: some failure text");
    }

    #[test]
    fn db_verdict_empty_output_falls_back_to_exit_code() {
        let e = db_verdict(2, "   ").unwrap_err();
        assert_eq!(e.zh, "无法启动：exit 2");
        let e = db_verdict(-1, "").unwrap_err();
        assert_eq!(e.zh, "无法启动：exit -1");
    }

    #[test]
    fn db_verdict_output_capped_at_200_chars() {
        let long = "x".repeat(300);
        let e = db_verdict(2, &long).unwrap_err();
        assert_eq!(e.zh, format!("无法启动：{}", "x".repeat(200)));
    }

    #[test]
    fn recording_host_propagates_scripted_exit_code() {
        let host = crate::host::RecordingHost::with_script(
            "spawn_capture",
            serde_json::json!({"stdout": "out-text", "code": 3}),
        );
        let req = crate::host::SpawnCaptureRequest {
            exe: "powershell.exe".into(),
            args: vec![],
            env: vec![],
            timeout_ms: 1000,
        };
        let out = host.spawn_capture(&req).unwrap();
        assert_eq!(out.code, 3);
        assert_eq!(out.stdout, "out-text");
    }

    #[test]
    fn recording_host_default_exit_code_zero() {
        let host = crate::host::RecordingHost::new();
        let req = crate::host::SpawnCaptureRequest {
            exe: "x.exe".into(),
            args: vec![],
            env: vec![],
            timeout_ms: 1000,
        };
        let out = host.spawn_capture(&req).unwrap();
        assert_eq!(out.code, 0);
    }

    #[test]
    fn db_shim_encoded_command_stable() {
        // the EncodedCommand must be utf16le-base64 of the verbatim script —
        // pinning the exact bytes guards the electron byte-parity of the spawn record.
        let (_ps, args, env) = db_shim_parts("C:\\x\\Launcher.exe");
        assert_eq!(args.len(), 6);
        assert!(args[5].len() > 100);
        use base64::Engine as _;
        let raw = base64::engine::general_purpose::STANDARD.decode(&args[5]).unwrap();
        let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let text = String::from_utf16_lossy(&units);
        assert!(text.contains("Start-Process -FilePath $env:SP_START_EXE"));
        assert!(text.contains("exit 3"));
        assert_eq!(env[0], ("SP_START_EXE".to_string(), "C:\\x\\Launcher.exe".to_string()));
        assert_eq!(env[1], ("SP_START_DIR".to_string(), "C:\\x".to_string()));
    }

    struct FakeRunning(bool);
    impl crate::mods::GameRunning for FakeRunning {
        fn running(&self) -> bool {
            self.0
        }
    }

    struct ScanFixture {
        base: PathBuf,
        root: PathBuf,
        project_dir: PathBuf,
        bin_dir: PathBuf,
        user_data: PathBuf,
        library: PathBuf,
        mods_dir: PathBuf,
    }

    fn mk_scan_fixture(tag: &str) -> ScanFixture {
        let base = crate::testutil::unique_dir(tag);
        let root = base.join("Game");
        let project_dir = root.join("SilverPalace");
        let bin_dir = project_dir.join("Binaries").join("Win64");
        let user_data = base.join("UserData");
        let library = PathBuf::from(format!("{}.ToolboxMods", root.to_string_lossy()));
        let mods_dir = project_dir.join("Content").join("Paks").join("SilverPalaceMods");
        std::fs::create_dir_all(&bin_dir).unwrap();
        std::fs::create_dir_all(&user_data).unwrap();
        std::fs::create_dir_all(&library).unwrap();
        std::fs::create_dir_all(&mods_dir).unwrap();
        ScanFixture { base, root, project_dir, bin_dir, user_data, library, mods_dir }
    }

    #[cfg(target_os = "windows")]
    fn make_junction(link: &Path, target: &Path) {
        let out = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(out.status.success(), "mklink /J failed: {}", String::from_utf8_lossy(&out.stderr));
    }

    #[test]
    fn ta_hash_computes_sha256_and_none_for_missing_or_dir() {
        let dir = crate::testutil::unique_dir("launch_ta_hash");
        let file = dir.join("sample.bin");
        std::fs::write(&file, b"hello").unwrap();
        assert_eq!(ta_hash(&file).as_deref(), Some(crate::status::sha256_bytes(b"hello").as_str()));
        assert_eq!(ta_hash(&dir.join("missing.bin")), None);
        assert_eq!(ta_hash(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_validate_accepts_regular_path_and_rejects_reparse_point() {
        let dir = crate::testutil::unique_dir("launch_la_val");
        let regular = dir.join("sub").join("mod_P.pak");
        std::fs::create_dir_all(regular.parent().unwrap()).unwrap();
        std::fs::write(&regular, b"pak").unwrap();
        assert!(la_validate(&regular).is_ok());

        #[cfg(target_os = "windows")]
        {
            let target = dir.join("real_target");
            let link = dir.join("linked_dir");
            std::fs::create_dir_all(&target).unwrap();
            make_junction(&link, &target);
            let err = la_validate(&link.join("mod_P.pak")).unwrap_err();
            assert!(err.contains("reparse point"), "unexpected error: {}", err);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fm_scan_mod_warning_skip_game_running_and_repair_flow() {
        let fx = mk_scan_fixture("launch_fm_repair");
        let lib_mod = fx.library.join("ModAlpha");
        let dep_mod = fx.mods_dir.join("ModAlpha");
        std::fs::create_dir_all(&lib_mod).unwrap();
        std::fs::create_dir_all(&dep_mod).unwrap();

        let pak_src = lib_mod.join("ModAlpha_P.pak");
        let ucas_src = lib_mod.join("ModAlpha_P.ucas");
        let utoc_src = lib_mod.join("ModAlpha_P.utoc");
        std::fs::write(&pak_src, b"pak-bytes").unwrap();
        std::fs::write(&ucas_src, b"ucas-bytes-123").unwrap();
        std::fs::write(&utoc_src, b"utoc-bytes-456").unwrap();
        std::fs::hard_link(&pak_src, dep_mod.join("ModAlpha_P.pak")).unwrap();

        let warn = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        let mw = warn.get("modWarning").expect("expected modWarning");
        let token = mw["token"].as_str().unwrap().to_string();
        assert!(!token.is_empty());
        assert_eq!(mw["missing"], json!(["ModAlpha/ModAlpha_P.ucas", "ModAlpha/ModAlpha_P.utoc"]));
        assert_eq!(mw["conflicts"], json!([]));

        // mismatched token keeps returning modWarning without repairing
        let bad_tok = json!({"token": "bad-token", "action": "repair"});
        let warn2 = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, Some(&bad_tok), &FakeRunning(false)).unwrap();
        assert!(warn2.get("modWarning").is_some());
        assert!(!dep_mod.join("ModAlpha_P.ucas").exists());

        // skip action returns {} and leaves missing files untouched
        let skip_mw = json!({"token": token, "action": "skip"});
        let skipped = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, Some(&skip_mw), &FakeRunning(false)).unwrap();
        assert_eq!(skipped, json!({}));
        assert!(!dep_mod.join("ModAlpha_P.ucas").exists());

        // repair while game running refuses via injected GameRunning seam
        let repair_mw = json!({"token": token, "action": "repair"});
        let err = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, Some(&repair_mw), &FakeRunning(true)).unwrap_err();
        assert_eq!(err.code, "game-running");

        // repair while stopped restores both missing files cleanly
        let repaired = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, Some(&repair_mw), &FakeRunning(false)).unwrap();
        assert_eq!(repaired, json!({"repaired": 2}));
        assert_eq!(ta_hash(&dep_mod.join("ModAlpha_P.ucas")), ta_hash(&ucas_src));
        assert_eq!(ta_hash(&dep_mod.join("ModAlpha_P.utoc")), ta_hash(&utoc_src));

        // subsequent clean scan returns {}
        let clean = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        assert_eq!(clean, json!({}));

        let _ = std::fs::remove_dir_all(&fx.base);
    }

    #[test]
    fn fm_scan_refuses_repair_when_conflicts_or_broken_link_hash_mismatch_exist() {
        let fx = mk_scan_fixture("launch_fm_conflict");
        let lib_mod = fx.library.join("ModConflict");
        let dep_mod = fx.mods_dir.join("ModConflict");
        std::fs::create_dir_all(&lib_mod).unwrap();
        std::fs::create_dir_all(&dep_mod).unwrap();

        std::fs::write(lib_mod.join("ModConflict_P.pak"), b"12345").unwrap();
        std::fs::write(lib_mod.join("ModConflict_P.ucas"), b"ucas-data").unwrap();
        std::fs::write(lib_mod.join("ModConflict_P.utoc"), b"utoc-data").unwrap();
        // Same byte length (5 bytes) for .pak but distinct file & content -> c_entries -> ta_hash mismatch -> conflict
        std::fs::write(dep_mod.join("ModConflict_P.pak"), b"99999").unwrap();
        std::fs::hard_link(lib_mod.join("ModConflict_P.utoc"), dep_mod.join("ModConflict_P.utoc")).unwrap();

        let warn = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        let mw = warn.get("modWarning").expect("expected modWarning");
        let token = mw["token"].as_str().unwrap().to_string();
        assert_eq!(mw["missing"], json!(["ModConflict/ModConflict_P.ucas"]));
        assert_eq!(mw["conflicts"], json!(["ModConflict/ModConflict_P.pak"]));

        // action="repair" with non-empty conflicts must return modWarning instead of repairing
        let repair_mw = json!({"token": token, "action": "repair"});
        let blocked = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, Some(&repair_mw), &FakeRunning(false)).unwrap();
        assert!(blocked.get("modWarning").is_some());
        assert!(!dep_mod.join("ModConflict_P.ucas").exists());

        let _ = std::fs::remove_dir_all(&fx.base);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn fm_scan_repair_rolls_back_earlier_files_when_later_la_validate_fails() {
        let fx = mk_scan_fixture("launch_fm_rollback");

        // ModOne: .pak + .utoc deployed, .ucas missing (non-pak sorts first -> repaired first into `done`)
        let lib_one = fx.library.join("ModOne");
        let dep_one = fx.mods_dir.join("ModOne");
        std::fs::create_dir_all(&lib_one).unwrap();
        std::fs::create_dir_all(&dep_one).unwrap();
        std::fs::write(lib_one.join("ModOne_P.pak"), b"one-pak").unwrap();
        std::fs::write(lib_one.join("ModOne_P.ucas"), b"one-ucas").unwrap();
        std::fs::write(lib_one.join("ModOne_P.utoc"), b"one-utoc").unwrap();
        std::fs::hard_link(lib_one.join("ModOne_P.pak"), dep_one.join("ModOne_P.pak")).unwrap();
        std::fs::hard_link(lib_one.join("ModOne_P.utoc"), dep_one.join("ModOne_P.utoc")).unwrap();

        // ModTwo: .ucas + .utoc deployed via hardlink inside real target, .pak missing (.pak sorts second -> hits junction in la_validate)
        let lib_two = fx.library.join("ModTwo");
        let real_two = fx.base.join("RealTwo");
        let dep_two = fx.mods_dir.join("ModTwo");
        std::fs::create_dir_all(&lib_two).unwrap();
        std::fs::create_dir_all(&real_two).unwrap();
        std::fs::write(lib_two.join("ModTwo_P.pak"), b"two-pak").unwrap();
        std::fs::write(lib_two.join("ModTwo_P.ucas"), b"two-ucas").unwrap();
        std::fs::write(lib_two.join("ModTwo_P.utoc"), b"two-utoc").unwrap();
        std::fs::hard_link(lib_two.join("ModTwo_P.ucas"), real_two.join("ModTwo_P.ucas")).unwrap();
        std::fs::hard_link(lib_two.join("ModTwo_P.utoc"), real_two.join("ModTwo_P.utoc")).unwrap();
        make_junction(&dep_two, &real_two);

        let warn = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        let token = warn["modWarning"]["token"].as_str().unwrap().to_string();

        let repair_mw = json!({"token": token, "action": "repair"});
        let err = fm_scan_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, Some(&repair_mw), &FakeRunning(false)).unwrap_err();
        assert_eq!(err.code, "io");
        assert!(err.en.contains("rolled back"), "expected rollback message, got: {}", err.en);
        assert!(err.en.contains("reparse point"), "expected reparse error, got: {}", err.en);
        // ModOne_P.ucas was created then rolled back cleanly
        assert!(!dep_one.join("ModOne_P.ucas").exists());
        assert!(!real_two.join("ModTwo_P.pak").exists());

        let _ = std::fs::remove_dir_all(&fx.base);
    }

    #[test]
    fn ds_modcheck_requires_loader_marker_and_supports_everlight_and_modloader() {
        let fx = mk_scan_fixture("launch_ds_modcheck");
        let lib_mod = fx.library.join("ModDS");
        let dep_mod = fx.mods_dir.join("ModDS");
        std::fs::create_dir_all(&lib_mod).unwrap();
        std::fs::create_dir_all(&dep_mod).unwrap();
        std::fs::write(lib_mod.join("ModDS_P.pak"), b"ds-pak").unwrap();
        std::fs::write(lib_mod.join("ModDS_P.ucas"), b"ds-ucas").unwrap();
        std::fs::hard_link(lib_mod.join("ModDS_P.pak"), dep_mod.join("ModDS_P.pak")).unwrap();

        // Without any loader marker, ds_modcheck_with is a no-op returning {}
        let none_res = ds_modcheck_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        assert_eq!(none_res, json!({}));

        // With Everlight marker, ds_modcheck_with runs fm_scan_with and surfaces modWarning
        let everlight = fx.bin_dir.join("Everlight");
        std::fs::create_dir_all(&everlight).unwrap();
        std::fs::write(everlight.join("installed-by-silverpalace-toolbox.txt"), "silverpalace toolbox mod loader\n").unwrap();
        let ev_res = ds_modcheck_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        assert!(ev_res.get("modWarning").is_some());

        // Remove Everlight and switch to AutoReload + legacy ModLoader marker
        let _ = std::fs::remove_dir_all(&everlight);
        let ar_dir = fx.bin_dir.join("ue4ss").join("Mods").join("AutoReload");
        std::fs::create_dir_all(&ar_dir).unwrap();
        std::fs::write(ar_dir.join("installed-by-toolbox.json"), "{}").unwrap();
        let ml_dir = fx.bin_dir.join("ModLoader");
        std::fs::create_dir_all(&ml_dir).unwrap();
        std::fs::write(ml_dir.join("installed-by-aurora-chain.txt"), "aurora silver palace pak chain\n").unwrap();
        let ml_res = ds_modcheck_with(&fx.root, &fx.bin_dir, &fx.project_dir, &fx.user_data, None, &FakeRunning(false)).unwrap();
        assert!(ml_res.get("modWarning").is_some());

        let _ = std::fs::remove_dir_all(&fx.base);
    }

    #[test]
    fn guard_routes_recheck_before_prelude_or_spawn() {
        let fx = mk_scan_fixture("launch_guard_routes");
        let host = crate::host::RecordingHost::new();
        let launcher = fx.root.join("Launcher.exe");
        std::fs::write(&launcher, b"MZ").unwrap();
        let stopped = FakeRunning(false);
        let mut lcx = LaunchCtx {
            game_root: fx.root.to_string_lossy().to_string(),
            platform: String::new(),
            bin_dir: fx.bin_dir.clone(),
            launcher_exe: Some(launcher.to_string_lossy().to_string()),
            frame_source: String::new(),
            resources_dir: None,
            host: &host,
            lang: "en".into(),
            profile: super::super::gfx::settings::pt(None),
            signature_restored: false,
            mw: None,
            user_data: fx.user_data.clone(),
            game_running: &stopped,
            signfix_apply: None,
        };
        let blocked = |ctx: &LaunchCtx, fast| launch_with_hooks(ctx, fast, || panic!("unexpected prelude"), &|_| {});
        let warning = blocked(&lcx, false).unwrap().result["gameWarning"].clone();
        assert_eq!(warning["official"], false);
        let only = json!({"action":"launcherOnly","token":warning["token"]});
        lcx.mw = Some(&only);
        assert!(blocked(&lcx, false).is_err());
        lcx.mw = None;
        std::fs::write(fx.root.join("SilverPalaceLauncher.exe"), b"MZ").unwrap();
        let warning = blocked(&lcx, true).unwrap().result["gameWarning"].clone();
        assert_eq!(warning["official"], true);
        let only = json!({"action":"launcherOnly","token":warning["token"]});
        let go = json!({"action":"continueGame","token":warning["token"]});
        lcx.mw = Some(&go);
        assert!(blocked(&lcx, false).is_err());
        lcx.game_root = fx.base.to_string_lossy().into_owned();
        assert!(blocked(&lcx, true).is_err());
        lcx.game_root = fx.root.to_string_lossy().into_owned();
        assert!(host.calls.lock().unwrap().is_empty());
        lcx.mw = Some(&only);
        let result = blocked(&lcx, true).unwrap().result;
        assert_eq!(result, json!({"panelKey":"","launcherOnly":true}));
        assert_eq!(host.calls.lock().unwrap().len(), 1);
        lcx.mw = Some(&go);
        let result = launch(&lcx, true).unwrap().result;
        assert_eq!(result, json!({"panelKey":""}));
        assert_eq!(host.calls.lock().unwrap().len(), 2);
        std::fs::write(fx.mods_dir.parent().unwrap().join("other.pak"), b"x").unwrap();
        for stale in [&only, &go] {
            lcx.mw = Some(stale);
            assert!(blocked(&lcx, true).is_err());
        }
        assert_eq!(host.calls.lock().unwrap().len(), 2);
        std::fs::remove_dir_all(&fx.base).unwrap();
    }

    #[test]
    fn launch_uses_injected_game_running_and_completes_mod_repair_flow() {
        let fx = mk_scan_fixture("launch_full_flow");
        std::fs::write(fx.mods_dir.parent().unwrap().join("variant.pak"), b"variant").unwrap();
        let launcher_exe = fx.root.join("Launcher.exe");
        std::fs::write(&launcher_exe, b"MZ").unwrap();
        let everlight = fx.bin_dir.join("Everlight");
        std::fs::create_dir_all(&everlight).unwrap();
        std::fs::write(everlight.join("installed-by-silverpalace-toolbox.txt"), "silverpalace toolbox mod loader\n").unwrap();

        let lib_mod = fx.library.join("ModFlow");
        let dep_mod = fx.mods_dir.join("ModFlow");
        std::fs::create_dir_all(&lib_mod).unwrap();
        std::fs::create_dir_all(&dep_mod).unwrap();
        std::fs::write(lib_mod.join("ModFlow_P.pak"), b"flow-pak").unwrap();
        std::fs::write(lib_mod.join("ModFlow_P.ucas"), b"flow-ucas").unwrap();
        std::fs::write(lib_mod.join("ModFlow_P.utoc"), b"flow-utoc").unwrap();
        std::fs::hard_link(lib_mod.join("ModFlow_P.pak"), dep_mod.join("ModFlow_P.pak")).unwrap();
        std::fs::hard_link(lib_mod.join("ModFlow_P.utoc"), dep_mod.join("ModFlow_P.utoc")).unwrap();

        let host = crate::host::RecordingHost::new();
        let running = FakeRunning(true);
        let lcx_running = LaunchCtx {
            game_root: fx.root.to_string_lossy().to_string(),
            platform: String::new(),
            bin_dir: fx.bin_dir.clone(),
            launcher_exe: Some(launcher_exe.to_string_lossy().to_string()),
            frame_source: String::new(),
            resources_dir: None,
            host: &host,
            lang: "en".into(),
            profile: super::super::gfx::settings::pt(None),
            signature_restored: false,
            mw: None,
            user_data: fx.user_data.clone(),
            game_running: &running,
            signfix_apply: None,
        };
        let err = launch(&lcx_running, false).unwrap_err();
        assert_eq!(err.err.code, "game-running");
        assert!(host.calls.lock().unwrap().is_empty());

        let stopped = FakeRunning(false);
        let lcx_warn = LaunchCtx { game_running: &stopped, ..lcx_running };
        let warn_out = launch(&lcx_warn, false).unwrap();
        let token = warn_out.result["modWarning"]["token"].as_str().unwrap().to_string();
        assert!(!warn_out.logs.is_empty());
        assert!(host.calls.lock().unwrap().is_empty());

        let mw_val = json!({"token": token, "action": "repair"});
        let lcx_repair = LaunchCtx {
            game_root: fx.root.to_string_lossy().to_string(),
            platform: String::new(),
            bin_dir: fx.bin_dir.clone(),
            launcher_exe: Some(launcher_exe.to_string_lossy().to_string()),
            frame_source: String::new(),
            resources_dir: None,
            host: &host,
            lang: "en".into(),
            profile: super::super::gfx::settings::pt(None),
            signature_restored: false,
            mw: Some(&mw_val),
            user_data: fx.user_data.clone(),
            game_running: &stopped,
            signfix_apply: None,
        };
        let ok_out = launch(&lcx_repair, false).unwrap();
        assert_eq!(ok_out.result["repaired"], json!(1));
        assert!(dep_mod.join("ModFlow_P.ucas").is_file());
        assert_eq!(host.calls.lock().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&fx.base);
    }
}
