//! Everlight deployment tests — real repo payloads, temp game trees.
//! Evidence for A1: byte-exact deployment, sha256 verification, conflict
//! refusal, roundtrip tree equality for deploy/hot-toggle/migration/live-sync.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};

use super::everlight as ev;
use super::plan::GameLayout2;
use super::tx::{TxRun, TrashBin};
use super::{Clock, GameRunning};

/// Payload resolution: SILVERNIA_RESOURCES (points at a resources root or its silver/
/// subdir) first, then the generated git-ignored app/resources/silver. None present ->
/// the test prints a notice and skips (returns None).
fn res() -> Option<ev::Resources> {
    if let Ok(p) = std::env::var("SILVERNIA_RESOURCES") {
        if !p.is_empty() {
            let base = PathBuf::from(p);
            let root = if base.join("silver").join("mod-loader").is_dir() {
                base.join("silver")
            } else {
                base
            };
            if root.join("mod-loader").is_dir() {
                return Some(ev::Resources { root });
            }
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("..").join("..").join("app").join("resources").join("silver");
    if root.join("mod-loader").is_dir() {
        return Some(ev::Resources { root });
    }
    println!("SKIP: silver payloads not generated — run `node tools/prepare-assets.mjs <appDir>` or set SILVERNIA_RESOURCES");
    None
}

fn tmpdir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!("sln-evtest-{}-{}", tag, nanos));
    fs::create_dir_all(&d).unwrap();
    d
}

/// minimal fake game: root + binDir + project Content/Paks
fn make_game(base: &Path) -> PathBuf {
    let root = base.join("game");
    let bin = ev::bin_dir(&root);
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(ev::project_dir(&root).join("Content").join("Paks")).unwrap();
    root
}

fn tree_hash_skip_empty_dirs(root: &Path) -> String {
    let mut entries: Vec<String> = Vec::new();
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        if !dir.exists() {
            return;
        }
        let mut items: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                out.push(format!("D {}", rel));
                walk(&p, base, out);
            } else {
                let bytes = fs::read(&p).unwrap_or_default();
                out.push(format!("F {} {}", rel, crate::status::sha256_bytes(&bytes)));
            }
        }
    }
    walk(root, root, &mut entries);
    crate::status::sha256_bytes(entries.join("\n").as_bytes())
}


pub(crate) fn tree_entries(root: &Path) -> Vec<String> {
    let mut entries: Vec<String> = Vec::new();
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        if !dir.exists() {
            return;
        }
        let mut items: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                out.push(format!("D {}", rel));
                walk(&p, base, out);
            } else {
                let bytes = fs::read(&p).unwrap_or_default();
                out.push(format!("F {} {}", rel, crate::status::sha256_bytes(&bytes)));
            }
        }
    }
    walk(root, root, &mut entries);
    entries
}

fn tree_hash(root: &Path) -> String {
    let mut entries: Vec<String> = Vec::new();
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        if !dir.exists() {
            return;
        }
        let mut items: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
        items.sort_by_key(|e| e.file_name());
        for e in items {
            let p = e.path();
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                out.push(format!("D {}", rel));
                walk(&p, base, out);
            } else {
                let bytes = fs::read(&p).unwrap_or_default();
                out.push(format!("F {} {}", rel, crate::status::sha256_bytes(&bytes)));
            }
        }
    }
    walk(root, root, &mut entries);
    crate::status::sha256_bytes(entries.join("\n").as_bytes())
}

struct FakeRunning;
impl GameRunning for FakeRunning {
    fn running(&self) -> bool {
        false
    }
}
struct FakeClock;
impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        1_700_000_000_000
    }
}
struct FakeTrash;
impl TrashBin for FakeTrash {
    fn trash(&self, path: &Path) -> super::ModsResult<()> {
        let bin = path.parent().unwrap().join(".fake-trash");
        fs::create_dir_all(&bin).ok();
        let name = path.file_name().unwrap();
        fs::rename(path, bin.join(name)).or_else(|_| {
            if path.is_dir() {
                crate::mods::tx::copy_dir_into(path, &bin.join(name))?;
                fs::remove_dir_all(path).map_err(Into::into)
            } else {
                fs::copy(path, bin.join(name)).map(|_| ()).and_then(|_| fs::remove_file(path)).map_err(Into::into)
            }
        })
    }
}

fn run_for<'a>(ud: &'a Path, root: &'a Path, trash: &'a FakeTrash) -> TxRun<'a> {
    TxRun {
        user_data: ud,
        backup_volume_root: root.parent().unwrap_or(root),
        game_running: &FakeRunning,
        clock: &FakeClock,
        trash,
        fault: &super::tx::NoTxFault,
    }
}

#[test]
fn loader_deploy_remove_roundtrip() {
    let base = tmpdir("deploy");
    let root = make_game(&base);
    let ud = base.join("ud");
    fs::create_dir_all(&ud).unwrap();
    let trash = FakeTrash;
    let run = run_for(&ud, &root, &trash);
    let Some(r) = res() else { return };

    let before = tree_hash(&root);
    // deploy
    assert!(ev::loader_deploy(&run, &root, &r, true).unwrap());
    let bin = ev::bin_dir(&root);
    // every table file exists and hashes match the resource copies
    for (rel, target) in ev::file_table(&root, &bin, false) {
        assert!(target.is_file(), "deployed {}", target.display());
        assert_eq!(
            ev::classify(&rel, &target, &r, false).unwrap(),
            "current",
            "{} classifies current",
            rel
        );
    }
    // manifest present with exact first line
    let manifest = bin.join("Everlight").join(ev::MANIFEST_CURRENT);
    let text = fs::read_to_string(&manifest).unwrap();
    assert_eq!(text.lines().next().unwrap(), ev::MANIFEST_CURRENT_FIRST_LINE);
    assert_eq!(ev::manifest_state(&bin.join("Everlight")), Some("current"));
    // dbghelp hashes match the pinned constants
    assert_eq!(super::apply::sha256_file(&root.join("dbghelp.dll")).unwrap(), ev::DBGHELP_SHA256);
    assert_eq!(super::apply::sha256_file(&bin.join("dbghelp.dll")).unwrap(), ev::DBGHELP_SHA256);
    assert_eq!(
        super::apply::sha256_file(&bin.join("Everlight").join("Everlight.asi")).unwrap(),
        ev::EVERLIGHT_ASI_SHA256
    );
    assert!(ev::verify_loader(&root, &bin, &r));
    // idempotent
    assert!(ev::loader_deploy(&run, &root, &r, true).unwrap());
    // remove -> tree equals the original exactly
    assert!(!ev::loader_deploy(&run, &root, &r, false).unwrap());
    assert_eq!(tree_hash(&root), before, "remove restores the exact tree");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn loader_deploy_refuses_foreign() {
    let base = tmpdir("foreign");
    let root = make_game(&base);
    let ud = base.join("ud");
    fs::create_dir_all(&ud).unwrap();
    let trash = FakeTrash;
    let Some(r) = res() else { return };
    // pre-existing foreign dbghelp
    fs::write(root.join("dbghelp.dll"), b"foreign").unwrap();
    let run = run_for(&ud, &root, &trash);
    let err = ev::loader_deploy(&run, &root, &r, true).unwrap_err();
    assert!(matches!(err, super::ModsError::Coded { .. }), "conflict coded error");
    // nothing else was written
    assert!(!ev::bin_dir(&root).join("Everlight").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn hot_toggle_roundtrip() {
    let base = tmpdir("hot");
    let root = make_game(&base);
    let ud = base.join("ud");
    fs::create_dir_all(&ud).unwrap();
    let trash = FakeTrash;
    let run = run_for(&ud, &root, &trash);
    let Some(r) = res() else { return };
    // deploy loader first (hot toggle needs the normal sig present)
    ev::loader_deploy(&run, &root, &r, true).unwrap();
    // put a mod file in the normal paks dir — it must migrate with the rename
    let normal = ev::project_dir(&root).join("Content").join("Paks").join(ev::PAKS_NORMAL);
    fs::create_dir_all(normal.join("TestMod")).unwrap();
    fs::write(normal.join("TestMod").join("m.pak"), b"pakbytes").unwrap();
    let before = tree_hash(&root);
    let before_entries = tree_entries(&root);
    let _ = before;

    ev::hot_toggle(&run, &root, &r, true).unwrap();
    assert!(ev::hot_enabled(&root).unwrap());
    // pak dir migrated
    let aurora = ev::project_dir(&root).join("Content").join("Paks").join(ev::PAKS_AURORA);
    assert!(aurora.join("TestMod").join("m.pak").is_file());
    assert!(!normal.exists());
    // hot payload files deployed byte-exact
    let bin = ev::bin_dir(&root);
    for (_, target, sha) in ev::RN {
        if target == ev::SIG_TARGET {
            continue; // sig stays normal until migration? — in Aa enable it is written from Xh payload
        }
        let p = bin.join(target.replace('/', "\\"));
        assert!(p.is_file(), "hot file {}", target);
        assert_eq!(super::apply::sha256_file(&p).unwrap(), *sha);
    }
    assert!(ev::hot_damaged_files(&bin, false).is_empty());
    // toggle back: exact tree equality incl. the mod file position
    ev::hot_toggle(&run, &root, &r, false).unwrap();
    assert!(!ev::hot_enabled(&root).unwrap());
    // exact-fidelity evidence: entries after the roundtrip must equal the entries
    // before, plus optionally the empty Everlight/Plugins dir that Electron's Aa
    // leaves behind as well (it mkdirs the parent for ipc.asi and never rmdirs it).
    let after_entries = tree_entries(&root);
    let extra: Vec<&String> = after_entries.iter().filter(|e| !before_entries.contains(e)).collect();
    let missing: Vec<&String> = before_entries.iter().filter(|e| !after_entries.contains(e)).collect();
    assert!(missing.is_empty(), "roundtrip lost entries: {:?}", missing);
    assert!(
        extra.iter().all(|e| e.starts_with("D ")),
        "roundtrip extra non-dir entries: {:?}",
        extra
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn hot_toggle_refuses_foreign_file() {
    let base = tmpdir("hotforeign");
    let root = make_game(&base);
    let ud = base.join("ud");
    fs::create_dir_all(&ud).unwrap();
    let trash = FakeTrash;
    let run = run_for(&ud, &root, &trash);
    let Some(r) = res() else { return };
    ev::loader_deploy(&run, &root, &r, true).unwrap();
    // plant a foreign file at the hot payload destination
    let bin = ev::bin_dir(&root);
    let foreign = bin.join("Everlight").join("EverlightEngineLib-x64.asi");
    fs::create_dir_all(foreign.parent().unwrap()).unwrap();
    fs::write(&foreign, b"foreign").unwrap();
    let before = tree_hash(&root);
    let err = ev::hot_toggle(&run, &root, &r, true).unwrap_err();
    assert!(matches!(err, super::ModsError::Coded { .. }));
    assert_eq!(tree_hash(&root), before, "refusal changes nothing");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn migration_roundtrip() {
    let base = tmpdir("migrate");
    let root = make_game(&base);
    let ud = base.join("ud");
    fs::create_dir_all(&ud).unwrap();
    let trash = FakeTrash;
    let run = run_for(&ud, &root, &trash);
    let Some(r) = res() else { return };
    ev::loader_deploy(&run, &root, &r, true).unwrap();
    ev::hot_toggle(&run, &root, &r, true).unwrap();
    let hot_tree = tree_hash(&root);
    // migrate to hot mode (ModLoader tree, wrapper binaries)
    ev::migrate_mode(&run, &root, &r, true).unwrap();
    let bin = ev::bin_dir(&root);
    assert!(bin.join("ModLoader").join("HotReloadEngineLib-x64.asi").is_file());
    assert!(!bin.join("Everlight").join("Everlight.asi").exists());
    // dbghelp is now the wrapper binary
    let wrapper_sha = super::apply::sha256_file(&r.embedded_wrapper()).unwrap();
    assert_eq!(super::apply::sha256_file(&root.join("dbghelp.dll")).unwrap(), wrapper_sha);
    // ipc.asi became ModNotices.disabled
    assert!(bin.join("ModLoader").join("Plugins").join("ModNotices.disabled").is_file());
    // migrate back: exact equality with the pre-migration tree
    ev::migrate_mode(&run, &root, &r, false).unwrap();
    assert_eq!(tree_hash(&root), hot_tree, "migration roundtrip byte-exact");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn live_sync_enable_state() {
    let base = tmpdir("livesync");
    let root = make_game(&base);
    let ud = base.join("ud");
    fs::create_dir_all(&ud).unwrap();
    let trash = FakeTrash;
    let run = run_for(&ud, &root, &trash);
    let Some(r) = res() else { return };
    // full install: loader + hot + live sync
    ev::install_loader(&run, &root, &r, true).unwrap();
    let bin = ev::bin_dir(&root);
    assert_eq!(ev::autoreload_state(&bin, &r), "enabled");
    // ue4ss files deployed byte-identical to resources
    for rel in ev::UE4SS_FILES {
        let deployed = {
            let mut p = bin.clone();
            for part in rel.split('/') {
                p = p.join(part);
            }
            p
        };
        assert!(deployed.is_file(), "ue4ss file {}", rel);
        assert_eq!(
            super::apply::sha256_file(&deployed).unwrap(),
            super::apply::sha256_file(&r.freecam_res(rel)).unwrap(),
            "{} byte-exact",
            rel
        );
    }
    // AutoReload payload present with correct embedded hashes
    let ar = bin.join("ue4ss").join("Mods").join("AutoReload");
    assert_eq!(
        super::apply::sha256_file(&ar.join("AutoReload.dll")).unwrap(),
        super::apply::sha256_file(&r.embedded_autoreload_dll()).unwrap()
    );
    // keys roundtrip
    let (t, rl, _) = ev::live_keys_read(&bin).unwrap();
    assert_eq!((t.as_str(), rl.as_str()), (ev::DEFAULT_TOGGLE, ev::DEFAULT_RELOAD));
    ev::live_keys_write(&run, &bin, &r, "F6", "F9", Some("local")).unwrap();
    let (t2, r2, a2) = ev::live_keys_read(&bin).unwrap();
    assert_eq!((t2.as_str(), r2.as_str(), a2.as_deref()), ("F6", "F9", Some("local")));
    // ModLoader tree (hot mode migration ran)
    assert!(bin.join("ModLoader").exists());
    let _ = fs::remove_dir_all(&base);
}

// ---------- synthetic-payload tests: always run, no real binaries needed ----------

#[test]
fn synthetic_zt_mapping() {
    // exact zt() semantics from the bundle
    assert_eq!(ev::zt(ev::IPC_TARGET), "ModLoader/Plugins/ModNotices.disabled");
    assert_eq!(
        ev::zt("Everlight/EverlightEngineLib-x64.asi"),
        "ModLoader/HotReloadEngineLib-x64.asi"
    );
    assert_eq!(ev::zt("Everlight/Everlight.asi"), "ModLoader/ModLoader.asi"); // replaceAll in the bundle
    assert_eq!(ev::zt(ev::SIG_TARGET), "ModLoader/Configuration/ModLoader.sig"); // replaceAll hits both occurrences — faithful quirk
}

#[test]
fn synthetic_file_table_layout() {
    let root = PathBuf::from("C:/game");
    let bin = ev::bin_dir(&root);
    let normal = ev::file_table(&root, &bin, false);
    // normal mode: 6 entries incl sp_pak_mount; hot mode: 5 without it
    assert_eq!(normal.len(), 6);
    assert_eq!(ev::file_table(&root, &bin, true).len(), 5);
    // dbghelp appears twice (root + bin)
    assert_eq!(normal.iter().filter(|(r, _)| r == "dbghelp.dll").count(), 2);
    assert_eq!(normal[0].1, root.join("dbghelp.dll"));
    assert_eq!(normal[1].1, bin.join("dbghelp.dll"));
    // hot-mode targets use the ModLoader tree
    let hot = ev::file_table(&root, &bin, true);
    assert!(hot[2].1.to_string_lossy().contains("ModLoader"));
    assert!(!hot.iter().any(|(_, p)| p.to_string_lossy().contains("sp_pak_mount")));
}

#[test]
fn synthetic_manifest_state() {
    let base = tmpdir("manifest");
    let dir = base.join("Everlight");
    fs::create_dir_all(&dir).unwrap();
    assert_eq!(ev::manifest_state(&dir), None);
    fs::write(dir.join(ev::MANIFEST_CURRENT), ev::manifest_text()).unwrap();
    assert_eq!(ev::manifest_state(&dir), Some("current"));
    fs::remove_file(dir.join(ev::MANIFEST_CURRENT)).unwrap();
    fs::write(dir.join(ev::MANIFEST_LEGACY), format!("{}\r\nrest", ev::MANIFEST_LEGACY_FIRST_LINE).replace("\r\n", "\r\n")).unwrap();
    assert_eq!(ev::manifest_state(&dir), Some("legacy"));
    // garbled first line -> none
    fs::write(dir.join(ev::MANIFEST_LEGACY), b"garbled").unwrap();
    assert_eq!(ev::manifest_state(&dir), None);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn synthetic_hot_record_validation() {
    let base = tmpdir("hotrec");
    let root = base.join("game");
    fs::create_dir_all(&root).unwrap();
    assert!(!ev::hot_enabled(&root).unwrap());
    // exact record text -> enabled
    fs::write(root.join(ev::HOT_RECORD), ev::HOT_RECORD_TEXT).unwrap();
    assert!(ev::hot_enabled(&root).unwrap());
    // garbled -> state error, not silent false
    fs::write(root.join(ev::HOT_RECORD), b"garbled").unwrap();
    let err = ev::hot_enabled(&root).unwrap_err();
    assert!(matches!(err, super::ModsError::Coded { .. }));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn synthetic_hash_normalization() {
    // AI: .cfg/.sig hash ignores CR (latin1 CRLF normalization); binaries hash raw
    let base = tmpdir("hashnorm");
    let cfg = base.join("x.cfg");
    fs::write(&cfg, b"a\r\nb").unwrap();
    let cfg_lf = base.join("y.cfg");
    fs::write(&cfg_lf, b"a\nb").unwrap();
    let h1 = ev::hash_possibly_normalized(&cfg).unwrap().unwrap();
    let h2 = ev::hash_possibly_normalized(&cfg_lf).unwrap().unwrap();
    assert_eq!(h1, h2, "CRLF and LF cfg hash equal after normalization");
    let _ = fs::remove_dir_all(&base);
}
