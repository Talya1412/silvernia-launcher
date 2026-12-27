use super::plan::InstallPlan;
use super::tx::{run_tx, FsOp, TxRun};
use super::{Clock, FreeSpace, GameRunning, ModsError, ModsResult, SystemClock};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct TxCtx<'a> {
    pub user_data: &'a Path,
    pub game_running: &'a dyn GameRunning,
    pub clock: &'a dyn Clock,
    pub free_space: &'a dyn FreeSpace,
    pub fault: Option<&'a dyn FaultInjection>,
}

// legacy fault trait kept for the install-one harness; the tx engine uses TxFault
pub trait FaultInjection {
    fn should_fail(&self, step: &str, index: usize) -> bool;
}

pub struct NoFault;

impl FaultInjection for NoFault {
    fn should_fail(&self, _step: &str, _index: usize) -> bool {
        false
    }
}

pub fn journal_dir(user_data: &Path) -> PathBuf {
    super::tx::journal_dir(user_data)
}

pub fn receipts_dir(user_data: &Path) -> PathBuf {
    user_data.join("silver").join("mods-v2").join("receipts")
}

#[derive(Clone, Debug)]
pub struct Receipt {
    pub mod_key: String,
    pub name: String,
    pub txid: String,
    pub files: Vec<ReceiptFile>,
    pub installed_at: u64,
    pub source: Value,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub struct ReceiptFile {
    pub dest: PathBuf,
    pub sha256: String,
    pub size: u64,
    pub replaced_backup: Option<PathBuf>,
    // ini-merge only: the exact bytes before the merge (None = file did not exist),
    // so undo can restore rather than delete. keep small: ini files are kilobytes.
    pub pre_merge_bytes: Option<String>,
}

fn valid_receipt_key(key: &str) -> bool {
    !key.is_empty()
        && !key.contains('/')
        && !key.contains('\\')
        && !key.contains('\0')
        && !key.contains("..")
        && super::sanitize_rel(key).is_ok()
}

impl Receipt {
    pub fn to_json(&self) -> Value {
        json!({
            "modKey": self.mod_key,
            "name": self.name,
            "txid": self.txid,
            "files": self.files.iter().map(|f| json!({
                "dest": f.dest.to_string_lossy(),
                "sha256": f.sha256,
                "size": f.size,
                "replacedBackup": f.replaced_backup.as_ref().map(|p| p.to_string_lossy().to_string()),
                "preMergeBytes": f.pre_merge_bytes,
            })).collect::<Vec<_>>(),
            "installedAt": self.installed_at,
            "source": self.source,
            "enabled": self.enabled,
        })
    }

    pub fn from_json(v: &Value) -> Receipt {
        Receipt {
            mod_key: v["modKey"].as_str().unwrap_or("").into(),
            name: v["name"].as_str().unwrap_or("").into(),
            txid: v["txid"].as_str().unwrap_or("").into(),
            files: v["files"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .map(|f| ReceiptFile {
                            dest: PathBuf::from(f["dest"].as_str().unwrap_or("")),
                            sha256: f["sha256"].as_str().unwrap_or("").into(),
                            size: f["size"].as_u64().unwrap_or(0),
                            replaced_backup: f["replacedBackup"].as_str().map(PathBuf::from),
                            pre_merge_bytes: f["preMergeBytes"].as_str().map(|x| x.to_string()),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            installed_at: v["installedAt"].as_u64().unwrap_or(0),
            source: v["source"].clone(),
            enabled: v["enabled"].as_bool().unwrap_or(false),
        }
    }

    pub fn save(&self, user_data: &Path) -> ModsResult<()> {
        if !valid_receipt_key(&self.mod_key) {
            return Err(ModsError::Invalid(format!("invalid receipt mod_key: {}", self.mod_key)));
        }
        let fin = receipts_dir(user_data).join(format!("{}.json", self.mod_key));
        let data = serde_json::to_string_pretty(&self.to_json()).unwrap_or_default();
        crate::writes::engine::atomic_write(&fin, data.as_bytes())?;
        Ok(())
    }

    pub fn load(user_data: &Path, mod_key: &str) -> Option<Receipt> {
        if !valid_receipt_key(mod_key) {
            return None;
        }
        let p = receipts_dir(user_data).join(format!("{}.json", mod_key));
        if super::has_reparse_ancestor_or_target(&p) {
            return None;
        }
        let v = crate::readers::read_json_file(&p)?;
        Some(Receipt::from_json(&v))
    }
}

// item 5: section merge like the electron one. returns merged bytes; undo restores
// the previous bytes only if the file is unchanged since the merge (hash check).
type IniParse = (Vec<String>, std::collections::BTreeMap<(String, String), String>, Vec<String>);

pub fn merge_ini_text(existing: &str, merge: &str) -> String {
    use std::collections::BTreeMap;
    let parse = |text: &str| -> IniParse {
        let mut order: Vec<String> = vec![];
        let mut kv: BTreeMap<(String, String), String> = BTreeMap::new();
        let mut sections: Vec<String> = vec![];
        let mut cur = String::new();
        for line in text.lines() {
            let t = line.trim();
            if t.starts_with('[') && t.ends_with(']') {
                cur = t[1..t.len() - 1].to_string();
                if !sections.contains(&cur) {
                    sections.push(cur.clone());
                }
                if !order.contains(&cur) {
                    order.push(cur.clone());
                }
            } else if let Some((k, v)) = t.split_once('=') {
                if !t.is_empty() && !t.starts_with(';') && !t.starts_with('#') {
                    kv.insert((cur.clone(), k.trim().to_string()), v.trim().to_string());
                }
            }
        }
        (order, kv, sections)
    };
    let (mut order, mut kv, _) = parse(existing);
    let (merge_order, merge_kv, _) = parse(merge);
    for sec in merge_order {
        if !order.contains(&sec) {
            order.push(sec);
        }
    }
    for (kk, vv) in merge_kv {
        kv.insert(kk, vv);
    }
    let mut out = String::new();
    for sec in &order {
        out.push_str(&format!("[{}]\r\n", sec));
        let mut keys: Vec<&(String, String)> = kv.keys().filter(|(s, _)| s == sec).collect();
        keys.sort_by(|a, b| a.1.cmp(&b.1));
        for k in keys {
            out.push_str(&format!("{}={}\r\n", k.1, kv[k]));
        }
        out.push_str("\r\n");
    }
    out
}

pub fn sha256_file(path: &Path) -> ModsResult<String> {
    crate::status::sha256_file_strict(path).map_err(ModsError::Io)
}

#[derive(Debug)]
pub enum ApplyOutcome {
    Applied(Receipt),
    Queued(Value),
}

// Install flow: extract every file to staging and hash-verify first, then run
// one journaled transaction whose ops are the dest moves plus the receipt write.
// The commit record carries the full receipt, so crash recovery can rewrite it.
pub fn apply(
    plan: &InstallPlan,
    library: &Path,
    extract: &dyn Fn(&str, &Path) -> ModsResult<()>,
    tx: &TxCtx,
    source_info: Value,
) -> ModsResult<ApplyOutcome> {
    apply_with_registry(plan, library, extract, tx, source_info, None)
}

/// A6: when a registry is present, extra (asi) units join the SAME journaled
/// transaction as the pak files — their store copies, deploy copies and the
/// registry-file write are FsOps in the shared ops vector.
pub fn apply_with_registry(
    plan: &InstallPlan,
    library: &Path,
    extract: &dyn Fn(&str, &Path) -> ModsResult<()>,
    tx: &TxCtx,
    source_info: Value,
    registry: Option<&dyn super::ExtraRegistry>,
) -> ModsResult<ApplyOutcome> {
    if tx.game_running.running() {
        return Ok(ApplyOutcome::Queued(json!({"queued": true, "reason": "game-running", "modKey": plan.mod_key})));
    }
    let total_size: u64 = plan.files.iter().map(|f| f.size).sum();
    if let Some(free) = tx.free_space.free_bytes(library) {
        if free < total_size.saturating_mul(2) + 1024 * 1024 {
            return Err(ModsError::TooLarge(format!("insufficient disk space: need {} free, have {}", total_size * 2, free)));
        }
    }
    let clock_now = tx.clock.now_ms();
    // nanos share the ~15.6ms Windows timer granularity across concurrent calls —
    // two parallel installs can land identical clock_now+pid+nanos and one guard
    // would delete the other's staging mid-extraction. atomic seq cannot collide.
    static STAGE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let uniq = STAGE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let staging = std::env::temp_dir().join(format!("sln-stage-{}-{}-{}", clock_now, std::process::id(), uniq));
    if super::has_reparse_ancestor_or_target(&staging) {
        return Err(ModsError::Unsafe("refusing to stage into reparse point".into()));
    }
    std::fs::create_dir_all(&staging)?;
    struct StageGuard(PathBuf);
    impl Drop for StageGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _guard = StageGuard(staging.clone());

    let mut staged: Vec<(PathBuf, String, u64)> = vec![];
    for (i, pf) in plan.files.iter().enumerate() {
        if let Some(f) = tx.fault {
            if f.should_fail("extract", i) {
                return Err(ModsError::Io("injected fault at extract".into()));
            }
        }
        let stage_file = staging.join(format!("{:06}", i));
        extract(&pf.source, &stage_file)?;
        let hash = sha256_file(&stage_file)?;
        let meta_len = std::fs::metadata(&stage_file).map(|m| m.len())?;
        if meta_len != pf.size && pf.size > 0 {
            return Err(ModsError::Invalid(format!("size mismatch for {}: plan {}, extracted {}", pf.source, pf.size, meta_len)));
        }
        staged.push((stage_file, hash, meta_len));
    }

    // blocking check: every replace action must be owned or explicitly allowed
    for (i, pf) in plan.files.iter().enumerate() {
        if pf.dest.exists() && pf.action == "conflict-existing-file" {
            return Err(ModsError::Unsafe(format!("blocking: unowned file at {}", pf.dest.display())));
        }
        let _ = i;
    }

    let volume_root = library.parent().unwrap_or(library).to_path_buf();
    let mut ops: Vec<FsOp> = vec![];
    let mut receipt_files: Vec<ReceiptFile> = vec![];
    for (i, pf) in plan.files.iter().enumerate() {
        if pf.action == "ini-merge" {
            let (stage_file, _, _) = &staged[i];
            let merge_text = std::fs::read_to_string(stage_file)?;
            let pre_bytes = if pf.dest.exists() { Some(std::fs::read_to_string(&pf.dest)?) } else { None };
            let existing = pre_bytes.clone().unwrap_or_default();
            let merged = merge_ini_text(&existing, &merge_text);
            let hash = crate::status::sha256_bytes(merged.as_bytes());
            ops.push(FsOp::WriteFile { path: pf.dest.clone(), data: merged.into_bytes() });
            receipt_files.push(ReceiptFile { dest: pf.dest.clone(), sha256: hash, size: 0, replaced_backup: None, pre_merge_bytes: pre_bytes });
            continue;
        }
        let (stage_file, hash, len) = &staged[i];
        if pf.action == "skip-identical" {
            continue;
        }
        ops.push(FsOp::Move { from: stage_file.clone(), to: pf.dest.clone() });
        receipt_files.push(ReceiptFile { dest: pf.dest.clone(), sha256: hash.clone(), size: *len, replaced_backup: None, pre_merge_bytes: None });
    }
    // A6 extras: stage unit files next to the pak staging and extend the ops
    if let Some(reg) = registry {
        for ex in &plan.extras {
            let stem = ex.get("stem").and_then(|v| v.as_str()).unwrap_or("extra");
            let files = ex.get("files").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            let mut primary: Option<PathBuf> = None;
            for f in &files {
                let rel = f.as_str().unwrap_or("");
                let base = rel.rsplit(['/', '\\']).next().unwrap_or(rel);
                let dest = staging.join(format!("extra-{}", stem)).join(base);
                extract(rel, &dest)?;
                if base.to_lowercase().ends_with(".asi") && primary.is_none() {
                    primary = Some(dest);
                }
            }
            let Some(src) = primary else {
                return Err(ModsError::Invalid(format!("extra unit {} has no .asi file", stem)));
            };
            let (exops, _entry) = reg.plan_install(&src, stem, true)?;
            ops.extend(exops);
        }
    }

    let receipt = Receipt {
        mod_key: plan.mod_key.clone(),
        name: plan.mod_name.clone(),
        txid: String::new(),
        files: receipt_files,
        installed_at: clock_now,
        source: source_info,
        enabled: false,
    };
    if !valid_receipt_key(&plan.mod_key) {
        return Err(ModsError::Invalid(format!("invalid receipt mod_key: {}", plan.mod_key)));
    }
    let receipt_path = receipts_dir(tx.user_data).join(format!("{}.json", plan.mod_key));
    let receipt_json = serde_json::to_string_pretty(&receipt.to_json()).unwrap_or_default();
    ops.push(FsOp::WriteFile { path: receipt_path, data: receipt_json.into_bytes() });

    let mut payload_receipt = receipt.to_json();
    payload_receipt["txid"] = json!("in-journal");
    let commit_payload = json!({"receipt": payload_receipt, "modKey": plan.mod_key});
    let trash_impl = super::tx::RealTrashBin;
    let nofault = super::tx::NoTxFault;
    let fault_storage;
    let fault_ref: &dyn super::tx::TxFault = match tx.fault {
        Some(f) => {
            fault_storage = LegacyFaultAdapter(f);
            &fault_storage
        }
        None => &nofault,
    };
    let run = TxRun {
        user_data: tx.user_data,
        backup_volume_root: &volume_root,
        game_running: tx.game_running,
        clock: tx.clock,
        trash: &trash_impl,
        fault: fault_ref,
    };
    let result = run_tx(&run, &ops, commit_payload, json!({"kind": "install", "modKey": plan.mod_key, "modName": plan.mod_name}))?;
    let mut final_receipt = receipt;
    final_receipt.txid = result.txid.clone();
    // rewrite the receipt with the real txid (the in-tx write used the placeholder)
    final_receipt.save(tx.user_data)?;
    Ok(ApplyOutcome::Applied(final_receipt))
}

struct LegacyFaultAdapter<'a>(&'a dyn FaultInjection);

impl<'a> super::tx::TxFault for LegacyFaultAdapter<'a> {
    fn fail_at(&self, point: &str) -> bool {
        // map legacy step/index faults onto tx points so old tests still exercise paths
        if let Some(rest) = point.strip_prefix("pre-fs:") {
            if let Ok(idx) = rest.parse::<usize>() {
                return self.0.should_fail("install", idx);
            }
        }
        if point == "pre-commit" {
            return self.0.should_fail("commit", 0);
        }
        if point == "post-commit" {
            return self.0.should_fail("post-commit", 0);
        }
        false
    }
}

pub use super::tx::recover_pending;

pub fn undo(receipt: &Receipt, tx: &TxCtx) -> ModsResult<Value> {
    undo_with_deployed(receipt, tx, None)
}

pub fn undo_with_deployed(receipt: &Receipt, tx: &TxCtx, deployed_dir: Option<&Path>) -> ModsResult<Value> {
    if tx.game_running.running() {
        return Err(ModsError::GameRunning);
    }
    let mut ops: Vec<FsOp> = vec![];
    let mut skipped_changed: Vec<String> = vec![];
    let mut removed = 0u64;
    let mut restored = 0u64;
    if let Some(dep) = deployed_dir {
        if dep.is_dir() {
            let hashes: std::collections::HashSet<&str> = receipt.files.iter().map(|f| f.sha256.as_str()).collect();
            let mut mismatched: Vec<String> = vec![];
            for e in walk_files(dep) {
                let h = sha256_file(&e)?;
                if !hashes.contains(h.as_str()) {
                    mismatched.push(e.to_string_lossy().to_string());
                }
            }
            if !mismatched.is_empty() {
                return Err(ModsError::Unsafe(format!("deployed copy has changed or extra files: {}", mismatched.join(", "))));
            }
            ops.push(FsOp::Trash { path: dep.to_path_buf() });
        }
    }
    for rf in receipt.files.iter().rev() {
        if rf.dest.exists() {
            let current = sha256_file(&rf.dest)?;
            if current != rf.sha256 {
                skipped_changed.push(rf.dest.to_string_lossy().to_string());
                continue;
            }
            if let Some(pre) = &rf.pre_merge_bytes {
                // ini-merge: restore the exact pre-merge bytes, never delete the user's ini
                ops.push(FsOp::WriteFile { path: rf.dest.clone(), data: pre.clone().into_bytes() });
                restored += 1;
            } else {
                ops.push(FsOp::RemoveFile { path: rf.dest.clone() });
                removed += 1;
            }
        } else if let Some(pre) = &rf.pre_merge_bytes {
            // merged file went missing entirely: still restore the pre-merge bytes
            ops.push(FsOp::WriteFile { path: rf.dest.clone(), data: pre.clone().into_bytes() });
            restored += 1;
        }
    }
    // remove the mod's library dir once it is empty (RemoveFile on dirs is
    // non-recursive and only applies to empty ones)
    let mut mod_dirs: Vec<PathBuf> = receipt.files.iter().filter_map(|f| f.dest.parent().map(|p| p.to_path_buf())).collect();
    mod_dirs.sort();
    mod_dirs.dedup();
    for d in mod_dirs {
        ops.push(FsOp::RemoveFile { path: d });
    }
    // the backup volume must be outside every tree the tx touches. receipt files
    // live in <volume>/<library>/<mod>/<file>; the volume root is the library's
    // grandparent level — using the mod dir itself would put .silvernia-tx inside
    // the very tree being backed up (recursive self-copy).
    let volume_root = receipt
        .files
        .first()
        .and_then(|f| f.dest.parent().and_then(|p| p.parent()).and_then(|p| p.parent()).map(|p| p.to_path_buf()))
        .unwrap_or_else(|| tx.user_data.to_path_buf());
    let trash_impl = super::tx::RealTrashBin;
    let nofault = super::tx::NoTxFault;
    let run = TxRun {
        user_data: tx.user_data,
        backup_volume_root: &volume_root,
        game_running: tx.game_running,
        clock: tx.clock,
        trash: &trash_impl,
        fault: &nofault,
    };
    let commit_payload = json!({"undo": receipt.mod_key});
    if !ops.is_empty() {
        run_tx(&run, &ops, commit_payload, json!({"kind": "undo", "modKey": receipt.mod_key}))?;
    }
    if valid_receipt_key(&receipt.mod_key) {
        let receipt_file = receipts_dir(tx.user_data).join(format!("{}.json", receipt.mod_key));
        if receipt_file.exists() && !super::has_reparse_ancestor_or_target(&receipt_file) {
            std::fs::remove_file(&receipt_file)?;
        }
    }
    let mut deployed_removed = false;
    if let Some(dep) = deployed_dir {
        deployed_removed = !dep.exists();
    }
    Ok(json!({"removed": removed, "restored": restored, "skippedChanged": skipped_changed, "deployedRemoved": deployed_removed}))
}

pub fn walk_files(dir: &Path) -> Vec<PathBuf> {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    let mut out = vec![];
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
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
                // skip symlinks and Windows directory junctions so a crafted mod
                // tree cannot loop the walker back into itself or escape outward.
                if ft.is_symlink() {
                    continue;
                }
                let p = e.path();
                if ft.is_dir() {
                    if depth < MAX_DEPTH {
                        stack.push((p, depth + 1));
                    }
                } else if ft.is_file() {
                    out.push(p);
                }
            }
        }
    }
    out
}

pub fn default_clock() -> SystemClock {
    SystemClock
}

/// Install the plan's extra (asi) units through the ExtraRegistry. Called by the
/// apply caller right after a successful `apply` as part of the same overall install
/// operation. Deviation documented in rust-v2.md: the registry's own file copies are
/// validated inside writes::extra_install but are not individual journaled FsOps
/// (Electron journals nothing at all; the pak-set part of the install IS journaled).
pub fn apply_extras(
    plan: &InstallPlan,
    registry: &dyn super::ExtraRegistry,
    extract: &dyn Fn(&str, &Path) -> ModsResult<()>,
    auto_enable: bool,
) -> ModsResult<Vec<Value>> {
    let mut out = vec![];
    for ex in &plan.extras {
        let stem = ex.get("stem").and_then(|v| v.as_str()).unwrap_or("extra");
        let files = ex.get("files").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        // stage the unit files into a temp dir, then hand the primary file to the registry
        static EXTRA_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let staging = std::env::temp_dir().join(format!(
            "sln-extra-{}-{}",
            std::process::id(),
            EXTRA_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&staging)?;
        struct G(PathBuf);
        impl Drop for G {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _g = G(staging.clone());
        let mut primary: Option<PathBuf> = None;
        for f in &files {
            let rel = f.as_str().unwrap_or("");
            let base = rel.rsplit(['/', '\\']).next().unwrap_or(rel);
            let dest = staging.join(base);
            extract(rel, &dest)?;
            if base.to_lowercase().ends_with(".asi") && primary.is_none() {
                primary = Some(dest);
            }
        }
        let Some(src) = primary else {
            return Err(ModsError::Invalid(format!("extra unit {} has no .asi file", stem)));
        };
        let res = registry.install(&src, stem, auto_enable)?;
        out.push(res);
    }
    Ok(out)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_roundtrip_save_and_load_preserves_fields() {
        let ud = crate::testutil::unique_dir("apply_receipt");
        std::fs::create_dir_all(&ud).unwrap();
        let r = Receipt {
            mod_key: "abc1234567890def".into(),
            name: "TestMod".into(),
            txid: "tx-1".into(),
            files: vec![
                ReceiptFile {
                    dest: PathBuf::from("C:\\Lib\\TestMod\\A.pak"),
                    sha256: "h1".into(),
                    size: 42,
                    replaced_backup: Some(PathBuf::from("C:\\Bak\\A.pak")),
                    pre_merge_bytes: None,
                },
                ReceiptFile {
                    dest: PathBuf::from("C:\\Cfg\\Engine.ini"),
                    sha256: "h2".into(),
                    size: 0,
                    replaced_backup: None,
                    pre_merge_bytes: Some("[Sec]\r\nk=1\r\n".into()),
                },
            ],
            installed_at: 12345,
            source: json!({"kind": "zip"}),
            enabled: true,
        };
        r.save(&ud).unwrap();

        let loaded = Receipt::load(&ud, &r.mod_key).expect("receipt loads");
        assert_eq!(loaded.mod_key, r.mod_key);
        assert_eq!(loaded.name, r.name);
        assert_eq!(loaded.txid, r.txid);
        assert_eq!(loaded.installed_at, r.installed_at);
        assert_eq!(loaded.source, r.source);
        assert!(loaded.enabled);
        assert_eq!(loaded.files.len(), 2);

        let f0 = &loaded.files[0];
        assert_eq!(f0.dest, PathBuf::from("C:\\Lib\\TestMod\\A.pak"));
        assert_eq!(f0.sha256, "h1");
        assert_eq!(f0.size, 42);
        assert_eq!(f0.replaced_backup, Some(PathBuf::from("C:\\Bak\\A.pak")));
        assert_eq!(f0.pre_merge_bytes, None);

        let f1 = &loaded.files[1];
        assert_eq!(f1.dest, PathBuf::from("C:\\Cfg\\Engine.ini"));
        assert_eq!(f1.sha256, "h2");
        assert_eq!(f1.size, 0);
        assert_eq!(f1.replaced_backup, None);
        assert_eq!(f1.pre_merge_bytes, Some("[Sec]\r\nk=1\r\n".to_string()));

        assert!(Receipt::load(&ud, "nonexistent").is_none(), "missing key loads nothing");

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn merge_ini_text_merges_sections_overrides_keys_and_ignores_comments() {
        let existing = "[SecA]\n; comment\n# hash\na=1\nb=2\n\n[SecB]\nx=10\n";
        let merge = "[SecA]\nb=99\nc=3\n\n[SecC]\nz=7\n";
        let merged = merge_ini_text(existing, merge);
        assert_eq!(
            merged,
            "[SecA]\r\na=1\r\nb=99\r\nc=3\r\n\r\n[SecB]\r\nx=10\r\n\r\n[SecC]\r\nz=7\r\n\r\n"
        );
    }

    #[test]
    fn walk_files_skips_junction_cycles_and_external_targets() {
        let root = crate::testutil::unique_dir("apply-walk");
        let outside = crate::testutil::unique_dir("apply-out");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("a.txt"), b"a").unwrap();
        std::fs::write(root.join("sub").join("b.txt"), b"b").unwrap();
        std::fs::write(outside.join("secret.txt"), b"s").unwrap();

        #[cfg(windows)]
        {
            let loop_junc = root.join("sub").join("loop_back");
            let ext_junc = root.join("ext_link");
            for (link, target) in [(&loop_junc, &root), (&ext_junc, &outside)] {
                let st = std::process::Command::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .arg(link)
                    .arg(target)
                    .output()
                    .expect("mklink spawn");
                assert!(st.status.success(), "mklink failed: {:?}", st);
            }
            let mut files: Vec<String> = walk_files(&root)
                .iter()
                .map(|p| p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default())
                .collect();
            files.sort();
            assert_eq!(files, vec!["a.txt".to_string(), "b.txt".to_string()], "no cycle, no external escape: {:?}", files);
            let _ = std::fs::remove_dir(&loop_junc);
            let _ = std::fs::remove_dir(&ext_junc);
        }

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
