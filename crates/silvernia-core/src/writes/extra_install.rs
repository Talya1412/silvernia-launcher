//! `_wsInstallExtraFromPath` — install an archive/file into the extra-mods
//! registry (`silver-extra-mods.json` + `silver-extra-mods/<id>/` store).
//! Detection priority asi -> lua -> win64-dll -> ini -> readme ini-patch -> tool-exe,
//! exactly as Electron 1.7.6.11.
use crate::mods::{ModsError, ModsResult};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn core_protected() -> &'static [&'static str] {
    &["dbghelp.dll", "d3d12.dll", "dxgi.dll", "dwmapi.dll", "xinput1_4.dll", "everlight.asi", "sp_pak_mount.asi", "renodx-mfgunlock.addon64", "dlss5-nr.addon64", "nvngx_dlss.dll", "nvngx_dlssg.dll", "nvngx_dlssnr.dll", "sl.interposer.dll", "sl.dlss_g.dll", "sl.common.dll", "sl.reflex.dll", "reshade.ini"]
}
pub fn sideload_shims() -> &'static [&'static str] {
    &["winmm.dll", "version.dll", "dinput8.dll", "dsound.dll", "dwmapi.dll", "xinput1_3.dll", "xinput1_4.dll", "dbghelp.dll"]
}
pub fn broken_asis() -> &'static [&'static str] {
    &["sp_sidekeys.asi"]
}

#[derive(Clone)]
pub struct XFile {
    pub rel: String,
    pub full: PathBuf,
    pub name: String,
    pub target_kind: String,
    pub target_rel: String,
    pub ini_entries: Option<Value>,
    pub ue4ss_mod_name: Option<String>,
}

fn dir_of(rel: &str) -> &str {
    match rel.rfind('/') {
        Some(i) => &rel[..i],
        None => "",
    }
}

fn ext_is(name: &str, pat: &str) -> bool {
    regex::Regex::new(pat).unwrap().is_match(name)
}

/// `_wsDetectIni` — filename map then content sniff.
pub fn detect_ini(name: &str, full: &Path) -> Option<(String, String)> {
    let low = name.to_lowercase();
    let mapped = match low.as_str() {
        "input.ini" => Some("Input.ini"),
        "engine.ini" => Some("Engine.ini"),
        "gameusersettings.ini" => Some("GameUserSettings.ini"),
        "scalability.ini" => Some("Scalability.ini"),
        "game.ini" => Some("Game.ini"),
        _ => None,
    };
    if let Some(m) = mapped {
        return Some(("ue5-ini".into(), m.into()));
    }
    let txt = std::fs::read_to_string(full).unwrap_or_default();
    let has = |pat: &str| regex::Regex::new(pat).unwrap().is_match(&txt);
    if has(r"(?m)^Techniques\s*=") || has(r"(?m)^PreprocessorDefinitions\s*=") {
        return Some(("reshade-ini".into(), name.into()));
    }
    if has(r"(?i)\[/Script/Engine\.InputSettings\]|ActionMappings=|AxisMappings=") {
        return Some(("ue5-ini".into(), "Input.ini".into()));
    }
    if has(r"(?i)\[/Script/Engine\.RendererSettings\]|\[SystemSettings\]|\[ConsoleVariables\]") {
        return Some(("ue5-ini".into(), "Engine.ini".into()));
    }
    None
}

/// `_wsParseReadmeIniPatch`: find a target ini mention plus [Section] key=value
/// blocks; capped at 64 KiB of readme text.
pub fn parse_readme_ini_patch(txt: &str) -> Option<Value> {
    if txt.is_empty() || txt.len() > 65536 {
        return None;
    }
    let tgt = regex::Regex::new(r"(?i)\b(Engine|Input|GameUserSettings|Scalability)\.ini\b").unwrap();
    let m = tgt.captures(txt)?;
    let target_rel = format!("{}.ini", match m[1].to_lowercase().as_str() {
        "engine" => "Engine",
        "input" => "Input",
        "gameusersettings" => "GameUserSettings",
        _ => "Scalability",
    });
    let sec_re = regex::Regex::new(r"(?m)^\s*\[([^\]\r\n]+)\]\s*$").unwrap();
    let kv_re = regex::Regex::new(r"^([^=;\s][^=]*)=(.*)$").unwrap();
    let mut entries: Vec<Value> = vec![];
    let mut cur_sec: Option<String> = None;
    for line in txt.lines() {
        if let Some(sm) = sec_re.captures(line) {
            cur_sec = Some(sm[1].trim().to_string());
            continue;
        }
        if let (Some(sec), Some(km)) = (cur_sec.clone(), kv_re.captures(line.trim())) {
            let key = km[1].trim().to_string();
            let value = km[2].trim().to_string();
            if !key.is_empty() && key.len() < 200 && value.len() < 2000 {
                entries.push(json!({"section": sec, "key": key, "value": value}));
            }
        }
    }
    if entries.is_empty() {
        return None;
    }
    Some(json!({"targetRel": target_rel, "entries": entries}))
}

/// Detection over the extracted file list — the exact Electron priority chain.
pub fn detect_picked(files: &[XFile]) -> ModsResult<(String, Vec<XFile>)> {
    let protected: std::collections::HashSet<&str> = core_protected().iter().copied().collect();
    let broken: std::collections::HashSet<&str> = broken_asis().iter().copied().collect();
    let shims: std::collections::HashSet<&str> = sideload_shims().iter().copied().collect();
    let safe: Vec<XFile> = files.iter().filter(|x| !protected.contains(x.name.to_lowercase().as_str())).cloned().collect();
    let blocked: Vec<&XFile> = safe.iter().filter(|x| broken.contains(x.name.to_lowercase().as_str())).collect();
    let asi_files: Vec<&XFile> = safe.iter().filter(|x| x.name.to_lowercase().ends_with(".asi") && !broken.contains(x.name.to_lowercase().as_str())).collect();
    let lua_files: Vec<&XFile> = safe.iter().filter(|x| x.name.to_lowercase().ends_with(".lua")).collect();
    let dll_skip = regex::Regex::new(r"(?i)^(?:ue4ss|vcruntime|msvcp|concrt)").unwrap();
    let dll_files: Vec<&XFile> = safe.iter().filter(|x| x.name.to_lowercase().ends_with(".dll") && !dll_skip.is_match(&x.name)).collect();
    let ini_files: Vec<&XFile> = safe.iter().filter(|x| x.name.to_lowercase().ends_with(".ini")).collect();
    let readme_re = regex::Regex::new(r"(?i)readme").unwrap();
    let mut picked: Vec<XFile> = vec![];
    let mut mod_type = String::new();

    if !asi_files.is_empty() {
        mod_type = "asi".into();
        let mut by_name: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for af in &asi_files {
            *by_name.entry(af.name.to_lowercase()).or_insert(0) += 1;
        }
        let has_dup = by_name.values().any(|v| *v > 1);
        let mut chosen_dir: Option<String> = None;
        if has_dup {
            let mut dirs: Vec<String> = asi_files.iter().map(|x| dir_of(&x.rel).to_string()).collect();
            dirs.sort();
            dirs.dedup();
            let rank = |d: &str| -> usize {
                let dl = d.to_lowercase();
                if dl.is_empty() {
                    return 0;
                }
                if regex::Regex::new(r"(?:^|/)(?:default|main|standard|everlight|aurora|plugins)$").unwrap().is_match(&dl) {
                    return 1;
                }
                2 + dl.matches('/').count()
            };
            dirs.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.cmp(b)));
            chosen_dir = Some(dirs[0].clone());
        }
        let comp: Vec<&XFile> = safe.iter().filter(|x| {
            if !ext_is(&x.name, r"(?i)\.(asi|ini|cfg|json|toml|dll|txt)$") || readme_re.is_match(&x.name) {
                return false;
            }
            if shims.contains(x.name.to_lowercase().as_str()) || broken.contains(x.name.to_lowercase().as_str()) {
                return false;
            }
            if let Some(cd) = &chosen_dir {
                let xd = dir_of(&x.rel);
                if xd != cd.as_str() && !xd.is_empty() {
                    return false;
                }
            }
            true
        }).collect();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for cf in comp {
            let parts: Vec<&str> = cf.rel.split('/').collect();
            let pi = parts.iter().position(|x| x.to_lowercase() == "plugins");
            let t_rel = match pi {
                Some(i) if i < parts.len() - 1 => parts[i + 1..].join("/"),
                _ => cf.name.clone(),
            };
            let tk = t_rel.to_lowercase();
            if seen.contains(&tk) {
                continue;
            }
            seen.insert(tk);
            let mut f = cf.clone();
            f.target_kind = "asi".into();
            f.target_rel = t_rel;
            picked.push(f);
        }
    } else if !lua_files.is_empty() {
        mod_type = "lua".into();
        let ue4_re = regex::Regex::new(r"(?i)(?:^|/)((?:ue4ss|4ss)/mods/([^/]+))/").unwrap();
        let found = lua_files.iter().find_map(|x| ue4_re.captures(&x.rel).map(|c| (x, c)));
        if let Some((owner, um)) = found {
            let mod_name = um[2].to_string();
            let start = um.get(0).unwrap().start();
            let prefix = format!("{}{}/", &owner.rel[..start], &um[1]);
            let prelow = prefix.to_lowercase();
            let skip_re = regex::Regex::new(r"(?i)readme|license|sha256|package_info").unwrap();
            let comp: Vec<&XFile> = safe.iter().filter(|x| {
                x.rel.to_lowercase().starts_with(&prelow)
                    && ext_is(&x.name, r"(?i)\.(lua|json|ini|cfg|toml|dll|txt)$")
                    && !skip_re.is_match(&x.name)
            }).collect();
            for cf in comp {
                if cf.rel.len() <= prefix.len() {
                    continue;
                }
                let t_rel = cf.rel[prefix.len()..].to_string();
                if t_rel.is_empty() {
                    continue;
                }
                let mut f = cf.clone();
                f.target_kind = "lua".into();
                f.target_rel = t_rel;
                f.ue4ss_mod_name = Some(mod_name.clone());
                picked.push(f);
            }
        } else {
            let scr_re = regex::Regex::new(r"(?i)^([^/]+)/scripts/").unwrap();
            let scr_match = lua_files.iter().find_map(|x| scr_re.captures(&x.rel));
            let top_pref = scr_match.as_ref().map(|m| format!("{}/", m[1].to_lowercase()));
            let mod_name = scr_match.as_ref().map(|m| m[1].to_string());
            let skip_re = regex::Regex::new(r"(?i)readme|license|sha256").unwrap();
            let comp: Vec<&XFile> = safe.iter().filter(|x| {
                (top_pref.is_none() || x.rel.to_lowercase().starts_with(top_pref.as_deref().unwrap()))
                    && ext_is(&x.name, r"(?i)\.(lua|json|ini|cfg|toml|txt)$")
                    && !skip_re.is_match(&x.name)
            }).collect();
            for cf in comp {
                let t_rel = if let Some(tp) = &top_pref {
                    if cf.rel.to_lowercase().starts_with(tp) {
                        cf.rel[tp.len()..].to_string()
                    } else {
                        cf.rel.clone()
                    }
                } else {
                    cf.rel.clone()
                };
                let mut f = cf.clone();
                f.target_kind = "lua".into();
                f.target_rel = t_rel;
                f.ue4ss_mod_name = mod_name.clone();
                picked.push(f);
            }
        }
    } else if !dll_files.is_empty() {
        mod_type = "dll".into();
        let dll_dirs: std::collections::HashSet<String> = dll_files.iter().map(|x| dir_of(&x.rel).to_lowercase()).collect();
        let comp: Vec<&XFile> = safe.iter().filter(|x| {
            ext_is(&x.name, r"(?i)\.(dll|ini|cfg|json|toml)$")
                && !readme_re.is_match(&x.name)
                && dll_dirs.contains(&dir_of(&x.rel).to_lowercase())
        }).collect();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for cf in comp {
            let parts: Vec<&str> = cf.rel.split('/').collect();
            let wi = parts.iter().position(|x| x.to_lowercase() == "win64");
            let t_rel = match wi {
                Some(i) if i < parts.len() - 1 => parts[i + 1..].join("/"),
                _ => cf.name.clone(),
            };
            let tk = t_rel.to_lowercase();
            if seen.contains(&tk) {
                continue;
            }
            seen.insert(tk);
            let mut f = cf.clone();
            f.target_kind = "win64-dll".into();
            f.target_rel = t_rel;
            picked.push(f);
        }
    } else if !ini_files.is_empty() {
        let mut mapped: Vec<XFile> = vec![];
        for cf in &ini_files {
            if let Some((kind, rel)) = detect_ini(&cf.name, &cf.full) {
                let mut f = (*cf).clone();
                f.target_kind = kind;
                f.target_rel = rel;
                mapped.push(f);
            }
        }
        if !mapped.is_empty() {
            mod_type = if mapped.iter().any(|x| x.target_kind == "ue5-ini") { "ini".into() } else { "reshade".into() };
            picked = mapped;
        }
    }

    if picked.is_empty() {
        // readme ini-patch fallback
        let mut docs: Vec<&XFile> = safe.iter().filter(|x| readme_re.is_match(&x.name) && ext_is(&x.name, r"(?i)\.(md|txt)$")).collect();
        let mut docs2: Vec<&XFile> = safe.iter().filter(|x| !readme_re.is_match(&x.name) && ext_is(&x.name, r"(?i)\.(md|txt)$")).collect();
        docs.append(&mut docs2);
        for df in docs {
            let raw = std::fs::read_to_string(&df.full).unwrap_or_default();
            if let Some(patch) = parse_readme_ini_patch(&raw) {
                let non_empty = patch.get("entries").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false);
                if non_empty {
                    mod_type = "ini".into();
                    picked = vec![XFile {
                        rel: "ini-patch.json".into(),
                        full: df.full.clone(),
                        name: "ini-patch.json".into(),
                        target_kind: "ue5-ini-patch".into(),
                        target_rel: patch["targetRel"].as_str().unwrap_or("Engine.ini").into(),
                        ini_entries: patch.get("entries").cloned(),
                        ue4ss_mod_name: None,
                    }];
                    break;
                }
            }
        }
    }

    if picked.is_empty() {
        // tool-exe fallback
        let excl = regex::Regex::new(r"(?i)(?:^|[\s._-])(?:unins|uninstall|setup|install|installer|crash|updater|redist|dxsetup|vcredist)").unwrap();
        let excl_rel = regex::Regex::new(r"(?i)(?:^|/)(?:source|src|obj|bin/debug)/").unwrap();
        let mut exes: Vec<&XFile> = safe.iter().filter(|x| x.name.to_lowercase().ends_with(".exe") && !excl.is_match(&x.name) && !excl_rel.is_match(&x.rel)).collect();
        if !exes.is_empty() {
            exes.sort_by(|a, b| a.rel.matches('/').count().cmp(&b.rel.matches('/').count()).then(a.rel.cmp(&b.rel)));
            let main = exes[0];
            let exe_dir = dir_of(&main.rel).to_lowercase();
            let data_skip = regex::Regex::new(r"(?i)readme|license|changelog|sha256").unwrap();
            mod_type = "tool".into();
            for cf in &safe {
                let is_main = cf.rel == main.rel;
                if is_main || (dir_of(&cf.rel).to_lowercase() == exe_dir && ext_is(&cf.name, r"(?i)\.(ini|cfg|json|toml|dll|txt)$") && !data_skip.is_match(&cf.name)) {
                    let mut f = cf.clone();
                    f.target_kind = if is_main { "tool-exe".into() } else { "tool-data".into() };
                    f.target_rel = cf.name.clone();
                    picked.push(f);
                }
            }
        }
    }

    if picked.is_empty() && !blocked.is_empty() {
        return Err(ModsError::Invalid(format!(
            "Plugin {} đã được tác giả cảnh báo gây treo/lỗi không vào được game Silver Palace. Hãy dùng bản công cụ chạy ngoài (SideKeys.exe) bằng cách tải lại từ Kho mod.",
            blocked.iter().map(|x| x.name.clone()).collect::<Vec<_>>().join(", ")
        )));
    }
    if picked.is_empty() {
        let mut exts: Vec<String> = safe.iter().filter_map(|x| x.name.rsplit_once('.').map(|(_, e)| format!(".{}", e.to_lowercase()))).collect();
        exts.sort();
        exts.dedup();
        exts.truncate(6);
        let exts = if exts.is_empty() { "(trống)".to_string() } else { exts.join(", ") };
        return Err(ModsError::Invalid(format!(
            "Gói mod không chứa tệp .pak/.ucas/.utoc, .asi, .lua, .dll, công cụ .exe hay cấu hình .ini hợp lệ (tìm thấy: {}) — hãy mở trang GameBanana để xem hướng dẫn cài đặt.",
            exts
        )));
    }
    Ok((mod_type, picked))
}

// ---------- install driver ----------

use crate::mods::archive::{extract_one, list_archive};

fn now_iso() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    crate::writes::queue::iso_from_unix((ms / 1000) as i64, (ms % 1000) as u32)
}

fn rand36(n: usize) -> String {
    let mut s = String::new();
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as u64 ^ d.as_secs()).unwrap_or(0);
    while s.len() < n {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        s.push_str(&format!("{:x}", x));
    }
    s.chars().take(n).collect()
}

fn base36_time() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let digits = "0123456789abcdefghijklmnopqrstuvwxyz";
    let mut n = ms;
    let mut out = String::new();
    if n == 0 {
        return "0".into();
    }
    while n > 0 {
        out.insert(0, digits.chars().nth((n % 36) as usize).unwrap());
        n /= 36;
    }
    out
}

/// walk extracted files into XFile rows (rel with forward slashes, name = basename).
fn walk_xfiles(root: &Path) -> Vec<XFile> {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    if crate::mods::is_reparse_point(root) {
        return vec![];
    }
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((d, depth)) = stack.pop() {
        if visited >= MAX_ENTRIES {
            break;
        }
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                visited += 1;
                if visited > MAX_ENTRIES {
                    break;
                }
                let ft = match e.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                // skip symlinks and Windows directory junctions so a crafted
                // archive cannot loop the walk or escape the extraction tree.
                if ft.is_symlink() {
                    continue;
                }
                let p = e.path();
                if crate::mods::is_reparse_point(&p) {
                    continue;
                }
                if ft.is_dir() {
                    if depth < MAX_DEPTH {
                        stack.push((p, depth + 1));
                    }
                } else if ft.is_file() {
                    let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    out.push(XFile {
                        rel,
                        full: p,
                        name,
                        target_kind: String::new(),
                        target_rel: String::new(),
                        ini_entries: None,
                        ue4ss_mod_name: None,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    out
}

/// Remove a directory entry without ever traversing a junction/symlink.
/// A bare `remove_dir_all` would recurse through any junction planted *inside*
/// the tree and wipe the attacker's target, so nested entries are unlinked with
/// an iterative post-order walk instead of recursive descent.
fn safe_remove_dir_entry(p: &Path) {
    let meta = match std::fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(_) => return,
    };
    if meta.file_type().is_symlink() || crate::mods::is_reparse_point(p) {
        let _ = std::fs::remove_dir(p).or_else(|_| std::fs::remove_file(p));
        return;
    }
    if !meta.is_dir() {
        let _ = std::fs::remove_file(p);
        return;
    }
    let mut stack: Vec<(std::path::PathBuf, bool)> = vec![(p.to_path_buf(), false)];
    while let Some((dir, visited)) = stack.pop() {
        if visited {
            let _ = std::fs::remove_dir(&dir);
            continue;
        }
        stack.push((dir.clone(), true));
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let cp = ent.path();
                let cm = match std::fs::symlink_metadata(&cp) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                if cm.file_type().is_symlink() || crate::mods::is_reparse_point(&cp) {
                    let _ = std::fs::remove_dir(&cp).or_else(|_| std::fs::remove_file(&cp));
                } else if cm.is_dir() {
                    stack.push((cp, false));
                } else {
                    let _ = std::fs::remove_file(&cp);
                }
            }
        }
    }
}

/// `_wsInstallExtraFromPath(gameDir, srcPath, displayTitle, autoEnable, workshopModId)`.
/// Returns `{item, updated, queued}`; enable/deploy goes through the existing
/// extra_set_enabled in engine.rs; game-running enable goes to the queue.
pub fn install_extra_from_path(
    env: &crate::writes::engine::WriteEnv,
    src_path: &Path,
    display_title: &str,
    auto_enable: bool,
    workshop_mod_id: Option<i64>,
) -> ModsResult<Value> {
    let tmp = std::env::temp_dir().join(format!("sp-extra-{}", rand36(8)));
    std::fs::create_dir_all(&tmp).map_err(|e| ModsError::Io(e.to_string()))?;
    let result = (|| -> ModsResult<Value> {
        let low = src_path.to_string_lossy().to_lowercase();
        let mut files: Vec<XFile> = vec![];
        if low.ends_with(".zip") || low.ends_with(".7z") || low.ends_with(".rar") {
            // extract all entries into tmp
            let listing = list_archive(src_path)?;
            for ent in &listing.entries {
                if ent.dir {
                    continue;
                }
                let safe_rel = crate::mods::sanitize_rel(&ent.rel)?;
                let dest = tmp.join(&safe_rel);
                if let Some(par) = dest.parent() {
                    let _ = std::fs::create_dir_all(par);
                }
                extract_one(src_path, &ent.rel, &dest)?;
            }
            files = walk_xfiles(&tmp);
            let has_payload = files.iter().any(|x| ext_is(&x.name, r"(?i)\.(pak|asi|lua|ini|dll|exe)$"));
            if !has_payload {
                let inner: Vec<&XFile> = files.iter().filter(|x| ext_is(&x.name, r"(?i)\.(zip|7z|rar)$")).collect();
                if inner.len() == 1 {
                    let nested = tmp.join("_nested");
                    let _ = std::fs::create_dir_all(&nested);
                    if let Ok(listing2) = list_archive(&inner[0].full) {
                        for ent in &listing2.entries {
                            if ent.dir {
                                continue;
                            }
                            let Ok(safe_rel) = crate::mods::sanitize_rel(&ent.rel) else { continue; };
                            let dest = nested.join(&safe_rel);
                            if let Some(par) = dest.parent() {
                                let _ = std::fs::create_dir_all(par);
                            }
                            let _ = extract_one(&inner[0].full, &ent.rel, &dest);
                        }
                        let nf = walk_xfiles(&nested);
                        if !nf.is_empty() {
                            files = nf;
                        }
                    }
                }
            }
        } else {
            let bn = src_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let dst = tmp.join(&bn);
            std::fs::copy(src_path, &dst).map_err(|e| ModsError::Io(format!("copy: {}", e)))?;
            files = vec![XFile {
                rel: bn.clone(),
                full: dst,
                name: bn,
                target_kind: String::new(),
                target_rel: String::new(),
                ini_entries: None,
                ue4ss_mod_name: None,
            }];
        }
        let (mod_type, picked) = detect_picked(&files)?;
        // registry mutation
        let list_file = crate::writes::engine::extra_file(&env.user_data);
        let mut list = crate::writes::engine::read_json_or(&list_file, json!([]));
        let arr = list.as_array_mut().ok_or_else(|| ModsError::Invalid("extra mods file corrupt".into()))?;
        let existing_idx = if let Some(wid) = workshop_mod_id {
            arr.iter().position(|x| x.get("workshopModId").and_then(|v| v.as_i64()) == Some(wid))
        } else {
            arr.iter().position(|x| x.get("name").and_then(|v| v.as_str()).map(|n| n.to_lowercase()) == Some(display_title.to_lowercase()))
        };
        let id = existing_idx
            .and_then(|i| arr[i].get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| format!("ex-{}-{}", base36_time(), rand36(4)));
        let was_enabled = existing_idx
            .map(|i| arr[i].get("enabled").and_then(|v| v.as_bool()).unwrap_or(false))
            .unwrap_or(false);
        if existing_idx.is_some() && was_enabled {
            let layout = env.layout().ok_or_else(|| ModsError::Invalid("no game".into()))?;
            let _ = crate::writes::engine::extra_set_enabled(env, &layout, &id, false);
        }
        // store files atomically: stage in a sibling dir, then swap.
        // Documented deviation from Electron 1.7.6.11 (which wipes store_dir
        // in place before copying): a mid-copy failure there destroys the
        // existing install. Here the old store stays intact until every file
        // is staged; the final rename pair is atomic on the same volume.
        let extra_root = crate::writes::engine::extra_mods_dir(&env.user_data);
        std::fs::create_dir_all(&extra_root).map_err(|e| ModsError::Io(e.to_string()))?;
        let store_dir = extra_root.join(&id);
        let pid = std::process::id();
        let stage_dir = extra_root.join(format!(".{}.stage-{}", id, pid));
        let old_dir = extra_root.join(format!(".{}.old-{}", id, pid));
        // best-effort cleanup of leftovers from a previously crashed install
        safe_remove_dir_entry(&stage_dir);
        safe_remove_dir_entry(&old_dir);
        std::fs::create_dir_all(&stage_dir).map_err(|e| ModsError::Io(e.to_string()))?;
        // if anything below errors out, the stage dir is removed and the
        // existing store_dir is never touched.
        struct StageCleanup(PathBuf);
        impl Drop for StageCleanup {
            fn drop(&mut self) {
                safe_remove_dir_entry(&self.0);
            }
        }
        let _stage_guard = StageCleanup(stage_dir.clone());
        let mut stored: Vec<Value> = vec![];
        for pf in &picked {
            // ini-patch synthetic file: write entries json instead of copying
            let safe_rel = crate::mods::sanitize_rel(&pf.rel)?;
            let dst = stage_dir.join(&safe_rel);
            if let Some(par) = dst.parent() {
                let _ = std::fs::create_dir_all(par);
            }
            if pf.target_kind == "ue5-ini-patch" {
                let entries = pf.ini_entries.clone().unwrap_or(json!([]));
                std::fs::write(&dst, serde_json::to_string_pretty(&entries).unwrap_or_default()).map_err(|e| ModsError::Io(e.to_string()))?;
            } else {
                std::fs::copy(&pf.full, &dst).map_err(|e| ModsError::Io(format!("store {}: {}", pf.rel, e)))?;
            }
            let mut row = json!({"rel": pf.rel, "targetKind": pf.target_kind, "targetRel": pf.target_rel});
            if let Some(ie) = &pf.ini_entries {
                row["iniEntries"] = ie.clone();
            }
            if let Some(um) = &pf.ue4ss_mod_name {
                row["ue4ssModName"] = json!(um);
            }
            stored.push(row);
        }
        // all files staged — swap. If the final rename fails after the old
        // store was moved aside, restore it so the previous install survives.
        let had_old = store_dir.exists();
        if had_old {
            std::fs::rename(&store_dir, &old_dir).map_err(|e| ModsError::Io(format!("store swap aside: {}", e)))?;
        }
        if let Err(e) = std::fs::rename(&stage_dir, &store_dir) {
            if had_old {
                let _ = std::fs::rename(&old_dir, &store_dir);
            }
            return Err(ModsError::Io(format!("store swap in: {}", e)));
        }
        if had_old {
            safe_remove_dir_entry(&old_dir);
        }
        // re-read list because extra_set_enabled may have written it
        let mut list2 = crate::writes::engine::read_json_or(&list_file, json!([]));
        let arr2 = list2.as_array_mut().ok_or_else(|| ModsError::Invalid("extra mods file corrupt".into()))?;
        let wmid = workshop_mod_id.or_else(|| existing_idx.and_then(|i| arr2.get(i).and_then(|r| r.get("workshopModId")).and_then(|v| v.as_i64())));
        let rec = json!({
            "id": id,
            "name": display_title,
            "type": mod_type,
            "files": stored,
            "enabled": false,
            "deployedPaths": [],
            "workshopModId": wmid,
            "installedAt": now_iso(),
        });
        let updated = existing_idx.is_some();
        if let Some(i) = arr2.iter().position(|x| x.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) {
            arr2[i] = rec.clone();
        } else {
            arr2.insert(0, rec.clone());
        }
        crate::writes::write_json(&list_file, &list2).map_err(|e| ModsError::Io(e.to_string()))?;
        let should_enable = was_enabled || auto_enable;
        let mut final_item = rec.clone();
        let mut queued = false;
        if should_enable {
            if env.game_running() {
                let op = json!({"kind": "extra-toggle", "extraId": id, "modName": display_title, "enabled": true});
                let _ = crate::writes::engine::queuex::enqueue(&env.user_data, op, &env.clock);
                queued = true;
            } else if let Some(layout) = env.layout() {
                if let Ok(it) = crate::writes::engine::extra_set_enabled(env, &layout, &id, true) {
                    final_item = it;
                }
            }
        }
        Ok(json!({"item": final_item, "updated": updated, "queued": queued}))
    })();
    safe_remove_dir_entry(&tmp);
    result
}

// ---------- A6: ExtraRegistry implementor — plan/execute through run_tx ----------

/// Registry implementation backed by the writes-layer store. `plan_install`
/// covers the asi case (the only unit kind the engine's apply path produces):
/// store copy + optional deploy copy + registry-file write, all FsOps.
pub struct WritesExtraRegistry<'a> {
    pub user_data: &'a Path,
    pub bin_dir: &'a Path,
}

impl<'a> WritesExtraRegistry<'a> {
    fn entry_for(&self, src: &Path, title: &str, auto_enable: bool, id: &str) -> (Vec<crate::mods::tx::FsOp>, Value) {
        use crate::mods::tx::FsOp;
        let mut ops = Vec::new();
        let fname = src.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "mod.asi".into());
        let store_dir = extra_store_dir(self.user_data, id);
        let store_dst = store_dir.join(&fname);
        let sha = crate::mods::ti::sha256_file(src).unwrap_or_default();
        ops.push(FsOp::CopyVerified { from: src.to_path_buf(), to: store_dst.clone(), sha256: sha.clone() });
        let mut deployed: Vec<Value> = vec![];
        if auto_enable {
            let dep = self.bin_dir.join("Everlight").join("Plugins").join(&fname);
            ops.push(FsOp::CopyVerified { from: src.to_path_buf(), to: dep.clone(), sha256: sha });
            deployed.push(json!({"path": dep.to_string_lossy()}));
        }
        let entry = json!({
            "id": id,
            "name": title,
            "type": "asi",
            "enabled": auto_enable,
            "files": [{"rel": fname, "targetKind": "asi", "targetRel": ""}],
            "deployedPaths": deployed,
        });
        (ops, entry)
    }
}

fn extra_store_dir(user_data: &Path, id: &str) -> PathBuf {
    crate::writes::engine::extra_mods_dir(user_data).join(id)
}

impl<'a> crate::mods::ExtraRegistry for WritesExtraRegistry<'a> {
    fn plan_install(&self, src: &Path, title: &str, auto_enable: bool) -> ModsResult<(Vec<crate::mods::tx::FsOp>, Value)> {
        let id = format!("ex-{}-{}", base36_time(), rand36(4));
        let (mut ops, entry) = self.entry_for(src, title, auto_enable, &id);
        // registry_after: the full list file with the new entry appended,
        // written as the final op of the tx.
        let mut list = crate::writes::engine::read_extra_list(self.user_data);
        list.retain(|x| x.get("name").and_then(|v| v.as_str()).map(|n| n.to_lowercase()) != Some(title.to_lowercase()));
        list.push(entry.clone());
        let bytes = serde_json::to_vec_pretty(&Value::Array(list)).map_err(|e| ModsError::Io(e.to_string()))?;
        ops.push(crate::mods::tx::FsOp::WriteFile { path: crate::writes::engine::extra_file(self.user_data), data: bytes });
        Ok((ops, entry))
    }

    fn install(&self, src: &Path, title: &str, auto_enable: bool) -> ModsResult<Value> {
        let (ops, entry) = self.plan_install(src, title, auto_enable)?;
        // standalone install still goes through one journaled tx
        let ud = self.user_data.to_path_buf();
        let running = crate::mods::RealGameRunning;
        let clock = crate::mods::SystemClock;
        let run = crate::mods::tx::TxRun {
            user_data: &ud,
            backup_volume_root: &ud,
            game_running: &running,
            clock: &clock,
            trash: &crate::mods::tx::RealTrashBin,
            fault: &crate::mods::tx::NoTxFault,
        };
        crate::mods::tx::run_tx(&run, &ops, json!({"extra-install": title}), json!({"kind": "extra-install"}))?;
        Ok(entry)
    }

    fn toggle(&self, _id: &str, _enabled: bool) -> ModsResult<()> {
        Err(ModsError::Invalid("use the writes engine extra_set_enabled (tx-based)".into()))
    }
    fn delete(&self, _id: &str) -> ModsResult<()> {
        Err(ModsError::Invalid("use the writes engine extra_delete (tx-based)".into()))
    }
    fn list(&self) -> Vec<Value> {
        crate::writes::engine::read_extra_list(self.user_data)
    }
}

// ---------- tests: host-trash routing + atomic store swap ----------

#[cfg(test)]
mod tests {
    use crate::host::RecordingHost;
    use crate::readers::Ctx;
    use crate::writes::engine::{self, WriteEnv};
    use serde_json::json;
    use std::path::PathBuf;

    /// leak a RecordingHost so the WriteEnv lifetime is satisfied while the
    /// test can still inspect recordings afterwards.
    fn leaked_host() -> &'static RecordingHost {
        Box::leak(Box::new(RecordingHost::new()))
    }

    fn mkctx() -> (PathBuf, Ctx) {
        let dir = crate::testutil::unique_dir("xinst");
        let ctx = Ctx { user_data: dir.join("ud"), game: None };
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        (dir, ctx)
    }

    fn write_asi(dir: &std::path::Path, name: &str, bytes: &[u8]) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn extra_delete_routes_store_dir_through_host_trash() {
        let (dir, ctx) = mkctx();
        let host = leaked_host();
        let env = WriteEnv::new(&ctx, host);
        let asi = write_asi(&dir, "my.asi", b"asi-bytes");
        let res = super::install_extra_from_path(&env, &asi, "MyAsi", false, None).unwrap();
        let id = res["item"]["id"].as_str().unwrap().to_string();
        let store = engine::extra_mods_dir(&ctx.user_data).join(&id);
        assert!(store.exists(), "store dir exists after install");
        assert_eq!(engine::read_extra_list(&ctx.user_data).len(), 1);
        let before = host.recorded().len();
        let out = engine::extra_mods_delete(&env, &json!({"id": id}));
        assert!(out.get("items").is_some(), "delete envelope ok: {}", out);
        assert!(!store.exists(), "store dir gone after delete");
        assert!(engine::read_extra_list(&ctx.user_data).is_empty(), "list empty");
        let calls = host.recorded();
        let trash_call = calls[before..]
            .iter()
            .find(|c| c.op == "trash")
            .expect("a trash host call was recorded");
        let p = trash_call.args["path"].as_str().unwrap();
        assert!(p.replace('\\', "/").ends_with(&id), "trash path is the store dir: {}", p);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extra_install_update_replaces_store_atomically_without_leftovers() {
        let (dir, ctx) = mkctx();
        let host = leaked_host();
        let env = WriteEnv::new(&ctx, host);
        let v1 = write_asi(&dir, "v1.asi", b"asi-v1");
        let r1 = super::install_extra_from_path(&env, &v1, "UpdatableAsi", false, None).unwrap();
        assert_eq!(r1["updated"], false);
        let id1 = r1["item"]["id"].as_str().unwrap().to_string();
        let v2 = write_asi(&dir, "v2.asi", b"asi-v2");
        let r2 = super::install_extra_from_path(&env, &v2, "UpdatableAsi", false, None).unwrap();
        assert_eq!(r2["updated"], true, "same title -> update");
        let id2 = r2["item"]["id"].as_str().unwrap().to_string();
        assert_eq!(id1, id2, "update reuses the id");
        let store = engine::extra_mods_dir(&ctx.user_data).join(&id1);
        let staged_file = store.join("v2.asi");
        assert!(staged_file.exists(), "v2 file stored");
        assert_eq!(std::fs::read(&staged_file).unwrap(), b"asi-v2");
        assert!(!store.join("v1.asi").exists(), "v1 file fully replaced");
        // no staging/old leftovers in the extra root
        let root = engine::extra_mods_dir(&ctx.user_data);
        let leftovers: Vec<String> = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "no .stage/.old leftovers: {:?}", leftovers);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn walk_xfiles_skips_junction_cycles_and_external_targets() {
        let dir = crate::testutil::unique_dir("extra-walk-junc");
        let root = dir.join("root");
        let outside = dir.join("outside");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("a.asi"), b"a").unwrap();
        std::fs::write(root.join("sub").join("b.ini"), b"b").unwrap();
        std::fs::write(outside.join("secret.asi"), b"s").unwrap();

        #[cfg(windows)]
        {
            let loop_junc = root.join("sub").join("loop_back");
            let ext_junc = root.join("ext");
            for (link, target) in [(&loop_junc, &root), (&ext_junc, &outside)] {
                let st = std::process::Command::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .arg(link)
                    .arg(target)
                    .output()
                    .expect("mklink spawn");
                assert!(st.status.success(), "mklink failed: {:?}", st);
            }
            let files = super::walk_xfiles(&root);
            let rels: Vec<String> = files.iter().map(|x| x.rel.clone()).collect();
            assert_eq!(rels, vec!["a.asi".to_string(), "sub/b.ini".to_string()], "no cycle, no external escape: {:?}", rels);
            let _ = std::fs::remove_dir(&loop_junc);
            let _ = std::fs::remove_dir(&ext_junc);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extra_install_rejects_zip_traversal_entry() {
        let (dir, ctx) = mkctx();
        let host = leaked_host();
        let env = WriteEnv::new(&ctx, host);
        let zp = dir.join("evil.zip");
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default();
            zw.start_file("../escape.asi", opt).unwrap();
            std::io::Write::write_all(&mut zw, b"evil").unwrap();
            zw.start_file("ok.asi", opt).unwrap();
            std::io::Write::write_all(&mut zw, b"ok").unwrap();
            zw.finish().unwrap();
        }
        let res = super::install_extra_from_path(&env, &zp, "EvilZip", false, None);
        assert!(res.is_err(), "zip-slip entry must abort the install: {:?}", res);
        assert!(engine::read_extra_list(&ctx.user_data).is_empty(), "nothing registered on failure");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
