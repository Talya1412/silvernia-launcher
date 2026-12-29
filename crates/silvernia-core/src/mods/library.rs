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
            let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
            if !meta.is_dir() || meta.file_type().is_symlink() || super::is_reparse_point(&p) {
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
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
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
                // skip symlinks and Windows directory junctions so a crafted tree
                // cannot loop the walk or pull in files from outside it.
                if ft.is_symlink() {
                    continue;
                }
                let p = e.path();
                // defense in depth: Windows directory junctions are reparse
                // points; never descend into or collect files beneath them.
                if super::is_reparse_point(&p) {
                    continue;
                }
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
    if new_name.is_empty() || new_name.contains(['/', '\\']) || super::sanitize_rel(new_name).is_err() {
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
            let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
            if !meta.is_dir() || meta.file_type().is_symlink() || super::is_reparse_point(&p) {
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
    const MAX_DEPTH: usize = 64;
    if super::has_reparse_ancestor_or_target(src) {
        return Err(ModsError::Unsafe(format!("symlink in dir: {}", src.display())));
    }
    // refuse to write into or through a symlink/junction: walk the FULL ancestor
    // chain so a junctioned grandparent whose target already contains the child
    // cannot redirect copied paks outside the intended tree.
    if super::has_reparse_ancestor_or_target(dst) {
        return Err(ModsError::Unsafe(format!("reparse point in dst: {}", dst.display())));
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
                return Err(ModsError::Unsafe(format!("symlink in dir: {}", p.display())));
            }
            let target = cur_dst.join(e.file_name());
            if meta.is_dir() {
                std::fs::create_dir_all(&target)?;
                stack.push((p, target, depth + 1));
            } else {
                std::fs::copy(&p, &target)?;
            }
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


#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::plan::GameLayout2;

    fn game_layout(base: &Path) -> GameLayout2 {
        let root = base.join("game");
        GameLayout2 {
            root: root.clone(),
            bin_dir: root.join("SilverPalace").join("Binaries").join("Win64"),
        }
    }

    #[test]
    fn library_scan_and_compare_deployed_detect_deployed_match_and_mismatch() {
        let base = crate::testutil::unique_dir("lib_scan");
        let game = game_layout(&base);
        let lib = game.library();
        std::fs::create_dir_all(lib.join("ModA")).unwrap();
        std::fs::write(lib.join("ModA").join("A_P.pak"), b"same").unwrap();
        std::fs::create_dir_all(lib.join("ModB")).unwrap();
        std::fs::write(lib.join("ModB").join("B_P.pak"), b"v1").unwrap();
        std::fs::create_dir_all(lib.join("ModC")).unwrap();
        std::fs::write(lib.join("ModC").join("C_P.pak"), b"x").unwrap();

        let aurora = game.aurora_mods();
        std::fs::create_dir_all(aurora.join("ModA")).unwrap();
        std::fs::write(aurora.join("ModA").join("A_P.pak"), b"same").unwrap();
        std::fs::create_dir_all(aurora.join("ModB")).unwrap();
        std::fs::write(aurora.join("ModB").join("B_P.pak"), b"v2").unwrap();

        let entries = library_scan(&game);
        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["ModA", "ModB", "ModC"]);

        let ma = entries.iter().find(|e| e.name == "ModA").unwrap();
        assert!(ma.deployed, "ModA deployed");
        assert!(ma.deployed_matches, "ModA matches deployed");
        assert_eq!(ma.pak_stems, vec!["A_P".to_string()]);
        assert_eq!(ma.size, 4);

        let mb = entries.iter().find(|e| e.name == "ModB").unwrap();
        assert!(mb.deployed, "ModB deployed");
        assert!(!mb.deployed_matches, "ModB mismatched");

        let mc = entries.iter().find(|e| e.name == "ModC").unwrap();
        assert!(!mc.deployed, "ModC not deployed");
        assert!(!mc.deployed_matches, "ModC not matching");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn adopt_copies_unmanaged_aurora_mods_skips_underscore_and_existing() {
        let base = crate::testutil::unique_dir("lib_adopt");
        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        let game = game_layout(&base);

        let aurora = game.aurora_mods();
        std::fs::create_dir_all(aurora.join("_SPF")).unwrap();
        std::fs::write(aurora.join("_SPF").join("x.txt"), b"x").unwrap();
        std::fs::create_dir_all(aurora.join("Existing")).unwrap();
        std::fs::write(aurora.join("Existing").join("e.pak"), b"e").unwrap();
        std::fs::create_dir_all(aurora.join("NewMod")).unwrap();
        std::fs::write(aurora.join("NewMod").join("n.pak"), b"n").unwrap();

        let lib = game.library();
        std::fs::create_dir_all(lib.join("Existing")).unwrap();
        std::fs::write(lib.join("Existing").join("e.pak"), b"e").unwrap();

        let res = adopt(&game, &ud);
        let arr = res["adopted"].as_array().expect("adopted array");
        assert_eq!(arr.len(), 1, "exactly one adopted: {:?}", arr);
        assert_eq!(arr[0]["name"], json!("NewMod"));

        assert!(lib.join("NewMod").join("n.pak").is_file(), "NewMod copied into library");
        assert!(!lib.join("_SPF").exists(), "underscore dirs never adopted");

        let key = crate::mods::plan::mod_key_for("NewMod");
        let r = crate::mods::apply::Receipt::load(&ud, &key).expect("receipt written");
        assert_eq!(r.txid, "adopted");
        assert!(r.enabled, "adopted receipt enabled");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn refresh_receipts_enabled_updates_receipt_flag_and_base_stem_strips_priority() {
        let ud = crate::testutil::unique_dir("lib_refresh");
        std::fs::create_dir_all(&ud).unwrap();
        let key = crate::mods::plan::mod_key_for("ModX");
        let r = crate::mods::apply::Receipt {
            mod_key: key.clone(),
            name: "ModX".into(),
            txid: "t1".into(),
            files: vec![],
            installed_at: 1,
            source: json!({}),
            enabled: true,
        };
        r.save(&ud).unwrap();

        let mk_entry = |deployed: bool| LibraryEntry {
            name: "ModX".into(),
            dir: PathBuf::from("x"),
            files: vec![],
            pak_stems: vec![],
            deployed,
            deployed_matches: false,
            size: 0,
        };

        let entry = mk_entry(false);
        refresh_receipts_enabled(&ud, std::slice::from_ref(&entry));
        assert!(!crate::mods::apply::Receipt::load(&ud, &key).unwrap().enabled, "receipt disabled");

        let entry = mk_entry(true);
        refresh_receipts_enabled(&ud, std::slice::from_ref(&entry));
        assert!(crate::mods::apply::Receipt::load(&ud, &key).unwrap().enabled, "receipt enabled");

        assert_eq!(base_stem("Hero_10_P"), "Hero");
        assert_eq!(base_stem("Hero"), "Hero");

        let _ = std::fs::remove_dir_all(&ud);
    }
    #[test]
    fn copy_dir_rejects_windows_junction() {
        let dir = crate::testutil::unique_dir("lib-copy-junc");
        let outside = dir.join("outside");
        let src = dir.join("src");
        let dst = dir.join("dst");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(outside.join("secret.pak"), b"secret").unwrap();
        std::fs::write(src.join("ok.pak"), b"ok").unwrap();
        let junc = src.join("junc");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert!(matches!(copy_dir(&src, &dst), Err(ModsError::Unsafe(_))), "junction must be rejected");
        assert!(!dst.join("junc").join("secret.pak").exists());
        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&dir);
    }


    #[test]
    fn collect_files_skips_junction_cycles_and_external_targets() {
        let dir = crate::testutil::unique_dir("lib-collect-junc");
        let root = dir.join("root");
        let outside = dir.join("outside");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("a.pak"), b"a").unwrap();
        std::fs::write(root.join("sub").join("b.utoc"), b"b").unwrap();
        std::fs::write(outside.join("secret.pak"), b"s").unwrap();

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
            let mut out = vec![];
            collect_files_pub(&root, &mut out);
            let mut names: Vec<String> = out
                .iter()
                .map(|p| p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default())
                .collect();
            names.sort();
            assert_eq!(names, vec!["a.pak".to_string(), "b.utoc".to_string()], "no cycle, no external escape: {:?}", names);
            let _ = std::fs::remove_dir(&loop_junc);
            let _ = std::fs::remove_dir(&ext_junc);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    struct NotRunning;
    impl crate::mods::GameRunning for NotRunning {
        fn running(&self) -> bool {
            false
        }
    }

    #[test]
    fn merged_multi_stem_roundtrip_deploys_all_and_preserves_single_stem() {
        let base = crate::testutil::unique_dir("lib_merged_roundtrip");
        let game = game_layout(&base);
        let lib = game.library();
        let merged_dir = lib.join("Merged");
        let solo_dir = lib.join("Solo");
        std::fs::create_dir_all(&merged_dir).unwrap();
        std::fs::create_dir_all(&solo_dir).unwrap();
        for stem in ["alpha", "beta"] {
            for ext in ["pak", "ucas", "utoc"] {
                std::fs::write(merged_dir.join(format!("{}.{}", stem, ext)), format!("{}-{}", stem, ext)).unwrap();
            }
        }
        for ext in ["pak", "ucas", "utoc"] {
            std::fs::write(solo_dir.join(format!("gamma.{}", ext)), format!("gamma-{}", ext)).unwrap();
        }

        let entries = library_scan(&game);
        let merged = entries.iter().find(|e| e.name == "Merged").unwrap();
        let mut stems = merged.pak_stems.clone();
        stems.sort();
        assert_eq!(stems, vec!["alpha".to_string(), "beta".to_string()]);
        assert_eq!(merged.files.len(), 6);

        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        let running = NotRunning;
        let clock = crate::mods::SystemClock;
        let run = tx_run_for(&ud, &game, &running, &clock);
        enable_tx(merged, &game, &run).unwrap();
        let solo = entries.iter().find(|e| e.name == "Solo").unwrap();
        enable_tx(solo, &game, &run).unwrap();

        let dep_merged = game.aurora_mods().join("Merged");
        for stem in ["alpha", "beta"] {
            for ext in ["pak", "ucas", "utoc"] {
                assert!(dep_merged.join(format!("{}.{}", stem, ext)).is_file());
            }
        }
        let scanned = library_scan(&game);
        assert!(scanned.iter().find(|e| e.name == "Merged").unwrap().deployed_matches);
        assert!(scanned.iter().find(|e| e.name == "Solo").unwrap().deployed_matches);

        let merged_now = scanned.iter().find(|e| e.name == "Merged").unwrap();
        disable_tx(merged_now, &game, &run, false).unwrap();
        assert!(!dep_merged.exists());
        for ext in ["pak", "ucas", "utoc"] {
            assert!(game.aurora_mods().join("Solo").join(format!("gamma.{}", ext)).is_file());
            assert!(merged_dir.join(format!("alpha.{}", ext)).is_file());
        }
        let after = library_scan(&game);
        assert!(after.iter().find(|e| e.name == "Solo").unwrap().deployed_matches);
        assert!(!after.iter().find(|e| e.name == "Merged").unwrap().deployed);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rename_mod_tx_rejects_traversal_and_reserved_names() {
        let base = crate::testutil::unique_dir("lib_rename");
        let game = game_layout(&base);
        let lib = game.library();
        std::fs::create_dir_all(lib.join("ModA")).unwrap();
        std::fs::write(lib.join("ModA").join("A_P.pak"), b"x").unwrap();
        let entry = LibraryEntry {
            name: "ModA".into(),
            dir: lib.join("ModA"),
            files: vec![],
            pak_stems: vec![],
            deployed: false,
            deployed_matches: false,
            size: 0,
        };
        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        let nr = NotRunning;
        let clock = crate::mods::SystemClock;
        let trash = crate::mods::tx::RealTrashBin;
        let fault = crate::mods::tx::NoTxFault;
        let run = TxRun {
            user_data: &ud,
            backup_volume_root: &base,
            game_running: &nr,
            clock: &clock,
            trash: &trash,
            fault: &fault,
        };
        for bad in ["..", ".", "CON", "nul", "COM1", "foo.", "foo ", "a/b", "a\\b"] {
            let r = rename_mod_tx(&entry, &game, &run, bad);
            assert!(matches!(r, Err(ModsError::Invalid(_))), "bad rename {:?} -> Invalid, got: {:?}", bad, r);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn adopt_and_library_scan_skip_windows_junction_dirs() {
        let base = crate::testutil::unique_dir("lib_junc_skip");
        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        let game = game_layout(&base);
        let aurora = game.aurora_mods();
        let lib = game.library();
        let outside = base.join("outside");
        std::fs::create_dir_all(&aurora).unwrap();
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.pak"), b"secret").unwrap();

        let aj = aurora.join("JuncMod");
        let lj = lib.join("JuncLib");
        let st1 = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&aj).arg(&outside).output().unwrap();
        let st2 = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&lj).arg(&outside).output().unwrap();
        if !aj.exists() || !lj.exists() {
            eprintln!("mklink failed, skipping: {} / {}", String::from_utf8_lossy(&st1.stderr), String::from_utf8_lossy(&st2.stderr));
            let _ = std::fs::remove_dir_all(&base);
            return;
        }

        // adopt must not treat the junctioned aurora dir as an adoptable mod
        let res = adopt(&game, &ud);
        let arr = res["adopted"].as_array().cloned().unwrap_or_default();
        assert!(!arr.iter().any(|v| v["name"] == json!("JuncMod")), "junction never adopted: {:?}", arr);

        // library_scan must not surface the junctioned library dir
        let entries = library_scan(&game);
        assert!(!entries.iter().any(|e| e.name == "JuncLib"), "junction never scanned: {:?}", entries.iter().map(|e| &e.name).collect::<Vec<_>>());

        let _ = std::fs::remove_dir(&aj);
        let _ = std::fs::remove_dir(&lj);
        let _ = std::fs::remove_dir_all(&base);
    }
}
