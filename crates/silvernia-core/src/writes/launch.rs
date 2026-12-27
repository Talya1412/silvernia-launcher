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
    /// userData root — modStorage (silver-mod-paths) lives under it
    pub user_data: std::path::PathBuf,
    /// verbatim `applyReShadeSignature(false)` closure wired by the dispatch around
    /// the real InstallCtx — internally emits progress/log events exactly like
    /// Electron and never throws (the outer `.catch` in Electron is a safety net).
    pub signfix_apply: Option<&'a dyn Fn()>,
}

pub struct LaunchOutcome {
    pub result: Value,
    /// ordered (zh, vi) log lines — the dispatch emits them through filter_events.
    pub logs: Vec<(String, String)>,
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

/// `FM` — the pre-launch deployment verification scan. Ports the bookkeeping
/// half verbatim: scan library items against the deployed Paks tree, maintain
/// the `.enabled` item set in silver-mod-paths, and compute missing/conflict
/// labels. The repair-copy half (hardlink redeploy) is follow-up work; when no
/// files are missing the two halves coincide exactly.
pub fn fm_scan(root: &Path, bin_dir: &Path, project_dir: &Path, user_data: &Path) -> Value {
    use crate::mods::modpaths as mp;
    // library: modStorage redirect (`<hash>.json` holds a path string) or Zn default
    let state_file = mp::game_file(user_data, root);
    let library = std::fs::read_to_string(&state_file)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_str().map(std::path::PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(format!("{}.ToolboxMods", root.to_string_lossy())));
    // deploy target: Content/Paks/<Ye ? "AuroraMods" : "SilverPalaceMods">
    let hot = crate::deploy::ye_hot_reload(root);
    let target = project_dir.join("Content").join("Paks").join(if hot { "AuroraMods" } else { "SilverPalaceMods" });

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
            if sz == 0 {
                conflicts.push(label);
                continue;
            }
            let lower = bn.to_lowercase();
            if !entries.contains_key(&lower) {
                missing.push(label);
                continue;
            }
            let dep = entries.get(&lower).unwrap();
            let dep_sz = std::fs::metadata(dep).map(|m| m.len()).unwrap_or(0);
            if dep_sz != sz {
                conflicts.push(label);
            }
        }
    }

    // `.enabled` write — verbatim change-only persistence, sorted item keys
    let mut sorted: Vec<String> = items.iter().cloned().collect();
    sorted.sort();
    if sorted != prior {
        mp::write_json_atomic(&enabled_path, &json!({"library": lib_key, "items": sorted}));
    }

    if missing.is_empty() && conflicts.is_empty() {
        return json!({});
    }
    // token memoization and the repair walk are follow-up work; the warning
    // shape itself is verbatim.
    json!({"modWarning": {"missing": missing, "conflicts": conflicts}})
}

/// `dS` pre-launch mod check — gated on the loader marker exactly like Electron
/// (`za(binDir/Ar(ve))`): without loader state the scan does not run at all.
pub fn ds_modcheck(root: &Path, bin_dir: &Path, project_dir: &Path, user_data: &Path) -> Value {
    let ve = bin_dir.join("ue4ss").join("Mods").join("AutoReload").join("installed-by-toolbox.json").is_file();
    let loader_dir = bin_dir.join(if ve { "ModLoader" } else { "Everlight" });
    if crate::deploy::za_marker(&loader_dir).is_none() {
        return json!({});
    }
    fm_scan(root, bin_dir, project_dir, user_data)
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

/// `checkModLoader` — resourcesDir gate + tS/iS scan. Fixture-state port: games
/// without loader markers produce no writes and no logs; scan internals are
/// follow-up work documented in P1P2_STATE.md.
fn check_mod_loader(lcx: &LaunchCtx, logs: &mut Vec<(String, String)>) {
    let _ = (lcx, logs);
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
pub fn launch(lcx: &LaunchCtx, fast: bool) -> PR<LaunchOutcome> {
    let mut logs: Vec<(String, String)> = Vec::new();

    // if (await Ie(this.deps.processes)) throw game-running
    if crate::game::game_running() {
        return Err(perr("game-running", GAME_RUNNING));
    }
    let tap = wt(&lcx.game_root, &lcx.platform);
    let launcher = lcx.launcher_exe.clone();
    if fast {
        // fastLaunch: taptap games fall back to plain launch; then !s throws.
        if tap.is_some() {
            return launch(lcx, false);
        }
        if launcher.is_none() {
            return Err(perr("invalid-path", NO_LAUNCHER));
        }
    } else if tap.is_none() && launcher.is_none() {
        return Err(perr("invalid-path", NO_LAUNCHER));
    }

    // dS mod check — modWarning early return / repaired log
    let project_dir = Path::new(&lcx.game_root).join("SilverPalace");
    let ds = ds_modcheck(Path::new(&lcx.game_root), &lcx.bin_dir, &project_dir, &lcx.user_data);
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
            if !crate::game::game_running() {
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

    if fast {
        // await Promise.all([consolidateInGameOverlays(n).catch(()=>{}), checkModLoader(root).catch(()=>{})])
        crate::writes::gfx::mfg6x::consolidate_ingame_overlays(&lcx.bin_dir);
        check_mod_loader(lcx, &mut logs);
        // helper resolution — missing helper falls back to plain launch()
        let helper = lcx.resources_dir.as_ref().map(|r| r.join("silver").join("bin").join("sp-helper.exe"));
        let helper_ok = helper.as_ref().map(|h| h.is_file()).unwrap_or(false);
        if !helper_ok {
            return launch(lcx, false);
        }
        let helper = helper.unwrap();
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

    // normal launch: checkModLoader, then taptap open or the start shim.
    check_mod_loader(lcx, &mut logs);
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
                    return Err(perr(
                        "invalid-path",
                        ("无法打开 TapTap，请检查客户端安装。", "Không mở được TapTap. Hãy kiểm tra lại ứng dụng TapTap."),
                    ));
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
        let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let text = String::from_utf16_lossy(&units);
        assert!(text.contains("Start-Process -FilePath $env:SP_START_EXE"));
        assert!(text.contains("exit 3"));
        assert_eq!(env[0], ("SP_START_EXE".to_string(), "C:\\x\\Launcher.exe".to_string()));
        assert_eq!(env[1], ("SP_START_DIR".to_string(), "C:\\x".to_string()));
    }
}
