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
                            .is_some_and(|r| r.rsplit(['/', '\\']).next().is_some_and(|s| s.eq_ignore_ascii_case("SPF.asi")))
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
    if env.game_running() {
        return Err(ModsError::Invalid("Game đang chạy — hãy thoát game trước khi thay đổi SPF.".into()));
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
    // staging cleanup is always executed after the operation, whatever the
    // outcome — the variable lives outside the closure for that reason.
    let mut cleanup: Option<std::path::PathBuf> = None;
    let mut op = || -> ModsResult<()> {
        let ext = src.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        // raw inputs must be exactly SPF.asi (case-insensitive basename) —
        // arbitrary .asi files are never accepted through this channel.
        if ext != "zip" && !src.file_name().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("SPF.asi")) {
            return Err(ModsError::Invalid("SPF.asi / ZIP".into()));
        }
        // never overwrite a manually installed (unmanaged) SPF — the user owns it.
        let cur = spfc::detect_with_root(&game.bin_dir, Some(&game.root));
        if cur.installed && find_spf_entry(&crate::writes::engine::read_extra_list(&env.user_data)).is_none() {
            return Err(ModsError::Invalid("SPF đã được cài thủ công ngoài launcher — hãy gỡ thủ công hoặc giữ nguyên.".into()));
        }
        // 1) when a zip ships `_SPF` content, merge it into the AuroraMods data
        //    dir first — user files are never overwritten.
        let mut asi_src: std::path::PathBuf = src.to_path_buf();
        if ext == "zip" {
            // validate the listing before ANY write: exactly one SPF.asi entry
            // (exact basename, case-insensitive — NotSPF.asi does not count).
            let listing = crate::mods::archive::list_archive(src)?;
            let mut asi_rel: Option<String> = None;
            let mut spf_entries: Vec<String> = vec![];
            for ent in &listing.entries {
                if ent.dir {
                    continue;
                }
                let low = ent.rel.replace('/', "\\").to_lowercase();
                let base = low.rsplit('\\').next().unwrap_or("");
                if base == "spf.asi" {
                    if asi_rel.is_some() {
                        return Err(ModsError::Invalid("Tệp nén chứa nhiều hơn một SPF.asi.".into()));
                    }
                    asi_rel = Some(ent.rel.clone());
                }
                if low.contains("\\_spf\\") || low.starts_with("_spf\\") {
                    spf_entries.push(ent.rel.clone());
                }
            }
            if asi_rel.is_none() {
                return Err(ModsError::Invalid("Tệp nén không chứa SPF.asi.".into()));
            }
            let tmp = std::env::temp_dir().join(format!(
                "sln-spfin-{}-{}",
                std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0)
            ));
            // the staging parent must be a real directory — never stage
            // through a symlink/junction.
            if let Some(par) = tmp.parent() {
                if crate::mods::has_reparse_ancestor_or_target(par) {
                    return Err(ModsError::Invalid("Thư mục tạm nằm trên liên kết tượng trưng.".into()));
                }
            }
            std::fs::create_dir(&tmp).map_err(|e| ModsError::Io(e.to_string()))?;
            cleanup = Some(tmp.clone());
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
                    // path inside the _SPF root — ascii-lowercase only, so the
                    // byte indices stay valid for non-ASCII (UTF-8) entry names.
                    let low_rel = rel.replace('/', "\\");
                    let idx = low_rel.to_ascii_lowercase().find("_spf\\").map(|i| i + 5).unwrap_or(0);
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
            return Err(ModsError::Invalid("Tệp nén không chứa SPF.asi.".into()));
        }
        // 2) register the asi through the extra pipeline (auto-enable)
        crate::writes::extra_install::install_extra_from_path(env, &asi_src, "SPF", true, None)?;
        let _ = extra_mods_dir; // silence unused in some cfgs
        Ok(())
    };
    let res = op();
    // staging cleanup always runs, whatever the operation outcome.
    if let Some(c) = &cleanup {
        let _ = crate::mods::tx::safe_remove_entry(c);
    }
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
        let Some(entry) = find_spf_entry(&list) else {
            return Err(ModsError::Invalid("SPF chưa được cài qua launcher — không thể gỡ.".into()));
        };
        let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        crate::writes::engine::extra_delete(env, &layout, &id)?;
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


#[cfg(test)]
mod tests {
    use super::*;
    use crate::readers::Ctx;

    struct FakeRunning(bool);
    impl crate::mods::GameRunning for FakeRunning {
        fn running(&self) -> bool {
            self.0
        }
    }
    static NOT_RUNNING: FakeRunning = FakeRunning(false);

    fn mk_env(base: &Path) -> (WriteEnv<'static>, crate::host::RecordingHost) {
        let root = base.join("fakegame");
        let bin = root.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("SilverPalaceClient-Win64-Shipping.exe"), b"exe").unwrap();
        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        let game = crate::game::GameLayout { root: root.clone(), exe: bin.join("SilverPalaceClient-Win64-Shipping.exe"), bin_dir: bin, launcher: None };
        let host = crate::host::RecordingHost::new();
        // leak the host box — tests are short-lived; gives WriteEnv its 'static host
        let host_ref: &'static crate::host::RecordingHost = Box::leak(Box::new(crate::host::RecordingHost::new()));
        let ctx = Ctx { user_data: ud, game: Some(game) };
        (WriteEnv::with_running(&ctx, host_ref, &NOT_RUNNING), host)
    }

    fn tmpbase(tag: &str) -> std::path::PathBuf {
        crate::testutil::unique_dir(tag)
    }

    fn spf_zip(path: &Path) {
        let f = std::fs::File::create(path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        use std::io::Write;
        w.start_file("deep/nested/SPF.asi", opts).unwrap();
        w.write_all(b"spf-asi-bytes").unwrap();
        w.start_file("deep/nested/_SPF/payload.txt", opts).unwrap();
        w.write_all(b"payload").unwrap();
        w.start_file("deep/nested/_SPF/spf.ini", opts).unwrap();
        w.write_all(b"zip-ini-should-not-win").unwrap();
        w.finish().unwrap();
    }

    #[test]
    fn channel_install_status_toggle_remove() {
        let base = tmpbase("spfchan");
        let (env, _host) = mk_env(&base);
        let zip_path = base.join("spf.zip");
        spf_zip(&zip_path);
        // pre-seed a user spf.ini — must survive install AND removal
        let game = env.game.as_ref().unwrap();
        let userdir = game.root.join("SilverPalace").join("Content").join("Paks").join("AuroraMods").join("_SPF");
        std::fs::create_dir_all(&userdir).unwrap();
        std::fs::write(userdir.join("spf.ini"), b"user-config").unwrap();

        let r = spf_install(&env, &json!({"path": zip_path.to_string_lossy()}));
        assert!(r.get("error").is_none(), "install ok: {}", r);
        let st = spf_status(&env);
        assert_eq!(st.get("installed").and_then(|v| v.as_bool()), Some(true), "installed: {}", st);
        assert_eq!(st.get("registered").and_then(|v| v.as_bool()), Some(true), "registered: {}", st);
        // user spf.ini preserved over the zip copy
        assert_eq!(std::fs::read(userdir.join("spf.ini")).unwrap(), b"user-config");
        // payload merged
        assert!(userdir.join("payload.txt").is_file());
        // asi deployed enabled
        assert!(game.bin_dir.join("Everlight").join("Plugins").join("SPF.asi").is_file());

        // toggle off -> asi disabled through the extra registry
        let eid = st.get("extraId").and_then(|v| v.as_str()).unwrap().to_string();
        let r = spf_toggle(&env, &json!({"id": eid, "enabled": false}));
        assert!(r.get("error").is_none(), "toggle off: {}", r);
        let st = spf_status(&env);
        assert_eq!(st.get("enabled").and_then(|v| v.as_bool()), Some(false), "disabled: {}", st);

        // remove: registry entry gone, payload non-user files removed, user ini preserved
        let r = spf_remove(&env);
        assert!(r.get("error").is_none(), "remove: {}", r);
        assert_eq!(std::fs::read(userdir.join("spf.ini")).unwrap(), b"user-config", "user ini survives removal");
        assert!(!userdir.join("payload.txt").exists(), "payload removed");
        let st = spf_status(&env);
        assert_eq!(st.get("registered").and_then(|v| v.as_bool()), Some(false));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn zip_without_spf_asi_writes_nothing() {
        let base = tmpbase("spfnoasi");
        let (env, _host) = mk_env(&base);
        let zip_path = base.join("nospf.zip");
        let f = std::fs::File::create(&zip_path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        use std::io::Write;
        w.start_file("readme.txt", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"no asi here").unwrap();
        // a NotSPF.asi suffix lookalike must not count as SPF.asi
        w.start_file("nested/NotSPF.asi", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"impostor").unwrap();
        w.finish().unwrap();
        let game = env.game.as_ref().unwrap();
        let everlight = game.bin_dir.join("Everlight");
        let r = spf_install(&env, &json!({"path": zip_path.to_string_lossy()}));
        assert!(r.get("error").is_some(), "must fail: {}", r);
        assert!(!everlight.exists(), "no writes happened");
    }

    #[test]
    fn mutations_refuse_while_game_running() {
        let base = tmpbase("spfrun");
        let (env, _host) = mk_env(&base);
        // rebuild env with a running probe
        static RUNNING: FakeRunning = FakeRunning(true);
        let ctx = crate::readers::Ctx { user_data: env.user_data.clone(), game: env.game.clone() };
        let host = Box::leak(Box::new(crate::host::RecordingHost::new()));
        let env2 = WriteEnv::with_running(&ctx, host, &RUNNING);
        for v in [
            spf_install(&env2, &json!({"path": "x.zip"})),
            spf_toggle(&env2, &json!({"enabled": false})),
            spf_remove(&env2),
        ] {
            let e = v.get("error").cloned().unwrap_or(json!({}));
            assert!(e != json!({}), "must error while running: {}", v);
        }
        // status stays readable
        assert!(spf_status(&env2).get("error").is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn remove_rejected_when_not_registered() {
        let base = tmpbase("spfunreg");
        let (env, _host) = mk_env(&base);
        let r = spf_remove(&env);
        assert!(r.get("error").is_some(), "unregistered removal must fail: {}", r);
        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn raw_impostor_asi_rejected() {
        let base = tmpbase("spfimpostor");
        let (env, _host) = mk_env(&base);
        // a raw file whose basename is not exactly SPF.asi is never accepted
        for name in ["NotSPF.asi", "spf.asi.bak", "xSPF.asi", "random.asi"] {
            let imp = base.join(name);
            std::fs::write(&imp, b"impostor").unwrap();
            let r = spf_install(&env, &json!({"path": imp.to_string_lossy()}));
            assert!(r.get("error").is_some(), "{} must fail: {}", name, r);
        }
        // exact basename, any case, is accepted past the input gate
        let good = base.join("spf.ASI");
        std::fs::write(&good, b"asi-bytes").unwrap();
        let r = spf_install(&env, &json!({"path": good.to_string_lossy()}));
        assert!(r.get("error").is_none(), "exact basename case-insensitive ok: {}", r);
        let game = env.game.as_ref().unwrap();
        assert!(!game.bin_dir.join("Everlight").join("Plugins").join("NotSPF.asi").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn zip_with_duplicate_spf_asi_rejected() {
        let base = tmpbase("spfdup");
        let (env, _host) = mk_env(&base);
        let zip_path = base.join("dup.zip");
        let f = std::fs::File::create(&zip_path).unwrap();
        let mut w = zip::ZipWriter::new(f);
        use std::io::Write;
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("a/SPF.asi", opts).unwrap();
        w.write_all(b"one").unwrap();
        w.start_file("b/spf.asi", opts).unwrap();
        w.write_all(b"two").unwrap();
        w.finish().unwrap();
        let game = env.game.as_ref().unwrap();
        let everlight = game.bin_dir.join("Everlight");
        let r = spf_install(&env, &json!({"path": zip_path.to_string_lossy()}));
        assert!(r.get("error").is_some(), "duplicate SPF must fail: {}", r);
        assert!(!everlight.exists(), "no writes happened");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn malformed_zip_rejected_without_writes() {
        let base = tmpbase("spfbadzip");
        let (env, _host) = mk_env(&base);
        let zip_path = base.join("broken.zip");
        std::fs::write(&zip_path, b"this is not a zip archive at all").unwrap();
        let game = env.game.as_ref().unwrap();
        let everlight = game.bin_dir.join("Everlight");
        let r = spf_install(&env, &json!({"path": zip_path.to_string_lossy()}));
        assert!(r.get("error").is_some(), "malformed zip must fail: {}", r);
        assert!(!everlight.exists(), "no writes happened");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn install_refuses_over_unmanaged_manual_install() {
        let base = tmpbase("spfunman");
        let (env, _host) = mk_env(&base);
        // drop a manual SPF.asi into the deploy target without any registry entry
        let game = env.game.as_ref().unwrap();
        let plugins = game.bin_dir.join("Everlight").join("Plugins");
        std::fs::create_dir_all(&plugins).unwrap();
        std::fs::write(plugins.join("SPF.asi"), b"manual-install").unwrap();
        let zip_path = base.join("spf.zip");
        spf_zip(&zip_path);
        let r = spf_install(&env, &json!({"path": zip_path.to_string_lossy()}));
        assert!(r.get("error").is_some(), "unmanaged install must refuse overwrite: {}", r);
        // the manual file is untouched
        assert_eq!(std::fs::read(plugins.join("SPF.asi")).unwrap(), b"manual-install");
        let _ = std::fs::remove_dir_all(&base);
    }
}
