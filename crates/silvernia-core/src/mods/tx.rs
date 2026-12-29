// Journaled filesystem transaction primitive. Every mutation in the mod engine
// goes through run_tx. The journal records, per operation, the exact paths and
// the pre-state of every touched file (absent | sha256 | dir), so recovery can
// roll back idempotently by inspecting actual on-disk state rather than assumptions.
use super::{Clock, GameRunning, ModsError, ModsResult};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub trait TrashBin {
    fn trash(&self, path: &Path) -> ModsResult<()>;
}

pub struct RealTrashBin;

impl TrashBin for RealTrashBin {
    fn trash(&self, path: &Path) -> ModsResult<()> {
        trash_bin_move(path)
    }
}

#[cfg(target_os = "windows")]
fn trash_bin_move(path: &Path) -> ModsResult<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::{FALSE, HWND};
    use windows::Win32::UI::Shell::{SHFileOperationW, SHFILEOPSTRUCTW};
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide.push(0);
    const FO_DELETE_VAL: u32 = 0x3;
    const FOF_ALLOWUNDO_VAL: u16 = 0x40;
    const FOF_NOCONFIRMATION_VAL: u16 = 0x10;
    const FOF_SILENT_VAL: u16 = 0x4;
    let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
    op.hwnd = HWND(std::ptr::null_mut());
    op.wFunc = FO_DELETE_VAL;
    op.pFrom = windows::core::PCWSTR(wide.as_ptr());
    op.fFlags = FOF_ALLOWUNDO_VAL | FOF_NOCONFIRMATION_VAL | FOF_SILENT_VAL;
    let _ = FALSE;
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc != 0 {
        return Err(ModsError::Io(format!("recycle bin failed ({}): {}", rc, path.display())));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err(ModsError::Io(format!("recycle bin aborted: {}", path.display())));
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn trash_bin_move(path: &Path) -> ModsResult<()> {
    let trash = std::env::temp_dir().join("sln-trash");
    std::fs::create_dir_all(&trash)?;
    let name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    let mut target = trash.join(&name);
    let mut i = 0;
    while target.exists() {
        i += 1;
        target = trash.join(format!("{}-{}", i, name.to_string_lossy()));
    }
    std::fs::rename(path, &target)?;
    Ok(())
}

#[derive(Clone, Debug)]
pub enum FsOp {
    Move { from: PathBuf, to: PathBuf },
    CopyVerified { from: PathBuf, to: PathBuf, sha256: String },
    Trash { path: PathBuf },
    MkDir { path: PathBuf },
    WriteFile { path: PathBuf, data: Vec<u8> },
    RemoveFile { path: PathBuf },
}

impl FsOp {
    pub fn describe(&self) -> Value {
        match self {
            FsOp::Move { from, to } => json!({"op": "move", "from": from.to_string_lossy(), "to": to.to_string_lossy()}),
            FsOp::CopyVerified { from, to, sha256 } => json!({"op": "copy-verified", "from": from.to_string_lossy(), "to": to.to_string_lossy(), "sha256": sha256}),
            FsOp::Trash { path } => json!({"op": "trash", "path": path.to_string_lossy()}),
            FsOp::MkDir { path } => json!({"op": "mkdir", "path": path.to_string_lossy()}),
            FsOp::WriteFile { path, data } => json!({"op": "write-file", "path": path.to_string_lossy(), "size": data.len()}),
            FsOp::RemoveFile { path } => json!({"op": "remove-file", "path": path.to_string_lossy()}),
        }
    }

    pub fn target(&self) -> &Path {
        match self {
            FsOp::Move { to, .. } => to,
            FsOp::CopyVerified { to, .. } => to,
            FsOp::Trash { path } => path,
            FsOp::MkDir { path } => path,
            FsOp::WriteFile { path, .. } => path,
            FsOp::RemoveFile { path } => path,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PreState {
    Absent,
    File(String, u64),
    Dir,
}

impl PreState {
    pub fn of(path: &Path) -> ModsResult<PreState> {
        match std::fs::symlink_metadata(path) {
            Ok(m) => {
                if m.is_dir() {
                    Ok(PreState::Dir)
                } else {
                    let hash = super::apply::sha256_file(path)?;
                    Ok(PreState::File(hash, m.len()))
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(PreState::Absent),
            Err(e) => Err(ModsError::Io(format!("pre-state stat {}: {}", path.display(), e))),
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            PreState::Absent => json!("absent"),
            PreState::File(h, sz) => json!({"file": h, "size": sz}),
            PreState::Dir => json!("dir"),
        }
    }
}

pub trait TxFault {
    fn fail_at(&self, point: &str) -> bool;
}

pub struct NoTxFault;

impl TxFault for NoTxFault {
    fn fail_at(&self, _point: &str) -> bool {
        false
    }
}

pub struct TxRun<'a> {
    pub user_data: &'a Path,
    pub backup_volume_root: &'a Path,
    pub game_running: &'a dyn GameRunning,
    pub clock: &'a dyn Clock,
    pub trash: &'a dyn TrashBin,
    pub fault: &'a dyn TxFault,
}

pub fn journal_dir(user_data: &Path) -> PathBuf {
    user_data.join("silver").join("mods-v2").join("journal")
}

pub fn backup_root_for(backup_volume_root: &Path, txid: &str) -> PathBuf {
    backup_volume_root.join(".silvernia-tx").join(txid)
}

fn temp_sibling(path: &Path) -> PathBuf {
    path.with_file_name(format!(
        "{}.sln-tmp",
        path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    ))
}

fn file_identity(file: &std::fs::File) -> Option<(u64, u64)> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The borrowed handle remains valid for this call.
        unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info) }.ok()?;
        Some((info.dwVolumeSerialNumber as u64, (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)))
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = file.metadata().ok()?;
        return Some((metadata.dev(), metadata.ino()));
    }
    #[cfg(not(any(target_os = "windows", unix)))]
    {
        let _ = file;
        return None;
    }
}

#[cfg(target_os = "windows")]
fn rename_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING};
    let mut old: Vec<u16> = from.as_os_str().encode_wide().collect();
    old.push(0);
    let mut new: Vec<u16> = to.as_os_str().encode_wide().collect();
    new.push(0);
    unsafe {
        MoveFileExW(
            windows::core::PCWSTR(old.as_ptr()),
            windows::core::PCWSTR(new.as_ptr()),
            MOVEFILE_REPLACE_EXISTING,
        )
    }
    .map_err(|e| std::io::Error::other(e.to_string()))
}

#[cfg(not(target_os = "windows"))]
fn rename_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
}

struct OwnedTemp {
    path: PathBuf,
    file: Option<std::fs::File>,
    identity: Option<(u64, u64)>,
    armed: bool,
}

impl OwnedTemp {
    fn create(target: &Path) -> std::io::Result<Self> {
        let path = temp_sibling(target);
        let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
        let identity = file_identity(&file);
        Ok(Self { path, file: Some(file), identity, armed: true })
    }

    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        self.file
            .as_mut()
            .ok_or_else(|| std::io::Error::other("owned temp already closed"))?
            .write_all(data)
    }

    fn owns_path(&self) -> bool {
        if !self.armed {
            return false;
        }
        let meta = match std::fs::symlink_metadata(&self.path) {
            Ok(m) => m,
            Err(_) => return false,
        };
        if !meta.is_file() || meta.file_type().is_symlink() {
            return false;
        }
        match (self.identity, std::fs::File::open(&self.path).ok().as_ref().and_then(file_identity)) {
            (Some(owned), Some(current)) => owned == current,
            _ => false,
        }
    }

    fn cleanup(&mut self) {
        self.file.take();
        if self.owns_path() {
            let _ = std::fs::remove_file(&self.path);
        }
        self.armed = false;
    }

    fn persist(mut self, target: &Path) -> std::io::Result<()> {
        self.file
            .as_mut()
            .ok_or_else(|| std::io::Error::other("owned temp already closed"))?
            .sync_all()?;
        if !self.owns_path() {
            return Err(std::io::Error::other(format!("owned temp was replaced: {}", self.path.display())));
        }
        self.file.take();
        let renamed = rename_replace(&self.path, target);
        if renamed.is_ok() {
            self.armed = false;
            if let Some(parent) = target.parent() {
                if let Ok(dir) = std::fs::File::open(parent) {
                    let _ = dir.sync_all();
                }
            }
        }
        renamed
    }
}

impl Drop for OwnedTemp {
    fn drop(&mut self) {
        self.cleanup();
    }
}

fn write_bytes_atomic(target: &Path, data: &[u8]) -> std::io::Result<()> {
    if super::has_reparse_ancestor_or_target(target) {
        return Err(std::io::Error::other(format!("reparse point rejected: {}", target.display())));
    }
    let mut tmp = OwnedTemp::create(target)?;
    tmp.write_all(data)?;
    tmp.persist(target)
}

fn append_line(path: &Path, line: &Value) -> ModsResult<()> {
    if super::has_reparse_ancestor_or_target(path) {
        return Err(ModsError::Unsafe(format!("refusing to write journal through reparse point: {}", path.display())));
    }
    let mut data = match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(ModsError::Unsafe(format!("refusing to rewrite non-file journal: {}", path.display())));
            }
            std::fs::read(path)?
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(ModsError::Io(format!("journal stat {}: {}", path.display(), e))),
    };
    data.extend_from_slice(serde_json::to_string(line).unwrap_or_default().as_bytes());
    data.push(b'\n');
    write_bytes_atomic(path, &data)?;
    Ok(())
}

pub fn read_journal(path: &Path) -> ModsResult<Vec<Value>> {
    let text = std::fs::read_to_string(path)?;
    let mut out = vec![];
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str(t) {
            out.push(v);
        }
    }
    Ok(out)
}

fn point_fail(fault: &dyn TxFault, point: &str) -> ModsResult<()> {
    if fault.fail_at(point) {
        Err(ModsError::Io(format!("injected fault at {}", point)))
    } else {
        Ok(())
    }
}

thread_local! {
    static FORCE_XVOL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// test hook: pretend every move is cross-volume so the verified copy path runs.
pub fn force_cross_volume_for_tests(v: bool) {
    FORCE_XVOL.with(|c| c.set(v));
}

fn xvol_forced() -> bool {
    FORCE_XVOL.with(|c| c.get())
}

/// sha256-verify that every file under `src` exists under `dst` with identical bytes.
fn verify_tree_equal(src: &Path, dst: &Path) -> std::io::Result<()> {
    let mut count = 0usize;
    for entry in walkdir(src)? {
        let rel = entry.strip_prefix(src).map_err(std::io::Error::other)?;
        let target = dst.join(rel);
        if entry.is_dir() {
            continue;
        }
        count += 1;
        if !target.is_file() {
            return Err(std::io::Error::other(format!("verify: {} missing in target", rel.display())));
        }
        let ha = super::apply::sha256_file(&entry).map_err(std::io::Error::other)?;
        let hb = super::apply::sha256_file(&target).map_err(std::io::Error::other)?;
        if ha != hb {
            return Err(std::io::Error::other(format!("verify: {} hash mismatch", rel.display())));
        }
    }
    if count == 0 {
        return Err(std::io::Error::other("verify: source tree held no files"));
    }
    Ok(())
}

fn walkdir(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    const MAX_DEPTH: usize = 64;
    if super::has_reparse_ancestor_or_target(root) {
        return Err(std::io::Error::other(format!("reparse point rejected: {}", root.display())));
    }
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((d, depth)) = stack.pop() {
        if depth >= MAX_DEPTH {
            return Err(std::io::Error::other(format!("directory depth limit exceeded: {}", d.display())));
        }
        for ent in std::fs::read_dir(&d)? {
            let ent = ent?;
            let p = ent.path();
            let meta = std::fs::symlink_metadata(&p)?;
            if meta.file_type().is_symlink() || super::is_reparse_point(&p) {
                return Err(std::io::Error::other(format!("symlink/reparse point rejected: {}", p.display())));
            }
            if meta.is_dir() {
                stack.push((p.clone(), depth + 1));
            }
            out.push(p);
        }
    }
    Ok(out)
}

/// Remove a filesystem entry without ever deleting through a symlink or
/// junction/reparse point: the link itself is unlinked, never its target.
/// Directory trees are walked iteratively in post-order so a junction planted
/// *inside* the tree cannot redirect the wipe — bare `remove_dir_all` would
/// follow it and delete the attacker's target.
pub(crate) fn safe_remove_entry(p: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(p) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || super::is_reparse_point(p) {
                std::fs::remove_dir(p).or_else(|_| std::fs::remove_file(p))
            } else if meta.is_dir() {
                let mut stack: Vec<(std::path::PathBuf, bool)> = vec![(p.to_path_buf(), false)];
                while let Some((dir, visited)) = stack.pop() {
                    if visited {
                        std::fs::remove_dir(&dir)?;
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
                            if cm.file_type().is_symlink() || super::is_reparse_point(&cp) {
                                let _ = std::fs::remove_dir(&cp).or_else(|_| std::fs::remove_file(&cp));
                            } else if cm.is_dir() {
                                stack.push((cp, false));
                            } else {
                                let _ = std::fs::remove_file(&cp);
                            }
                        }
                    }
                }
                Ok(())
            } else {
                std::fs::remove_file(p)
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// move with a verified cross-volume fallback: rename when possible; otherwise
/// copy, sha256-verify every file, then remove the source "atomically" — rename
/// it to a sibling `.sp-tx-gone-*` marker and delete that best-effort. A crash
/// anywhere leaves either the full source or a full verified target (or both),
/// never a partially-copied target as the only copy.
fn move_verified(from: &Path, to: &Path) -> std::io::Result<()> {
    if !xvol_forced() && std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if from.is_dir() {
        copy_dir_into(from, to).map_err(std::io::Error::other)?;
        verify_tree_equal(from, to)?;
    } else {
        std::fs::copy(from, to)?;
        let sa = std::fs::metadata(from)?.len();
        let sb = std::fs::metadata(to)?.len();
        if sa != sb {
            return Err(std::io::Error::other(format!("partial copy: {} != {} bytes", sb, sa)));
        }
        if super::apply::sha256_file(from).map_err(std::io::Error::other)?
            != super::apply::sha256_file(to).map_err(std::io::Error::other)?
        {
            return Err(std::io::Error::other("copy verification hash mismatch"));
        }
    }
    // verified: the target is complete. remove the source atomically-ish.
    let gone = from.parent().unwrap_or_else(|| Path::new(".")).join(format!(
        ".sp-tx-gone-{}-{}",
        std::process::id(),
        from.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    ));
    // a stale marker from an earlier crash must not block the rename
    if gone.exists() {
        let _ = safe_remove_entry(&gone);
    }
    std::fs::rename(from, &gone)?;
    let _ = safe_remove_entry(&gone);
    Ok(())
}

fn execute_op(op: &FsOp, trash: &dyn TrashBin) -> ModsResult<()> {
    match op {
        FsOp::Move { from, to } => {
            if let Some(parent) = to.parent() {
                if !parent.exists() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            if to.exists() {
                // the backup move already captured the pre-state; clear the way
                safe_remove_entry(to)?;
            }
            move_verified(from, to)?;
        }
        FsOp::CopyVerified { from, to, sha256 } => {
            if let Some(parent) = to.parent() {
                if !parent.exists() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            std::fs::copy(from, to)?;
            let actual = super::apply::sha256_file(to)?;
            if actual != *sha256 {
                return Err(ModsError::Io(format!("copy verification failed for {}", to.display())));
            }
        }
        FsOp::Trash { path } => {
            if path.exists() {
                trash.trash(path)?;
            }
        }
        FsOp::MkDir { path } => {
            std::fs::create_dir_all(path)?;
        }
        FsOp::WriteFile { path, data } => {
            if let Some(parent) = path.parent() {
                if !parent.exists() {
                    std::fs::create_dir_all(parent)?;
                }
            }
            write_bytes_atomic(path, data)?;
        }
        FsOp::RemoveFile { path } => {
            if path.exists() {
                if path.is_dir() {
                    // dir removals are cleanup-only: never recursive, never permanent
                    // delete of contents. non-empty dirs stay behind.
                    if std::fs::read_dir(path).map(|mut r| r.next().is_none()).unwrap_or(false) {
                        std::fs::remove_dir(path)?;
                    }
                } else {
                    std::fs::remove_file(path)?;
                }
            }
        }
    }
    Ok(())
}

pub struct TxResult {
    pub txid: String,
    pub committed: bool,
    pub commit_payload: Option<Value>,
}

// Runs ops as one journaled transaction. On error the in-process rollback uses
// the same journal-driven rollback as crash recovery. Trash ops are deferred:
// they execute only after the commit record is durable.
pub fn run_tx(run: &TxRun, ops: &[FsOp], commit_payload: Value, intent_extra: Value) -> ModsResult<TxResult> {
    // no game-running refusal here: Electron executes hot-mode writes live while
    // the game runs (the toggle path takes the operation lock instead), and the
    // non-hot running case is queued by the callers before reaching run_tx.
    let now = run.clock.now_ms();
    let txid = format!("tx-{}-{}", now, std::process::id());
    let dir = journal_dir(run.user_data);
    std::fs::create_dir_all(&dir)?;
    let journal_path = dir.join(format!("{}.json", txid));
    match std::fs::symlink_metadata(&journal_path) {
        Ok(_) => return Err(ModsError::Invalid(format!("txid collision: {}", txid))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(ModsError::Io(format!("journal collision stat {}: {}", journal_path.display(), e))),
    }
    let backup_root = backup_root_for(run.backup_volume_root, &txid);
    let intent = json!({
        "type": "intent",
        "txid": txid,
        "time": now,
        "ops": ops.iter().map(|o| o.describe()).collect::<Vec<_>>(),
        "backupRoot": backup_root.to_string_lossy(),
        "extra": intent_extra,
    });
    append_line(&journal_path, &intent)?;

    let result = execute_ops(run, &journal_path, &backup_root, ops, &commit_payload);
    match result {
        Ok(()) => {
            post_commit_cleanup(run, &backup_root, ops)?;
            std::fs::remove_file(&journal_path)?;
            Ok(TxResult { txid, committed: true, commit_payload: Some(commit_payload) })
        }
        Err(e) => {
            // injected faults simulate process death: stop exactly where we are,
            // no in-process rollback, no cleanup — recovery must reconstruct from records
            if e.to_string().starts_with("injected fault") {
                return Err(e);
            }
            // a commit record may be durable even if a later fault fired: finish as committed
            let committed = read_journal(&journal_path).map(|ls| ls.iter().any(|l| l["type"] == "commit")).unwrap_or(false);
            if committed {
                post_commit_cleanup(run, &backup_root, ops)?;
                std::fs::remove_file(&journal_path)?;
                return Ok(TxResult { txid, committed: true, commit_payload: Some(commit_payload) });
            }
            match rollback_journal(&journal_path) {
                Ok(()) => {
                    let _ = std::fs::remove_file(&journal_path);
                    if backup_root.exists() {
                        let empty = std::fs::read_dir(&backup_root).map(|mut r| r.next().is_none()).unwrap_or(false);
                        if empty {
                            let _ = std::fs::remove_dir(&backup_root);
                            prune_tx_parent(&backup_root);
                        }
                    }
                }
                Err(rbe) => {
                    return Err(ModsError::Io(format!("{}; rollback incomplete: {} (journal and backups kept at {})", e, rbe, backup_root.display())));
                }
            }
            Err(e)
        }
    }
}

fn prune_tx_parent(backup_root: &Path) {
    if let Some(parent) = backup_root.parent() {
        if parent.file_name().map(|n| n == ".silvernia-tx").unwrap_or(false) {
            let empty = std::fs::read_dir(parent).map(|mut r| r.next().is_none()).unwrap_or(false);
            if empty {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
}

fn execute_ops(run: &TxRun, journal_path: &Path, backup_root: &Path, ops: &[FsOp], commit_payload: &Value) -> ModsResult<()> {
    let fault = run.fault;
    for (seq, op) in ops.iter().enumerate() {
        point_fail(fault, &format!("pre-begin:{}", seq))?;
        let target = op.target();
        let pre = PreState::of(target)?;
        let touches_file = matches!(op, FsOp::Move { .. } | FsOp::CopyVerified { .. } | FsOp::WriteFile { .. } | FsOp::RemoveFile { .. });
        let mut backup_path: Option<PathBuf> = None;
        // exception: RemoveFile on a directory is empty-only cleanup — backing up
        // (moving!) a non-empty dir would itself destroy the tree before the op
        // decides to do nothing. an empty dir needs no content backup.
        let is_dir_cleanup = matches!(op, FsOp::RemoveFile { .. }) && matches!(pre, PreState::Dir);
        if touches_file && !is_dir_cleanup && !matches!(pre, PreState::Absent) {
            backup_path = Some(backup_root.join(format!("pre-{:06}", seq)));
        }
        // parents the op will implicitly create, outermost first, so rollback can
        // remove them again (tree fidelity incl. empty dirs)
        let mut mkdirs: Vec<String> = vec![];
        if let Some(mut par) = op.target().parent().map(|p| p.to_path_buf()) {
            let mut chain = vec![];
            loop {
                if par.exists() {
                    break;
                }
                chain.push(par.clone());
                match par.parent() {
                    Some(pp) => par = pp.to_path_buf(),
                    None => break,
                }
            }
            chain.reverse();
            mkdirs = chain.iter().map(|p| p.to_string_lossy().to_string()).collect();
        }
        let begin = json!({
            "type": "op-begin",
            "seq": seq,
            "op": op.describe(),
            "pre": pre.to_json(),
            "backup": backup_path.as_ref().map(|p| p.to_string_lossy().to_string()),
            "mkdirs": mkdirs,
        });
        append_line(journal_path, &begin)?;
        point_fail(fault, &format!("post-begin:{}", seq))?;
        if let Some(bp) = &backup_path {
            if target.exists() {
                point_fail(fault, &format!("pre-backup-fs:{}", seq))?;
                if let Some(parent) = bp.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::rename(target, bp).or_else(|_| -> std::io::Result<()> {
                    if target.is_dir() {
                        copy_dir_into(target, bp).map_err(std::io::Error::other)?;
                        safe_remove_entry(target)
                    } else {
                        std::fs::copy(target, bp)?;
                        std::fs::remove_file(target)
                    }
                })?;
                point_fail(fault, &format!("post-backup-fs:{}", seq))?;
                append_line(journal_path, &json!({"type": "backup-done", "seq": seq, "backup": bp.to_string_lossy().to_string()}))?;
            }
        }
        point_fail(fault, &format!("pre-fs:{}", seq))?;
        execute_op(op, run.trash)?;
        point_fail(fault, &format!("post-fs:{}", seq))?;
        append_line(journal_path, &json!({"type": "op-done", "seq": seq}))?;
        point_fail(fault, &format!("post-done:{}", seq))?;
    }
    point_fail(fault, "pre-commit")?;
    append_line(journal_path, &json!({"type": "commit", "payload": commit_payload}))?;
    point_fail(fault, "post-commit")?;
    Ok(())
}

pub fn copy_dir_into(src: &Path, dst: &Path) -> ModsResult<()> {
    const MAX_DEPTH: usize = 64;
    if super::has_reparse_ancestor_or_target(src) {
        return Err(ModsError::Unsafe(format!("refusing to copy reparse point: {}", src.display())));
    }
    if super::has_reparse_ancestor_or_target(dst) {
        return Err(ModsError::Unsafe(format!("refusing to copy into reparse point: {}", dst.display())));
    }
    // never copy a tree into itself or its own descendant (backup-root misplacement
    // would otherwise recurse until the stack or disk dies)
    let src_c = src.canonicalize().unwrap_or_else(|_| src.to_path_buf());
    let dst_c = dst.canonicalize().unwrap_or_else(|_| dst.to_path_buf());
    if dst_c.starts_with(&src_c) {
        return Err(ModsError::Unsafe(format!("refusing recursive copy: {} into {}", src.display(), dst.display())));
    }
    std::fs::create_dir_all(dst)?;
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf(), 0usize)];
    while let Some((cur_src, cur_dst, depth)) = stack.pop() {
        if depth >= MAX_DEPTH {
            return Err(ModsError::Unsafe(format!("directory depth limit exceeded: {}", cur_src.display())));
        }
        for e in std::fs::read_dir(&cur_src)? {
            let e = e?;
            let p = e.path();
            let meta = std::fs::symlink_metadata(&p)?;
            if meta.file_type().is_symlink() || super::is_reparse_point(&p) {
                return Err(ModsError::Unsafe(format!("refusing to copy symlink/reparse point: {}", p.display())));
            }
            let t = cur_dst.join(e.file_name());
            if meta.is_dir() {
                std::fs::create_dir_all(&t)?;
                stack.push((p, t, depth + 1));
            } else {
                std::fs::copy(&p, &t)?;
            }
        }
    }
    Ok(())
}

fn post_commit_cleanup(run: &TxRun, backup_root: &Path, ops: &[FsOp]) -> ModsResult<()> {
    let mut first_err: Option<ModsError> = None;
    for op in ops {
        if let FsOp::Trash { path } = op {
            if !path.exists() {
                continue;
            }
            if let Err(e) = run.trash.trash(path) {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    // commit is the point of no return: backups of replaced pre-states are only
    // restorable while the tx is uncommitted. anything still in the backup root is
    // obsolete now — remove it completely. (replaced content was either receipt-owned
    // or explicitly allow_replaced; disabled-file backups are hash-verified copies of
    // files that remain in the library.)
    if backup_root.exists() {
        safe_remove_entry(backup_root)?;
        prune_tx_parent(backup_root);
    }
    if let Some(e) = first_err {
        return Err(e);
    }
    Ok(())
}

// Idempotent rollback driven purely by journal records and actual fs state.
// Returns Err if any step could not be reversed; journal and backups are kept.
pub fn rollback_journal(journal_path: &Path) -> ModsResult<()> {
    let lines = read_journal(journal_path)?;
    let committed = lines.iter().any(|l| l["type"] == "commit");
    if committed {
        return Err(ModsError::Invalid("cannot roll back a committed tx".into()));
    }
    let mut begins: Vec<&Value> = lines.iter().filter(|l| l["type"] == "op-begin").collect();
    begins.sort_by_key(|l| l["seq"].as_u64().unwrap_or(0));
    let dones: std::collections::HashSet<u64> = lines
        .iter()
        .filter(|l| l["type"] == "op-done")
        .filter_map(|l| l["seq"].as_u64())
        .collect();
    let mut errors: Vec<String> = vec![];
    for begin in begins.iter().rev() {
        let seq = begin["seq"].as_u64().unwrap_or(0) as usize;
        let op = &begin["op"];
        let kind = op["op"].as_str().unwrap_or("").to_string();
        let pre = begin["pre"].clone();
        let backup = begin["backup"].as_str().map(PathBuf::from);
        let target = match kind.as_str() {
            "move" | "copy-verified" => PathBuf::from(op["to"].as_str().unwrap_or("")),
            "write-file" | "remove-file" | "mkdir" => PathBuf::from(op["path"].as_str().unwrap_or("")),
            _ => continue,
        };
        let done = dones.contains(&(seq as u64));
        let mkdirs: Vec<PathBuf> = begin["mkdirs"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(PathBuf::from)).collect())
            .unwrap_or_default();
        let move_from = if kind == "move" {
            op["from"].as_str().map(PathBuf::from)
        } else {
            None
        };
        if let Err(e) = rollback_one(seq, &kind, &target, &pre, backup.as_deref(), done, move_from.as_deref()) {
            errors.push(format!("op {}: {}", seq, e));
        } else {
            for d in mkdirs.iter().rev() {
                if d.is_dir() {
                    let empty = std::fs::read_dir(d).map(|mut r| r.next().is_none()).unwrap_or(false);
                    if empty {
                        let _ = std::fs::remove_dir(d);
                    }
                }
            }
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ModsError::Io(format!("rollback steps failed: {}", errors.join("; "))))
    }
}

fn rollback_one(_seq: usize, kind: &str, target: &Path, pre: &Value, backup: Option<&Path>, done: bool, move_from: Option<&Path>) -> Result<(), String> {
    // rollback is driven by the ACTUAL state, idempotently:
    // - backup present on disk -> the original content is safe there; whatever sits at
    //   the target is tx-placed or partial: remove it and move the backup back.
    // - no backup, pre absent -> anything at target was created by the tx: remove it.
    // - no backup, pre present -> untouched or already restored iff target hash equals
    //   the recorded pre hash; anything else is unrecoverable data loss: report, keep.
    let absent = pre.as_str().map(|s| s == "absent").unwrap_or(false);
    let pre_hash = pre["file"].as_str().map(|s| s.to_string());
    let backup_on_disk = backup.map(|b| b.exists()).unwrap_or(false);
    let target_exists = target.exists();
    let target_hash = if target_exists && target.is_file() {
        super::apply::sha256_file(target).ok()
    } else {
        None
    };
    match kind {
        "move" | "copy-verified" | "write-file" | "remove-file" => {
            if kind == "move" && target_exists {
                if let Some(fr) = move_from {
                    // done=true: the move completed. reverse it unless the source is
                    // occupied again — only that case is unrecoverable.
                    // done=false: the move did not complete. source gone means the
                    // atomic rename happened (crash before op-done) -> reverse. source
                    // present means the target is either untouched pre-state or a
                    // PARTIAL cross-volume copy: remove the partial, never move-back.
                    // did the move actually happen? target still holding the exact
                    // pre-state bytes means it never started (crash before the fs op):
                    // reversing then would destroy the untouched original.
                    let pre_absent_flag = pre.as_str().map(|x| x == "absent").unwrap_or(false);
                    let target_is_pre_state = if pre_absent_flag {
                        false
                    } else if let Some(ph) = pre["file"].as_str() {
                        target_hash.as_deref() == Some(ph)
                    } else {
                        target.is_dir() // dir pre-state cannot be hashed; conservative
                    };
                    if done {
                        if !fr.exists() {
                            if let Some(parent) = fr.parent() {
                                if !parent.exists() {
                                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                                }
                            }
                            move_verified(target, fr).map_err(|e| format!("move-back {} -> {}: {}", target.display(), fr.display(), e))?;
                        } else {
                            return Err(format!(
                                "cannot reverse move: original location {} is occupied (unrecoverable; journal and backups kept)",
                                fr.display()
                            ));
                        }
                    } else if !fr.exists() {
                        // source gone: either the rename completed (target holds the new
                        // content) or the move never started (target is pre-state).
                        if target_exists && !target_is_pre_state {
                            if let Some(parent) = fr.parent() {
                                if !parent.exists() {
                                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                                }
                            }
                            move_verified(target, fr).map_err(|e| format!("move-back {} -> {}: {}", target.display(), fr.display(), e))?;
                        }
                    } else {
                        // source present, move incomplete: is the target pre-state or partial?
                        let pre_absent = pre.as_str().map(|x| x == "absent").unwrap_or(false);
                        let is_pre_state = if pre_absent {
                            false
                        } else if let Some(ph) = pre["file"].as_str() {
                            target_hash.as_deref() == Some(ph)
                        } else {
                            true // dir pre-state cannot be hashed; conservative no-touch
                        };
                        if !is_pre_state {
                            remove_path(target).map_err(|e| format!("remove partial move target {}: {}", target.display(), e))?;
                        }
                    }
                }
            }
            if backup_on_disk {
                let bp = backup.unwrap();
                if target.exists() {
                    remove_path(target)?;
                }
                if let Some(parent) = target.parent() {
                    if !parent.exists() {
                        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                }
                std::fs::rename(bp, target)
                    .or_else(|_| {
                        if bp.is_dir() {
                            copy_dir_into(bp, target).map_err(|e| std::io::Error::other(e.to_string()))?;
                            safe_remove_entry(bp)
                        } else {
                            std::fs::copy(bp, target)?;
                            std::fs::remove_file(bp)
                        }
                    })
                    .map_err(|e| format!("restore backup {}: {}", bp.display(), e))?;
                return Ok(());
            }
            if absent {
                if target_exists && !(kind == "move" && move_from.is_some()) {
                    remove_path(target)?;
                }
                return Ok(());
            }
            // pre present, no backup on disk
            match (&pre_hash, &target_hash) {
                (Some(ph), Some(th)) if ph == th => Ok(()), // never touched or already restored
                (None, _) if target_exists && target.is_dir() => Ok(()), // pre was a dir, still there
                (None, _) if !target_exists && pre.as_str().map(|s| s == "dir").unwrap_or(false) => {
                    // removed empty dir: recreate it (it held no content)
                    std::fs::create_dir_all(target).map_err(|e| e.to_string())
                }
                (None, _) if !target_exists => Err(format!("pre-state was a dir but {} is missing and no backup recorded", target.display())),
                _ => Err(format!(
                    "cannot restore {}: backup missing and content does not match the recorded pre-state (unrecoverable; journal and backups kept)",
                    target.display()
                )),
            }
        }
        "mkdir" => {
            if absent && target.is_dir() {
                let empty = std::fs::read_dir(target).map(|mut r| r.next().is_none()).unwrap_or(false);
                if empty {
                    std::fs::remove_dir(target).map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn remove_path(target: &Path) -> Result<(), String> {
    safe_remove_entry(target).map_err(|e| format!("remove {}: {}", target.display(), e))
}

// Crash recovery entry point: scan journals, finish committed cleanups (incl.
// the receipt recorded inside the commit payload), roll back uncommitted.
// Every step idempotent; failures keep the journal and backups.
pub fn recover_pending(user_data: &Path, backup_volume_root: &Path, trash: &dyn TrashBin) -> Vec<Value> {
    let mut outcomes = vec![];
    let dir = journal_dir(user_data);
    let entries = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(_) => return outcomes,
    };
    for e in entries.flatten() {
        let p = e.path();
        if !p.extension().map(|x| x == "json").unwrap_or(false) {
            continue;
        }
        outcomes.push(recover_one(&p, backup_volume_root, trash));
    }
    outcomes
}

fn recover_one(journal_path: &Path, backup_volume_root: &Path, trash: &dyn TrashBin) -> Value {
    let txid = journal_path.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
    let lines = match read_journal(journal_path) {
        Ok(l) => l,
        Err(e) => return json!({"txid": txid, "error": format!("journal unreadable: {}", e)}),
    };
    let committed = lines.iter().any(|l| l["type"] == "commit");
    let backup_root = lines
        .iter()
        .find(|l| l["type"] == "intent")
        .and_then(|l| l["backupRoot"].as_str().map(PathBuf::from))
        .unwrap_or_else(|| backup_root_for(backup_volume_root, &txid));
    if committed {
        if let Some(commit) = lines.iter().find(|l| l["type"] == "commit") {
            // item 2: the full receipt lives in the commit record; recovery writes it
            if let Some(receipt) = commit["payload"].get("receipt") {
                if let (Some(user_data), Some(mod_key)) = (user_data_of(journal_path), receipt["modKey"].as_str()) {
                    let dir = super::apply::receipts_dir(&user_data);
                    let target = dir.join(format!("{}.json", mod_key));
                    if !target.exists() {
                        let _ = std::fs::create_dir_all(&dir);
                        if let Err(e) = std::fs::write(&target, serde_json::to_string_pretty(receipt).unwrap_or_default()) {
                            return json!({"txid": txid, "error": format!("receipt rewrite failed: {}", e)});
                        }
                    }
                }
            }
            let mut trash_err: Option<String> = None;
            if let Some(intent) = lines.iter().find(|l| l["type"] == "intent") {
                if let Some(ops) = intent["ops"].as_array() {
                    for op in ops {
                        if op["op"].as_str() == Some("trash") {
                            let path = PathBuf::from(op["path"].as_str().unwrap_or(""));
                            if path.exists() {
                                if let Err(e) = trash.trash(&path) {
                                    trash_err = Some(e.to_string());
                                }
                            }
                        }
                    }
                }
            }
            if let Some(e) = trash_err {
                return json!({"txid": txid, "error": format!("post-commit trash incomplete: {}", e)});
            }
        }
        if backup_root.exists() {
            let _ = safe_remove_entry(&backup_root);
        }
        prune_tx_parent(&backup_root);
        let _ = std::fs::remove_file(journal_path);
        return json!({"txid": txid, "recovery": "committed-cleanup"});
    }
    match rollback_journal(journal_path) {
        Ok(()) => {
            if backup_root.exists() {
                let leftover = std::fs::read_dir(&backup_root).map(|mut r| r.next().is_some()).unwrap_or(false);
                if leftover {
                    return json!({"txid": txid, "error": "rollback completed but backup root not empty; kept for inspection"});
                }
                let _ = std::fs::remove_dir(&backup_root);
                prune_tx_parent(&backup_root);
            }
            let _ = std::fs::remove_file(journal_path);
            json!({"txid": txid, "recovery": "rolled-back"})
        }
        Err(e) => json!({"txid": txid, "error": format!("rollback incomplete: {} (journal and backups kept)", e)}),
    }
}

fn user_data_of(journal_path: &Path) -> Option<PathBuf> {
    let journal_dir = journal_path.parent()?;
    let mods_v2 = journal_dir.parent()?;
    let silver = mods_v2.parent()?;
    let user_data = silver.parent()?;
    Some(user_data.to_path_buf())
}


#[cfg(test)]
mod tx_move_rollback_tests {
    use super::*;
    use serde_json::json;

    fn dir2(p: &Path) {
        std::fs::create_dir_all(p).unwrap();
    }

    // done=false, source present, target is a PARTIAL copy (differs from pre-state):
    // partial must be removed, source kept. pre-state here = absent (target did not
    // exist pre-tx), so any content at target is partial residue.
    #[test]
    fn move_rollback_partial_copy_removed_source_kept() {
        let base = crate::testutil::unique_dir("mvpart");
        dir2(&base);
        let from = base.join("src.bin");
        let target = base.join("dst.bin");
        std::fs::write(&from, b"full-content-here").unwrap();
        std::fs::write(&target, b"ful").unwrap(); // partial copy residue
        let pre = json!("absent");
        let r = rollback_one(0, "move", &target, &pre, None, false, Some(&from));
        assert!(r.is_ok(), "{:?}", r);
        assert!(!target.exists(), "partial target must be removed");
        assert_eq!(std::fs::read(&from).unwrap(), b"full-content-here", "source kept");
        let _ = std::fs::remove_dir_all(&base);
    }

    // done=true, source absent: the move-back must restore the content to `from`.
    #[test]
    fn move_rollback_done_moves_back() {
        let base = crate::testutil::unique_dir("mvdone");
        dir2(&base);
        let from = base.join("src.bin");
        let target = base.join("dst.bin");
        std::fs::write(&target, b"moved-bytes").unwrap();
        let pre = json!("absent");
        let r = rollback_one(0, "move", &target, &pre, None, true, Some(&from));
        assert!(r.is_ok(), "{:?}", r);
        assert!(!target.exists());
        assert_eq!(std::fs::read(&from).unwrap(), b"moved-bytes");
        let _ = std::fs::remove_dir_all(&base);
    }

    // done=true with occupied source: unrecoverable error, both copies kept.
    #[test]
    fn move_rollback_done_occupied_source_errors_and_keeps() {
        let base = crate::testutil::unique_dir("mvocc");
        dir2(&base);
        let from = base.join("src.bin");
        let target = base.join("dst.bin");
        std::fs::write(&from, b"new-content").unwrap();
        std::fs::write(&target, b"moved-bytes").unwrap();
        let pre = json!("absent");
        let r = rollback_one(0, "move", &target, &pre, None, true, Some(&from));
        assert!(r.is_err(), "occupied source must error");
        assert!(r.unwrap_err().contains("occupied"));
        assert_eq!(std::fs::read(&target).unwrap(), b"moved-bytes", "target content kept");
        assert_eq!(std::fs::read(&from).unwrap(), b"new-content", "source untouched");
        let _ = std::fs::remove_dir_all(&base);
    }

    // done=false, source present, target matches the recorded pre-state: untouched.
    #[test]
    fn move_rollback_untouched_pre_state_kept() {
        let base = crate::testutil::unique_dir("mvpre");
        dir2(&base);
        let from = base.join("src.bin");
        let target = base.join("dst.bin");
        std::fs::write(&from, b"staging").unwrap();
        std::fs::write(&target, b"original").unwrap();
        let h = super::super::apply::sha256_file(&target).unwrap();
        let pre = json!({"file": h});
        let r = rollback_one(0, "move", &target, &pre, None, false, Some(&from));
        assert!(r.is_ok(), "{:?}", r);
        assert_eq!(std::fs::read(&target).unwrap(), b"original", "pre-state untouched");
        assert!(from.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
    // item 0a: forced cross-volume DIRECTORY move verifies every file sha256 and
    // removes the source via the gone-marker; nothing partial survives.
    #[test]
    fn xvol_dir_move_verified_complete() {
        force_cross_volume_for_tests(true);
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                force_cross_volume_for_tests(false);
            }
        }
        let _r = Reset;
        let base = crate::testutil::unique_dir("xvolmv");
        let src = base.join("srcdir");
        std::fs::create_dir_all(src.join("nested")).unwrap();
        std::fs::write(src.join("a.pak"), b"pak-data-1").unwrap();
        std::fs::write(src.join("nested").join("b.ucas"), b"ucas-data-2").unwrap();
        let dst = base.join("dstdir");
        move_verified(&src, &dst).unwrap();
        assert!(!src.exists(), "source gone");
        assert_eq!(std::fs::read(dst.join("a.pak")).unwrap(), b"pak-data-1");
        assert_eq!(std::fs::read(dst.join("nested").join("b.ucas")).unwrap(), b"ucas-data-2");
        // no gone-marker debris
        let debris: Vec<_> = std::fs::read_dir(&base)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".sp-tx-gone-"))
            .collect();
        assert!(debris.is_empty(), "no marker debris: {:?}", debris);
        let _ = std::fs::remove_dir_all(&base);
    }

    // item 0a negative: a corrupted copy must refuse before the source is touched.
    #[test]
    fn xvol_dir_move_hash_mismatch_keeps_source() {
        force_cross_volume_for_tests(true);
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                force_cross_volume_for_tests(false);
            }
        }
        let _r = Reset;
        let base = crate::testutil::unique_dir("xvolbad");
        let src = base.join("srcdir");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.pak"), b"original").unwrap();
        let dst = base.join("dstdir");
        // simulate a copy that lands corrupted: pre-create the target with wrong
        // bytes and poison copy_dir_into's output by racing is not possible; instead
        // verify the verifier itself rejects mismatched trees.
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(dst.join("a.pak"), b"tampered!").unwrap();
        let r = verify_tree_equal(&src, &dst);
        assert!(r.is_err(), "mismatched tree must fail verification");
        assert!(src.join("a.pak").exists(), "source untouched");
        let _ = std::fs::remove_dir_all(&base);
    }

    // item 0b: rollback move-back goes through the verified fallback too.
    #[test]
    fn xvol_moveback_uses_verified_fallback() {
        force_cross_volume_for_tests(true);
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                force_cross_volume_for_tests(false);
            }
        }
        let _r = Reset;
        let base = crate::testutil::unique_dir("xvolback");
        dir2(&base);
        let from = base.join("srcdir");
        let target = base.join("dstdir");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("f.pak"), b"moved-dir-bytes").unwrap();
        let pre = json!("absent");
        let r = rollback_one(0, "move", &target, &pre, None, true, Some(&from));
        assert!(r.is_ok(), "{:?}", r);
        assert!(!target.exists(), "target consumed");
        assert_eq!(std::fs::read(from.join("f.pak")).unwrap(), b"moved-dir-bytes");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn copy_dir_into_and_walkdir_reject_windows_junction() {
        let base = crate::testutil::unique_dir("tx_junc");
        let src = base.join("src");
        let outside = base.join("outside");
        let dst = base.join("dst");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        std::fs::write(src.join("ok.txt"), b"ok").unwrap();
        let junc = src.join("link");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            let _ = std::fs::remove_dir_all(&base);
            return;
        }
        // copy_dir_into must refuse, never descend the junction
        let r = copy_dir_into(&src, &dst);
        assert!(matches!(r, Err(ModsError::Unsafe(_))), "copy_dir_into -> Unsafe, got: {:?}", r);
        assert!(!dst.join("link").join("secret.txt").exists(), "junction contents never copied");
        // walkdir must error on the reparse point too
        assert!(walkdir(&src).is_err(), "walkdir must reject junction");
        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn write_file_foreign_temp_hardlink_target_and_temp_untouched() {
        let base = crate::testutil::unique_dir("tx_foreign_tmp");
        dir2(&base);
        let target = base.join("real-user-file.bin");
        std::fs::write(&target, b"user-original").unwrap();
        let tmp = temp_sibling(&target);
        std::fs::hard_link(&target, &tmp).unwrap();
        let r = execute_op(
            &FsOp::WriteFile { path: target.clone(), data: b"replacement".to_vec() },
            &RealTrashBin,
        );
        assert!(r.is_err(), "foreign temp must fail closed: {:?}", r);
        assert_eq!(std::fs::read(&target).unwrap(), b"user-original", "target untouched");
        assert_eq!(std::fs::read(&tmp).unwrap(), b"user-original", "foreign temp untouched");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn journal_append_foreign_temp_preserves_existing_journal() {
        let base = crate::testutil::unique_dir("tx_journal_tmp");
        dir2(&base);
        let journal = base.join("tx-test.json");
        append_line(&journal, &json!({"type":"intent"})).unwrap();
        let before = std::fs::read(&journal).unwrap();
        let tmp = temp_sibling(&journal);
        std::fs::hard_link(&journal, &tmp).unwrap();
        let r = append_line(&journal, &json!({"type":"commit"}));
        assert!(r.is_err(), "foreign journal temp must fail closed: {:?}", r);
        assert_eq!(std::fs::read(&journal).unwrap(), before, "journal untouched");
        assert_eq!(std::fs::read(&tmp).unwrap(), before, "foreign temp untouched");
        let _ = std::fs::remove_dir_all(&base);
    }
}
