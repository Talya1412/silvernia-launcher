use super::*;
use crate::mods::ti;
use crate::writes::wsinstall::gb_url_of;
use std::collections::BTreeMap;

pub(crate) static COMMIT: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn blocked(reason: &str) -> Value {
    let msg = format!("Không thể xác minh đúng bản mod ({reason}). Hãy kiểm tra thư viện trước.");
    let mut v = err_envelope("identity-conflict", &msg, &msg);
    v["identityConflict"] = json!(true);
    v["reason"] = json!(reason);
    v["message"] = json!(msg);
    v
}

pub(crate) fn registry(env: &WriteEnv) -> Result<Value, &'static str> {
    let p = inst_file(&env.user_data);
    if crate::mods::has_reparse_ancestor_or_target(&p) { return Err("unsafe-path"); }
    match p.try_exists() {
        Ok(false) => Ok(json!({})),
        Ok(true) => crate::readers::read_json_file(&p).filter(Value::is_object).ok_or("invalid-registry"),
        Err(_) => Err("invalid-registry"),
    }
}

pub(crate) fn claims<'a>(inst: &'a Value, name: &str) -> impl Iterator<Item=(&'a String, &'a Value)> {
    let key = name.to_lowercase();
    inst.as_object().into_iter().flatten().filter(move |(_, r)| {
        r["kind"] != "extra" && r["modName"].as_str().is_some_and(|s| s.to_lowercase() == key)
    })
}

fn stem_key(s: &str) -> String {
    strip_prio_suffix(s).to_lowercase()
}

// A priority change renames every member of the set. Bind the base stem and
// extension->digest map, not the folder label, timestamps, or preview.
pub(crate) fn fingerprint(dir: &Path) -> Result<Value, &'static str> {
    let files = scan::pak_set_files(dir);
    if !scan::vi_valid(&files) { return Err("invalid-payload"); }
    let mut hashes = BTreeMap::new();
    for p in &files {
        if crate::mods::has_reparse_ancestor_or_target(p) { return Err("unsafe-path"); }
        let ext = p.extension().and_then(|s| s.to_str()).ok_or("invalid-payload")?;
        hashes.insert(ext.to_lowercase(), ti::sha256_file(p).ok_or("unreadable-payload")?);
    }
    let stem = files[0].file_stem().and_then(|s| s.to_str()).ok_or("invalid-payload")?;
    Ok(json!({"stem":stem_key(stem), "sha256":hashes}))
}

pub(crate) fn source(m: &Value) -> Option<Value> {
    let (provider, id) = if let Some(url) = gb_url_of(m) {
        ("gamebanana", crate::workshopdl::extract_gamebanana_mod_id(&url)?)
    } else {
        ("nexus", m["nexusModId"].as_u64()?)
    };
    (id > 0).then(|| json!({"provider":provider,"id":id,"variant":m["variantName"].as_str().unwrap_or("")}))
}

pub(crate) fn file_matches(rec: &Value, file: &str) -> bool {
    !file.is_empty() && rec["gbFile"].as_str().is_some_and(|s| s.eq_ignore_ascii_case(file))
}

pub(crate) fn check_source(rec: &Value, m: &Value) -> Result<(), &'static str> {
    if let Some(s) = rec.get("verifiedSource") {
        if source(m).as_ref() != Some(s) { return Err("source-mismatch"); }
    }
    if let (Some(new), Some(old)) = (version(m), version(rec)) {
        if new < old { return Err("downgrade"); }
    }
    if let Some(file) = m["gbFile"].as_str().or_else(|| m["fileName"].as_str()) {
        if !file_matches(rec, file) { return Err("file-mismatch"); }
    }
    Ok(())
}

pub(crate) fn verify<'a>(env: &WriteEnv, inst: &Value, id: &str, items: &'a [scan::ModItem])
    -> Result<&'a scan::ModItem, &'static str> {
    let rec = &inst[id];
    let name = rec["modName"].as_str().filter(|s| !s.is_empty()).ok_or("missing-record")?;
    if rec["kind"] == "extra" { return Err("wrong-kind"); }
    if claims(inst, name).count() != 1 { return Err("duplicate-owner"); }
    let low = name.to_lowercase();
    let mut hits = items.iter().filter(|it| it.name.to_lowercase() == low);
    let it = hits.next().ok_or("missing-folder")?;
    if hits.next().is_some() { return Err("duplicate-folder"); }
    let layout = env.layout().ok_or("missing-game")?;
    let ti = ti_env(env, &layout).map_err(|_| "unsafe-path")?;
    if crate::mods::has_reparse_ancestor_or_target(&it.dir)
        || ti.find_item(&it.name).map_err(|_| "missing-folder")?.0 != it.folder {
        return Err("ambiguous-path");
    }
    if rec["stem"].as_str().is_some_and(|s| stem_key(s) != stem_key(&it.stem)) {
        return Err("file-mismatch");
    }
    let files = scan::pak_set_files(&it.dir);
    if ti::is_pure_pak(&files) {
        let dst = ti.game.sp_local_paks().join(files[0].file_name().unwrap());
        if ti::lexists(&dst) && (crate::mods::has_reparse_ancestor_or_target(&dst) || !ti::pure_match(&ti.game, &files[0])) {
            return Err("deployment-changed");
        }
    }
    match (rec.get("verifiedSource"),rec.get("contentFingerprint")) {
        (Some(src),Some(fp)) => {
            if src["id"].as_u64().unwrap_or(0) == 0 || rec["verifiedFile"] != rec["gbFile"]
                || !file_matches(rec, rec["verifiedFile"].as_str().unwrap_or("")) {
                return Err("file-mismatch");
            }
            if &fingerprint(&it.dir)? != fp { return Err("payload-changed"); }
        }
        // Legacy archive names are not PAK stems. Never invent a digest for
        // these rows, and never use an unverified row for a batch update.
        (None,None) if rec.get("verifiedFile").is_none() => (),
        _ => return Err("incomplete-identity"),
    }
    Ok(it)
}

// Re-resolve after downloading: the game, library and registry may have
// changed while the network request was in flight. No name-only replacement.
pub(crate) fn commit(
    env: &WriteEnv, ti: &TiEnvX<'_>, id: i64, staged: &Path, receipt: Value, expected: Option<&Value>,
) -> Result<(), Value> {
    let _lock = COMMIT.lock().map_err(|_| blocked("busy"))?;
    let mut inst = registry(env).map_err(blocked)?;
    let key = id.to_string();
    let name = receipt["modName"].as_str().unwrap_or("");
    if safe_folder(name).as_deref() != Some(name) || name.starts_with('.') {
        return Err(blocked("unsafe-path"));
    }
    let items = scan_items(env);
    let mut ops = vec![];
    let dest = if let Some(expected) = expected {
        let old = verify(env, &inst, &key, &items).map_err(blocked)?;
        if old.name != name || &queue_stamp(&inst[&key], &old.dir).map_err(blocked)? != expected {
            return Err(blocked("stale-install"));
        }
        let new = &receipt["contentFingerprint"];
        if new["stem"] != expected["payload"]["stem"] {
            return Err(blocked("file-mismatch"));
        }
        let files = scan::pak_set_files(&old.dir);
        let deployed = ti::inside(&ti.deployed_root(), &old.folder, name).map_err(|_| blocked("unsafe-path"))?;
        let local = ti.game.sp_local_paks().join(files[0].file_name().unwrap());
        let live_dir = ti::lexists(&deployed);
        let pure = ti::is_pure_pak(&files) && ti::lexists(&local);
        if live_dir || pure || old.enabled {
            // Update only exact, verified deployed copies. Never infer how to
            // migrate a different layout, disabled copy, or a legacy deployment.
            if env.game_running() || !old.enabled || live_dir == pure
                || (live_dir && !ti::deployed_matches(&files, &deployed, false, false))
                || new["sha256"].as_object().map(|o| o.len()) != Some(files.len()) {
                return Err(blocked("deployment-changed"));
            }
            for f in &files {
                let base = f.file_name().unwrap();
                let to = if pure { local.clone() } else { deployed.join(base) };
                let from = staged.join(base);
                if !from.is_file() || crate::mods::has_reparse_ancestor_or_target(&to) {
                    return Err(blocked("file-mismatch"));
                }
                let ext = f.extension().unwrap().to_string_lossy().to_lowercase();
                let sha256 = new["sha256"][&ext].as_str().ok_or_else(|| blocked("file-mismatch"))?.to_string();
                ops.push(FsOp::CopyVerified { from, to, sha256 });
            }
        }
        let backup = ti.library.join(".sp-workshop-backups").join(format!("{id}-{}",env.clock.now_ms()));
        if ti::lexists(&backup) || crate::mods::has_reparse_ancestor_or_target(&backup) {
            return Err(blocked("unsafe-backup"));
        }
        let metadata = backup.with_extension("json");
        let metadata_tmp = metadata.with_file_name(format!(
            "{}.sln-tmp",
            metadata.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        ));
        let occupied = |p: &Path| match std::fs::symlink_metadata(p) {
            Ok(_) => true,
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        };
        if occupied(&metadata) || occupied(&metadata_tmp)
            || crate::mods::has_reparse_ancestor_or_target(&metadata)
            || crate::mods::has_reparse_ancestor_or_target(&metadata_tmp) {
            return Err(blocked("unsafe-backup"));
        }
        ops.push(FsOp::WriteFile {
            path: metadata,
            data: serde_json::to_vec(&json!({"id":id,"before":inst[&key],"after":receipt,"oldFingerprint":expected["payload"]}))
                .map_err(|_| blocked("invalid-registry"))?,
        });
        ops.push(FsOp::Move { from: old.dir.clone(), to: backup });
        old.dir.clone()
    } else {
        let target = ti::inside(&ti.library, "", name).map_err(|_| blocked("unsafe-path"))?;
        if inst.get(&key).is_some() || claims(&inst,name).next().is_some()
            || items.iter().any(|it| it.name.to_lowercase() == name.to_lowercase())
            || ti::lexists(&target) || ti::lexists(&ti.deployed_root().join(name))
            || crate::mods::has_reparse_ancestor_or_target(&target) {
            return Err(blocked("name-in-use"));
        }
        target
    };
    ops.push(FsOp::Move { from: staged.to_path_buf(), to: dest });
    inst[&key] = receipt;
    ops.push(FsOp::WriteFile {
        path: inst_file(&env.user_data),
        data: serde_json::to_vec_pretty(&inst).map_err(|_| blocked("invalid-registry"))?,
    });
    run_tx(&ti.run, &ops, json!({"workshop":id}), json!({"kind":"workshop","id":id}))
        .map_err(|e| mods_err(&e))?;
    Ok(())
}

pub(crate) fn protect_delete(env: &WriteEnv, name: &str, mid: Option<&Value>) -> Result<Option<String>, &'static str> {
    let inst = registry(env)?;
    let owner = claims(&inst,name).next().map(|(id,_)| id.clone());
    if let Some(v) = mid {
        let key = v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string());
        if owner.as_ref() != Some(&key) { return Err("stale-queue"); }
    }
    let items = scan_items(env);
    if let Some(id) = &owner {
        verify(env, &inst, id, &items)?;
    } else if items.iter().filter(|e| e.name.to_lowercase() == name.to_lowercase()).count() > 1 {
        return Err("duplicate-folder");
    }
    Ok(owner)
}

pub(crate) fn queue_stamp(rec: &Value, dir: &Path) -> Result<Value, &'static str> {
    Ok(json!({"record":rec,"payload":fingerprint(dir)?}))
}

pub(crate) fn delete_op(env: &WriteEnv, name: &str) -> Result<Value, &'static str> {
    let mut op = json!({"kind":"delete","modName":name});
    if let Some(id) = protect_delete(env, name, None)? {
        let inst = registry(env)?;
        let items = scan_items(env);
        let item = verify(env, &inst, &id, &items)?;
        op["modId"] = json!(id.parse::<i64>().map_err(|_| "invalid-id")?);
        op["identity"] = queue_stamp(&inst[&id], &item.dir)?;
    }
    Ok(op)
}

pub(crate) fn toggle_op(env: &WriteEnv, id: i64, name: &str, enabled: bool) -> Result<Value, &'static str> {
    let inst = registry(env)?;
    let key = id.to_string();
    let items = scan_items(env);
    let item = verify(env, &inst, &key, &items)?;
    if item.name.to_lowercase() != name.to_lowercase() { return Err("name-mismatch"); }
    Ok(json!({
        "kind":"toggle",
        "modId":id,
        "modName":item.name,
        "enabled":enabled,
        "identity":queue_stamp(&inst[&key], &item.dir)?,
    }))
}

pub(crate) fn check_queue(env: &WriteEnv, op: &Value) -> ModsResult<()> {
    let name = op["modName"].as_str().unwrap_or("");
    let fail = |s: &str| ModsError::Invalid(format!("Workshop identity conflict: {s}"));
    let owner = protect_delete(env,name,op.get("modId")).map_err(fail)?;
    if op["kind"] == "ws-update" || (op["kind"] == "delete" && owner.is_some())
        || (op["kind"] == "toggle" && op.get("modId").is_some()) || op.get("identity").is_some() {
        let id = owner.ok_or_else(|| fail("missing-record"))?;
        let inst = registry(env).map_err(fail)?;
        let items = scan_items(env);
        let item = verify(env,&inst,&id,&items).map_err(fail)?;
        if op["identity"] != queue_stamp(&inst[&id], &item.dir).map_err(fail)? {
            return Err(fail("stale-queue"));
        }
    }
    Ok(())
}

fn version(v: &Value) -> Option<Vec<u64>> {
    let s = v["version"].as_str()?.trim().trim_start_matches(['v','V']);
    let mut parts = s.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u64>>>()?;
    while parts.last() == Some(&0) { parts.pop(); }
    Some(parts)
}

pub(crate) fn is_outdated(m: &Value, rec: Option<&Value>) -> bool {
    let Some(rec) = rec else { return false };
    rec["identityConflict"] != true && rec.get("contentFingerprint").is_some()
        && matches!((version(m),version(rec)), (Some(new),Some(old)) if new > old)
        && check_source(rec,m).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Idle;
    impl GameRunning for Idle {
        fn running(&self) -> bool { false }
    }

    fn fixture(registry: Value, check: impl FnOnce(&WriteEnv, &Path)) {
        let root = crate::testutil::unique_dir("ws-identity");
        let game = root.join("game");
        let ctx = Ctx {
            user_data: root.join("ud"),
            game: Some(crate::game::GameLayout {
                exe: game.join("test.exe"), launcher: None,
                bin_dir: game.join("SilverPalace/Binaries/Win64"), root: game,
            }),
        };
        let host = crate::host::RecordingHost::new();
        let env = WriteEnv::with_running(&ctx, &host, &Idle);
        let dir = scan::current_library(&ctx).unwrap().join("PegasusSkins");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        std::fs::write(dir.join("Pegasus.pak"), b"old").unwrap();
        write_json_atomic(&inst_file(&ctx.user_data), &registry).unwrap();
        check(&env, &dir);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pegasus_duplicate_ownership() {
        fixture(json!({"11211":{"modName":"PegasusSkins"},"11226":{"modName":"pegasusskins"}}), |env, _| {
            let live = live_installed(env);
            for id in ["11211", "11226"] {
                assert_eq!(live[id]["stem"], "Pegasus");
                assert_eq!(live[id]["identityConflict"], true, "{live}");
            }
        });
    }

    #[test]
    fn bentham_date_only() {
        let old = json!({"version":"4.5","gbFile":"Bentham.zip","updatedAt":"2026-01-01"});
        let mut new = old.clone();
        new["updatedAt"] = json!("2026-01-02");
        assert!(!is_outdated(&new, Some(&old)));
    }

    #[test]
    fn source_mismatch_rejected() {
        let rec = json!({"verifiedSource":{"provider":"gamebanana","id":111,"variant":""},
            "gbFile":"Pegasus.zip","verifiedFile":"Pegasus.zip"});
        let other = json!({"gbModUrl":"https://gamebanana.com/mods/222"});
        assert_eq!(check_source(&rec, &other), Err("source-mismatch"));
        let same = json!({"gbModUrl":"https://gamebanana.com/mods/111"});
        assert!(check_source(&rec, &same).is_ok());
    }

    #[test]
    fn numeric_downgrade_rejected_and_legacy_same_version_allowed() {
        let manual = json!({"version":"1.10","gbFile":"Pegasus.zip"});
        let older = json!({"version":"1.2","gbFile":"Pegasus.zip"});
        assert_eq!(check_source(&manual, &older), Err("downgrade"));
        let same = json!({"version":"v1.10.0","gbFile":"Pegasus.zip"});
        assert!(check_source(&manual, &same).is_ok());
        let newer = json!({"version":"1.11","gbFile":"Pegasus.zip"});
        assert!(check_source(&manual, &newer).is_ok());
        let incomparable = json!({"version":"beta","gbFile":"Pegasus.zip"});
        assert!(check_source(&manual, &incomparable).is_ok());
    }

    #[test]
    fn queue_stale_rejected() {
        fixture(json!({"11211":{"modName":"PegasusSkins","version":"1.0","gbFile":"Pegasus.zip"}}), |env, _| {
            let inst = registry(env).unwrap();
            let items = scan_items(env);
            let item = verify(env, &inst, "11211", &items).unwrap();
            let mut op = json!({"kind":"delete","modName":"PegasusSkins","modId":11211,
                "identity":queue_stamp(&inst["11211"], &item.dir).unwrap()});
            assert!(check_queue(env, &op).is_ok());
            op["identity"]["payload"]["stem"] = json!("tampered");
            let err = check_queue(env, &op).unwrap_err();
            assert!(format!("{err:?}").contains("stale-queue"), "{err:?}");
        });
    }

    #[test]
    fn toggle_op_stamps_identity_and_missing_stamp_is_stale() {
        fixture(json!({"11211":{"modName":"PegasusSkins","version":"1.0","gbFile":"Pegasus.zip"}}), |env, _| {
            let op = toggle_op(env, 11211, "PegasusSkins", true).unwrap();
            assert_eq!(op["modName"], "PegasusSkins");
            assert!(op["identity"].is_object());
            assert!(check_queue(env, &op).is_ok());
            let missing = json!({"kind":"toggle","modName":"PegasusSkins","modId":11211,"enabled":true});
            let err = check_queue(env, &missing).unwrap_err();
            assert!(format!("{err:?}").contains("stale-queue"), "{err:?}");
        });
    }

    #[test]
    fn commit_valid_update_stores_receipt_with_fingerprint() {
        let root = crate::testutil::unique_dir("ws-commit-identity");
        let game = root.join("game");
        let ctx = Ctx {
            user_data: root.join("ud"),
            game: Some(crate::game::GameLayout {
                exe: game.join("test.exe"), launcher: None,
                bin_dir: game.join("SilverPalace/Binaries/Win64"), root: game,
            }),
        };
        let host = crate::host::RecordingHost::new();
        let env = WriteEnv::with_running(&ctx, &host, &Idle);
        let lib = scan::current_library(&ctx).unwrap();
        let dir = lib.join("PegasusSkins");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        std::fs::write(dir.join("Pegasus.pak"), b"old").unwrap();
        let before_fp = fingerprint(&dir).unwrap();
        let before = json!({
            "version":"1.0",
            "updatedAt":"2026-01-01",
            "modName":"PegasusSkins",
            "gbFile":"Pegasus.zip",
            "verifiedSource":{"provider":"gamebanana","id":11211,"variant":""},
            "verifiedFile":"Pegasus.zip",
            "contentFingerprint":before_fp,
        });
        write_json_atomic(&inst_file(&ctx.user_data), &json!({"11211":before.clone()})).unwrap();
        let inst = registry(&env).unwrap();
        let items = scan_items(&env);
        let item = verify(&env, &inst, "11211", &items).unwrap();
        let expected = queue_stamp(&inst["11211"], &item.dir).unwrap();
        let layout = env.layout().unwrap();
        let ti = ti_env(&env, &layout).unwrap();
        let staged = root.join("stage").join("payload");
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join("Pegasus.pak"), b"new").unwrap();
        let mut receipt = before.clone();
        receipt["version"] = json!("1.1");
        receipt["contentFingerprint"] = fingerprint(&staged).unwrap();
        commit(&env, &ti, 11211, &staged, receipt.clone(), Some(&expected)).unwrap();

        assert_eq!(std::fs::read(dir.join("Pegasus.pak")).unwrap().as_slice(), b"new");
        let after = registry(&env).unwrap();
        assert_eq!(after["11211"], receipt);
        assert_eq!(after["11211"]["contentFingerprint"], fingerprint(&dir).unwrap());
        let backup_root = lib.join(".sp-workshop-backups");
        let metas: Vec<_> = std::fs::read_dir(&backup_root).unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
            .collect();
        assert_eq!(metas.len(), 1);
        let meta: Value = serde_json::from_slice(&std::fs::read(&metas[0]).unwrap()).unwrap();
        assert_eq!(meta["id"], json!(11211));
        assert_eq!(meta["before"], before);
        assert_eq!(meta["after"], receipt);
        assert_eq!(meta["oldFingerprint"], expected["payload"]);
        std::fs::remove_dir_all(root).unwrap();
    }
}
