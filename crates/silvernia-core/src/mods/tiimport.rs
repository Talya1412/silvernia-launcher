//! tI import actions: `archive`, `folder`, `files` — translated from Electron 1.7.6.11
//! (Yg walker, bg grouping, oS naming, aS validation, Dt library placement).
//! The extraction proper reuses mods::archive (itself a port of the same archiver
//! semantics); the naming/dedup/conflict rules are exact translations.

use super::ti::*;
use super::tiops::{valid_folder_name, TiEnv};
use super::tx::{run_tx, FsOp};
use super::{ModsError, ModsResult};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn pak_ext(name: &str) -> Option<String> {
    // ir(): extension of the name with any .disabled suffix stripped, if a pak-set ext
    let stripped = name.strip_suffix(".disabled").unwrap_or(name);
    let lower = stripped.to_lowercase();
    let stripped2 = if lower.ends_with(".disabled") {
        &stripped[..stripped.len() - 9]
    } else {
        stripped
    };
    let ext = stripped2.rsplit('.').next().unwrap_or("").to_lowercase();
    if ["pak", "ucas", "utoc"].contains(&ext.as_str()) && stripped2.contains('.') {
        Some(format!(".{}", ext))
    } else {
        None
    }
}

/// One pak set: files keyed by extension, all sharing stem+dir (Electron `vi` shape).
pub struct PakSet {
    pub stem: String,
    pub dir: PathBuf,
    pub files: BTreeMap<String, PathBuf>,
}

impl PakSet {
    /// no(): missing companion exts — non-empty only for partial ioStore sets.
    pub fn missing(&self) -> Vec<&'static str> {
        let has_ucas = self.files.contains_key(".ucas");
        let has_utoc = self.files.contains_key(".utoc");
        if has_ucas && has_utoc {
            return vec![];
        }
        if !has_ucas && !has_utoc {
            return vec![]; // pure pak — complete
        }
        let mut out = vec![];
        if !has_ucas {
            out.push(".ucas");
        }
        if !has_utoc {
            out.push(".utoc");
        }
        out
    }
}

fn collect_sets_in_dir(dir: &Path, out: &mut Vec<PakSet>) -> ModsResult<()> {
    // group pak/ucas/utoc files in this dir by lowercase stem
    let mut groups: BTreeMap<String, (String, BTreeMap<String, PathBuf>)> = BTreeMap::new();
    let rd = std::fs::read_dir(dir)?;
    for ent in rd.flatten() {
        let ft = ent.file_type().map_err(|e| ModsError::Io(e.to_string()))?;
        if ft.is_symlink() || super::is_reparse_point(&ent.path()) {
            return Err(ModsError::Invalid(format!(
                "Mod có chứa liên kết tượng trưng (symlink): {}",
                ent.path().display()
            )));
        }
        if !ft.is_file() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().to_string();
        if let Some(ext) = pak_ext(&name) {
            let stem_part = {
                let stripped = name.strip_suffix(".disabled").unwrap_or(&name);
                let lower = stripped.to_lowercase();
                let s2 = if lower.ends_with(".disabled") {
                    &stripped[..stripped.len() - 9]
                } else {
                    stripped
                };
                s2[..s2.len() - ext.len()].to_string()
            };
            let key = stem_part.to_lowercase();
            let g = groups.entry(key).or_insert_with(|| (stem_part.clone(), BTreeMap::new()));
            g.1.insert(ext, ent.path());
        }
    }
    for (_, (stem, files)) in groups {
        out.push(PakSet { stem, dir: dir.to_path_buf(), files });
    }
    Ok(())
}

fn walk_sets(dir: &Path, out: &mut Vec<PakSet>) -> ModsResult<()> {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    if super::has_reparse_ancestor_or_target(dir) {
        return Err(ModsError::Invalid(format!(
            "Mod có chứa liên kết tượng trưng (symlink): {}",
            dir.display()
        )));
    }
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((cur, depth)) = stack.pop() {
        collect_sets_in_dir(&cur, out)?;
        let rd = std::fs::read_dir(&cur)?;
        for ent in rd.flatten() {
            visited = visited.saturating_add(1);
            if visited > MAX_ENTRIES {
                break;
            }
            let ft = ent.file_type().map_err(|e| ModsError::Io(e.to_string()))?;
            if ft.is_symlink() || super::is_reparse_point(&ent.path()) {
                return Err(ModsError::Invalid(format!(
                    "Mod có chứa liên kết tượng trưng (symlink): {}",
                    ent.path().display()
                )));
            }
            if ft.is_dir() && depth < MAX_DEPTH {
                stack.push((ent.path(), depth + 1));
            }
        }
    }
    Ok(())
}

/// Yg: gather pak sets from source. Archives extract to a temp dir first;
/// the temp dir is returned alongside so the caller can clean up.
pub fn gather_sets(source: &Path) -> ModsResult<(Vec<PakSet>, Option<PathBuf>)> {
    if source.is_dir() {
        let mut out = vec![];
        walk_sets(source, &mut out)?;
        return Ok((out, None));
    }
    let ext = source
        .extension()
        .map(|x| x.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ["pak", "ucas", "utoc"].contains(&ext.as_str()) {
        // raw pak-set file(s): group in place
        let mut out = vec![];
        if let Some(parent) = source.parent() {
            collect_sets_in_dir(parent, &mut out)?;
        }
        return Ok((out, None));
    }
    if !source.is_file() {
        return Err(ModsError::Invalid("Nguồn mod không hợp lệ.".into()));
    }
    // archive: extract fully to temp, then walk
    let tmp = std::env::temp_dir().join(format!("sp-import-{}-{}", std::process::id(), nanos()));
    std::fs::create_dir_all(&tmp)?;
    let listing = super::archive::list_archive(source)?;
    for e in &listing.entries {
        if e.dir {
            continue;
        }
        let clean = match super::sanitize_rel(&e.rel) {
            Ok(p) => p,
            Err(_) => {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(ModsError::Unsafe(format!("archive entry escapes: {}", e.rel)));
            }
        };
        let dest = tmp.join(&clean);
        if let Some(p) = dest.parent() {
            if let Err(err) = std::fs::create_dir_all(p) {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(err.into());
            }
        }
        let canon_tmp = tmp.canonicalize().unwrap_or_else(|_| tmp.clone());
        let canon_dest_parent = dest
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .unwrap_or_else(|| dest.parent().map(|p| p.to_path_buf()).unwrap_or_default());
        if !canon_dest_parent.starts_with(&canon_tmp) {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(ModsError::Unsafe(format!("archive entry escapes: {}", e.rel)));
        }
        if let Err(e2) = super::archive::extract_one(source, &e.rel, &dest) {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(e2);
        }
    }
    let mut out = vec![];
    walk_sets(&tmp, &mut out)?;
    Ok((out, Some(tmp)))
}

fn nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

/// sS: single-root-folder name of an extracted archive/folder, sanitized.
pub fn single_root_name(root: &Path) -> Option<String> {
    let rd = std::fs::read_dir(root).ok()?;
    let ents: Vec<_> = rd.flatten().collect();
    if ents.len() != 1 {
        return None;
    }
    let ent = &ents[0];
    if !ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
        return None;
    }
    let raw = ent.file_name().to_string_lossy().to_string();
    let mut s = String::new();
    for c in raw.chars() {
        if "[\\/:*?\"<>|]".contains(c) {
            s.push('_');
        } else {
            s.push(c);
        }
    }
    // strip trailing dots/spaces, trim, cap 80
    let s = s.trim().trim_end_matches(['.', ' ']).trim().to_string();
    let s: String = s.chars().take(80).collect();
    if s.is_empty() || s.starts_with('.') {
        None
    } else {
        Some(s)
    }
}

/// oS: per-set names for a multi-set import.
pub fn set_names(base: &str, sets: &[&PakSet]) -> Vec<String> {
    if sets.len() == 1 {
        return vec![base.to_string()];
    }
    let uniq = |v: &[String]| {
        let mut seen = std::collections::HashSet::new();
        v.iter().all(|s| seen.insert(s.to_lowercase()))
    };
    let mut names: Vec<String> = sets.iter().map(|s| s.stem.clone()).collect();
    if !uniq(&names) {
        names = sets
            .iter()
            .map(|s| s.dir.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default())
            .collect();
    }
    if !uniq(&names) {
        names = (1..=sets.len()).map(|i| i.to_string()).collect();
    }
    names.iter().map(|n| format!("{} - {}", base, n)).collect()
}

/// aS: validation — Err(needs-confirm) with the zh/vi listing unless accept.
pub fn validate_sets(all: &[PakSet], sets: &[&PakSet], names: &[String], accept: bool) -> ModsResult<()> {
    if accept {
        return Ok(());
    }
    let incomplete: Vec<&&PakSet> = sets.iter().filter(|s| !s.missing().is_empty()).collect();
    let orphans: Vec<&PakSet> = all.iter().filter(|s| !s.files.contains_key(".pak")).collect();
    if sets.len() == 1 && incomplete.is_empty() && orphans.is_empty() {
        return Ok(());
    }
    let fmt = |v: &[String], zh: bool| {
        let mut out = v.iter().take(12).cloned().collect::<Vec<_>>().join("\n");
        if v.len() > 12 {
            out.push_str(&if zh {
                format!("\n…（共 {} 个）", v.len())
            } else {
                format!("\n… ({} in all)", v.len())
            });
        }
        out
    };
    let mut zh: Vec<String> = vec![];
    let mut en: Vec<String> = vec![];
    if sets.len() > 1 {
        let list: Vec<String> = names.iter().map(|n| format!("· {}", n)).collect();
        zh.push(format!("这里有 {} 套 Mod，会分别装成 {} 个 Mod：\n{}", sets.len(), sets.len(), fmt(&list, true)));
        en.push(format!("This holds {} Mods; each is installed as its own Mod:\n{}", sets.len(), fmt(&list, false)));
    }
    for s in &incomplete {
        let miss = s.missing();
        zh.push(format!("「{}」缺少 {}，游戏可能不会加载它。", s.stem, miss.join("、")));
        en.push(format!("\"{}\" has no {}; the game may not load it.", s.stem, miss.join(" or ")));
    }
    if !orphans.is_empty() {
        let list: Vec<String> = orphans.iter().map(|s| format!("· {}", s.stem)).collect();
        zh.push(format!("这些文件没有同名的 .pak，会被跳过：\n{}", fmt(&list, true)));
        en.push(format!("These have no .pak of the same name and are skipped:\n{}", fmt(&list, false)));
    }
    zh.push("要安装吗？".into());
    en.push("Install?".into());
    Err(ModsError::NeedsConfirm {
        zh: zh.join("\n\n"),
        en: en.join("\n\n"),
    })
}

impl<'a> TiEnv<'a> {
    /// The archive/folder/files import. Returns the list of installed mod names.
    pub fn import(
        &self,
        sources: &[PathBuf],
        base_name: &str,
        folder: &str,
        on_exists: Option<&str>,
        accept: bool,
    ) -> ModsResult<Vec<String>> {
        if base_name.is_empty()
            || base_name.contains('\\')
            || base_name.contains('/')
            || base_name.starts_with(".sp-")
        {
            return Err(ModsError::Invalid("Tên mod không hợp lệ.".into()));
        }
        if !valid_folder_name(folder) {
            return Err(ModsError::Invalid("Tên thư mục nhóm không hợp lệ.".into()));
        }
        // gather: multiple sources = the `files` action; single source = archive/folder
        let mut all_sets: Vec<PakSet> = vec![];
        let mut tmps: Vec<PathBuf> = vec![];
        let cleanup = |tmps: &[PathBuf]| {
            for t in tmps {
                let _ = std::fs::remove_dir_all(t);
            }
        };
        for src in sources {
            if !src.exists() {
                return Err(ModsError::Invalid(format!("Không tìm thấy tệp: {}", src.display())));
            }
            match gather_sets(src) {
                Ok((sets, tmp)) => {
                    all_sets.extend(sets);
                    if let Some(t) = tmp {
                        tmps.push(t);
                    }
                }
                Err(e) => {
                    cleanup(&tmps);
                    return Err(e);
                }
            }
        }
        // sibling files passed as separate sources gather the SAME set once per
        // source (grouping scans the shared parent dir) — dedup by dir+stem or one
        // pak-set becomes several "name - N" mods.
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        all_sets.retain(|set| {
            let key = format!("{}|{}", set.dir.to_string_lossy().to_lowercase(), set.stem.to_lowercase());
            seen.insert(key)
        });
        let result = self.import_sets(all_sets, base_name, folder, on_exists, accept);
        cleanup(&tmps);
        result
    }

    fn import_sets(
        &self,
        all_sets: Vec<PakSet>,
        base_name: &str,
        folder: &str,
        on_exists: Option<&str>,
        accept: bool,
    ) -> ModsResult<Vec<String>> {
        // bg: only sets with .pak participate
        let pak_sets: Vec<&PakSet> = all_sets.iter().filter(|s| s.files.contains_key(".pak")).collect();
        if pak_sets.is_empty() {
            return Err(ModsError::Invalid(if all_sets.is_empty() {
                "Không tìm thấy tệp mod (.pak cùng .ucas / .utoc tương ứng).".into()
            } else {
                "Tìm thấy .ucas / .utoc nhưng thiếu tệp .pak trùng tên — game cần tệp .pak để nạp mod nên chưa cài.".into()
            }));
        }
        let names = set_names(base_name, &pak_sets);
        validate_sets(&all_sets, &pak_sets, &names, accept)?;

        // existing-name universe: library items + unmanaged + deployed dirs
        let existing_lower: std::collections::HashSet<String> = {
            let mut s = std::collections::HashSet::new();
            if let Ok(rd) = std::fs::read_dir(&self.library) {
                for ent in rd.flatten() {
                    if ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        s.insert(ent.file_name().to_string_lossy().to_lowercase());
                        // one level down for group folders
                        if let Ok(rd2) = std::fs::read_dir(ent.path()) {
                            for e2 in rd2.flatten() {
                                if e2.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                    s.insert(e2.file_name().to_string_lossy().to_lowercase());
                                }
                            }
                        }
                    }
                }
            }
            s
        };
        let name_taken = |n: &str| -> bool {
            if existing_lower.contains(&n.to_lowercase()) {
                return true;
            }
            let lib_hit = inside(&self.library, folder, n).ok().as_deref().map(lexists).unwrap_or(false);
            let dep_hit = inside(&self.deployed_root(), folder, n).ok().as_deref().map(lexists).unwrap_or(false);
            lib_hit || dep_hit
        };
        let dedup = |base: &str| -> String {
            let mut i = 2;
            loop {
                let cand = format!("{} ({})", base, i);
                if !name_taken(&cand) {
                    return cand;
                }
                i += 1;
            }
        };

        let group_dir = if folder.is_empty() {
            self.library.clone()
        } else {
            inside(&self.library, "", folder)?
        };
        let mut installed: Vec<String> = vec![];
        let multi = pak_sets.len() > 1;
        for (idx, set) in pak_sets.iter().enumerate() {
            let target = if multi {
                let n = &names[idx];
                if name_taken(n) {
                    dedup(n)
                } else {
                    n.clone()
                }
            } else if !name_taken(base_name) {
                base_name.to_string()
            } else if on_exists == Some("rename") {
                dedup(base_name)
            } else if on_exists == Some("replace") {
                // managed-mod replace: stage new copy, delete old, move into place
                base_name.to_string()
            } else {
                return Err(ModsError::Conflict {
                    zh: format!("已经有同名的 Mod「{}」。", base_name),
                    en: format!("Đã tồn tại Mod cùng tên \"{}\".", base_name),
                    name: base_name.to_string(),
                });
            };
            self.place_set(set, &target, &group_dir, on_exists == Some("replace") && !multi)?;
            installed.push(target);
        }
        Ok(installed)
    }

    /// Dt: copy the set into `<group_dir>/<name>` atomically-ish through run_tx.
    fn place_set(&self, set: &PakSet, name: &str, group_dir: &Path, replace: bool) -> ModsResult<()> {
        std::fs::create_dir_all(group_dir)?;
        let final_dir = inside(group_dir, "", name)?;
        if replace && lexists(&final_dir) {
            // .sp-replace swap: copy new into temp sibling, move old aside, move temp
            // into place, then recycle the old copy — all inside one transaction.
            let uniq = nanos() % 1_000_000_000;
            let tmp = group_dir.join(format!(".sp-replace-{}-{}", std::process::id(), uniq));
            let old = group_dir.join(format!(".sp-old-{}-{}", std::process::id(), uniq));
            let mut ops = vec![];
            for f in set.files.values() {
                let raw = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let fname = raw.strip_suffix(".disabled").unwrap_or(&raw).to_string();
                let sha = sha256_file(f).ok_or_else(|| ModsError::Io("hash failed".into()))?;
                ops.push(FsOp::CopyVerified { from: f.clone(), to: tmp.join(&fname), sha256: sha });
            }
            ops.push(FsOp::Move { from: final_dir.clone(), to: old.clone() });
            ops.push(FsOp::Move { from: tmp.clone(), to: final_dir.clone() });
            ops.push(FsOp::Trash { path: old });
            run_tx(&self.run, &ops, serde_json::json!({"import-replace": name}), serde_json::json!({"kind": "import", "name": name}))?;
            return Ok(());
        }
        let mut ops = vec![];
        let staging = group_dir.join(format!(".sp-import-{}-{}", std::process::id(), nanos() % 1_000_000));
        for f in set.files.values() {
            let raw = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            let fname = raw.strip_suffix(".disabled").unwrap_or(&raw).to_string();
            let sha = sha256_file(f).ok_or_else(|| ModsError::Io("hash failed".into()))?;
            ops.push(FsOp::CopyVerified { from: f.clone(), to: staging.join(&fname), sha256: sha });
        }
        ops.push(FsOp::Move { from: staging, to: final_dir });
        run_tx(&self.run, &ops, serde_json::json!({"import": name}), serde_json::json!({"kind": "import", "name": name}))?;
        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pak_ext_and_pak_set_missing_detect_partial_iostore() {
        assert_eq!(pak_ext("a.pak"), Some(".pak".to_string()));
        assert_eq!(pak_ext("a.PAK"), Some(".pak".to_string()));
        assert_eq!(pak_ext("a.pak.disabled"), Some(".pak".to_string()));
        assert_eq!(pak_ext("a.pak.DISABLED"), Some(".pak".to_string()));
        assert_eq!(pak_ext("a.ucas"), Some(".ucas".to_string()));
        assert_eq!(pak_ext("a.utoc"), Some(".utoc".to_string()));
        assert_eq!(pak_ext("a.ucas.disabled"), Some(".ucas".to_string()));
        assert_eq!(pak_ext("a.txt"), None);
        assert_eq!(pak_ext("pak"), None);

        let set = |exts: &[&str]| {
            let mut files = BTreeMap::new();
            for e in exts {
                files.insert(e.to_string(), PathBuf::from(format!("m{}", e)));
            }
            PakSet { stem: "m".into(), dir: PathBuf::from("d"), files }
        };
        assert!(set(&[".pak"]).missing().is_empty(), "pure pak complete");
        assert!(set(&[".pak", ".ucas", ".utoc"]).missing().is_empty(), "full iostore complete");
        assert_eq!(set(&[".pak", ".ucas"]).missing(), vec![".utoc"]);
        assert_eq!(set(&[".pak", ".utoc"]).missing(), vec![".ucas"]);
    }

    #[test]
    fn gather_sets_walks_folder_and_groups_by_lowercase_stem() {
        let dir = crate::testutil::unique_dir("tiimport_gather");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        // one ioStore set spread across three differently-cased file names
        std::fs::write(dir.join("RootMod.pak"), b"p").unwrap();
        std::fs::write(dir.join("rootmod.ucas"), b"c").unwrap();
        std::fs::write(dir.join("ROOTMOD.utoc"), b"t").unwrap();
        // a pure pak in a subdir + a non-pak file
        std::fs::write(dir.join("sub").join("Pure.pak"), b"p").unwrap();
        std::fs::write(dir.join("sub").join("readme.txt"), b"hi").unwrap();

        let (sets, tmp) = gather_sets(&dir).unwrap();
        assert!(tmp.is_none(), "folder source extracts no temp dir");
        assert_eq!(sets.len(), 2, "two stems grouped");
        let sizes: Vec<usize> = {
            let mut v: Vec<usize> = sets.iter().map(|s| s.files.len()).collect();
            v.sort();
            v
        };
        assert_eq!(sizes, vec![1, 3], "one full set of 3, one pure pak of 1");

        // missing source path -> Invalid
        let missing = gather_sets(&dir.join("missing_path"));
        assert!(matches!(missing, Err(ModsError::Invalid(_))), "missing path invalid");

        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn gather_sets_rejects_windows_junction() {
        let dir = crate::testutil::unique_dir("tiimport-junc");
        let outside = dir.join("outside");
        let folder = dir.join("folder");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(outside.join("ext.pak"), b"ext").unwrap();
        std::fs::write(folder.join("real.pak"), b"real").unwrap();
        let junc = folder.join("junc");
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
        assert!(matches!(gather_sets(&folder), Err(ModsError::Invalid(_))), "junction must be rejected");
        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gather_sets_rejects_zip_traversal_without_creating_outside_dir() {
        let dir = crate::testutil::unique_dir("tiimport-zip-slip");
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("evil.zip");
        let probe = format!("sp-tiimport-escape-probe-{}", std::process::id());
        let probe_path = std::env::temp_dir().join(&probe);
        let _ = std::fs::remove_dir_all(&probe_path);
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default();
            zw.start_file(format!("../{}/evil.pak", probe), opt).unwrap();
            std::io::Write::write_all(&mut zw, b"evil").unwrap();
            zw.start_file("good.pak", opt).unwrap();
            std::io::Write::write_all(&mut zw, b"good").unwrap();
            zw.finish().unwrap();
        }
        let res = gather_sets(&zp);
        assert!(matches!(res, Err(ModsError::Unsafe(_))), "traversal entry must be rejected: {:?}", res.is_ok());
        assert!(!probe_path.exists(), "no directory created outside temp before rejection");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&probe_path);
    }


    struct NotRunning;
    impl crate::mods::GameRunning for NotRunning {
        fn running(&self) -> bool {
            false
        }
    }

    #[test]
    fn import_sets_rejects_folder_traversal() {
        let base = crate::testutil::unique_dir("tiimport-folder-trav");
        let game = base.join("game");
        let lib = base.join("lib");
        let ud = base.join("ud");
        let src = base.join("src");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&ud).unwrap();
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("m.pak"), b"pak").unwrap();

        let nr = NotRunning;
        let run = crate::mods::tx::TxRun {
            user_data: &ud,
            backup_volume_root: &base,
            game_running: &nr,
            clock: &crate::mods::SystemClock,
            trash: &crate::mods::tx::RealTrashBin,
            fault: &crate::mods::tx::NoTxFault,
        };
        let env = TiEnv::new(&game, lib.clone(), run).unwrap();
        let (sets, tmp) = gather_sets(&src).unwrap();
        assert!(tmp.is_none(), "folder source extracts no temp dir");
        let res = env.import_sets(sets, "ModA", "../escape", None, true);
        assert!(matches!(res, Err(ModsError::Invalid(_))), "folder traversal must be rejected: {:?}", res.is_ok());
        assert!(!base.join("escape").exists(), "no escape dir created outside library");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn walk_sets_respects_depth_cap_without_stack_overflow() {
        let dir = crate::testutil::unique_dir("tiimport-depth");
        // 36-level nested chain of 1-char dirs (~72 chars deep — no MAX_PATH issue)
        let mut cur = dir.clone();
        for _ in 0..36 {
            cur = cur.join("a");
        }
        std::fs::create_dir_all(&cur).unwrap();
        // top.pak at level 1 (inside depth cap), deep.pak at level 36 (beyond cap)
        let lvl1 = dir.join("a");
        std::fs::write(lvl1.join("top.pak"), b"t").unwrap();
        std::fs::write(cur.join("deep.pak"), b"d").unwrap();

        let (sets, _) = gather_sets(&dir).unwrap();
        assert!(sets.iter().any(|s| s.stem == "top"), "level-1 set found: {:?}", sets.iter().map(|s| &s.stem).collect::<Vec<_>>());
        assert!(!sets.iter().any(|s| s.stem == "deep"), "level-36 set beyond depth cap");

        let _ = std::fs::remove_dir_all(&dir);
    }

}
