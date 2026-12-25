use super::apply::receipts_dir;
use super::library::library_scan;
use super::plan::GameLayout2;
use super::{ModsError, ModsResult};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn loadouts_dir(user_data: &Path) -> PathBuf {
    user_data.join("silver").join("mods-v2").join("loadouts")
}

pub fn loadout_path(user_data: &Path, name: &str) -> ModsResult<PathBuf> {
    if name.is_empty() || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(ModsError::Invalid(format!("invalid loadout name: {}", name)));
    }
    Ok(loadouts_dir(user_data).join(format!("{}.json", name)))
}

pub fn capture(user_data: &Path, game: &GameLayout2, name: &str) -> ModsResult<Value> {
    let entries = library_scan(game);
    let mods: Vec<Value> = entries
        .iter()
        .filter(|e| e.deployed)
        .map(|e| {
            let key = super::plan::mod_key_for(&e.name);
            let receipt = super::apply::Receipt::load(user_data, &key);
            json!({
                "name": e.name,
                "modKey": key,
                "receiptHash": receipt.map(|r| r.txid).unwrap_or_default(),
            })
        })
        .collect();
    let loadout = json!({"name": name, "version": 1, "mods": mods});
    let dir = loadouts_dir(user_data);
    std::fs::create_dir_all(&dir)?;
    let p = loadout_path(user_data, name)?;
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&loadout).unwrap_or_default())?;
    std::fs::rename(&tmp, &p)?;
    Ok(json!({"saved": name, "mods": mods.len()}))
}

pub fn load(user_data: &Path, name: &str) -> ModsResult<Value> {
    let p = loadout_path(user_data, name)?;
    crate::readers::read_json_file(&p).ok_or_else(|| ModsError::Invalid(format!("loadout not found: {}", name)))
}

// a loadout is ONE transaction: all enable copies and disable removals in a single ops vec
pub fn apply_loadout(user_data: &Path, game: &GameLayout2, name: &str, run: &super::tx::TxRun, force: bool) -> ModsResult<Value> {
    let lo = load(user_data, name)?;
    let wanted: Vec<String> = lo["mods"].as_array().map(|a| a.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let entries = library_scan(game);
    let mut enabled = vec![];
    let mut disabled = vec![];
    let mut missing = vec![];
    let mut ops: Vec<super::tx::FsOp> = vec![];
    for e in &entries {
        let should = wanted.contains(&e.name);
        if should && !e.deployed {
            let target_root = game.aurora_mods().join(&e.name);
            for f in &e.files {
                let rel = f.strip_prefix(&e.dir).map_err(|_| ModsError::Invalid("bad library rel".into()))?;
                let hash = super::apply::sha256_file(f)?;
                ops.push(super::tx::FsOp::CopyVerified { from: f.clone(), to: target_root.join(rel), sha256: hash });
            }
            enabled.push(e.name.clone());
        } else if !should && e.deployed {
            let target_root = game.aurora_mods().join(&e.name);
            let mut dep_files = vec![];
            super::library::collect_files_pub(&target_root, &mut dep_files);
            let lib_keys: std::collections::BTreeMap<String, &PathBuf> = e
                .files
                .iter()
                .filter_map(|f| f.strip_prefix(&e.dir).ok().map(|r| (r.to_string_lossy().replace('\\', "/").to_lowercase(), f)))
                .collect();
            let mut refuse: Vec<String> = vec![];
            for df in &dep_files {
                let rel = df.strip_prefix(&target_root).map_err(|_| ModsError::Invalid("bad deployed rel".into()))?;
                let key = rel.to_string_lossy().replace('\\', "/").to_lowercase();
                match lib_keys.get(&key) {
                    Some(lf) => {
                        let lh = super::apply::sha256_file(lf)?;
                        let dh = super::apply::sha256_file(df)?;
                        if lh != dh && !force {
                            refuse.push(format!("changed: {}:{}", e.name, rel.to_string_lossy()));
                            continue;
                        }
                        ops.push(super::tx::FsOp::RemoveFile { path: df.clone() });
                    }
                    None => {
                        if !force {
                            refuse.push(format!("extra: {}:{}", e.name, rel.to_string_lossy()));
                            continue;
                        }
                        ops.push(super::tx::FsOp::RemoveFile { path: df.clone() });
                    }
                }
            }
            if !refuse.is_empty() {
                return Err(ModsError::Unsafe(format!("loadout blocked by unowned deployed files: {}", refuse.join("; "))));
            }
            ops.push(super::tx::FsOp::RemoveFile { path: target_root });
            disabled.push(e.name.clone());
        }
    }
    for w in &wanted {
        if !entries.iter().any(|e| &e.name == w) {
            missing.push(w.clone());
        }
    }
    if !ops.is_empty() {
        super::tx::run_tx(run, &ops, json!({"loadout": name}), json!({"kind": "loadout", "name": name}))?;
    }
    Ok(json!({"enabled": enabled, "disabled": disabled, "missing": missing}))
}

pub fn list(user_data: &Path) -> Value {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(loadouts_dir(user_data)) {
        for e in rd.flatten() {
            if e.path().extension().map(|x| x == "json").unwrap_or(false) {
                if let Some(v) = crate::readers::read_json_file(&e.path()) {
                    out.push(json!({"name": v["name"], "mods": v["mods"].as_array().map(|a| a.len()).unwrap_or(0)}));
                }
            }
        }
    }
    json!(out)
}

pub fn diff_loadouts(user_data: &Path, a: &str, b: &str) -> ModsResult<Value> {
    let la = load(user_data, a)?;
    let lb = load(user_data, b)?;
    let sa: Vec<String> = la["mods"].as_array().map(|x| x.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let sb: Vec<String> = lb["mods"].as_array().map(|x| x.iter().filter_map(|m| m["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let only_a: Vec<&String> = sa.iter().filter(|x| !sb.contains(x)).collect();
    let only_b: Vec<&String> = sb.iter().filter(|x| !sa.contains(x)).collect();
    Ok(json!({"onlyA": only_a, "onlyB": only_b, "common": sa.len() - only_a.len()}))
}

pub fn export(user_data: &Path, name: &str, dest: &Path) -> ModsResult<Value> {
    let lo = load(user_data, name)?;
    std::fs::write(dest, serde_json::to_string_pretty(&lo).unwrap_or_default())?;
    Ok(json!({"exported": dest.to_string_lossy()}))
}

pub fn import(user_data: &Path, src: &Path, name: &str) -> ModsResult<Value> {
    let v = crate::readers::read_json_file(src).ok_or_else(|| ModsError::Invalid("unreadable loadout file".into()))?;
    if v["version"].as_u64() != Some(1) || !v["mods"].is_array() {
        return Err(ModsError::Invalid("not a v1 loadout".into()));
    }
    let dir = loadouts_dir(user_data);
    std::fs::create_dir_all(&dir)?;
    let p = loadout_path(user_data, name)?;
    std::fs::write(&p, serde_json::to_string_pretty(&json!({"name": name, "version": 1, "mods": v["mods"]})).unwrap_or_default())?;
    Ok(json!({"imported": name}))
}

pub fn unused_receipts(user_data: &Path, live_keys: &[String]) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(receipts_dir(user_data)) {
        for e in rd.flatten() {
            let key = e.path().file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            if !live_keys.contains(&key) {
                out.push(e.path());
            }
        }
    }
    out
}
