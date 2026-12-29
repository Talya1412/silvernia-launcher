//! Opt-in Silver Palace pack importer. No archiver process, extraction tree,
//! renderer-supplied paths, automatic deployment or replacement of existing mods.
use super::engine::WriteEnv;
use crate::{
    host::PickOptions,
    mods::ti::TiGame,
    mods::tx::{run_tx, FsOp, TxRun},
    mods_scan,
    readers::Ctx,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const MANIFEST: &str = "modulus-pack.json";
const MAX_BYTES: u64 = 32 << 30;
type Result<T> = io::Result<T>;

fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Manifest {
    version: u8,
    game_id: String,
    name: String,
    mods: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    path: String,
    kind: String,
    #[serde(default, deserialize_with = "category")]
    category: String,
}

fn category<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<String, D::Error> {
    let name = String::deserialize(d)?;
    if name.trim().is_empty() {
        return Err(serde::de::Error::custom("empty category"));
    }
    Ok(name)
}

fn leaf(s: &str) -> Result<()> {
    let stem = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    check(
        !s.is_empty()
            && !s.ends_with([' ', '.'])
            && s.encode_utf16().count() <= 255
            && !s.contains(['/', '\\', '<', '>', ':', '"', '|', '?', '*'])
            && !s.chars().any(|c| {
                c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            })
            && !matches!(
                stem.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            && !stem
                .strip_prefix("COM")
                .or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|v| v.chars().count() == 1 && "0123456789¹²³".contains(v)),
    )
}

fn relative(s: &str) -> Result<String> {
    check(s.len() <= 2048 && s.split(['/', '\\']).count() <= 32)?;
    for part in s.split(['/', '\\']) {
        leaf(part)?;
    }
    Ok(s.replace('\\', "/"))
}

// Check every component, including junctions above the selection and library.
fn safe(p: &Path) -> Result<()> {
    check(
        p.is_absolute()
            && !p
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir)),
    )?;
    #[cfg(windows)]
    check(
        matches!(p.components().next(), Some(std::path::Component::Prefix(c))
        if matches!(c.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_))),
    )?;
    for a in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = match fs::symlink_metadata(a) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            r => r?,
        };
        #[cfg(windows)]
        check(std::os::windows::fs::MetadataExt::file_attributes(&m) & 0x400 == 0)?;
        check(!m.is_symlink() && (m.is_dir() || (a == p && m.is_file())))?;
    }
    Ok(())
}

struct Entry {
    path: String,
    index: usize,
    size: u64,
    hash: Vec<u8>,
}

struct Source {
    path: PathBuf,
    zip: Option<zip::ZipArchive<File>>,
    archive: Option<crate::mods::archive::Listing>,
    temp: Option<PathBuf>,
}

impl Source {
    fn open(path: &Path) -> Result<Self> {
        safe(path)?;
        let mut zip = None;
        let mut archive = None;
        if !path.is_dir() {
            check(path.extension().is_some_and(|e| {
                matches!(e.to_string_lossy().to_lowercase().as_str(), "zip" | "7z" | "rar")
            }))?;
            match crate::mods::archive::sniff_kind(path) {
                crate::mods::archive::ArchiveKind::Zip => {
                    zip = Some(zip::ZipArchive::new(File::open(path)?)?);
                }
                crate::mods::archive::ArchiveKind::SevenZ | crate::mods::archive::ArchiveKind::Rar => {
                    let listing = crate::mods::archive::list_archive(path)
                        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
                    check(!listing.encrypted)?;
                    archive = Some(listing);
                }
                _ => check(false)?,
            }
        }
        Ok(Self {
            path: path.into(),
            zip,
            archive,
            temp: None,
        })
    }

    fn files(&mut self) -> Result<Vec<Entry>> {
        let mut entries = vec![];
        let mut seen = HashSet::new();
        let mut total = 0;
        let mut add = |path: String, index: usize, size: u64, dir: bool| -> Result<()> {
            let path = relative(&path)?;
            check(
                seen.len() < 20000 && seen.insert(path.to_lowercase()) && size <= MAX_BYTES - total,
            )?;
            total += size;
            if !dir {
                entries.push(Entry {
                    path,
                    index,
                    size,
                    hash: vec![],
                });
            }
            Ok(())
        };
        if let Some(zip) = &mut self.zip {
            check(zip.len() <= 20000)?;
            for i in 0..zip.len() {
                let f = zip.by_index(i)?;
                let kind = f.unix_mode().unwrap_or(0) & 0o170000;
                check(
                    !f.encrypted() && !f.is_symlink() && matches!(kind, 0 | 0o040000 | 0o100000),
                )?;
                let name = f.name();
                check(!name.contains('\0'))?;
                add(
                    name.strip_suffix(['/', '\\']).unwrap_or(name).into(),
                    i,
                    f.size(),
                    f.is_dir(),
                )?;
            }
        } else if let Some(listing) = &self.archive {
            check(listing.entries.len() <= 20000)?;
            for (i, f) in listing.entries.iter().enumerate() {
                let name = f.rel.as_str();
                check(!name.contains('\0'))?;
                add(
                    name.strip_suffix(['/', '\\']).unwrap_or(name).into(),
                    i,
                    f.size,
                    f.dir,
                )?;
            }
        } else {
            let mut dirs = vec![self.path.clone()];
            while let Some(dir) = dirs.pop() {
                safe(&dir)?;
                for f in fs::read_dir(dir)? {
                    let p = f?.path();
                    safe(&p)?;
                    let m = fs::symlink_metadata(&p)?;
                    let rel = p
                        .strip_prefix(&self.path)
                        .unwrap()
                        .to_str()
                        .ok_or(io::ErrorKind::InvalidData)?;
                    add(
                        rel.into(),
                        0,
                        if m.is_file() { m.len() } else { 0 },
                        m.is_dir(),
                    )?;
                    if m.is_dir() {
                        dirs.push(p);
                    }
                }
            }
        }
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(entries)
    }

    fn temp_root(&mut self) -> Result<PathBuf> {
        if self.temp.is_none() {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "sln-pack-import-{}-{nanos}",
                std::process::id()
            ));
            fs::create_dir(&dir)?;
            safe(&dir)?;
            self.temp = Some(dir);
        }
        Ok(self.temp.as_ref().unwrap().clone())
    }

    fn read(&mut self, e: &Entry) -> Result<Box<dyn Read + '_>> {
        if self.archive.is_some() {
            let root = self.temp_root()?;
            let p = root.join(format!("entry-{}", e.index));
            crate::mods::archive::extract_one(&self.path, &e.path, &p)
                .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
            safe(&p)?;
            let f = File::open(&p)?;
            let m = f.metadata()?;
            check(m.is_file() && m.len() == e.size)?;
            Ok(Box::new(f))
        } else if let Some(zip) = &mut self.zip {
            let f = zip.by_index(e.index)?;
            check(relative(f.name())? == e.path && f.size() == e.size && f.is_file())?;
            Ok(Box::new(f))
        } else {
            let p = self.path.join(&e.path);
            safe(&p)?;
            let f = File::open(p)?;
            check(f.metadata()?.is_file() && f.metadata()?.len() == e.size)?;
            Ok(Box::new(f))
        }
    }

    fn stream(&mut self, e: &Entry, mut out: impl Write) -> Result<Vec<u8>> {
        let mut reader = self.read(e)?.take(e.size + 1);
        let mut hash = Sha256::new();
        let mut buf = vec![0; 128 * 1024];
        let mut n = 0;
        let mut prefix = Vec::new();
        loop {
            let k = reader.read(&mut buf)?;
            if k == 0 {
                break;
            }
            n += k as u64;
            check(n <= e.size)?;
            if prefix.len() < 4 {
                prefix.extend_from_slice(&buf[..k.min(4 - prefix.len())]);
                check(
                    !prefix.starts_with(b"MZ")
                        && !prefix.starts_with(b"\x7fELF")
                        && !prefix.starts_with(b"#!"),
                )?;
            }
            hash.update(&buf[..k]);
            out.write_all(&buf[..k])?;
        }
        check(n == e.size && n > 0)?;
        Ok(hash.finalize().to_vec())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(dir) = &self.temp {
            if safe(dir).is_ok() {
                let _ = fs::remove_dir_all(dir);
            }
        }
    }
}

#[cfg(test)]
mod archive_source_tests {
    use super::*;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn invalid_archives_and_duplicate_entries_fail_closed() -> Result<()> {
        let root = std::env::temp_dir().join(format!(
            "pack-invalid-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let _guard = Temp(root.clone());
        for ext in ["zip", "7z", "rar"] {
            let path = root.join(format!("bad.{ext}"));
            fs::write(&path, b"not an archive")?;
            assert!(Source::open(&path).is_err(), "{ext}");
        }
        let path = root.join("dup.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path)?);
        for name in ["a.pak", "A.pak"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())?;
            zip.write_all(b"data")?;
        }
        zip.finish()?;
        assert!(Source::open(&path)?.files().is_err());
        assert!(Source::open(&root.join("missing.zip")).is_err());
        Ok(())
    }
}

struct Set {
    name: String,
    stem: String,
    category: String,
    files: BTreeMap<String, Entry>,
}
struct Plan {
    source: PathBuf,
    library: PathBuf,
    root: PathBuf,
    title: String,
    sets: Vec<Set>,
}

fn review(path: &Path, root: PathBuf, library: PathBuf) -> Result<Plan> {
    let mut source = Source::open(path)?;
    let files = source.files()?;
    let manifests: Vec<_> = files
        .iter()
        .filter(|e| {
            e.path
                .rsplit('/')
                .next()
                .unwrap()
                .eq_ignore_ascii_case(MANIFEST)
        })
        .collect();
    let (title, items, prefix) = match manifests.as_slice() {
        [m] => {
            check(m.size <= 256 * 1024 && m.path.matches('/').count() <= 1)?;
            let mut raw = String::new();
            source.read(m)?.take(m.size + 1).read_to_string(&mut raw)?;
            check(raw.len() as u64 == m.size)?;
            let pack: Manifest = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
            let title = pack.name.trim();
            check(
                pack.version == 1
                    && pack.game_id == "silver-palace"
                    && !title.is_empty()
                    && !title.chars().any(char::is_control)
                    && title.encode_utf16().count() <= 100
                    && (1..=256).contains(&pack.mods.len()),
            )?;
            (
                title.to_string(),
                pack.mods,
                m.path[..m.path.len() - MANIFEST.len()].to_string(),
            )
        }
        [] => {
            let base = if source.zip.is_some() {
                path.file_stem()
            } else {
                path.file_name()
            };
            (
                base.and_then(|n| n.to_str())
                    .ok_or(io::ErrorKind::InvalidData)?
                    .into(),
                vec![],
                String::new(),
            )
        }
        _ => return Err(io::ErrorKind::InvalidData.into()),
    };
    let mut folders: Vec<(String, String, String)> = vec![];
    for item in items {
        check(item.kind == "pak" && item.path.encode_utf16().count() <= 220)?;
        let rel = relative(&item.path)?;
        let key = format!("{prefix}{rel}/").to_lowercase();
        check(
            !folders
                .iter()
                .any(|(p, _, _)| key.starts_with(p) || p.starts_with(&key)),
        )?;
        let category = item.category.trim();
        if !item.category.is_empty() {
            leaf(category)?;
            check(category.encode_utf16().count() <= 64 && mods_scan::valid_folder_name(category))?;
        }
        folders.push((key, rel.rsplit('/').next().unwrap().into(), category.into()));
    }
    if folders.is_empty() {
        folders.push((String::new(), title.clone(), String::new()));
    }
    let mut groups: Vec<BTreeMap<String, Set>> =
        (0..folders.len()).map(|_| BTreeMap::new()).collect();
    for mut file in files {
        let lower = file.path.to_lowercase();
        let (stem, ext) = lower.rsplit_once('.').ok_or(io::ErrorKind::InvalidData)?;
        if lower == format!("{prefix}{MANIFEST}").to_lowercase()
            || matches!(ext, "txt" | "md" | "png" | "jpg" | "jpeg" | "webp")
        {
            continue;
        }
        check(matches!(ext, "pak" | "ucas" | "utoc") && !stem.ends_with('/') && !stem.is_empty())?;
        let i = folders
            .iter()
            .position(|(p, _, _)| lower.starts_with(p))
            .ok_or(io::ErrorKind::InvalidData)?;
        let set = groups[i].entry(stem.to_string()).or_insert_with(|| Set {
            name: file
                .path
                .rsplit('/')
                .next()
                .unwrap()
                .rsplit_once('.')
                .unwrap()
                .0
                .into(),
            stem: file
                .path
                .rsplit('/')
                .next()
                .unwrap()
                .rsplit_once('.')
                .unwrap()
                .0
                .into(),
            category: folders[i].2.clone(),
            files: BTreeMap::new(),
        });
        file.hash = source.stream(&file, io::sink())?;
        check(set.files.insert(ext.into(), file).is_none())?;
    }
    let mut sets = vec![];
    for ((_, base, _), group) in folders.into_iter().zip(groups) {
        check(!group.is_empty() && sets.len() + group.len() <= 256)?;
        let multi = group.len() > 1;
        for (_, mut set) in group {
            check(set.files.contains_key("pak") && matches!(set.files.len(), 1 | 3))?;
            set.name = if multi {
                format!("{} - {}", base, set.name)
            } else {
                base.clone()
            };
            leaf(&set.name)?;
            check(mods_scan::valid_folder_name(&set.name))?;
            sets.push(set);
        }
    }
    let plan = Plan {
        source: path.into(),
        root,
        library,
        title,
        sets,
    };
    preflight(&plan, GroupMode::Split)?;
    Ok(plan)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupMode {
    Split,
    Merge,
}

impl GroupMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Merge => "merge",
        }
    }
}

fn group_mode(req: &Value) -> Result<GroupMode> {
    match req.get("groupMode") {
        None | Some(Value::Null) => Ok(GroupMode::Split),
        Some(Value::String(s)) if s == "split" => Ok(GroupMode::Split),
        // Physical multi-stem merge is implemented below but deliberately rejected
        // here: the legacy scan/toggle pipeline is single-stem-oriented, so a merged
        // library entry could not be displayed or managed. Split + group switch is
        // the supported multi-set flow until that pipeline grows multi-stem support.
        Some(Value::String(s)) if s == "merge" => Err(io::ErrorKind::Unsupported.into()),
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

struct Target<'a> {
    name: String,
    category: String,
    sets: Vec<&'a Set>,
}

fn validate_set(set: &Set) -> Result<()> {
    check(set.files.contains_key("pak"))?;
    match set.files.len() {
        1 => {}
        3 => check(set.files.contains_key("ucas") && set.files.contains_key("utoc"))?,
        _ => check(false)?,
    }
    leaf(&set.stem)?;
    for e in set.files.values() {
        let name = e.path.rsplit('/').next().unwrap();
        let stem = name
            .rsplit_once('.')
            .ok_or(io::ErrorKind::InvalidData)?
            .0;
        check(stem.eq_ignore_ascii_case(&set.stem))?;
    }
    Ok(())
}

fn merged_target(plan: &Plan) -> Result<(String, String)> {
    check(plan.sets.len() > 1)?;
    leaf(&plan.title)?;
    check(mods_scan::valid_folder_name(&plan.title))?;
    let first = plan.sets.first().ok_or(io::ErrorKind::InvalidData)?;
    let common = plan
        .sets
        .iter()
        .all(|s| s.category.eq_ignore_ascii_case(&first.category));
    Ok((
        plan.title.clone(),
        if common { first.category.clone() } else { String::new() },
    ))
}

fn plan_targets<'a>(plan: &'a Plan, mode: GroupMode) -> Result<Vec<Target<'a>>> {
    check(!plan.sets.is_empty())?;
    for set in &plan.sets {
        validate_set(set)?;
    }
    match mode {
        GroupMode::Split => Ok(plan
            .sets
            .iter()
            .map(|set| Target {
                name: set.name.clone(),
                category: set.category.clone(),
                sets: vec![set],
            })
            .collect()),
        GroupMode::Merge => {
            check(plan.sets.len() > 1)?;
            let mut stems = HashSet::new();
            for set in &plan.sets {
                check(stems.insert(set.stem.to_lowercase()))?;
            }
            let mut leaves = HashSet::new();
            for set in &plan.sets {
                for e in set.files.values() {
                    check(leaves.insert(e.path.rsplit('/').next().unwrap().to_lowercase()))?;
                }
            }
            let (name, category) = merged_target(plan)?;
            Ok(vec![Target {
                name,
                category,
                sets: plan.sets.iter().collect(),
            }])
        }
    }
}

fn preflight(plan: &Plan, mode: GroupMode) -> Result<Vec<Target<'_>>> {
    let targets = plan_targets(plan, mode)?;
    let game = TiGame::new(&plan.root);
    let mut names = HashSet::new();
    for dir in [
        &plan.library,
        &game.deployed_root(true),
        &game.deployed_root(false),
    ] {
        safe(dir)?;
        if !dir.try_exists()? {
            continue;
        }
        for ent in fs::read_dir(dir)? {
            let p = ent?.path();
            safe(&p)?;
            names.insert(p.file_name().unwrap().to_string_lossy().to_lowercase());
            if p.is_dir() {
                for child in fs::read_dir(&p)? {
                    let child = child?;
                    safe(&child.path())?;
                    if child.file_type()?.is_dir() {
                        names.insert(child.file_name().to_string_lossy().to_lowercase());
                    }
                }
            }
        }
    }
    for target in &targets {
        let dir = plan.library.join(&target.category);
        safe(&dir)?;
        if !target.category.is_empty() && dir.try_exists()? {
            for child in fs::read_dir(&dir)? {
                let p = child?.path();
                check(
                    !p.is_file()
                        || !matches!(
                            p.extension()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_lowercase()
                                .as_str(),
                            "pak" | "ucas" | "utoc"
                        ),
                )?;
            }
        }
        check(
            names.insert(target.name.to_lowercase())
                && !targets
                    .iter()
                    .any(|t| t.category.to_lowercase() == target.name.to_lowercase()),
        )?;
    }
    Ok(targets)
}

fn check_unowned(env: &WriteEnv, targets: &[Target<'_>]) -> Result<()> {
    let installed = super::engine::identity::registry(env)
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    for target in targets {
        check(super::engine::identity::claims(&installed, &target.name).next().is_none())?;
    }
    Ok(())
}

struct StageDir(PathBuf);

impl Drop for StageDir {
    fn drop(&mut self) {
        if safe(&self.0).is_ok() {
            let _ = crate::mods::tx::safe_remove_entry(&self.0);
        }
    }
}

fn staging_root(library: &Path) -> Result<PathBuf> {
    safe(library)?;
    fs::create_dir_all(library)?;
    safe(library)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let root = library.join(format!(
        ".sln-pack-import-stage-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir(&root)?;
    safe(&root)?;
    Ok(root)
}

fn final_dir(library: &Path, target: &Target<'_>) -> PathBuf {
    if target.category.is_empty() {
        library.join(&target.name)
    } else {
        library.join(&target.category).join(&target.name)
    }
}

fn place_all(
    src: &mut Source,
    library: &Path,
    targets: &[Target<'_>],
    run: &TxRun<'_>,
    mode: GroupMode,
) -> Result<()> {
    let stage_root = staging_root(library)?;
    let _guard = StageDir(stage_root.clone());
    let mut ops = vec![];
    let mut finals = vec![];
    for (index, target) in targets.iter().enumerate() {
        let stage = stage_root.join(format!("item-{index}"));
        fs::create_dir(&stage)?;
        safe(&stage)?;
        let dest = final_dir(library, target);
        safe(&dest)?;
        check(!dest.try_exists()?)?;
        for set in &target.sets {
            // Write .pak last so incomplete companions never count as a valid mod.
            for e in set.files.values().rev() {
                let name = e.path.rsplit('/').next().unwrap();
                leaf(name)?;
                let out_path = stage.join(name);
                safe(&out_path)?;
                let mut out = File::create_new(&out_path)?;
                check(src.stream(e, &mut out)? == e.hash)?;
                out.sync_all()?;
            }
        }
        ops.push(FsOp::Move {
            from: stage,
            to: dest.clone(),
        });
        finals.push(dest);
    }
    // The tx engine's Move is replace-capable for recovery reasons. Re-check every
    // destination immediately before commit setup; imports themselves never replace.
    for dest in &finals {
        safe(dest)?;
        check(!dest.try_exists()?)?;
    }
    run_tx(
        run,
        &ops,
        json!({"pack-import": mode.as_str()}),
        json!({"kind": "pack-import", "groupMode": mode.as_str()}),
    )
    .map_err(|e| io::Error::other(e.to_string()))?;
    Ok(())
}

static PENDING: Mutex<Option<(String, Plan)>> = Mutex::new(None);

fn dispatch(env: &WriteEnv, req: &Value) -> Result<Value> {
    let mut pending = PENDING.try_lock().map_err(|_| io::ErrorKind::WouldBlock)?;
    let ctx = Ctx {
        user_data: env.user_data.clone(),
        game: env.game.clone(),
    };
    let root = env
        .game
        .as_ref()
        .ok_or(io::ErrorKind::NotFound)?
        .root
        .clone();
    let library = mods_scan::current_library(&ctx).ok_or(io::ErrorKind::NotFound)?;
    let obj = req.as_object().ok_or(io::ErrorKind::InvalidInput)?;
    let fields = obj.len();
    match req["action"].as_str() {
        Some("folder" | "zip") if fields == 1 => {
            *pending = None;
            let folder = req["action"] == "folder";
            let pick = env
                .host
                .pick(&PickOptions {
                    title: "Silver Palace · modulus-pack.json / PAK".into(),
                    directory: folder,
                    filters: if folder {
                        vec![]
                    } else {
                        vec![("ZIP / 7Z".into(), vec!["zip".into(), "7z".into()])]
                    },
                    ..Default::default()
                })
                .map_err(|_| io::ErrorKind::Interrupted)?;
            let Some(path) = pick.and_then(|mut v| v.pop()) else {
                return Ok(Value::Null);
            };
            let plan = review(&path, root, library)?;
            let token = format!("{:?}", std::time::SystemTime::now());
            let sets: Vec<_> = plan.sets.iter().map(|s| json!({"name":s.name,"stem":s.stem,"category":s.category,
                "files":s.files.values().map(|e|json!({"path":e.path,"size":e.size})).collect::<Vec<_>>()})).collect();
            let merge = merged_target(&plan).ok();
            let result = json!({
                "token":token,
                "name":plan.title,
                "sets":sets,
                "library":plan.library,
                "defaultGroupMode":"split",
                "canMerge":merge.is_some(),
                "mergeName":merge.as_ref().map(|(name, _)| name),
                "mergeCategory":merge.as_ref().map(|(_, category)| category),
            });
            *pending = Some((token, plan));
            Ok(result)
        }
        Some("install")
            if req["approved"] == true
                && (fields == 3 || (fields == 4 && obj.contains_key("groupMode"))) =>
        {
            let mode = group_mode(req)?;
            let (token, plan) = pending.take().ok_or(io::ErrorKind::InvalidInput)?;
            check(
                req["token"] == token
                    && plan.root == root
                    && plan.library == library
                    && !env.game_running(),
            )?;
            let targets = preflight(&plan, mode)?;
            check_unowned(env, &targets)?;
            let game = env.game.as_ref().ok_or(io::ErrorKind::NotFound)?;
            let layout = crate::mods::plan::GameLayout2 {
                root: root.clone(),
                bin_dir: game.bin_dir.clone(),
            };
            let run = env.tx_run(&layout);
            let mut source = Source::open(&plan.source)?;
            place_all(&mut source, &library, &targets, &run, mode)?;
            let installed: Vec<_> = targets.iter().map(|t| t.name.clone()).collect();
            let entries: Vec<_> = targets
                .iter()
                .map(|t| json!({
                    "name":t.name,
                    "category":t.category,
                    "sets":t.sets.iter().map(|s| json!({
                        "name":s.name,
                        "stem":s.stem,
                        "category":s.category,
                    })).collect::<Vec<_>>(),
                }))
                .collect();
            Ok(json!({"installed":installed,"groupMode":mode.as_str(),"entries":entries}))
        }
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}

pub fn pack_import(env: &WriteEnv, req: &Value) -> Value {
    match dispatch(env, req) {
        Ok(value) => json!({"ok":true,"value":value}),
        Err(e) => json!({"ok":false,"error":{"code":format!("{:?}",e.kind())}}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_lock() -> &'static std::sync::Mutex<()> {
        static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
        LOCK.get_or_init(|| std::sync::Mutex::new(()))
    }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pack-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn review(&self, p: &Path) -> Result<Plan> {
            review(p, self.0.join("Game"), self.0.join("Library"))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn strict_pack() -> Result<()> {
        let f = Fixture::new();
        let folder = f.0.join("test");
        fs::create_dir_all(folder.join("mods/A"))?;
        fs::write(folder.join("mods/A/a.pak"), "a")?;
        let manifest = folder.join(MANIFEST);
        let doc = json!({"version":1,"gameId":"silver-palace","name":"My Pack","mods":[{"path":"mods/A","kind":"pak","category":"Character"}]});
        fs::write(&manifest, doc.to_string())?;
        let p = f.review(&folder)?;
        assert_eq!(p.sets[0].name, "A");
        assert_eq!(p.sets[0].category, "Character");
        for bad in [
            "../test/mods/A",
            "mods/./A",
            "mods\\..\\mods\\A",
            "C:/mods/A",
            "//share/A",
            "NUL.txt",
            "mods/A:ads",
            "mods//A",
            "mods/A.",
        ] {
            let mut copy = doc.clone();
            copy["mods"][0]["path"] = json!(bad);
            fs::write(&manifest, copy.to_string())?;
            assert!(f.review(&folder).is_err());
        }
        for bad in [
            json!({"command":"evil"}),
            json!({"version":2}),
            json!({"gameId":"other"}),
            json!({"mods":[{"path":"mods","kind":"pak"},{"path":"mods/A","kind":"pak"}]}),
        ] {
            let mut copy = doc.clone();
            copy.as_object_mut()
                .unwrap()
                .extend(bad.as_object().unwrap().clone());
            fs::write(&manifest, copy.to_string())?;
            assert!(f.review(&folder).is_err());
        }
        fs::write(&manifest, doc.to_string())?;
        fs::write(folder.join("run.exe"), "bad")?;
        assert!(f.review(&folder).is_err());
        fs::remove_file(folder.join("run.exe"))?;
        fs::write(folder.join("mods/A/a.pak"), "MZpayload")?;
        assert!(f.review(&folder).is_err());
        assert!(!p.library.exists());
        Ok(())
    }

    #[test]
    fn native_review_only_then_install_is_all_or_nothing() -> Result<()> {
        let _serial = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        use crate::{host::RecordingHost, mods::GameRunning};
        struct Stopped;
        impl GameRunning for Stopped {
            fn running(&self) -> bool {
                false
            }
        }
        let f = Fixture::new();
        let folder = f.0.join("pack");
        fs::create_dir(&folder)?;
        fs::write(folder.join("a.pak"), "one")?;
        fs::write(folder.join("b.pak"), "two")?;
        let host = RecordingHost::new();
        host.script
            .lock()
            .unwrap()
            .insert("pick".into(), json!([folder]));
        let game = crate::game::GameLayout {
            root: f.0.join("Game"),
            bin_dir: f.0.join("bin"),
            exe: f.0.join("none"),
            launcher: None,
        };
        let ctx = Ctx {
            user_data: f.0.join("data"),
            game: Some(game),
        };
        let env = WriteEnv::with_running(&ctx, &host, &Stopped);
        let call = |req: Value| pack_import(&env, &req);
        assert_eq!(call(json!({"action":"folder","path":folder}))["ok"], false);
        let plan = call(json!({"action":"folder"}));
        assert_eq!(plan["ok"], true, "{plan}");
        assert_eq!(plan["value"]["defaultGroupMode"], "split");
        assert_eq!(plan["value"]["canMerge"], true);
        let lib = mods_scan::current_library(&ctx).unwrap();
        let mut request =
            json!({"action":"install","token":plan["value"]["token"],"approved":false});
        assert_eq!(call(request.clone())["ok"], false);
        assert!(!lib.exists());
        fs::write(folder.join("b.pak"), "new")?;
        request["approved"] = json!(true);
        assert_eq!(call(request.clone())["ok"], false);
        assert!(!lib.join("pack - a").exists());
        assert!(!lib.join("pack - b").exists());
        assert_eq!(call(request)["ok"], false);
        assert_eq!(call(json!({"action":"folder"}))["ok"], true);
        Ok(())
    }

    #[test]
    fn split_installs_and_merge_is_rejected_without_writes() -> Result<()> {
        let _serial = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        use crate::{host::RecordingHost, mods::GameRunning};
        struct Stopped;
        impl GameRunning for Stopped {
            fn running(&self) -> bool {
                false
            }
        }
        for mode in ["split", "merge"] {
            let f = Fixture::new();
            let folder = f.0.join(format!("{mode}pack"));
            fs::create_dir(&folder)?;
            for stem in ["a", "b"] {
                for ext in ["pak", "ucas", "utoc"] {
                    fs::write(folder.join(format!("{stem}.{ext}")), format!("{stem}-{ext}"))?;
                }
            }
            let host = RecordingHost::new();
            host.script
                .lock()
                .unwrap()
                .insert("pick".into(), json!([folder]));
            let game = crate::game::GameLayout {
                root: f.0.join("Game"),
                bin_dir: f.0.join("bin"),
                exe: f.0.join("none"),
                launcher: None,
            };
            let ctx = Ctx {
                user_data: f.0.join("data"),
                game: Some(game),
            };
            let env = WriteEnv::with_running(&ctx, &host, &Stopped);
            let plan = pack_import(&env, &json!({"action":"folder"}));
            assert_eq!(plan["ok"], true, "{plan}");
            assert_eq!(plan["value"]["canMerge"], true);
            let lib = mods_scan::current_library(&ctx).unwrap();
            let request = json!({"action":"install","token":plan["value"]["token"],"approved":true,"groupMode":mode});
            let result = pack_import(&env, &request);
            if mode == "split" {
                assert_eq!(result["ok"], true, "{result}");
                assert_eq!(result["value"]["groupMode"], mode);
                assert_eq!(result["value"]["installed"], json!(["splitpack - a", "splitpack - b"]));
                assert!(lib.join("splitpack - a/a.pak").is_file());
                assert!(lib.join("splitpack - b/b.utoc").is_file());
            } else {
                // merge stays rejected at the entry point until the legacy
                // scan/toggle pipeline grows multi-stem support; nothing is written.
                assert_eq!(result["ok"], false, "{result}");
                assert!(!lib.join("mergepack").exists());
                assert!(!lib.join("mergepack - a").exists());
                assert!(!lib.join("mergepack - b").exists());
            }
        }

        let f = Fixture::new();
        let partial = f.0.join("partial");
        fs::create_dir(&partial)?;
        for ext in ["pak", "ucas", "utoc"] {
            fs::write(partial.join(format!("a.{ext}")), "ok")?;
        }
        fs::write(partial.join("b.pak"), "ok")?;
        fs::write(partial.join("b.ucas"), "orphaned companion")?;
        assert!(f.review(&partial).is_err());

        let duplicate = f.0.join("duplicate");
        fs::create_dir_all(duplicate.join("one"))?;
        fs::create_dir_all(duplicate.join("two"))?;
        for dir in ["one", "two"] {
            for ext in ["pak", "ucas", "utoc"] {
                fs::write(duplicate.join(dir).join(format!("same.{ext}")), "ok")?;
            }
        }
        let doc = json!({"version":1,"gameId":"silver-palace","name":"duplicate","mods":[{"path":"one","kind":"pak"},{"path":"two","kind":"pak"}]});
        fs::write(duplicate.join(MANIFEST), doc.to_string())?;
        let plan = f.review(&duplicate)?;
        assert_eq!(plan.sets.len(), 2);
        assert!(plan_targets(&plan, GroupMode::Merge).is_err());
        assert!(plan_targets(&plan, GroupMode::Split).is_ok());
        Ok(())
    }

    #[test]
    fn zip_allowlist_and_companions() -> Result<()> {
        let f = Fixture::new();
        let path = f.0.join("mods.zip");
        for extra in [
            "../bad.pak",
            "side.dll",
            "b.ucas",
            "a.utoc",
            "A.PAK",
            "a.txt",
        ] {
            let mut zip = zip::ZipWriter::new(File::create(&path)?);
            for name in ["a.pak", extra] {
                zip.start_file(name, zip::write::SimpleFileOptions::default())?;
                zip.write_all(b"data")?;
            }
            zip.finish()?;
            assert_eq!(f.review(&path).is_ok(), extra == "a.txt", "{extra}");
        }
        Ok(())
    }
}
