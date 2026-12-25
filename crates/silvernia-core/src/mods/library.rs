use super::apply::{sha256_file, Receipt};
use super::plan::{priority_stem, strip_priority, stem_priority, GameLayout2};
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LibraryEntry {
    pub name: String,
    pub dir: PathBuf,
    pub files: Vec<PathBuf>,
    pub pak_stems: Vec<String>,
    pub deployed: bool,
    pub deployed_matches: bool,
    pub size: u64,
}

impl LibraryEntry {
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "path": self.dir.to_string_lossy(),
            "fileCount": self.files.len(),
            "pakStems": self.pak_stems,
            "deployed": self.deployed,
            "deployedMatches": self.deployed_matches,
            "size": self.size,
        })
    }
}

pub fn library_scan(game: &GameLayout2) -> Vec<LibraryEntry> {
    let lib = game.library();
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(&lib) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let mut files = vec![];
            collect_files(&p, &mut files);
            let pak_stems = files
                .iter()
                .filter(|f| f.extension().map(|x| x == "pak").unwrap_or(false))
                .filter_map(|f| f.file_stem().map(|s| s.to_string_lossy().to_string()))
                .collect::<Vec<_>>();
            let deployed_dir = game.aurora_mods().join(&name);
            let deployed = deployed_dir.is_dir();
            let size: u64 = files.iter().filter_map(|f| std::fs::metadata(f).ok().map(|m| m.len())).sum();
            let mut entry = LibraryEntry {
                name,
                dir: p,
                pak_stems,
                deployed,
                deployed_matches: false,
                files,
                size,
            };
            entry.deployed_matches = deployed && compare_deployed(&entry, game);
            out.push(entry);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn collect_files_pub(dir: &Path, out: &mut Vec<PathBuf>) {
    collect_files(dir, out)
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_files(&p, out);
            } else {
                out.push(p);
            }
        }
    }
}

pub fn compare_deployed(entry: &LibraryEntry, game: &GameLayout2) -> bool {
    let deployed_dir = game.aurora_mods().join(&entry.name);
    if !deployed_dir.is_dir() {
        return false;
    }
    let mut dep_files = vec![];
    collect_files(&deployed_dir, &mut dep_files);
    let lib_rel: BTreeMap<String, &PathBuf> = entry
        .files
        .iter()
        .filter_map(|f| f.strip_prefix(&entry.dir).ok().map(|r| (r.to_string_lossy().replace('\\', "/").to_lowercase(), f)))
        .collect();
    let dep_rel: BTreeMap<String, &PathBuf> = dep_files
        .iter()
        .filter_map(|f| f.strip_prefix(&deployed_dir).ok().map(|r| (r.to_string_lossy().replace('\\', "/").to_lowercase(), f)))
        .collect();
    if lib_rel.len() != dep_rel.len() {
        return false;
    }
    for (rel, lf) in &lib_rel {
        let Some(df) = dep_rel.get(rel) else { return false };
        let (Ok(lh), Ok(dh)) = (sha256_file(lf), sha256_file(df)) else { return false };
        if lh != dh {
            return false;
        }
    }
    true
}

pub fn tx_run_for<'a>(user_data: &'a Path, game: &'a GameLayout2, running: &'a dyn super::GameRunning, clock: &'a dyn super::Clock) -> TxRun<'a> {
    TxRun {
        user_data,
        backup_volume_root: game.root.parent().unwrap_or(&game.root),
        game_running: running,
        clock,
        trash: &super::tx::RealTrashBin,
        fault: &super::tx::NoTxFault,
    }
}

// enable = copy every library file into the deployed tree, verified, one tx.
// existing deployed files are backed up by the tx machinery automatically.
pub fn enable_tx(entry: &LibraryEntry, game: &GameLayout2, run: &TxRun) -> ModsResult<Value> {
    let target_root = game.aurora_mods().join(&entry.name);
    let mut ops = vec![];
    for f in &entry.files {
        let rel = f.strip_prefix(&entry.dir).map_err(|_| ModsError::Invalid("bad library rel".into()))?;
        let dest = target_root.join(rel);
        let hash = sha256_file(f)?;
        ops.push(FsOp::CopyVerified { from: f.clone(), to: dest, sha256: hash });
    }
    if ops.is_empty() {
        return Err(ModsError::Invalid("library entry has no files".into()));
    }
    run_tx(run, &ops, json!({"enable": entry.name}), json!({"kind": "enable", "name": entry.name}))?;
    Ok(json!({"enabled": true, "target": target_root.to_string_lossy()}))
}

// disable = remove only files whose hash equals the library copy. changed or
// extra files refuse with a list unless force; force moves them to the tx backup.
pub fn disable_tx(entry: &LibraryEntry, game: &GameLayout2, run: &TxRun, force: bool) -> ModsResult<Value> {
    let target_root = game.aurora_mods().join(&entry.name);
    if !target_root.exists() {
        return Ok(json!({"enabled": false, "note": "not deployed"}));
    }
    let mut dep_files = vec![];
    collect_files(&target_root, &mut dep_files);
    let lib_by_rel: BTreeMap<String, &PathBuf> = entry
        .files
        .iter()
        .filter_map(|f| f.strip_prefix(&entry.dir).ok().map(|r| (r.to_string_lossy().replace('\\', "/").to_lowercase(), f)))
        .collect();
    let mut refuse: Vec<String> = vec![];
    let mut ops = vec![];
    for df in &dep_files {
        let rel = df.strip_prefix(&target_root).map_err(|_| ModsError::Invalid("bad deployed rel".into()))?;
        let key = rel.to_string_lossy().replace('\\', "/").to_lowercase();
        match lib_by_rel.get(&key) {
            Some(lf) => {
                let lh = sha256_file(lf)?;
                let dh = sha256_file(df)?;
                if lh == dh {
                    ops.push(FsOp::RemoveFile { path: df.clone() });
                } else if force {
                    // user-modified content must survive: recycle bin, not permanent delete
                    ops.push(FsOp::Trash { path: df.clone() });
                } else {
                    refuse.push(format!("changed: {}", rel.to_string_lossy()));
                }
            }
            None => {
                if force {
                    // not ours at all: recycle bin, never permanent delete
                    ops.push(FsOp::Trash { path: df.clone() });
                } else {
                    refuse.push(format!("extra: {}", rel.to_string_lossy()));
                }
            }
        }
    }
    if !refuse.is_empty() {
        return Err(ModsError::Unsafe(format!("refusing to disable; deployed copy has unowned changes: {}", refuse.join("; "))));
    }
    // remove the now-empty dir tree at the end (best-effort cleanup ops)
    ops.push(FsOp::RemoveFile { path: target_root.clone() });
    run_tx(run, &ops, json!({"disable": entry.name}), json!({"kind": "disable", "name": entry.name, "force": force}))?;
    Ok(json!({"enabled": false}))
}

// permanent removal: disable first, then the library copy goes to the recycle bin.
pub fn remove_mod_tx(entry: &LibraryEntry, game: &GameLayout2, run: &TxRun, force: bool) -> ModsResult<Value> {
    disable_tx(entry, game, run, force)?;
    let ops = vec![FsOp::Trash { path: entry.dir.clone() }];
    run_tx(run, &ops, json!({"remove": entry.name}), json!({"kind": "remove", "name": entry.name}))?;
    Ok(json!({"removed": true}))
}

pub fn rename_mod_tx(entry: &LibraryEntry, game: &GameLayout2, run: &TxRun, new_name: &str) -> ModsResult<Value> {
    if new_name.is_empty() || new_name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(ModsError::Invalid(format!("invalid name: {}", new_name)));
    }
    let new_dir = entry.dir.parent().unwrap_or(&entry.dir).join(new_name);
    // check every target before touching anything
    if new_dir.exists() {
        return Err(ModsError::Invalid(format!("target name exists: {}", new_name)));
    }
    let deployed_dir = game.aurora_mods().join(&entry.name);
    let new_deployed = game.aurora_mods().join(new_name);
    let was_deployed = deployed_dir.is_dir();
    if was_deployed && new_deployed.exists() {
        return Err(ModsError::Invalid(format!("deployed target exists: {}", new_name)));
    }
    let mut ops = vec![];
    if was_deployed {
        ops.push(FsOp::Move { from: deployed_dir, to: new_deployed });
    }
    ops.push(FsOp::Move { from: entry.dir.clone(), to: new_dir });
    run_tx(run, &ops, json!({"rename": entry.name, "to": new_name}), json!({"kind": "rename", "name": entry.name}))?;
    Ok(json!({"renamed": new_name, "deployedRenamed": was_deployed}))
}

pub fn set_priority_tx(entry: &LibraryEntry, game: &GameLayout2, run: &TxRun, prio: i64) -> ModsResult<Value> {
    let mut ops = vec![];
    let mut renamed: Vec<Value> = vec![];
    for loc in [entry.dir.clone(), game.aurora_mods().join(&entry.name)] {
        if !loc.is_dir() {
            continue;
        }
        for f in entry.files.clone() {
            let rel = match f.strip_prefix(&entry.dir) {
                Ok(r) => r.to_path_buf(),
                Err(_) => continue,
            };
            let ext = f.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !matches!(ext.as_str(), "pak" | "ucas" | "utoc") {
                continue;
            }
            let stem = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if stem_priority(&stem) == 0 && !stem.ends_with("_P") {
                continue;
            }
            let newstem = priority_stem(&stem, prio);
            let cur_path = loc.join(&rel);
            if cur_path.exists() {
                let new_path = cur_path.with_file_name(format!("{}.{}", newstem, ext));
                if cur_path != new_path {
                    if new_path.exists() {
                        return Err(ModsError::Invalid(format!("priority rename target exists: {}", new_path.display())));
                    }
                    ops.push(FsOp::Move { from: cur_path.clone(), to: new_path });
                    renamed.push(json!({"from": cur_path.file_name().map(|x| x.to_string_lossy().to_string()), "to": format!("{}.{}", newstem, ext)}));
                }
            }
        }
    }
    if ops.is_empty() {
        return Ok(json!({"priority": prio, "renamed": renamed}));
    }
    run_tx(run, &ops, json!({"priority": entry.name, "prio": prio}), json!({"kind": "set-priority", "name": entry.name}))?;
    Ok(json!({"priority": prio, "renamed": renamed}))
}

pub fn adopt(game: &GameLayout2, user_data: &Path) -> Value {
    let aurora = game.aurora_mods();
    let lib = game.library();
    let mut adopted = vec![];
    if let Ok(rd) = std::fs::read_dir(&aurora) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('_') {
                continue;
            }
            let lib_target = lib.join(&name);
            if lib_target.exists() {
                continue;
            }
            std::fs::create_dir_all(&lib).ok();
            if copy_dir(&p, &lib_target).is_ok() {
                let receipt = Receipt {
                    mod_key: super::plan::mod_key_for(&name),
                    name: name.clone(),
                    txid: "adopted".into(),
                    files: vec![],
                    installed_at: 0,
                    source: json!({"adopted": true}),
                    enabled: true,
                };
                let _ = receipt.save(user_data);
                adopted.push(json!({"name": name, "source": "unknown", "reviewed": false}));
            }
        }
    }
    json!({"adopted": adopted})
}

fn copy_dir(src: &Path, dst: &Path) -> ModsResult<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let p = e.path();
        let target = dst.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &target)?;
        } else {
            std::fs::copy(&p, &target)?;
        }
    }
    Ok(())
}

pub fn refresh_receipts_enabled(user_data: &Path, entries: &[LibraryEntry]) {
    for e in entries {
        let key = super::plan::mod_key_for(&e.name);
        if let Some(mut r) = Receipt::load(user_data, &key) {
            let new_enabled = e.deployed;
            if r.enabled != new_enabled {
                r.enabled = new_enabled;
                let _ = r.save(user_data);
            }
        }
    }
}

pub fn base_stem(stem: &str) -> String {
    strip_priority(stem)
}
