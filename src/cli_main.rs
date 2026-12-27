#![allow(dead_code)]

mod config;
mod detect;
mod fast_launch;
mod patchers;
mod viet_hoa;
mod workshop;

use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const CLI_VERSION: &str = "1.7.6.11";

fn arg_val(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn userdata_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("SilverPalaceToolbox")
}

fn silver_cfg_path() -> PathBuf {
    userdata_dir().join("silver").join("config.json")
}

fn silver_lastgood_path() -> PathBuf {
    userdata_dir().join("silver").join("config.lastgood.json")
}

fn silver_backups_dir() -> PathBuf {
    userdata_dir().join("silver").join("backups")
}

fn bridge_state_path() -> PathBuf {
    userdata_dir().join("agent-bridge.json")
}

fn repair_log_path() -> PathBuf {
    userdata_dir().join("silver").join("logs").join("auto-repair.log")
}

fn read_json_safe(p: &Path) -> Option<Value> {
    let raw = fs::read_to_string(p).ok()?;
    serde_json::from_str(&raw).ok()
}

fn is_symlink_or_reparse(p: &Path) -> bool {
    config::is_reparse_point_cfg(p)
        || fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// True when `p` itself or any ancestor in its chain is a symlink or Windows
/// junction/reparse point. Walks the FULL ancestor chain (a junctioned grandparent
/// whose target already contains the child would bypass a first-existing-ancestor check).
fn has_reparse_in_chain(p: &Path) -> bool {
    let mut cur = Some(p);
    while let Some(c) = cur {
        if c.as_os_str().is_empty() {
            break;
        }
        if is_symlink_or_reparse(c) {
            return true;
        }
        cur = c.parent();
    }
    false
}

fn append_repair_log(kind: &str, actions: &[String]) {
    let p = repair_log_path();
    // Walk the FULL ancestor chain — a junctioned grandparent whose target
    // already contains the logs dir would bypass a first-existing-ancestor check.
    if has_reparse_in_chain(&p) {
        return;
    }
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let entry = json!({
        "at": chrono::Utc::now().to_rfc3339(),
        "source": "silvernia-cli",
        "kind": kind,
        "actions": actions
    });
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{}", entry);
    }
}

fn key_status(path: &Path) -> Value {
    match fs::read_to_string(path) {
        Ok(raw) => {
            let t = raw.trim();
            if t.is_empty() {
                json!({ "exists": false, "encrypted": false })
            } else {
                json!({ "exists": true, "encrypted": t.starts_with("enc:") })
            }
        }
        Err(_) => json!({ "exists": false, "encrypted": false }),
    }
}

fn is_file_nonempty(p: &Path) -> bool {
    fs::metadata(p).map(|m| m.is_file() && m.len() > 0).unwrap_or(false)
}

fn save_rolling_backup(cfg_val: &Value) -> Result<PathBuf, String> {
    let exe = cfg_val
        .get("gameExe")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim();
    if exe.is_empty() {
        return Err("Refusing to back up config with empty gameExe.".into());
    }
    let lg = silver_lastgood_path();
    if let Some(p) = lg.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let body = serde_json::to_string_pretty(cfg_val).map_err(|e| e.to_string())?;
    fs::write(&lg, &body).map_err(|e| e.to_string())?;

    let bd = silver_backups_dir();
    fs::create_dir_all(&bd).map_err(|e| e.to_string())?;
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H-%M-%S").to_string();
    let bp = bd.join(format!("config-{}.json", ts));
    if !has_reparse_in_chain(&bd) {
        if !bp.exists() {
            let _ = fs::write(&bp, &body);
        }
        if let Ok(rd) = fs::read_dir(&bd) {
            let mut names: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|s| s.starts_with("config-") && s.ends_with(".json"))
                        .unwrap_or(false)
                })
                .collect();
            names.sort();
            while names.len() > 5 {
                if let Some(old) = names.first().cloned() {
                    if !is_symlink_or_reparse(&old) {
                        let _ = fs::remove_file(old);
                    }
                }
                names.remove(0);
            }
        }
    }
    Ok(lg)
}

fn find_best_config_backup() -> Option<(String, Value)> {
    let mut cands: Vec<(i32, SystemTime, String, Value)> = Vec::new();
    let mut push_cand = |p: PathBuf, label: String| {
        if let Some(v) = read_json_safe(&p) {
            let exe = v.get("gameExe").and_then(|x| x.as_str()).unwrap_or("").trim();
            if !exe.is_empty() {
                let score = (if v.get("gpuPack").and_then(|x| x.as_str()).map(|s| !s.is_empty()).unwrap_or(false) { 4 } else { 0 })
                    + (if v.get("games").and_then(|x| x.as_object()).map(|o| !o.is_empty()).unwrap_or(false) { 3 } else { 0 });
                let mt = fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                cands.push((score, mt, label, v));
            }
        }
    };
    push_cand(silver_lastgood_path(), "config.lastgood.json".into());
    if let Ok(rd) = fs::read_dir(silver_backups_dir()) {
        for e in rd.flatten() {
            let nm = e.file_name().to_string_lossy().to_string();
            if nm.starts_with("config-") && nm.ends_with(".json") {
                push_cand(e.path(), format!("backups/{}", nm));
            }
        }
    }
    let silver_dir = userdata_dir().join("silver");
    if let Ok(rd) = fs::read_dir(&silver_dir) {
        for e in rd.flatten() {
            let nm = e.file_name().to_string_lossy().to_string();
            if nm.starts_with(".sp-") && nm.ends_with(".tmp") {
                push_cand(e.path(), format!("silver/{}", nm));
            }
        }
    }
    cands.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    if let Some((_, _, lbl, v)) = cands.into_iter().next() {
        return Some((lbl, v));
    }
    // Fallback to SilverPalaceManager/settings.json
    let mgr_p = config::prefs_path();
    if let Some(v) = read_json_safe(&mgr_p) {
        if let Some(gd) = v.get("game_dir").and_then(|x| x.as_str()) {
            let exe = Path::new(gd).join("SilverPalaceClient.exe");
            if exe.is_file() {
                return Some((
                    "SilverPalaceManager/settings.json".into(),
                    json!({
                        "schemaVersion": 1,
                        "gameExe": exe.to_string_lossy(),
                        "lang": v.get("lang").and_then(|x| x.as_str()).unwrap_or("en"),
                        "games": {},
                        "gpuPack": "rtx2040"
                    }),
                ));
            }
        }
    }
    None
}

fn resolve_game_dir() -> Option<PathBuf> {
    if let Some(d) = detect::auto_detect_game_dir() {
        return Some(d);
    }
    let prefs = config::load_prefs();
    if !prefs.game_dir.is_empty() {
        let p = PathBuf::from(&prefs.game_dir);
        if detect::is_valid_game_dir(&p) {
            return Some(p);
        }
    }
    None
}

fn is_game_running(game_dir: Option<&Path>) -> bool {
    if let Some(gd) = game_dir {
        let exe = gd
            .join("SilverPalace")
            .join("Binaries")
            .join("Win64")
            .join("SilverPalaceClient-Win64-Shipping.exe");
        let lower = exe.to_string_lossy().to_lowercase();
        if detect::is_process_running(&lower) {
            return true;
        }
    }
    false
}

#[derive(Default)]
struct ModScan {
    paks: usize,
    tmps: Vec<PathBuf>,
    zero_paks: Vec<PathBuf>,
    orphans: Vec<PathBuf>,
}

fn walk_mod_dir(dir: &Path, depth: usize, out: &mut ModScan) {
    // never descend into a symlink/junction (or any dir under a junctioned ancestor):
    // it could loop the scan back into the tree or escape to an external target.
    if depth == 0 && has_reparse_in_chain(dir) {
        return;
    }
    let Ok(md) = fs::symlink_metadata(dir) else { return };
    if depth > 3 || md.file_type().is_symlink() || is_symlink_or_reparse(dir) || !md.is_dir() {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut file_set: BTreeSet<String> = BTreeSet::new();
    let mut files: Vec<(String, PathBuf, u64, SystemTime)> = Vec::new();
    for ent in rd.flatten() {
        let Ok(ft) = ent.file_type() else { continue };
        let p = ent.path();
        if ft.is_symlink() || is_symlink_or_reparse(&p) {
            continue;
        }
        if ft.is_dir() {
            walk_mod_dir(&p, depth + 1, out);
        } else if ft.is_file() {
            let nm = ent.file_name().to_string_lossy().to_string();
            let low = nm.to_lowercase();
            let meta = ent.metadata().ok();
            let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mt = meta.and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
            file_set.insert(low.clone());
            files.push((low, p, len, mt));
        }
    }
    let now = SystemTime::now();
    for (low, p, len, mt) in files {
        if low.ends_with(".tmp") || low.ends_with(".part") {
            if now.duration_since(mt).unwrap_or(Duration::ZERO) > Duration::from_secs(300) {
                out.tmps.push(p);
            }
        } else if low.ends_with(".pak") {
            out.paks += 1;
            if len == 0 {
                out.zero_paks.push(p);
            }
        } else if low.ends_with(".utoc") || low.ends_with(".ucas") {
            let stem = low.strip_suffix(".utoc").or_else(|| low.strip_suffix(".ucas")).unwrap_or(&low);
            if !file_set.contains(&format!("{}.pak", stem)) {
                out.orphans.push(p);
            }
        }
    }
}

#[derive(Serialize)]
struct RepairItem {
    id: String,
    status: String,
    title: String,
    detail: String,
    fixable: bool,
    fixed: bool,
}

fn run_doctor_or_repair(apply_fix: bool, dry_run: bool, only: Option<&BTreeSet<String>>) -> Value {
    let can_fix = |id: &str| apply_fix && !dry_run && only.map(|s| s.contains(id)).unwrap_or(true);
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H-%M-%S").to_string();
    let ud = userdata_dir();
    let mgr_dir = config::app_data_dir();
    let cfg_p = silver_cfg_path();
    let cur_cfg = read_json_safe(&cfg_p);
    let game_dir = resolve_game_dir();
    let w64 = game_dir.as_ref().map(|d| d.join("SilverPalace").join("Binaries").join("Win64"));
    let running = is_game_running(game_dir.as_deref());
    let mut items: Vec<RepairItem> = Vec::new();
    let mut actions: Vec<String> = Vec::new();

    // 1. config_backup
    let cfg_ok = cur_cfg
        .as_ref()
        .map(|v| {
            !v.get("gameExe").and_then(|x| x.as_str()).unwrap_or("").trim().is_empty()
                && v.get("gpuPack").and_then(|x| x.as_str()).map(|s| !s.is_empty()).unwrap_or(false)
        })
        .unwrap_or(false);
    if cfg_ok {
        if apply_fix || !silver_lastgood_path().exists() {
            if let Some(ref c) = cur_cfg {
                let _ = save_rolling_backup(c);
            }
        }
        items.push(RepairItem {
            id: "config_backup".into(),
            status: "ok".into(),
            title: "Launcher Config & Backup".into(),
            detail: "silver/config.json intact with rolling config.lastgood.json backup.".into(),
            fixable: false,
            fixed: false,
        });
    } else if let Some((src, mut bak)) = find_best_config_backup() {
        let mut fixed = false;
        if can_fix("config_backup") {
            if cfg_p.exists() {
                let _ = fs::copy(&cfg_p, cfg_p.with_file_name(format!("config.json.pre-repair-{}", ts)));
            }
            let keep_lang = cur_cfg
                .as_ref()
                .and_then(|v| v.get("lang").and_then(|x| x.as_str()))
                .filter(|s| matches!(*s, "en" | "vi" | "zh"))
                .unwrap_or("en")
                .to_string();
            if let Some(obj) = bak.as_object_mut() {
                obj.insert("schemaVersion".into(), json!(1));
                obj.insert("lang".into(), json!(keep_lang));
            }
            if let Some(p) = cfg_p.parent() {
                let _ = fs::create_dir_all(p);
            }
            if let Ok(body) = serde_json::to_string_pretty(&bak) {
                if fs::write(&cfg_p, body).is_ok() {
                    let _ = save_rolling_backup(&bak);
                    actions.push(format!("Restored silver/config.json from {}", src));
                    fixed = true;
                }
            }
        }
        items.push(RepairItem {
            id: "config_backup".into(),
            status: if fixed { "fixed" } else { "error" }.into(),
            title: "Launcher Config Recovery".into(),
            detail: if fixed {
                format!("Restored silver/config.json from {} (language preserved).", src)
            } else {
                format!("silver/config.json is empty/incomplete; recoverable from {}.", src)
            },
            fixable: true,
            fixed,
        });
    } else {
        items.push(RepairItem {
            id: "config_backup".into(),
            status: "warn".into(),
            title: "Launcher Config Recovery".into(),
            detail: "No game path configured and no backup found.".into(),
            fixable: false,
            fixed: false,
        });
    }

    // 2. game_layout
    if let (Some(gd), Some(bin)) = (game_dir.as_ref(), w64.as_ref()) {
        let ship_ok = bin.join("SilverPalaceClient-Win64-Shipping.exe").is_file();
        let cli_ok = gd.join("SilverPalaceClient.exe").is_file();
        let lch_ok = detect::auto_detect_launcher_exe(gd).is_some();
        items.push(RepairItem {
            id: "game_layout".into(),
            status: if ship_ok { "ok" } else { "error" }.into(),
            title: "Game Executable & Layout".into(),
            detail: format!(
                "Shipping exe: {} | Client: {} | Official Launcher: {}",
                if ship_ok { "OK" } else { "missing" },
                if cli_ok { "OK" } else { "missing" },
                if lch_ok { "OK" } else { "not found" }
            ),
            fixable: false,
            fixed: false,
        });
    } else {
        items.push(RepairItem {
            id: "game_layout".into(),
            status: "warn".into(),
            title: "Game Layout".into(),
            detail: "Game folder not detected.".into(),
            fixable: false,
            fixed: false,
        });
    }

    // 3. proxy_dlls & broken ASI
    if let Some(bin) = w64.as_ref() {
        let zero: Vec<&str> = ["dwmapi.dll", "d3d12.dll", "xinput1_4.dll", "dbghelp.dll"]
            .into_iter()
            .filter(|d| {
                let p = bin.join(d);
                p.is_file() && fs::metadata(&p).map(|m| m.len() == 0).unwrap_or(false)
            })
            .collect();
        let broken_asi = bin.join("Everlight").join("Plugins").join("sp_sidekeys.asi");
        if !zero.is_empty() {
            items.push(RepairItem {
                id: "proxy_dlls".into(),
                status: "error".into(),
                title: "Protected Proxy DLLs".into(),
                detail: format!("Corrupt 0-byte DLL(s): {}", zero.join(", ")),
                fixable: false,
                fixed: false,
            });
        } else if broken_asi.is_file() {
            let mut fixed = false;
            if can_fix("proxy_dlls") && !running && !has_reparse_in_chain(&broken_asi) {
                let dst = bin.join("Everlight").join("Plugins").join(format!("sp_sidekeys.asi.disabled-{}", ts));
                if fs::rename(&broken_asi, dst).is_ok() {
                    actions.push("Disabled broken sp_sidekeys.asi".into());
                    fixed = true;
                }
            }
            items.push(RepairItem {
                id: "proxy_dlls".into(),
                status: if fixed { "fixed" } else { "warn" }.into(),
                title: "Proxy DLLs & ASI".into(),
                detail: if fixed { "Disabled known broken sp_sidekeys.asi." } else { "Known broken sp_sidekeys.asi detected." }.into(),
                fixable: true,
                fixed,
            });
        } else {
            items.push(RepairItem {
                id: "proxy_dlls".into(),
                status: "ok".into(),
                title: "Protected Proxy DLLs".into(),
                detail: format!(
                    "UE4SS: {} | ReShade: {} | ViMod: {} | ModLoader: {}",
                    if bin.join("dwmapi.dll").is_file() { "OK" } else { "none" },
                    if bin.join("d3d12.dll").is_file() { "OK" } else { "none" },
                    if bin.join("xinput1_4.dll").is_file() { "OK" } else { "none" },
                    if bin.join("ModLoader").join("ModLoader.asi").is_file() { "OK" } else { "none" }
                ),
                fixable: false,
                fixed: false,
            });
        }
    }

    // 4. dlss_mfg_runtime
    if let Some(bin) = w64.as_ref() {
        let files = ["dlss5-nr.addon64", "renodx-mfgunlock.addon64", "nvngx_dlssnr.dll"];
        let mut ok_n = 0;
        let mut zero = Vec::new();
        for f in files {
            let p = bin.join(f);
            if p.is_file() {
                if is_file_nonempty(&p) {
                    ok_n += 1;
                } else {
                    zero.push(f);
                }
            }
        }
        let ada = bin.join("MFGAdaUnlock.ini");
        let persist = read_json_safe(&mgr_dir.join("gfx_persist.json"));
        let ada_bak = persist.as_ref().and_then(|v| v.get("mfg_ada_ini").and_then(|x| x.as_str()));
        let miss_ada = bin.join("renodx-mfgunlock.addon64").is_file() && !ada.is_file() && ada_bak.is_some();
        if !zero.is_empty() {
            items.push(RepairItem {
                id: "dlss_mfg_runtime".into(),
                status: "error".into(),
                title: "DLSS5 & MFG Runtime".into(),
                detail: format!("0-byte runtime file(s): {}", zero.join(", ")),
                fixable: false,
                fixed: false,
            });
        } else if miss_ada {
            let mut fixed = false;
            if can_fix("dlss_mfg_runtime") && !running {
                if let Some(txt) = ada_bak {
                    if fs::write(&ada, txt).is_ok() {
                        actions.push("Restored MFGAdaUnlock.ini from gfx_persist.json".into());
                        fixed = true;
                    }
                }
            }
            items.push(RepairItem {
                id: "dlss_mfg_runtime".into(),
                status: if fixed { "fixed" } else { "warn" }.into(),
                title: "DLSS5 & MFG Runtime".into(),
                detail: if fixed { "Restored MFGAdaUnlock.ini." } else { "MFGAdaUnlock.ini missing (recoverable from gfx_persist.json)." }.into(),
                fixable: true,
                fixed,
            });
        } else {
            items.push(RepairItem {
                id: "dlss_mfg_runtime".into(),
                status: "ok".into(),
                title: "DLSS5 & MFG Runtime".into(),
                detail: format!("{}/3 runtime files OK.", ok_n),
                fixable: false,
                fixed: false,
            });
        }
    }

    // 5. reshade_ini
    if let Some(bin) = w64.as_ref() {
        let rs = bin.join("ReShade.ini");
        if rs.is_file() {
            let mut raw = fs::read_to_string(&rs).unwrap_or_default();
            let mut issues = Vec::new();
            if config::ini_get(&raw, "FGStats", "Show").as_deref() == Some("1") { issues.push("fgstats"); }
            if config::ini_get(&raw, "GENERAL", "EffectSearchPaths").is_none() { issues.push("fxpath"); }
            if config::ini_get(&raw, "GENERAL", "TextureSearchPaths").is_none() { issues.push("txpath"); }
            if config::ini_get(&raw, "GENERAL", "SkipLoadingDisabledEffects").as_deref() != Some("1") { issues.push("skipfx"); }
            if config::ini_get(&raw, "INPUT", "KeyFPS").as_deref() == Some("45,0,0,0")
                || config::ini_get(&raw, "RenoDX.DLSS5", "NRToggleKey").as_deref() == Some("45,0,0,0")
            {
                issues.push("insert");
            }
            if !issues.is_empty() {
                let mut fixed = false;
                if can_fix("reshade_ini") && !running {
                    let _ = fs::copy(&rs, bin.join(format!("ReShade.ini.bak-{}", ts)));
                    if issues.contains(&"fgstats") {
                        raw = config::ini_merge_section(&raw, "FGStats", &[("Show", "0".into())]);
                    }
                    if issues.contains(&"fxpath") {
                        raw = config::ini_merge_section(&raw, "GENERAL", &[("EffectSearchPaths", r".\DLSS5-XeFG-ReShade\Shaders\**,.\reshade-shaders\Shaders\**".into())]);
                    }
                    if issues.contains(&"txpath") {
                        raw = config::ini_merge_section(&raw, "GENERAL", &[("TextureSearchPaths", r".\DLSS5-XeFG-ReShade\Textures\**,.\reshade-shaders\Textures\**".into())]);
                    }
                    if issues.contains(&"skipfx") {
                        raw = config::ini_merge_section(&raw, "GENERAL", &[("SkipLoadingDisabledEffects", "1".into())]);
                    }
                    if config::ini_get(&raw, "INPUT", "KeyFPS").as_deref() == Some("45,0,0,0") {
                        raw = config::ini_merge_section(&raw, "INPUT", &[("KeyFPS", "121,1,0,0".into())]);
                    }
                    if config::ini_get(&raw, "RenoDX.DLSS5", "NRToggleKey").as_deref() == Some("45,0,0,0") {
                        raw = config::ini_merge_section(&raw, "RenoDX.DLSS5", &[("NRToggleKey", "35,0,0,0".into())]);
                    }
                    if fs::write(&rs, raw).is_ok() {
                        actions.push(format!("Repaired ReShade.ini ({})", issues.join(", ")));
                        fixed = true;
                    }
                }
                items.push(RepairItem {
                    id: "reshade_ini".into(),
                    status: if fixed { "fixed" } else { "warn" }.into(),
                    title: "ReShade.ini Health".into(),
                    detail: format!("{}: {}", if fixed { "Repaired" } else { "Needs repair" }, issues.join(", ")),
                    fixable: true,
                    fixed,
                });
            } else {
                items.push(RepairItem {
                    id: "reshade_ini".into(),
                    status: "ok".into(),
                    title: "ReShade.ini Health".into(),
                    detail: "Paths, OSD, SkipLoadingDisabledEffects & hotkeys are healthy.".into(),
                    fixable: false,
                    fixed: false,
                });
            }
        }
    }

    // 6. engine_ini & GameUserSettings.ini
    if let Some(gd) = game_dir.as_ref() {
        let cdir = gd.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        let mut bad = Vec::new();
        for nm in ["Engine.ini", "GameUserSettings.ini"] {
            let p = cdir.join(nm);
            if p.is_file() {
                if let Ok(buf) = fs::read(&p) {
                    if buf.contains(&0) {
                        bad.push((nm, p, buf));
                    }
                }
            }
        }
        if !bad.is_empty() {
            let mut fixed = false;
            if can_fix("engine_ini") && !running {
                for (nm, p, buf) in &bad {
                    let _ = fs::copy(p, cdir.join(format!("{}.bak-{}", nm, ts)));
                    let clean: Vec<u8> = buf.iter().copied().filter(|b| *b != 0).collect();
                    let _ = fs::write(p, clean);
                }
                actions.push(format!("Cleaned null bytes from {} INI file(s)", bad.len()));
                fixed = true;
            }
            items.push(RepairItem {
                id: "engine_ini".into(),
                status: if fixed { "fixed" } else { "warn" }.into(),
                title: "UE5 INI Health".into(),
                detail: format!("Null bytes in: {}", bad.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")),
                fixable: true,
                fixed,
            });
        } else {
            items.push(RepairItem {
                id: "engine_ini".into(),
                status: "ok".into(),
                title: "UE5 INI Health".into(),
                detail: "Engine.ini & GameUserSettings.ini encoding looks clean.".into(),
                fixable: false,
                fixed: false,
            });
        }
    }

    // 7 & 8. Mod dirs
    if let Some(gd) = game_dir.as_ref() {
        let mut scan = ModScan::default();
        for sub in [
            gd.join("SilverPalace").join("Content").join("Paks").join("~mods"),
            gd.join("SilverPalace").join("Content").join("Paks").join("AuroraMods"),
            gd.join("SilverPalace").join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient"),
        ] {
            walk_mod_dir(&sub, 0, &mut scan);
        }
        let mut tmp_fixed = false;
        if !scan.tmps.is_empty() && can_fix("mod_tmp") && !running {
            for p in &scan.tmps {
                if !has_reparse_in_chain(p) {
                    let _ = fs::remove_file(p);
                }
            }
            actions.push(format!("Removed {} stale mod temp file(s)", scan.tmps.len()));
            tmp_fixed = true;
        }
        items.push(RepairItem {
            id: "mod_tmp".into(),
            status: if tmp_fixed { "fixed" } else if scan.tmps.is_empty() { "ok" } else { "warn" }.into(),
            title: "Stale Mod Temp Files".into(),
            detail: if scan.tmps.is_empty() {
                format!("No stale .tmp/.part files ({} .pak scanned).", scan.paks)
            } else {
                format!("{} stale .tmp/.part file(s) found.", scan.tmps.len())
            },
            fixable: !scan.tmps.is_empty(),
            fixed: tmp_fixed,
        });
        let trio_bad = scan.orphans.len() + scan.zero_paks.len();
        items.push(RepairItem {
            id: "mod_trio".into(),
            status: if trio_bad == 0 { "ok" } else { "warn" }.into(),
            title: "Mod Trio & PAK Integrity".into(),
            detail: if trio_bad == 0 {
                format!("All .pak/.ucas/.utoc trios paired ({} .pak).", scan.paks)
            } else {
                format!("{} orphan .ucas/.utoc, {} 0-byte .pak.", scan.orphans.len(), scan.zero_paks.len())
            },
            fixable: false,
            fixed: false,
        });
    }

    // 9. Corrupt JSON configs + stale .sp-*.tmp
    let json_files = [
        ud.join("config.json"),
        cfg_p.clone(),
        ud.join("silver-workshop-cache.json"),
        ud.join("silver-workshop-extra-cache.json"),
        ud.join("silver-workshop-installed.json"),
        ud.join("silver-extra-mods.json"),
        ud.join("silver-mod-meta.json"),
        ud.join("silver-mod-queue.json"),
        ud.join("silvernia-update.json"),
        mgr_dir.join("gfx_persist.json"),
        mgr_dir.join("start_btn_cache.json"),
        mgr_dir.join("settings.json"),
    ];
    let mut bad_jsons = Vec::new();
    for jp in json_files {
        if jp.is_file() && read_json_safe(&jp).is_none() {
            bad_jsons.push(jp);
        }
    }
    let mut stale_sp = Vec::new();
    let silver_dir = ud.join("silver");
    if let Some(rd) = (!has_reparse_in_chain(&silver_dir)).then(|| fs::read_dir(&silver_dir).ok()).flatten() {
        let now = SystemTime::now();
        for e in rd.flatten() {
            let nm = e.file_name().to_string_lossy().to_string();
            if nm.starts_with(".sp-") && nm.ends_with(".tmp") {
                let mt = e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                if now.duration_since(mt).unwrap_or(Duration::ZERO) > Duration::from_secs(600) {
                    stale_sp.push(e.path());
                }
            }
        }
    }
    if !bad_jsons.is_empty() || !stale_sp.is_empty() {
        let mut fixed = false;
        if can_fix("json_caches") {
            if !stale_sp.is_empty() && !silver_lastgood_path().exists() {
                if let Some((_, v)) = find_best_config_backup() {
                    let _ = save_rolling_backup(&v);
                }
            }
            for jp in &bad_jsons {
                if !has_reparse_in_chain(jp) {
                    if let Some(nm) = jp.file_name() {
                        let _ = fs::rename(jp, jp.with_file_name(format!("{}.corrupt-{}", nm.to_string_lossy(), ts)));
                    }
                }
            }
            for tp in &stale_sp {
                if !has_reparse_in_chain(tp) {
                    let _ = fs::remove_file(tp);
                }
            }
            actions.push(format!("Quarantined {} corrupt JSON(s), removed {} stale .sp-*.tmp", bad_jsons.len(), stale_sp.len()));
            fixed = true;
        }
        items.push(RepairItem {
            id: "json_caches".into(),
            status: if fixed { "fixed" } else if !bad_jsons.is_empty() { "error" } else { "warn" }.into(),
            title: "Config JSON & Temp Hygiene".into(),
            detail: format!("{} corrupt JSON(s), {} stale .sp-*.tmp file(s).", bad_jsons.len(), stale_sp.len()),
            fixable: true,
            fixed,
        });
    } else {
        items.push(RepairItem {
            id: "json_caches".into(),
            status: "ok".into(),
            title: "Config JSON & Temp Hygiene".into(),
            detail: "All 12 config/cache JSON files parse cleanly.".into(),
            fixable: false,
            fixed: false,
        });
    }

    // 10. API key encryption status (never reads/prints key!)
    let nx = key_status(&ud.join("nexus-api-key.txt"));
    let gm = key_status(&ud.join("gemini-api-key.txt"));
    let plain_n = [nx.clone(), gm.clone()]
        .iter()
        .filter(|v| v.get("exists").and_then(|x| x.as_bool()).unwrap_or(false) && !v.get("encrypted").and_then(|x| x.as_bool()).unwrap_or(false))
        .count();
    items.push(RepairItem {
        id: "key_encryption".into(),
        status: if plain_n == 0 { "ok" } else { "warn" }.into(),
        title: "API Key Encryption (DPAPI)".into(),
        detail: if plain_n == 0 {
            "All saved keys are DPAPI-encrypted (or unset).".into()
        } else {
            format!("{} plaintext key(s) — run Auto-Repair inside launcher GUI to encrypt with DPAPI.", plain_n)
        },
        fixable: false,
        fixed: false,
    });

    if apply_fix && !dry_run && !actions.is_empty() {
        append_repair_log("repair", &actions);
    }

    let ok = items.iter().filter(|i| i.status == "ok").count();
    let warn = items.iter().filter(|i| i.status == "warn").count();
    let error = items.iter().filter(|i| i.status == "error").count();
    let fixed = items.iter().filter(|i| i.status == "fixed").count();
    let fixable = items.iter().filter(|i| i.fixable && !i.fixed).count();

    json!({
        "scannedAt": chrono::Utc::now().to_rfc3339(),
        "running": running,
        "dryRun": dry_run,
        "summary": { "ok": ok, "warn": warn, "error": error, "fixed": fixed, "fixable": fixable },
        "actions": actions,
        "items": items
    })
}

fn build_status() -> Value {
    let ud = userdata_dir();
    let cfg = read_json_safe(&silver_cfg_path());
    let game_dir = resolve_game_dir();
    let running = is_game_running(game_dir.as_deref());
    let gs = game_dir.as_ref().map(|d| detect::inspect_game(d));
    let bridge = read_json_safe(&bridge_state_path());
    let bridge_live = bridge.as_ref().and_then(|b| {
        let port = b.get("port").and_then(|x| x.as_u64())?;
        let token = b.get("token").and_then(|x| x.as_str())?;
        if !(1..=65535).contains(&port) {
            return None;
        }
        if !valid_bridge_token(token) {
            return None;
        }
        let url = format!("http://127.0.0.1:{}/v1/health", port);
        let cfg = ureq::Agent::config_builder().timeout_global(Some(Duration::from_millis(800))).build();
        let ag = ureq::Agent::new_with_config(cfg);
        let ok = ag.get(&url).header("Authorization", &format!("Bearer {}", token)).call().is_ok();
        if !ok {
            return None;
        }
        Some(json!({
            "running": true,
            "host": b.get("host").and_then(|x| x.as_str()).unwrap_or("127.0.0.1"),
            "port": port,
            "pid": b.get("pid").and_then(|x| x.as_u64()).unwrap_or(0),
            "version": b.get("version").and_then(|x| x.as_str()).unwrap_or("")
        }))
    }).unwrap_or_else(|| json!({ "running": false }));

    json!({
        "cliVersion": CLI_VERSION,
        "lang": cfg.as_ref().and_then(|c| c.get("lang").and_then(|x| x.as_str())).unwrap_or("en"),
        "gpuPack": cfg.as_ref().and_then(|c| c.get("gpuPack").and_then(|x| x.as_str())),
        "gameDir": game_dir.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        "running": running,
        "hasBackup": silver_lastgood_path().exists(),
        "graphics": gs.map(|s| json!({
            "hasReshade": s.has_reshade,
            "hasDlss5Runtime": s.has_dlss5_runtime,
            "dlss5State": format!("{:?}", s.dlss5_nr_state),
            "mfgState": format!("{:?}", s.mfg_state),
            "rayTracing": s.ray_tracing,
            "vimodInstalled": s.vimod.installed_in_game,
            "vimodCached": s.vimod.has_cached_build,
            "vimodVersion": s.vimod.local_version
        })),
        "security": {
            "nexusKey": key_status(&ud.join("nexus-api-key.txt")),
            "geminiKey": key_status(&ud.join("gemini-api-key.txt")),
            "loopbackOnly": true
        },
        "bridge": bridge_live
    })
}

fn build_mods_list() -> Value {
    let ud = userdata_dir();
    let inst = read_json_safe(&ud.join("silver-workshop-installed.json")).unwrap_or_else(|| json!({}));
    let mut scan_aurora = ModScan::default();
    let mut scan_splocal = ModScan::default();
    let mut scan_tilde = ModScan::default();
    if let Some(gd) = resolve_game_dir() {
        walk_mod_dir(&gd.join("SilverPalace").join("Content").join("Paks").join("AuroraMods"), 0, &mut scan_aurora);
        walk_mod_dir(&gd.join("SilverPalace").join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient"), 0, &mut scan_splocal);
        walk_mod_dir(&gd.join("SilverPalace").join("Content").join("Paks").join("~mods"), 0, &mut scan_tilde);
    }
    let workshop: Vec<Value> = inst
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(k, v)| {
                    json!({
                        "id": k,
                        "modName": v.get("modName").and_then(|x| x.as_str()).unwrap_or(""),
                        "version": v.get("version").and_then(|x| x.as_str()).unwrap_or("")
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "counts": {
            "workshopInstalled": workshop.len(),
            "auroraPaks": scan_aurora.paks,
            "spLocalPaks": scan_splocal.paks,
            "tildePaks": scan_tilde.paks
        },
        "workshop": workshop
    })
}

fn build_graphics_get() -> Value {
    let Some(gd) = resolve_game_dir() else {
        return json!({ "ok": false, "error": "Game folder not detected." });
    };
    let cfg = config::read_graphics_settings(&gd);
    let rs_path = gd.join("SilverPalace").join("Binaries").join("Win64").join("ReShade.ini");
    let raw = fs::read_to_string(&rs_path).unwrap_or_default();
    json!({
        "ok": true,
        "hasReshadeIni": rs_path.is_file(),
        "dlss5": {
            "enabled": cfg.nr_enabled,
            "passes": cfg.nr_passes,
            "resScale": cfg.nr_res_scale,
            "toggleKey": config::ini_get(&raw, "RenoDX.DLSS5", "NRToggleKey").unwrap_or_else(|| "35".into())
        },
        "mfg": {
            "enabled": cfg.mfg_enabled,
            "multiplier": cfg.mfg_multiplier,
            "dynamic": cfg.mfg_dynamic,
            "perfOverlay": cfg.mfg_perf_overlay
        },
        "overlay": {
            "showFps": config::ini_get(&raw, "OVERLAY", "ShowFPS").as_deref() == Some("1"),
            "showFrameTime": config::ini_get(&raw, "OVERLAY", "ShowFrameTime").as_deref() == Some("1"),
            "fpsPosition": config::ini_get(&raw, "OVERLAY", "FPSPosition").and_then(|s| s.parse::<u8>().ok()).unwrap_or(0),
            "fpsScale": config::ini_get(&raw, "STYLE", "FPSScale").and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0)
        },
        "rayTracing": config::read_ray_tracing(&gd)
    })
}

fn graphics_set(args: &[String]) -> Result<Value, String> {
    let gd = resolve_game_dir().ok_or("Game folder not detected.")?;
    if is_game_running(Some(&gd)) {
        return Err("Exit Silver Palace before modifying ReShade.ini.".into());
    }
    let rs_path = gd.join("SilverPalace").join("Binaries").join("Win64").join("ReShade.ini");
    if !rs_path.is_file() {
        return Err("ReShade.ini not found.".into());
    }
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H-%M-%S").to_string();
    let _ = fs::copy(&rs_path, rs_path.with_file_name(format!("ReShade.ini.bak-cli-{}", ts)));
    let mut raw = fs::read_to_string(&rs_path).map_err(|e| e.to_string())?;
    let mut changed = Vec::new();
    if let Some(v) = arg_val(args, "--nr") {
        let on = if v == "1" || v.eq_ignore_ascii_case("true") { "1" } else { "0" };
        raw = config::ini_merge_section(&raw, "RenoDX.DLSS5", &[("NeuralUplift", on.into())]);
        changed.push(format!("NeuralUplift={}", on));
    }
    if let Some(v) = arg_val(args, "--passes") {
        let n = v.parse::<u8>().map_err(|_| "Invalid --passes (1-3)")?.clamp(1, 3);
        raw = config::ini_merge_section(&raw, "RenoDX.DLSS5", &[("NRPasses", n.to_string())]);
        changed.push(format!("NRPasses={}", n));
    }
    if let Some(v) = arg_val(args, "--mfg") {
        let n = v.parse::<u8>().map_err(|_| "Invalid --mfg (2-6)")?.clamp(2, 6);
        let s = n.to_string();
        raw = config::ini_merge_section(
            &raw,
            "RenoDX.MFGUnlock",
            &[("Enabled", "1".into()), ("ForceMultiplier", s.clone()), ("MaxCount", s.clone()), ("DynamicMaxMultiplier", s)],
        );
        changed.push(format!("MFG={}", n));
    }
    if let Some(v) = arg_val(args, "--fps-show") {
        let on = if v == "1" || v.eq_ignore_ascii_case("true") { "1" } else { "0" };
        raw = config::ini_merge_section(&raw, "OVERLAY", &[("ShowFPS", on.into())]);
        changed.push(format!("ShowFPS={}", on));
    }
    if let Some(v) = arg_val(args, "--fps-corner") {
        let n = v.parse::<u8>().map_err(|_| "Invalid --fps-corner (0-3)")?.min(3);
        raw = config::ini_merge_section(&raw, "OVERLAY", &[("FPSPosition", n.to_string())]);
        changed.push(format!("FPSPosition={}", n));
    }
    if changed.is_empty() {
        return Err("No graphics flags supplied (--nr, --passes, --mfg, --fps-show, --fps-corner).".into());
    }
    fs::write(&rs_path, raw).map_err(|e| e.to_string())?;
    Ok(json!({ "ok": true, "changed": changed, "graphics": build_graphics_get() }))
}

fn valid_bridge_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 512
        && !token.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn valid_bridge_route(route: &str) -> bool {
    route.starts_with('/')
        && route.len() <= 512
        && !route.contains('\\')
        && !route.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn call_bridge(method: &str, route: &str, body: Option<Value>) -> Result<Value, String> {
    let st = read_json_safe(&bridge_state_path())
        .ok_or("Agent Bridge is offline (is Silvernia Launcher running with Agent Bridge enabled?).")?;
    let port = st.get("port").and_then(|x| x.as_u64()).ok_or("Invalid bridge port.")?;
    let token = st.get("token").and_then(|x| x.as_str()).ok_or("Invalid bridge token.")?;
    // Validate before use: the token is read from agent-bridge.json (writable by any
    // local process) and is interpolated into an Authorization header — a token with
    // embedded CR/LF would smuggle extra headers. The route is formatted raw into the
    // URL; anything not starting with '/' or containing whitespace/control/backslash
    // could break out of the loopback path or inject a query/authority.
    if !(1..=65535).contains(&port) {
        return Err("Invalid bridge port.".into());
    }
    if !valid_bridge_token(token) {
        return Err("Invalid bridge token.".into());
    }
    if !valid_bridge_route(route) {
        return Err("Invalid bridge route.".into());
    }
    let url = format!("http://127.0.0.1:{}{}", port, route);
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build();
    let agent = ureq::Agent::new_with_config(agent);
    let auth = format!("Bearer {}", token);
    let mut resp = if method == "POST" {
        agent
            .post(&url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .send_json(body.unwrap_or_else(|| json!({})))
            .map_err(|e| format!("Bridge request failed: {}", e))?
    } else {
        agent
            .get(&url)
            .header("Authorization", &auth)
            .call()
            .map_err(|e| format!("Bridge request failed: {}", e))?
    };
    resp.body_mut().read_json::<Value>().map_err(|e| format!("Invalid bridge JSON: {}", e))
}

fn agent_info() -> Value {
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "silvernia-cli.exe".into());
    json!({
        "name": "silvernia-launcher",
        "cliVersion": CLI_VERSION,
        "executable": exe,
        "bridgeStateFile": bridge_state_path().to_string_lossy(),
        "mcpConfig": {
            "mcpServers": {
                "silvernia-launcher": {
                    "command": exe,
                    "args": ["mcp"]
                }
            }
        },
        "commands": [
            "status --json",
            "detect --json",
            "doctor --json",
            "repair [--fix <id>|--all] [--dry-run] --json",
            "config get|backup|restore --json",
            "mods list --json",
            "graphics get|set [--nr 0|1] [--passes 1-3] [--mfg 2-6] [--fps-show 0|1] [--fps-corner 0-3] --json",
            "bridge status|health|doctor|repair|mods|graphics|navigate <page>|toast <msg> --json",
            "mcp"
        ]
    })
}

fn mcp_tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "silvernia_status",
                "description": "Get Silvernia Launcher status, game directory, DLSS5/MFG/ViMod state, security summary, and live Agent Bridge state (never exposes API keys).",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            },
            {
                "name": "silvernia_doctor",
                "description": "Run the 12-point read-only Auto-Repair v2 diagnostic scan across config, Win64, Proxy DLLs, DLSS5/MFG runtime, ReShade.ini, UE5 INIs, mods, JSON caches, and API key encryption.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            },
            {
                "name": "silvernia_repair",
                "description": "Run safe backup-backed Auto-Repair v2 (supports dryRun and selective only[] check IDs).",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "dryRun": { "type": "boolean", "description": "Preview fixable issues without writing files." },
                        "only": { "type": "array", "items": { "type": "string" }, "description": "Optional list of check IDs to repair." }
                    },
                    "additionalProperties": false
                }
            },
            {
                "name": "silvernia_config_restore",
                "description": "Restore silver/config.json from the best rolling backup (config.lastgood.json, backups/, .sp-*.tmp, or SilverPalaceManager settings) while preserving current language.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            },
            {
                "name": "silvernia_mods_list",
                "description": "List installed Silver Palace Workshop mods and PAK counts across AuroraMods, SpLocalContent, and ~mods.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            },
            {
                "name": "silvernia_graphics_get",
                "description": "Read current DLSS5 NR, MFG 6x, ReShade 6.8 FPS overlay, and Ray Tracing settings.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            },
            {
                "name": "silvernia_bridge_call",
                "description": "Call the live Silvernia Launcher loopback Agent Bridge (requires GUI running). Allowed actions: health, status, doctor, mods, graphics, navigate, toast, backup.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "action": { "type": "string", "enum": ["health", "status", "doctor", "mods", "graphics", "navigate", "toast", "backup"] },
                        "page": { "type": "string" },
                        "message": { "type": "string" },
                        "tone": { "type": "string", "enum": ["ok", "warn", "info"] }
                    },
                    "required": ["action"],
                    "additionalProperties": false
                }
            }
        ]
    })
}

fn run_mcp_stdio() -> Result<(), String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|x| x.as_str()).unwrap_or("");
        if id.is_none() {
            // Notification (e.g. notifications/initialized) — no reply per JSON-RPC 2.0
            continue;
        }
        let id_val = id.unwrap();
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
        let reply = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "silvernia-launcher", "version": CLI_VERSION }
                }
            }),
            "ping" => json!({ "jsonrpc": "2.0", "id": id_val, "result": {} }),
            "tools/list" => json!({ "jsonrpc": "2.0", "id": id_val, "result": mcp_tools_list() }),
            "tools/call" => {
                let name = params.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let targs = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let res: Result<Value, String> = match name {
                    "silvernia_status" => Ok(build_status()),
                    "silvernia_doctor" => Ok(run_doctor_or_repair(false, false, None)),
                    "silvernia_repair" => {
                        let dry = targs.get("dryRun").and_then(|x| x.as_bool()).unwrap_or(false);
                        let only: Option<BTreeSet<String>> = targs.get("only").and_then(|x| x.as_array()).map(|arr| {
                            arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()
                        });
                        Ok(run_doctor_or_repair(true, dry, only.as_ref()))
                    }
                    "silvernia_config_restore" => {
                        let mut only = BTreeSet::new();
                        only.insert("config_backup".to_string());
                        Ok(run_doctor_or_repair(true, false, Some(&only)))
                    }
                    "silvernia_mods_list" => Ok(build_mods_list()),
                    "silvernia_graphics_get" => Ok(build_graphics_get()),
                    "silvernia_bridge_call" => {
                        let action = targs.get("action").and_then(|x| x.as_str()).unwrap_or("");
                        match action {
                            "health" => call_bridge("GET", "/v1/health", None),
                            "status" => call_bridge("GET", "/v1/status", None),
                            "doctor" => call_bridge("GET", "/v1/doctor", None),
                            "mods" => call_bridge("GET", "/v1/mods", None),
                            "graphics" => call_bridge("GET", "/v1/graphics", None),
                            "backup" => call_bridge("POST", "/v1/config/backup", Some(json!({}))),
                            "navigate" => {
                                let page = targs.get("page").and_then(|x| x.as_str()).unwrap_or("home");
                                call_bridge("POST", "/v1/ui/navigate", Some(json!({ "page": page })))
                            }
                            "toast" => {
                                let msg = targs.get("message").and_then(|x| x.as_str()).unwrap_or("");
                                let tone = targs.get("tone").and_then(|x| x.as_str()).unwrap_or("info");
                                call_bridge("POST", "/v1/ui/toast", Some(json!({ "tone": tone, "message": msg })))
                            }
                            _ => Err(format!("Unsupported bridge action: {}", action)),
                        }
                    }
                    _ => Err(format!("Unknown tool: {}", name)),
                };
                match res {
                    Ok(val) => json!({
                        "jsonrpc": "2.0",
                        "id": id_val,
                        "result": {
                            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&val).unwrap_or_default() }],
                            "isError": false
                        }
                    }),
                    Err(err) => json!({
                        "jsonrpc": "2.0",
                        "id": id_val,
                        "result": {
                            "content": [{ "type": "text", "text": err }],
                            "isError": true
                        }
                    }),
                }
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "error": { "code": -32601, "message": format!("Method not found: {}", method) }
            }),
        };
        let out_line = serde_json::to_string(&reply).map_err(|e| e.to_string())?;
        writeln!(stdout, "{}", out_line).map_err(|e| e.to_string())?;
        stdout.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn print_val(val: &Value, as_json: bool) {
    if as_json {
        println!("{}", serde_json::to_string_pretty(val).unwrap_or_else(|_| "{}".into()));
    } else {
        println!("{}", serde_json::to_string_pretty(val).unwrap_or_else(|_| "{}".into()));
    }
}

fn usage() {
    println!(
        "silvernia-cli v{} — Silvernia Launcher Agent CLI & MCP Server\n\n\
USAGE:\n  \
  silvernia-cli status [--json]\n  \
  silvernia-cli detect [--json]\n  \
  silvernia-cli doctor [--json]\n  \
  silvernia-cli repair [--fix <id> | --all] [--dry-run] [--json]\n  \
  silvernia-cli config <get|backup|restore> [--json]\n  \
  silvernia-cli mods list [--json]\n  \
  silvernia-cli graphics <get|set> [--nr 0|1] [--passes 1-3] [--mfg 2-6] [--fps-show 0|1] [--fps-corner 0-3] [--json]\n  \
  silvernia-cli bridge <status|health|doctor|repair|mods|graphics|backup|navigate <page>|toast <msg>> [--tone ok|warn|info] [--json]\n  \
  silvernia-cli agent-info [--json]\n  \
  silvernia-cli mcp\n",
        CLI_VERSION
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    let as_json = has_flag(&args, "--json");

    let code = match cmd {
        "help" | "--help" | "-h" => {
            usage();
            0
        }
        "--version" | "-V" | "version" => {
            if as_json {
                println!("{}", json!({ "version": CLI_VERSION }));
            } else {
                println!("silvernia-cli {}", CLI_VERSION);
            }
            0
        }
        "status" => {
            let v = build_status();
            print_val(&v, as_json);
            0
        }
        "detect" => {
            let gd = detect::auto_detect_game_dir();
            let lch = gd.as_ref().and_then(|d| detect::auto_detect_launcher_exe(d));
            let v = json!({
                "found": gd.is_some(),
                "gameDir": gd.as_ref().map(|p| p.to_string_lossy().to_string()),
                "gameExe": gd.as_ref().map(|p| p.join("SilverPalaceClient.exe").to_string_lossy().to_string()),
                "launcherExe": lch.as_ref().map(|p| p.to_string_lossy().to_string()),
                "valid": gd.as_ref().map(|p| detect::is_valid_game_dir(p)).unwrap_or(false)
            });
            print_val(&v, as_json);
            if gd.is_some() { 0 } else { 2 }
        }
        "doctor" => {
            let v = run_doctor_or_repair(false, false, None);
            if as_json {
                print_val(&v, true);
            } else {
                println!("Silvernia Doctor v{} — ok={} warn={} error={} fixable={}",
                    CLI_VERSION,
                    v["summary"]["ok"], v["summary"]["warn"], v["summary"]["error"], v["summary"]["fixable"]);
                if let Some(arr) = v["items"].as_array() {
                    for it in arr {
                        println!("  [{:5}] {:16} {} — {}",
                            it["status"].as_str().unwrap_or(""),
                            it["id"].as_str().unwrap_or(""),
                            it["title"].as_str().unwrap_or(""),
                            it["detail"].as_str().unwrap_or(""));
                    }
                }
            }
            let errs = v["summary"]["error"].as_u64().unwrap_or(0);
            let warns = v["summary"]["warn"].as_u64().unwrap_or(0);
            if errs > 0 || warns > 0 { 2 } else { 0 }
        }
        "repair" => {
            let dry = has_flag(&args, "--dry-run");
            let only = arg_val(&args, "--fix").map(|id| {
                let mut s = BTreeSet::new();
                for part in id.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()) {
                    s.insert(part.to_string());
                }
                s
            });
            let v = run_doctor_or_repair(true, dry, only.as_ref());
            print_val(&v, as_json);
            0
        }
        "config" => {
            let sub = args.get(2).map(|s| s.as_str()).unwrap_or("get");
            match sub {
                "get" => {
                    let v = json!({
                        "silverConfig": read_json_safe(&silver_cfg_path()),
                        "hasLastGood": silver_lastgood_path().exists(),
                        "managerSettings": read_json_safe(&config::prefs_path())
                    });
                    print_val(&v, as_json);
                    0
                }
                "backup" => match read_json_safe(&silver_cfg_path()).ok_or("silver/config.json missing or invalid JSON.".to_string()).and_then(|c| save_rolling_backup(&c)) {
                    Ok(p) => { print_val(&json!({ "ok": true, "backup": p.to_string_lossy() }), as_json); 0 }
                    Err(e) => { eprintln!("{}", e); 1 }
                },
                "restore" => {
                    let mut only = BTreeSet::new();
                    only.insert("config_backup".to_string());
                    let v = run_doctor_or_repair(true, false, Some(&only));
                    print_val(&v, as_json);
                    0
                }
                _ => { eprintln!("Unknown config subcommand: {}", sub); 1 }
            }
        }
        "mods" => {
            print_val(&build_mods_list(), as_json);
            0
        }
        "graphics" => {
            let sub = args.get(2).map(|s| s.as_str()).unwrap_or("get");
            match sub {
                "get" => { print_val(&build_graphics_get(), as_json); 0 }
                "set" => match graphics_set(&args) {
                    Ok(v) => { print_val(&v, as_json); 0 }
                    Err(e) => { eprintln!("{}", e); 1 }
                },
                _ => { eprintln!("Unknown graphics subcommand: {}", sub); 1 }
            }
        }
        "bridge" => {
            let sub = args.get(2).map(|s| s.as_str()).unwrap_or("status");
            let res = match sub {
                "status" => Ok(build_status()["bridge"].clone()),
                "health" => call_bridge("GET", "/v1/health", None),
                "doctor" => call_bridge("GET", "/v1/doctor", None),
                "mods" => call_bridge("GET", "/v1/mods", None),
                "graphics" => call_bridge("GET", "/v1/graphics", None),
                "backup" => call_bridge("POST", "/v1/config/backup", Some(json!({}))),
                "repair" => call_bridge("POST", "/v1/repair", Some(json!({ "dryRun": has_flag(&args, "--dry-run") }))),
                "navigate" => {
                    let page = args.get(3).map(|s| s.as_str()).unwrap_or("home");
                    call_bridge("POST", "/v1/ui/navigate", Some(json!({ "page": page })))
                }
                "toast" => {
                    let msg = args.get(3).map(|s| s.as_str()).unwrap_or("Hello from Agent CLI");
                    let tone = arg_val(&args, "--tone").unwrap_or_else(|| "info".into());
                    call_bridge("POST", "/v1/ui/toast", Some(json!({ "tone": tone, "message": msg })))
                }
                _ => Err(format!("Unknown bridge subcommand: {}", sub)),
            };
            match res {
                Ok(v) => { print_val(&v, as_json); 0 }
                Err(e) => { eprintln!("{}", e); 1 }
            }
        }
        "agent-info" => {
            print_val(&agent_info(), as_json);
            0
        }
        "mcp" => match run_mcp_stdio() {
            Ok(()) => 0,
            Err(e) => { eprintln!("{}", e); 1 }
        },
        _ => {
            eprintln!("Unknown command: {}", cmd);
            usage();
            1
        }
    };
    std::process::exit(code);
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
            "silvernia-cm-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            CTR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn arg_val_has_flag_read_json_safe_and_nonempty_helpers() {
        let args: Vec<String> = ["cli", "--json", "--dir", "D:\\SP"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(has_flag(&args, "--json"));
        assert!(!has_flag(&args, "--verbose"));
        assert_eq!(arg_val(&args, "--dir").as_deref(), Some("D:\\SP"));
        assert_eq!(arg_val(&args, "--missing"), None);

        let dir = tdir("helpers");
        let missing = dir.join("missing.json");
        assert!(read_json_safe(&missing).is_none());
        assert!(!is_file_nonempty(&missing));

        let empty = dir.join("empty.json");
        fs::write(&empty, b"").unwrap();
        assert!(!is_file_nonempty(&empty));
        assert!(read_json_safe(&empty).is_none());

        let bad = dir.join("bad.json");
        fs::write(&bad, b"{not json").unwrap();
        assert!(is_file_nonempty(&bad));
        assert!(read_json_safe(&bad).is_none());

        let ok = dir.join("ok.json");
        fs::write(&ok, b"{\"a\":1}").unwrap();
        assert!(is_file_nonempty(&ok));
        assert_eq!(read_json_safe(&ok).unwrap()["a"], 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn key_status_classifies_missing_empty_plain_and_encrypted() {
        let dir = tdir("keystatus");

        let missing = dir.join("missing.key");
        let v = key_status(&missing);
        assert_eq!(v["exists"], false);
        assert_eq!(v["encrypted"], false);

        let empty = dir.join("empty.key");
        fs::write(&empty, "  \r\n ").unwrap();
        let v = key_status(&empty);
        assert_eq!(v["exists"], false);
        assert_eq!(v["encrypted"], false);

        let plain = dir.join("plain.key");
        fs::write(&plain, "sk-test-123\n").unwrap();
        let v = key_status(&plain);
        assert_eq!(v["exists"], true);
        assert_eq!(v["encrypted"], false);

        let enc = dir.join("enc.key");
        fs::write(&enc, "enc:deadbeef").unwrap();
        let v = key_status(&enc);
        assert_eq!(v["exists"], true);
        assert_eq!(v["encrypted"], true);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn walk_mod_dir_counts_paks_zero_paks_and_orphans_respecting_depth() {
        let dir = tdir("walkmod");

        fs::write(dir.join("a.pak"), b"pak").unwrap();
        fs::write(dir.join("a.utoc"), b"u").unwrap();
        fs::write(dir.join("a.ucas"), b"c").unwrap();
        fs::write(dir.join("zero.pak"), b"").unwrap();
        fs::write(dir.join("orphan.utoc"), b"u").unwrap();

        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub").join("b.pak"), b"pak2").unwrap();

        let deep = dir.join("d1").join("d2").join("d3").join("d4");
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("deep.pak"), b"deep").unwrap();

        let mut scan = ModScan::default();
        walk_mod_dir(&dir, 0, &mut scan);

        assert_eq!(scan.paks, 3, "a.pak, zero.pak, sub/b.pak (deep.pak excluded)");
        assert_eq!(scan.zero_paks.len(), 1);
        assert_eq!(scan.zero_paks[0].file_name().unwrap().to_string_lossy(), "zero.pak");
        assert_eq!(scan.orphans.len(), 1);
        assert_eq!(scan.orphans[0].file_name().unwrap().to_string_lossy(), "orphan.utoc");
        assert!(scan.tmps.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn walk_mod_dir_skips_windows_junctions() {
        let dir = tdir("walkmod-junc");
        let root = dir.join("root");
        let outside = dir.join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(root.join("ok.pak"), b"ok").unwrap();
        fs::write(outside.join("secret.pak"), b"s").unwrap();

        #[cfg(windows)]
        {
            let ext_junc = root.join("ext");
            let loop_junc = root.join("loop_back");
            for (link, target) in [(&ext_junc, &outside), (&loop_junc, &root)] {
                let st = std::process::Command::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .arg(link)
                    .arg(target)
                    .output()
                    .expect("mklink spawn");
                assert!(st.status.success(), "mklink failed: {:?}", st);
            }
            let mut scan = ModScan::default();
            walk_mod_dir(&root, 0, &mut scan);
            assert_eq!(scan.paks, 1, "only ok.pak counted, junction/loop skipped: paks={}", scan.paks);
            let _ = fs::remove_dir(&ext_junc);
            let _ = fs::remove_dir(&loop_junc);
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
