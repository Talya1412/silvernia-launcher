//! User-initiated rollback of verified workshop-mod updates.
//!
//! The update path leaves the old library folder in `.sp-workshop-backups` and
//! a small receipt beside it. This channel is deliberately narrow: it never
//! accepts paths, never downloads anything, and only swaps a byte-identical,
//! disabled library item with its byte-identical backup after a single-use
//! consent ticket is consumed.

use super::engine::{self, identity, WriteEnv};
use crate::mods::tx::{run_tx, FsOp};
use crate::mods::Clock;
use crate::mods_scan as scan;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const CONSENT_TTL_MS: u64 = 10 * 60 * 1000;
const MAX_BACKUPS: usize = 256;

fn err(code: &str, msg: &str) -> Value {
    engine::err_envelope(code, msg, msg)
}

fn parse_backup_name(name: &str) -> Option<(u64, u64)> {
    if name.len() > 80 || !name.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return None;
    }
    let (a, b) = name.split_once('-')?;
    if a.is_empty() || b.is_empty() || b.contains('-') || a.starts_with('0') {
        return None;
    }
    let id = a.parse::<u64>().ok().filter(|v| *v > 0)?;
    let millis = b.parse::<u64>().ok()?;
    Some((id, millis))
}

fn valid_workshop_receipt(v: &Value) -> bool {
    v.is_object()
        && v["modName"].as_str().is_some_and(|s| !s.is_empty())
        && v["contentFingerprint"].is_object()
}

fn canonical(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut rows: Vec<_> = map.iter().collect();
            rows.sort_by(|(a, _), (b, _)| a.cmp(b));
            let mut out = Map::new();
            for (k, val) in rows {
                out.insert(k.clone(), canonical(val));
            }
            Value::Object(out)
        }
        Value::Array(xs) => Value::Array(xs.iter().map(canonical).collect()),
        _ => v.clone(),
    }
}

fn digest_value(v: &Value) -> String {
    format!("{:x}", Sha256::digest(canonical(v).to_string().as_bytes()))
}

fn backup_digest(receipt: &Value, payload_fingerprint: &Value) -> String {
    digest_value(&json!({
        "receipt": receipt,
        "payloadFingerprint": payload_fingerprint,
    }))
}

fn backup_root(env: &WriteEnv) -> Result<PathBuf, &'static str> {
    let layout = env.layout().ok_or("missing-game")?;
    Ok(engine::effective_library(env, &layout).join(".sp-workshop-backups"))
}

fn read_backup(root: &Path, name: &str) -> Result<(Value, PathBuf, PathBuf), &'static str> {
    let (id, _) = parse_backup_name(name).ok_or("invalid-backup")?;
    let dir = root.join(name);
    let receipt_path = root.join(format!("{name}.json"));
    if crate::mods::has_reparse_ancestor_or_target(&dir)
        || crate::mods::has_reparse_ancestor_or_target(&receipt_path)
    {
        return Err("unsafe-path");
    }
    let dm = std::fs::symlink_metadata(&dir).map_err(|_| "missing-backup")?;
    let rm = std::fs::symlink_metadata(&receipt_path).map_err(|_| "missing-receipt")?;
    if !dm.is_dir() || !rm.is_file() {
        return Err("invalid-backup");
    }
    let receipt = crate::readers::read_json_file(&receipt_path).ok_or("invalid-receipt")?;
    if receipt["id"].as_u64() != Some(id)
        || !valid_workshop_receipt(&receipt["before"])
        || !valid_workshop_receipt(&receipt["after"])
        || !receipt["oldFingerprint"].is_object()
        || receipt["before"]["modName"] != receipt["after"]["modName"]
        || receipt["before"]["contentFingerprint"] != receipt["oldFingerprint"]
    {
        return Err("invalid-receipt");
    }
    Ok((receipt, dir, receipt_path))
}

fn receipt_source_valid(rec: &Value) -> Result<(), &'static str> {
    let src = rec
        .get("verifiedSource")
        .filter(|v| v.is_object())
        .ok_or("source-mismatch")?;
    // The provider ID is not the catalog ID. Both receipts must bind to the
    // same source, while read_backup checks the separate catalog key.
    if src["id"].as_u64().unwrap_or(0) == 0 {
        return Err("ownership-mismatch");
    }
    if !matches!(src["provider"].as_str(), Some("gamebanana" | "nexus"))
        || !src["variant"].is_string()
    {
        return Err("source-mismatch");
    }
    if !identity::file_matches(rec, rec["verifiedFile"].as_str().unwrap_or("")) {
        return Err("file-mismatch");
    }
    Ok(())
}

fn validate_receipt_identity(receipt: &Value, item_name: &str) -> Result<(), &'static str> {
    let before = &receipt["before"];
    let after = &receipt["after"];
    if before["modName"] != after["modName"] || after["modName"].as_str() != Some(item_name) {
        return Err("name-mismatch");
    }
    if before["verifiedSource"] != after["verifiedSource"] {
        return Err("source-mismatch");
    }
    for rec in [before, after] {
        if rec["kind"] == "extra" {
            return Err("wrong-kind");
        }
        receipt_source_valid(rec)?;
    }
    if before["contentFingerprint"]["stem"] != after["contentFingerprint"]["stem"] {
        return Err("file-mismatch");
    }
    Ok(())
}

fn exact_backup_payload(dir: &Path) -> Result<(), &'static str> {
    let files = scan::pak_set_files(dir);
    if !scan::vi_valid(&files) {
        return Err("invalid-payload");
    }
    let mut expected: HashSet<String> = files
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let mut seen = 0usize;
    for ent in std::fs::read_dir(dir).map_err(|_| "backup-changed")? {
        let ent = ent.map_err(|_| "backup-changed")?;
        let path = ent.path();
        let meta = std::fs::symlink_metadata(&path).map_err(|_| "backup-changed")?;
        if meta.file_type().is_symlink() || crate::mods::is_reparse_point(&path) {
            return Err("unsafe-path");
        }
        let name = ent.file_name().to_string_lossy().into_owned();
        if meta.is_file()
            && meta.len() <= 8 * 1024 * 1024
            && matches!(
                name.as_str(),
                "preview_SP.png" | "preview_SP.jpg" | "preview_SP.webp"
            )
        {
            continue;
        }
        if !meta.is_file() || !expected.remove(&name) {
            return Err("foreign-extra");
        }
        seen += 1;
    }
    if seen != files.len() || !expected.is_empty() {
        return Err("backup-changed");
    }
    Ok(())
}

fn tree_has_link(root: &Path) -> bool {
    if crate::mods::has_reparse_ancestor_or_target(root) {
        return true;
    }
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth >= 64 {
            return true;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return true;
        };
        for ent in rd.flatten() {
            let path = ent.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                return true;
            };
            if meta.file_type().is_symlink() || crate::mods::is_reparse_point(&path) {
                return true;
            }
            if meta.is_dir() {
                stack.push((path, depth + 1));
            }
        }
    }
    false
}

fn backup_names(root: &Path) -> Result<Vec<String>, &'static str> {
    if !root.exists() {
        return Ok(vec![]);
    }
    if crate::mods::has_reparse_ancestor_or_target(root) {
        return Err("unsafe-path");
    }
    let mut out = vec![];
    for ent in std::fs::read_dir(root).map_err(|_| "unreadable-backups")? {
        let ent = ent.map_err(|_| "unreadable-backups")?;
        let meta = std::fs::symlink_metadata(ent.path()).map_err(|_| "unreadable-backups")?;
        if !meta.is_file() {
            continue;
        }
        let Some(file) = ent.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(stem) = file.strip_suffix(".json") else {
            continue;
        };
        if parse_backup_name(stem).is_some() {
            out.push(stem.to_string());
        }
    }
    out.sort();
    out.dedup();
    if out.len() > MAX_BACKUPS {
        return Err("too-many-backups");
    }
    Ok(out)
}

struct Ready<'a> {
    id: u64,
    item: &'a scan::ModItem,
    receipt: Value,
    backup_dir: PathBuf,
    receipt_path: PathBuf,
    installed_digest: String,
    backup_digest: String,
}

fn assess<'a>(
    env: &WriteEnv,
    inst: &Value,
    items: &'a [scan::ModItem],
    root: &Path,
    name: &str,
) -> Result<Ready<'a>, &'static str> {
    let (id, _) = parse_backup_name(name).ok_or("invalid-backup")?;
    if env.game_running() {
        return Err("game-running");
    }
    let (receipt, backup_dir, receipt_path) = read_backup(root, name)?;
    if crate::mods::has_reparse_ancestor_or_target(&backup_dir) {
        return Err("unsafe-path");
    }
    exact_backup_payload(&backup_dir)?;
    if tree_has_link(&backup_dir) {
        return Err("unsafe-path");
    }
    let backup_fp = identity::fingerprint(&backup_dir).map_err(|e| {
        if e == "unsafe-path" {
            "unsafe-path"
        } else {
            "backup-changed"
        }
    })?;
    if backup_fp != receipt["oldFingerprint"] {
        return Err("backup-changed");
    }
    let key = id.to_string();
    let rec = inst.get(&key).ok_or("missing-record")?;
    if rec != &receipt["after"] {
        return Err("stale-identity");
    }
    let item = identity::verify(env, inst, &key, items)?;
    if item.enabled {
        return Err("enabled");
    }
    validate_receipt_identity(&receipt, &item.name)?;
    if tree_has_link(&item.dir) {
        return Err("unsafe-path");
    }

    // Offline means no deployed footprint at all. `verify` proves the library
    // payload is untouched; these checks additionally refuse a stale pure-PAK
    // or folder deployment rather than guessing how it should be migrated.
    let layout = env.layout().ok_or("missing-game")?;
    let ti = engine::ti_env_pub(env, &layout).map_err(|_| "unsafe-path")?;
    let files = scan::pak_set_files(&item.dir);
    let deployed = crate::mods::ti::inside(&ti.deployed_root(), &item.folder, &item.name)
        .map_err(|_| "unsafe-path")?;
    if crate::mods::ti::lexists(&deployed) {
        return Err("not-offline");
    }
    if crate::mods::ti::is_pure_pak(&files) {
        let local = ti
            .game
            .sp_local_paks()
            .join(files[0].file_name().ok_or("invalid-payload")?);
        if crate::mods::ti::lexists(&local) {
            return Err("not-offline");
        }
    }

    let installed_digest = digest_value(rec);
    let bdigest = backup_digest(&receipt, &backup_fp);
    Ok(Ready {
        id,
        item,
        receipt,
        backup_dir,
        receipt_path,
        installed_digest,
        backup_digest: bdigest,
    })
}

fn consent_store() -> &'static Mutex<HashMap<String, u64>> {
    static STORE: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn issue_consent_at(
    id: u64,
    backup: &str,
    installed_digest: &str,
    backup_digest: &str,
    now: u64,
) -> Value {
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nonce = digest_value(&json!([
        id,
        backup,
        installed_digest,
        backup_digest,
        now,
        seq,
        std::process::id()
    ]));
    let expires = now.saturating_add(CONSENT_TTL_MS);
    let consent = json!({
        "v": 1,
        "modId": id,
        "backup": backup,
        "installedReceiptDigest": installed_digest,
        "backupDigest": backup_digest,
        "nonce": nonce,
        "expiresAt": expires,
    });
    let key = digest_value(&consent);
    if let Ok(mut store) = consent_store().lock() {
        store.retain(|_, exp| *exp > now);
        store.insert(key, expires);
    }
    consent
}

fn consume_consent_at(consent: &Value, now: u64) -> bool {
    if consent["v"].as_u64() != Some(1)
        || consent["modId"].as_u64().unwrap_or(0) == 0
        || consent["backup"]
            .as_str()
            .and_then(parse_backup_name_ok)
            .is_none()
        || consent["installedReceiptDigest"]
            .as_str()
            .is_none_or(|s| s.len() != 64)
        || consent["backupDigest"]
            .as_str()
            .is_none_or(|s| s.len() != 64)
        || consent["nonce"].as_str().is_none_or(|s| s.len() != 64)
    {
        return false;
    }
    let exp = consent["expiresAt"].as_u64().unwrap_or(0);
    if exp <= now {
        return false;
    }
    let key = digest_value(consent);
    consent_store()
        .lock()
        .ok()
        .and_then(|mut s| s.remove(&key))
        .is_some()
}

fn parse_backup_name_ok(s: &str) -> Option<(u64, u64)> {
    parse_backup_name(s)
}

fn issue_consent(env: &WriteEnv, ready: &Ready<'_>, backup: &str) -> Value {
    issue_consent_at(
        ready.id,
        backup,
        &ready.installed_digest,
        &ready.backup_digest,
        env.clock.now_ms(),
    )
}

fn consume_consent(env: &WriteEnv, consent: &Value) -> bool {
    consume_consent_at(consent, env.clock.now_ms())
}

fn list_backups(env: &WriteEnv) -> Value {
    let root = match backup_root(env) {
        Ok(v) => v,
        Err(e) => return err("state", e),
    };
    let names = match backup_names(&root) {
        Ok(v) => v,
        Err(e) => return err("state", e),
    };
    let _commit_guard = match identity::COMMIT.lock() {
        Ok(g) => g,
        Err(_) => return identity::blocked("busy"),
    };
    let inst = match identity::registry(env) {
        Ok(v) => v,
        Err(e) => return identity::blocked(e),
    };
    let items = engine::scan_items(env);
    let mut rows = vec![];
    for name in names {
        let base = match parse_backup_name(&name) {
            Some((id, millis)) => json!({"modId": id, "backup": name, "backupMillis": millis}),
            None => continue,
        };
        let row = match assess(env, &inst, &items, &root, &name) {
            Ok(ready) => {
                let mut row = base;
                row["restorable"] = json!(true);
                row["modName"] = ready.receipt["after"]["modName"].clone();
                row["currentVersion"] = ready.receipt["after"]["version"].clone();
                row["restoreVersion"] = ready.receipt["before"]["version"].clone();
                row["consent"] = issue_consent(env, &ready, &name);
                row
            }
            Err(reason) => {
                let mut row = base;
                row["restorable"] = json!(false);
                row["reason"] = json!(reason);
                if let Ok((receipt, _, _)) = read_backup(&root, &name) {
                    row["modName"] = receipt["after"]["modName"].clone();
                    row["currentVersion"] = receipt["after"]["version"].clone();
                    row["restoreVersion"] = receipt["before"]["version"].clone();
                }
                row
            }
        };
        rows.push(row);
    }
    json!({"ok": true, "scannedAt": env.clock.now_ms(), "backups": rows})
}

fn restore_one(env: &WriteEnv, backup: &str, consent: &Value) -> Value {
    if parse_backup_name(backup).is_none() {
        return err("invalid-input", "invalid backup id");
    }
    let commit_guard = match identity::COMMIT.lock() {
        Ok(g) => g,
        Err(_) => return identity::blocked("busy"),
    };
    let root = match backup_root(env) {
        Ok(v) => v,
        Err(e) => return err("state", e),
    };
    let inst = match identity::registry(env) {
        Ok(v) => v,
        Err(e) => return identity::blocked(e),
    };
    let items = engine::scan_items(env);
    let ready = match assess(env, &inst, &items, &root, backup) {
        Ok(v) => v,
        Err(e) => return identity::blocked(e),
    };
    if consent["modId"].as_u64() != Some(ready.id)
        || consent["backup"].as_str() != Some(backup)
        || consent["installedReceiptDigest"].as_str() != Some(ready.installed_digest.as_str())
        || consent["backupDigest"].as_str() != Some(ready.backup_digest.as_str())
    {
        return err("stale-consent", "stale restore consent");
    }
    let layout = match env.layout() {
        Some(v) => v,
        None => return err("state", "missing-game"),
    };
    let ti = match engine::ti_env_pub(env, &layout) {
        Ok(v) => v,
        Err(e) => return engine::mods_err(&e),
    };
    let name = ready.item.name.clone();
    let current_dir = ready.item.dir.clone();
    let staging = root.join(format!(".restore-{backup}-{}", env.clock.now_ms()));
    for p in [
        &current_dir,
        &ready.backup_dir,
        &ready.receipt_path,
        &staging,
    ] {
        if crate::mods::has_reparse_ancestor_or_target(p) {
            return identity::blocked("unsafe-path");
        }
    }
    if staging.exists() {
        return identity::blocked("unsafe-path");
    }

    let inst_now = match identity::registry(env) {
        Ok(v) => v,
        Err(e) => return identity::blocked(e),
    };
    if inst_now != inst {
        return identity::blocked("stale-identity");
    }
    let receipt_now = match read_backup(&root, backup) {
        Ok((v, _, _)) => v,
        Err(e) => return identity::blocked(e),
    };
    if receipt_now != ready.receipt {
        return identity::blocked("stale-identity");
    }
    if !crate::mods::ti::lexists(&current_dir)
        || !crate::mods::ti::lexists(&ready.backup_dir)
        || !crate::mods::ti::lexists(&ready.receipt_path)
    {
        return identity::blocked("stale-delete");
    }
    if exact_backup_payload(&ready.backup_dir).is_err()
        || tree_has_link(&ready.backup_dir)
        || tree_has_link(&current_dir)
    {
        return identity::blocked("unsafe-path");
    }
    if identity::fingerprint(&ready.backup_dir).ok().as_ref()
        != Some(&ready.receipt["oldFingerprint"])
        || identity::fingerprint(&current_dir).ok().as_ref()
            != Some(&ready.receipt["after"]["contentFingerprint"])
    {
        return identity::blocked("stale-identity");
    }

    // The ticket is consumed only after the final fail-closed state check and
    // before mutation. If the transaction fails the user scans again and
    // receives a fresh ticket bound to the post-failure state.
    if !consume_consent(env, consent) {
        return err("stale-consent", "stale restore consent");
    }

    let mut new_inst = inst.clone();
    let key = ready.id.to_string();
    new_inst[&key] = ready.receipt["before"].clone();
    let reversed = json!({
        "id": ready.id,
        "before": ready.receipt["after"].clone(),
        "after": ready.receipt["before"].clone(),
        "oldFingerprint": ready.receipt["after"]["contentFingerprint"].clone(),
    });
    let ops = vec![
        FsOp::Move {
            from: current_dir,
            to: staging.clone(),
        },
        FsOp::Move {
            from: ready.backup_dir.clone(),
            to: ready.item.dir.clone(),
        },
        FsOp::Move {
            from: staging,
            to: ready.backup_dir,
        },
        FsOp::WriteFile {
            path: engine::inst_file(&env.user_data),
            data: match serde_json::to_vec_pretty(&new_inst) {
                Ok(v) => v,
                Err(_) => return err("state", "invalid-registry"),
            },
        },
        FsOp::WriteFile {
            path: ready.receipt_path,
            data: match serde_json::to_vec_pretty(&reversed) {
                Ok(v) => v,
                Err(_) => return err("state", "invalid-receipt"),
            },
        },
    ];
    if let Err(e) = run_tx(
        &ti.run,
        &ops,
        json!({"restoreMod": ready.id}),
        json!({"kind": "restore-mod", "id": ready.id}),
    ) {
        return engine::mods_err(&e);
    }
    drop(commit_guard);
    engine::remember_after(
        env,
        &layout,
        "restore",
        "",
        false,
        std::slice::from_ref(&name),
        &[],
    );
    json!({
        "ok": true,
        "restored": true,
        "modId": ready.id,
        "modName": name,
        "version": ready.receipt["before"]["version"].clone(),
        "installed": engine::live_installed(env),
    })
}

/// Direct `silver:restore-mod` channel implementation.
///
/// Requests are `{action:"list"|"scan"}` or
/// `{action:"restore",backup:"<id>-<millis>",consent:<ticket>}`. `op` is accepted
/// as a compatibility alias for `action`; filesystem paths are never accepted.
pub fn restore_mod(env: &super::engine::WriteEnv, req: &serde_json::Value) -> serde_json::Value {
    let action = req
        .get("action")
        .or_else(|| req.get("op"))
        .and_then(Value::as_str)
        .unwrap_or("list");
    match action {
        "list" | "scan" => list_backups(env),
        "restore" => {
            let Some(backup) = req.get("backup").and_then(Value::as_str) else {
                return err("invalid-input", "missing backup id");
            };
            let Some(consent) = req.get("consent").filter(|v| v.is_object()) else {
                return err("invalid-input", "missing restore consent");
            };
            restore_one(env, backup, consent)
        }
        _ => err("invalid-input", "unknown restore-mod action"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_names_are_strictly_numeric_and_never_paths() {
        assert_eq!(parse_backup_name("42-1000"), Some((42, 1000)));
        for bad in [
            "", "42", "x-1", "1-x", "1-2-3", "01-2", "../1-2", "1\\2-3", "1/2-3",
        ] {
            assert_eq!(parse_backup_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn digest_is_canonical_for_object_key_order() {
        let a = json!({"b":2,"a":{"d":4,"c":3},"x":[1,{"z":0,"y":1}]});
        let b = json!({"x":[1,{"y":1,"z":0}],"a":{"c":3,"d":4},"b":2});
        assert_eq!(digest_value(&a), digest_value(&b));
    }

    #[test]
    fn consent_is_single_use_and_bound_to_exact_digits() {
        let now = 1_700_000_000_000;
        let c = issue_consent_at(42, "42-1000", &"a".repeat(64), &"b".repeat(64), now);
        assert!(consume_consent_at(&c, now + 1));
        assert!(!consume_consent_at(&c, now + 1), "second use rejected");
        let expired = issue_consent_at(42, "42-1000", &"a".repeat(64), &"b".repeat(64), now);
        assert!(!consume_consent_at(&expired, now + CONSENT_TTL_MS + 1));
    }

    #[test]
    fn malformed_receipt_is_fail_closed() {
        let root = crate::testutil::unique_dir("restore-mod-receipt");
        std::fs::create_dir_all(root.join("42-1000")).unwrap();
        std::fs::write(root.join("42-1000.json"), "{}").unwrap();
        assert_eq!(
            read_backup(&root, "42-1000").unwrap_err(),
            "invalid-receipt"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    struct Idle;
    impl crate::mods::GameRunning for Idle {
        fn running(&self) -> bool {
            false
        }
    }

    #[test]
    fn verified_disabled_update_restores_reverses_and_rejects_replay() {
        let root = crate::testutil::unique_dir("restore-mod-roundtrip");
        let game = root.join("game");
        let ctx = crate::readers::Ctx {
            user_data: root.join("ud"),
            game: Some(crate::game::GameLayout {
                exe: game.join("test.exe"),
                launcher: None,
                bin_dir: game.join("SilverPalace/Binaries/Win64"),
                root: game,
            }),
        };
        let host = crate::host::RecordingHost::new();
        let env = WriteEnv::with_running(&ctx, &host, &Idle);
        let lib = scan::current_library(&ctx).unwrap();
        let dir = lib.join("PegasusSkins");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        std::fs::write(dir.join("Pegasus.pak"), b"old").unwrap();
        std::fs::write(dir.join("preview_SP.webp"), b"cover").unwrap();
        let before_fp = identity::fingerprint(&dir).unwrap();
        let before = json!({
            "version":"1.0",
            "updatedAt":"2026-01-01",
            "modName":"PegasusSkins",
            "gbFile":"Pegasus.zip",
            "verifiedSource":{"provider":"gamebanana","id":24680,"variant":""},
            "verifiedFile":"Pegasus.zip",
            "contentFingerprint":before_fp,
        });
        engine::write_json_atomic(
            &engine::inst_file(&ctx.user_data),
            &json!({"11211":before.clone()}),
        )
        .unwrap();
        let inst = identity::registry(&env).unwrap();
        let items = engine::scan_items(&env);
        let item = identity::verify(&env, &inst, "11211", &items).unwrap();
        let expected = identity::queue_stamp(&inst["11211"], &item.dir).unwrap();
        let layout = env.layout().unwrap();
        let ti = engine::ti_env_pub(&env, &layout).unwrap();
        let staged = root.join("stage").join("payload");
        std::fs::create_dir_all(&staged).unwrap();
        std::fs::write(staged.join("Pegasus.pak"), b"new").unwrap();
        let mut receipt = before.clone();
        receipt["version"] = json!("1.1");
        receipt["contentFingerprint"] = identity::fingerprint(&staged).unwrap();
        identity::commit(&env, &ti, 11211, &staged, receipt.clone(), Some(&expected)).unwrap();

        let backup_root = lib.join(".sp-workshop-backups");
        let backup_name = std::fs::read_dir(&backup_root)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .find_map(|file| file.strip_suffix(".json").map(|s| s.to_owned()))
            .unwrap();
        let backup_dir = backup_root.join(&backup_name);
        let receipt_path = backup_root.join(format!("{backup_name}.json"));
        let original_meta: Value =
            serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();

        let listed = restore_mod(&env, &json!({"action":"list"}));
        assert_eq!(listed["ok"], true, "{listed}");
        let row = listed["backups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["backup"].as_str() == Some(backup_name.as_str()))
            .unwrap();
        assert_eq!(row["restorable"], true, "{row}");
        let consent1 = row["consent"].clone();

        let first = restore_mod(
            &env,
            &json!({"action":"restore","backup":backup_name.as_str(),"consent":consent1.clone()}),
        );
        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(
            std::fs::read(dir.join("Pegasus.pak")).unwrap().as_slice(),
            b"old"
        );
        assert_eq!(
            std::fs::read(backup_dir.join("Pegasus.pak"))
                .unwrap()
                .as_slice(),
            b"new"
        );
        let reversed_meta: Value =
            serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();
        let expected_reverse = json!({
            "id":11211,
            "before":original_meta["after"].clone(),
            "after":original_meta["before"].clone(),
            "oldFingerprint":original_meta["after"]["contentFingerprint"].clone(),
        });
        assert_eq!(reversed_meta, expected_reverse);
        assert_eq!(identity::registry(&env).unwrap()["11211"], before);

        let listed2 = restore_mod(&env, &json!({"action":"list"}));
        let row2 = listed2["backups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["backup"].as_str() == Some(backup_name.as_str()))
            .unwrap();
        assert_eq!(row2["restorable"], true, "{row2}");
        let consent2 = row2["consent"].clone();
        let second = restore_mod(
            &env,
            &json!({"action":"restore","backup":backup_name.as_str(),"consent":consent2}),
        );
        assert_eq!(second["ok"], true, "{second}");
        assert_eq!(
            std::fs::read(dir.join("Pegasus.pak")).unwrap().as_slice(),
            b"new"
        );
        assert_eq!(
            std::fs::read(backup_dir.join("Pegasus.pak"))
                .unwrap()
                .as_slice(),
            b"old"
        );
        let final_meta: Value =
            serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();
        assert_eq!(final_meta, original_meta);
        assert_eq!(identity::registry(&env).unwrap()["11211"], receipt);

        let replay = restore_mod(
            &env,
            &json!({"action":"restore","backup":backup_name.as_str(),"consent":consent1}),
        );
        assert_eq!(replay["ok"], false);
        assert_eq!(replay["error"]["code"], "stale-consent", "{replay}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
