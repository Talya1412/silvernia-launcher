//! silver:spf-status|install|toggle|remove — SPF management on top of the
//! extra registry (spec feature, no Electron source): the asi deploys like any
//! user asi, the `_SPF` data merges into the AuroraMods pak tree with the
//! user files always preserved.

use crate::mods::spf as spfc;
use crate::mods::tx::{run_tx, FsOp};
use crate::mods::{ModsError, ModsResult};
use crate::writes::engine::{extra_mods_dir, extra_set_enabled, WriteEnv};
use serde_json::{json, Value};
use std::path::Path;

fn err_envelope(code: &str, zh: &str, vi: &str) -> Value {
    json!({"error": {"code": code, "message": zh, "vi": vi}})
}

fn mods_err(e: &ModsError) -> Value {
    json!({"error": e.to_json()})
}

/// find the registry entry that owns SPF.asi
fn find_spf_entry(list: &[Value]) -> Option<Value> {
    list.iter()
        .find(|x| {
            x.get("files")
                .and_then(|v| v.as_array())
                .map(|fs| {
                    fs.iter().any(|f| {
                        f.get("rel")
                            .and_then(|r| r.as_str())
                            .map(|r| r.to_lowercase().ends_with("spf.asi"))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false)
        })
        .cloned()
}

fn status_payload(env: &WriteEnv) -> Value {
    let fs = env
        .game
        .as_ref()
        .map(|g| spfc::detect_with_root(&g.bin_dir, Some(&g.root)))
        .unwrap_or(spfc::SpfStatus { installed: false, enabled: false, version: "unknown".into(), user_dir: false });
    let list = crate::writes::engine::read_extra_list(&env.user_data);
    let entry = find_spf_entry(&list);
    let registered = entry.is_some();
    let reg_enabled = entry
        .as_ref()
        .and_then(|e| e.get("enabled"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let reg_id = entry.as_ref().and_then(|e| e.get("id")).and_then(|v| v.as_str()).map(String::from);
    json!({
        "installed": fs.installed || registered,
        "enabled": fs.enabled || reg_enabled,
        "version": fs.version,
        "userDataDir": fs.user_dir,
        "registered": registered,
        "extraId": reg_id,
    })
}

pub fn spf_status(env: &WriteEnv) -> Value {
    status_payload(env)
}

fn require_game(env: &WriteEnv) -> ModsResult<()> {
    if env.game.is_none() {
        return Err(ModsError::Invalid("Hãy chọn thư mục game Silver Palace trước.".into()));
    }
    Ok(())
}

/// install from a user-supplied .asi or .zip:
/// `_SPF` payload merges first (journaled), then the asi registers through the
/// extra pipeline as item titled "SPF".
pub fn spf_install(env: &WriteEnv, args: &Value) -> Value {
    if let Err(e) = require_game(env) {
        return mods_err(&e);
    }
    let source = args
        .get("path")
        .or_else(|| args.get("source"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if source.is_empty() {
        return err_envelope("invalid-input", "参数无效。", "Tham số không hợp lệ.");
    }
    let src = std::path::Path::new(source);
    if !src.is_file() {
        return err_envelope("invalid-input", "文件不存在。", "Tệp không tồn tại.");
    }
    let game = env.game.clone().unwrap();
    let layout = match env.layout() {
        Some(l) => l,
        None => return mods_err(&ModsError::Invalid("no game".into())),
    };
    let res = (|| -> ModsResult<()> {
        let ext = src.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        // 1) when a zip ships `_SPF` content, merge it into the AuroraMods data
        //    dir first — user files are never overwritten.
        let mut asi_src: std::path::PathBuf = src.to_path_buf();
        let mut cleanup: Option<std::path::PathBuf> = None;
        if ext == "zip" {
            let tmp = std::env::temp_dir().join(format!(
                "sln-spfin-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0)
            ));
            std::fs::create_dir_all(&tmp).map_err(|e| ModsError::Io(e.to_string()))?;
            cleanup = Some(tmp.clone());
            let listing = crate::mods::archive::list_archive(src)?;
            let mut asi_rel: Option<String> = None;
            let mut spf_entries: Vec<String> = vec![];
            for ent in &listing.entries {
                if ent.dir {
                    continue;
                }
                let low = ent.rel.replace('/', "\\").to_lowercase();
                let base = low.rsplit('\\').next().unwrap_or("");
                if base == "spf.asi" && asi_rel.is_none() {
                    asi_rel = Some(ent.rel.clone());
                }
                if low.contains("\\_spf\\") || low.starts_with("_spf\\") {
                    spf_entries.push(ent.rel.clone());
                }
            }
            // extract the asi for the registry import
            if let Some(rel) = &asi_rel {
                let dest = tmp.join("SPF.asi");
                crate::mods::archive::extract_one(src, rel, &dest)?;
                asi_src = dest;
            }
            // merge the _SPF payload
            if !spf_entries.is_empty() {
                let data_root = spfc::spf_data_dir(&game.root);
                let mut ops = vec![FsOp::MkDir { path: data_root.clone() }];
                let mut staged_any = false;
                for rel in &spf_entries {
                    // path inside the _SPF root
                    let low_rel = rel.replace('/', "\\");
                    let idx = low_rel.to_lowercase().find("_spf\\").map(|i| i + 5).unwrap_or(0);
                    let inner = &low_rel[idx..];
                    if inner.is_empty() {
                        continue;
                    }
                    let fname = inner.rsplit('\\').next().unwrap_or(inner);
                    let target = data_root.join(inner);
                    if spfc::is_user_file_pub(fname) && crate::mods::ti::lexists(&target) {
                        continue; // never overwrite user files
                    }
                    let staged = tmp.join("stage").join(inner);
                    if let Some(par) = staged.parent() {
                        let _ = std::fs::create_dir_all(par);
                    }
                    crate::mods::archive::extract_one(src, rel, &staged)?;
                    if crate::mods::ti::lexists(&target) {
                        ops.push(FsOp::RemoveFile { path: target.clone() });
                    }
                    let sha = crate::mods::ti::sha256_file(&staged).ok_or_else(|| ModsError::Io("hash failed".into()))?;
                    ops.push(FsOp::CopyVerified { from: staged, to: target, sha256: sha });
                    staged_any = true;
                }
                if staged_any {
                    let run = env.tx_run(&layout);
                    run_tx(&run, &ops, json!({"spf-data-merge": true}), json!({"kind": "spf-install"}))?;
                }
            }
        }
        if !asi_src.is_file() {
            if let Some(c) = &cleanup {
                let _ = std::fs::remove_dir_all(c);
            }
            return Err(ModsError::Invalid("Tệp nén không chứa SPF.asi.".into()));
        }
        // 2) register the asi through the extra pipeline (auto-enable)
        crate::writes::extra_install::install_extra_from_path(env, &asi_src, "SPF", true, None)?;
        if let Some(c) = &cleanup {
            let _ = std::fs::remove_dir_all(c);
        }
        let _ = extra_mods_dir; // silence unused in some cfgs
        Ok(())
    })();
    match res {
        Ok(()) => status_payload(env),
        Err(e) => mods_err(&e),
    }
}

pub fn spf_toggle(env: &WriteEnv, args: &Value) -> Value {
    if let Err(e) = require_game(env) {
        return mods_err(&e);
    }
    let enabled = args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    let layout = match env.layout() {
        Some(l) => l,
        None => return mods_err(&ModsError::Invalid("no game".into())),
    };
    let list = crate::writes::engine::read_extra_list(&env.user_data);
    let Some(entry) = find_spf_entry(&list) else {
        return err_envelope("state", "SPF 未安装。", "SPF chưa được cài.");
    };
    let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    match extra_set_enabled(env, &layout, &id, enabled) {
        Ok(_) => status_payload(env),
        Err(e) => mods_err(&e),
    }
}

pub fn spf_remove(env: &WriteEnv) -> Value {
    if let Err(e) = require_game(env) {
        return mods_err(&e);
    }
    let layout = match env.layout() {
        Some(l) => l,
        None => return mods_err(&ModsError::Invalid("no game".into())),
    };
    let game = env.game.clone().unwrap();
    let res = (|| -> ModsResult<()> {
        // 1) undeploy + delete the registry entry (store goes to the recycle bin)
        let list = crate::writes::engine::read_extra_list(&env.user_data);
        if let Some(entry) = find_spf_entry(&list) {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            crate::writes::engine::extra_delete(env, &layout, &id)?;
        }
        // 2) remove non-user files of the AuroraMods `_SPF` data dir — user
        //    files (spf.ini, state.ini, game_profile.user.ini) always survive.
        let run = env.tx_run(&layout);
        spfc::remove_data_dir(&run, &game.root)?;
        Ok(())
    })();
    match res {
        Ok(()) => status_payload(env),
        Err(e) => mods_err(&e),
    }
}

pub fn path_exists(p: &Path) -> bool {
    crate::mods::ti::lexists(p)
}
