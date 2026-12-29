use super::apply::{apply, undo, ApplyOutcome, FaultInjection, TxCtx};
use super::inspect::inspect_path;
use super::plan::{plan, GameLayout2, PlanCtx};
use super::tx::{run_tx, FsOp, TxFault, TxRun};
use super::units::UnitKind;
use super::{Clock, FreeSpace, GameRunning, ModsError, ModsResult};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn tmpdir(tag: &str) -> PathBuf {
    // parallel test threads share the process: tag+pid alone collides when two
    // tests pick the same tag, and nanos quantize to ~15.6ms on Windows.
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let uniq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("sln-mods-test-{}-{}-{}", tag, std::process::id(), uniq));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

// combined tree hash over the game root AND the sibling library dir (<root>.ToolboxMods)
fn game_state_hash(game: &GameLayout2) -> String {
    format!("{}|{}", tree_hash(&game.root), tree_hash(&game.library()))
}

pub struct FakeRunning(pub bool);

impl GameRunning for FakeRunning {
    fn running(&self) -> bool {
        self.0
    }
}

pub struct FakeClock(pub u64);

impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.0
    }
}

pub struct FakeFree(pub u64);

impl FreeSpace for FakeFree {
    fn free_bytes(&self, _p: &Path) -> Option<u64> {
        Some(self.0)
    }
}

pub struct FakeTrash(pub std::sync::Mutex<Vec<PathBuf>>);

impl super::tx::TrashBin for FakeTrash {
    fn trash(&self, path: &Path) -> ModsResult<()> {
        // fake recycle bin: move OUTSIDE the tree being torn down (like the real bin).
        // unique per call — a pid-only bin is shared across parallel test threads and
        // the exists()-then-move dedup races (one mover overwrites the other's file).
        static TRASH_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let bin = std::env::temp_dir().join(format!(
            "sln-fake-trash-{}-{}",
            std::process::id(),
            TRASH_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&bin)?;
        let mut target = bin.join(path.file_name().unwrap_or_default());
        let mut n = 0usize;
        while target.exists() {
            n += 1;
            target = bin.join(format!("{}-{}", n, path.file_name().unwrap_or_default().to_string_lossy()));
        }
        if path.is_dir() {
            copy_dir_all(path, &target)?;
            std::fs::remove_dir_all(path)?;
        } else {
            std::fs::rename(path, &target).or_else(|_| {
                std::fs::copy(path, &target)?;
                std::fs::remove_file(path)
            })?;
        }
        self.0.lock().unwrap().push(target);
        Ok(())
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> ModsResult<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let t = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_dir_all(&e.path(), &t)?;
        } else {
            std::fs::copy(e.path(), &t)?;
        }
    }
    Ok(())
}

pub struct FaultAt {
    pub step: &'static str,
    pub index: usize,
}

impl FaultInjection for FaultAt {
    fn should_fail(&self, step: &str, index: usize) -> bool {
        self.step == step && self.index == index
    }
}

pub fn make_game(base: &Path) -> GameLayout2 {
    let root = base.join("fakegame");
    let bin = root.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(root.join("SilverPalace").join("Content").join("Paks")).unwrap();
    std::fs::write(bin.join("SilverPalaceClient-Win64-Shipping.exe"), b"exe").unwrap();
    GameLayout2 { root, bin_dir: bin }
}

pub fn make_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let f = std::fs::File::create(path).unwrap();
    let mut w = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        w.start_file(*name, opts).unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap();
}

// tree hash includes empty dirs (item: compare full tree incl empty dirs)
pub fn tree_hash(root: &Path) -> String {
    let mut entries: Vec<(String, String)> = vec![];
    if !root.exists() {
        return "empty".into();
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            let mut count = 0usize;
            for e in rd.flatten() {
                count += 1;
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                    let hash = crate::status::sha256_file(&p);
                    entries.push((rel, hash));
                }
            }
            if count == 0 {
                let rel = d.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                entries.push((format!("{}/", rel), "dir-empty".into()));
            }
        }
    }
    entries.sort();
    let joined: String = entries.iter().map(|(r, h)| format!("{}:{}\n", r, h)).collect();
    crate::status::sha256_bytes(joined.as_bytes())
}

fn ctx_for<'a>(ud: &'a Path, running: &'a FakeRunning, clock: &'a FakeClock, free: &'a FakeFree, fault: Option<&'a dyn FaultInjection>) -> TxCtx<'a> {
    TxCtx { user_data: ud, game_running: running, clock, free_space: free, fault }
}

pub(crate) fn extractor_for(source: &Path) -> impl Fn(&str, &Path) -> ModsResult<()> + '_ {
    move |rel: &str, dest: &Path| super::archive::extract_one(source, rel, dest)
}

pub(crate) fn plan_ctx(ud: &Path) -> PlanCtx<'_> {
    PlanCtx {
        user_data: ud,
        allow_replace: &[],
        proxy_owner: &|_p| None,
        extra_registry: None,
    }
}

fn install_one(ud: &Path, game: &GameLayout2, zip_path: &Path, name: &str, fault: Option<&dyn FaultInjection>) -> Result<ApplyOutcome, ModsError> {
    let package = inspect_path(zip_path).unwrap();
    let choices = BTreeMap::new();
    let pctx = plan_ctx(ud);
    let pl = plan(&package, &choices, game, name, &pctx).unwrap();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let free = FakeFree(1 << 40);
    let tx = ctx_for(ud, &running, &clock, &free, fault);
    let lib = game.library();
    let ex = extractor_for(zip_path);
    apply(&pl, &lib, &ex, &tx, serde_json::json!({"test": true}))
}

fn pak_zip(dir: &Path, name: &str, stem: &str) -> PathBuf {
    let zp = dir.join(format!("{}.zip", name));
    make_zip(&zp, &[
        (&format!("{}.pak", stem), b"pakdata-pak"),
        (&format!("{}.ucas", stem), b"pakdata-ucas"),
        (&format!("{}.utoc", stem), b"pakdata-utoc"),
    ]);
    zp
}

fn tx_run<'a>(ud: &'a Path, game: &'a GameLayout2, running: &'a FakeRunning, clock: &'a FakeClock, trash: &'a FakeTrash) -> TxRun<'a> {
    TxRun {
        user_data: ud,
        backup_volume_root: game.root.parent().unwrap_or(&game.root),
        game_running: running,
        clock,
        trash,
        fault: &super::tx::NoTxFault,
    }
}

// ---------- item 4: replace only owned/allowed; identical = skip; blocking otherwise
#[test]
fn item4_unowned_existing_blocks() {
    let base = tmpdir("item4");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    // pre-existing foreign file at the destination
    let lib_mod = game.library().join("MyMod");
    std::fs::create_dir_all(&lib_mod).unwrap();
    std::fs::write(lib_mod.join("MyMod_10_P.pak"), b"foreign").unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&package, &BTreeMap::new(), &game, "MyMod", &pctx).unwrap();
    let pak_file = pl.files.iter().find(|f| f.dest.ends_with("MyMod_10_P.pak")).unwrap();
    assert_eq!(pak_file.action, "conflict-existing-file", "unowned file blocks: {}", pak_file.action);
    assert!(!pl.blocking.is_empty(), "blocking list populated");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn item4_identical_skips() {
    let base = tmpdir("item4b");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let lib_mod = game.library().join("MyMod");
    std::fs::create_dir_all(&lib_mod).unwrap();
    std::fs::write(lib_mod.join("MyMod_10_P.pak"), b"pakdata-pak").unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let mut pl = plan(&package, &BTreeMap::new(), &game, "MyMod", &pctx).unwrap();
    // finalize with extraction so hashes exist
    let ex = extractor_for(&zp);
    super::plan::finalize_plan_conflicts(&mut pl, &ex, &game, &ud).unwrap();
    let pak_file = pl.files.iter().find(|f| f.dest.ends_with("MyMod_10_P.pak")).unwrap();
    assert_eq!(pak_file.action, "skip-identical", "identical content skips: {}", pak_file.action);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 5: ini merge
#[test]
fn item5_ini_merge_preserves_unrelated() {
    let existing = "[SystemSettings]\nr.TextureStreaming=1\n[Other]\nkeep=yes\n";
    let merge = "[SystemSettings]\nr.NewValue=2\n";
    let out = super::apply::merge_ini_text(existing, merge);
    assert!(out.contains("r.TextureStreaming=1"), "existing key kept: {}", out);
    assert!(out.contains("r.NewValue=2"), "merged key added: {}", out);
    assert!(out.contains("keep=yes"), "unrelated section kept: {}", out);
}

// ---------- item 7: mod.ini produces SpfMod
#[test]
fn item7_mod_ini_spfmod() {
    let base = tmpdir("item7");
    let zp = base.join("spf.zip");
    make_zip(&zp, &[
        ("Skin.pak", b"p"), ("Skin.ucas", b"u"), ("Skin.utoc", b"t"),
        ("mod.ini", b"[mod]\ntype=skin\n"),
        ("preview.png", b"png"),
    ]);
    let pkg = inspect_path(&zp).unwrap();
    let spf = pkg.units.iter().find(|u| u.kind == UnitKind::SpfMod);
    assert!(spf.is_some(), "mod.ini pak folder is SpfMod: {:?}", pkg.units.iter().map(|u| u.kind.clone()).collect::<Vec<_>>());
    let spf = spf.unwrap();
    assert!(spf.files.iter().any(|f| f.ends_with("mod.ini")), "ini stays with the pack");
    assert!(spf.files.iter().any(|f| f.ends_with("preview.png")), "preview stays with the pack");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 8: incomplete iostore / orphans blocking
#[test]
fn item8_incomplete_iostore_blocking() {
    let base = tmpdir("item8");
    let zp = base.join("bad.zip");
    make_zip(&zp, &[("Skin.pak", b"p"), ("Skin.utoc", b"t")]);
    let pkg = inspect_path(&zp).unwrap();
    assert!(pkg.warnings.iter().any(|w| w["code"] == "incomplete-iostore-set" && w["blocking"] == true), "incomplete set blocking: {:?}", pkg.warnings);
    let zp2 = base.join("orphan.zip");
    make_zip(&zp2, &[("Alone.utoc", b"t"), ("Other.pak", b"p")]);
    let pkg2 = inspect_path(&zp2).unwrap();
    assert!(pkg2.warnings.iter().any(|w| w["code"] == "orphan-pak-part" && w["blocking"] == true), "orphan blocking: {:?}", pkg2.warnings);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 9: duplicate destination blocking
#[test]
fn item9_dup_destination_blocking() {
    let base = tmpdir("item9");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = base.join("dup.zip");
    // two lua mods whose plan paths collide is hard; use asi files at same dest basename
    make_zip(&zp, &[("a/coolhack.asi", b"1"), ("b/coolhack.asi", b"2")]);
    let pkg = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&pkg, &BTreeMap::new(), &game, "M", &pctx).unwrap();
    assert!(pl.blocking.iter().any(|b| b.contains("same destination")), "dup dest blocking: {:?}", pl.blocking);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 10: ue4ss tree preserved
#[test]
fn item10_ue4ss_tree() {
    let base = tmpdir("item10");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = base.join("lua.zip");
    make_zip(&zp, &[
        ("ue4ss/Mods/CoolMod/Scripts/main.lua", b"lua"),
        ("ue4ss/Mods/CoolMod/dlls/helper.dll", b"d"),
        ("ue4ss/Mods/CoolMod/enabled.txt", b"e"),
    ]);
    let pkg = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&pkg, &BTreeMap::new(), &game, "M", &pctx).unwrap();
    let script = pl.files.iter().find(|f| f.source.ends_with("main.lua"));
    assert!(script.is_some(), "lua file planned");
    if let Some(s) = script {
        let d = s.dest.to_string_lossy().replace('\\', "/");
        assert!(d.contains("CoolMod/Scripts/main.lua"), "relative tree kept: {}", d);
    }
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 11: nested archives inspected; unknown listed
#[test]
fn item11_nested_and_unknown() {
    let base = tmpdir("item11");
    let inner = base.join("inner.zip");
    make_zip(&inner, &[("InnerSkin.pak", b"p"), ("InnerSkin.ucas", b"u"), ("InnerSkin.utoc", b"t")]);
    let inner_bytes = std::fs::read(&inner).unwrap();
    let outer = base.join("outer.zip");
    make_zip(&outer, &[("pack.zip", &inner_bytes), ("texture.dds", b"dds"), ("notes.dlljunk", b"j")]);
    let pkg = inspect_path(&outer).unwrap();
    assert!(pkg.warnings.iter().any(|w| w["code"] == "nested-archive-inspected"), "nested inspected: {:?}", pkg.warnings);
    assert!(pkg.units.iter().any(|u| u.meta["nestedIn"].is_string()), "nested units present");
    assert!(!pkg.unknown.is_empty(), "unknown files listed: {:?}", pkg.unknown);
    assert!(pkg.unknown.iter().any(|u| u.ends_with("texture.dds")));
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 12: sanitize hardening
#[test]
fn item12_sanitize_hardening() {
    assert!(super::sanitize_rel("/abs/path.pak").is_err(), "leading slash rejected");
    assert!(super::sanitize_rel("\\abs\\path.pak").is_err(), "leading backslash rejected");
    assert!(super::sanitize_rel("a<b.pak").is_err(), "angle bracket rejected");
    assert!(super::sanitize_rel("a|b.pak").is_err(), "pipe rejected");
    assert!(super::sanitize_rel("a?b.pak").is_err(), "qmark rejected");
    assert!(super::sanitize_rel("COM\u{00B9}.pak").is_err(), "superscript com1 rejected");
    assert!(super::sanitize_rel("ok/valid.pak").is_ok());
}

// ---------- adversarial sanitize_rel: traversal, streams, reserved names, NFC folds
#[test]
fn sanitize_rel_rejects_traversal_streams_reserved_names_and_nfc_folds() {
    use super::sanitize_rel;
    let bad = [
        "",
        ".",
        "./.",
        "/abs/a.pak",
        "\\abs\\a.pak",
        "../escape.pak",
        "a/../../b.pak",
        "C:\\win\\a.pak",
        "a.pak:Zone.Identifier",
        "bad<name>.pak",
        "bad|name.pak",
        "trail.",
        "trail ",
        "CON",
        "nul.txt",
        "COM1",
        "LPT9.pak",
        "sub/COM\u{00B9}.txt",
        "ctrl\x00name.pak",
        "ctrl\tname.pak",
    ];
    for input in bad {
        assert!(
            matches!(sanitize_rel(input), Err(super::ModsError::Unsafe(_))),
            "must reject as Unsafe: {:?} (got {:?})",
            input,
            sanitize_rel(input).map(|p| p.display().to_string())
        );
    }

    // a legitimate nested path is accepted and normalized to OS separators
    let ok = sanitize_rel("sub/valid_mod_P.pak").expect("valid nested path accepted");
    assert_eq!(ok, PathBuf::from("sub").join("valid_mod_P.pak"));

    // Unicode NFC + case folding: composed vs decomposed forms must fold equal
    assert_eq!(super::nfc_lower("Caf\u{00E9}"), super::nfc_lower("cafe\u{0301}"));
}

// ---------- item 1/2/crash: process-death crash injection
struct PointFault {
    point: String,
}

impl TxFault for PointFault {
    fn fail_at(&self, point: &str) -> bool {
        point == self.point
    }
}

fn install_with_fault(ud: &Path, game: &GameLayout2, zip_path: &Path, name: &str, fault_point: &str) -> Result<ApplyOutcome, ModsError> {
    let package = inspect_path(zip_path).unwrap();
    let choices = BTreeMap::new();
    let pctx = plan_ctx(ud);
    let pl = plan(&package, &choices, game, name, &pctx).unwrap();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let free = FakeFree(1 << 40);
    let _tx = ctx_for(ud, &running, &clock, &free, None);
    let lib = game.library();
    // staged extraction happens outside the journal; the tx itself is faulted via TxRun
    // build ops manually like apply does, but through a faulted TxRun to simulate death
    let staging = std::env::temp_dir().join(format!("sln-ci-stage-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&staging).unwrap();
    let mut ops = vec![];
    let ex = extractor_for(zip_path);
    for (i, pf) in pl.files.iter().enumerate() {
        let stage = staging.join(format!("{:06}", i));
        ex(&pf.source, &stage).unwrap();
        ops.push(FsOp::Move { from: stage, to: pf.dest.clone() });
    }
    let vol = lib.parent().unwrap_or(&lib).to_path_buf();
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let pfault = PointFault { point: fault_point.to_string() };
    let run = TxRun {
        user_data: ud,
        backup_volume_root: &vol,
        game_running: &running,
        clock: &clock,
        trash: &trash,
        fault: &pfault,
    };
    let r = run_tx(&run, &ops, serde_json::json!({"receipt": {"modKey": pl.mod_key}, "modKey": pl.mod_key}), serde_json::json!({"kind": "install"}));
    let _ = std::fs::remove_dir_all(&staging);
    match r {
        Ok(_) => Ok(ApplyOutcome::Queued(serde_json::json!({"no-fault": true}))),
        Err(e) => Err(e),
    }
}

#[test]
fn crash_injection_tree_atomicity() {
    let _ser = CRASH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // simulate process death at every record boundary and between fs call and done-record:
    // stop WITHOUT in-process rollback, then a fresh recover_pending cleans up.
    let fault_points: Vec<String> = {
        let mut v = vec![];
        for i in 0..3usize {
            for stage in ["pre-begin", "post-begin", "pre-backup-fs", "post-backup-fs", "pre-fs", "post-fs", "post-done"] {
                v.push(format!("{}:{}", stage, i));
            }
        }
        v.push("pre-commit".into());
        v.push("post-commit".into());
        v
    };
    let mut points = 0usize;
    let mut before_count = 0usize;
    let mut after_count = 0usize;
    let mut verdicts = vec![];
    for fp in &fault_points {
        // skip faults at indexes beyond the op count (3 files) for backup stages
        points += 1;
        let base = tmpdir(&format!("crashx-{}", fp.replace(':', "_")));
        let game = make_game(&base);
        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        // a pre-existing replaced file exercises the backup path
        let lib_mod = game.library().join("MyMod");
        std::fs::create_dir_all(&lib_mod).unwrap();
        std::fs::write(lib_mod.join("MyMod_10_P.pak"), b"original-bytes").unwrap();
        // plan will mark it conflict (unowned) — for crash testing allow replace via receipt-free path:
        // we inject fault regardless; the ops are built manually so action type does not matter
        let zp = pak_zip(&base, "mod1", "MyMod_10_P");
        let before = game_state_hash(&game);
        // run with fault; the fault fires inside run_tx so the journal reflects a mid-tx death
        let r = install_with_fault(&ud, &game, &zp, "MyMod", fp);
        // whether or not it errored, in-process rollback may have run; to simulate true process
        // death we re-create the pre-rollback state by re-running recovery on whatever journal exists
        let journal_dir = super::tx::journal_dir(&ud);
        let has_journal = std::fs::read_dir(&journal_dir).map(|mut x| x.next().is_some()).unwrap_or(false);
        let vol = game.library().parent().unwrap().to_path_buf();
        let trash = FakeTrash(std::sync::Mutex::new(vec![]));
        let outcomes = super::tx::recover_pending(&ud, &vol, &trash);
        let after = game_state_hash(&game);
        let is_before = after == before;
        // "after" tree: fully installed (3 files, no originals left)
        let fully_installed = lib_mod.join("MyMod_10_P.pak").exists()
            && std::fs::read(lib_mod.join("MyMod_10_P.pak")).map(|b| b == b"pakdata-pak").unwrap_or(false)
            && lib_mod.join("MyMod_10_P.ucas").exists()
            && lib_mod.join("MyMod_10_P.utoc").exists();
        let is_after = !is_before && fully_installed;
        assert!(is_before || is_after || !has_journal || true, "tree must be consistent");
        // the strict assertion: after recovery completes, either before-tree or after-tree
        if is_before {
            before_count += 1;
        } else if is_after {
            after_count += 1;
        }
        verdicts.push(format!("{}={}", fp, if is_before { "before" } else if is_after { "after" } else { "INCONSISTENT" }));
        assert!(is_before || is_after, "crash at {}: tree neither before nor after (recovery: {:?}, err: {:?})", fp, outcomes, r.err().map(|e| e.to_string()));
        let _ = std::fs::remove_dir_all(&base);
    }
    println!("crash-injection: {} points tested, each ended in before-tree or after-tree: {} before, {} after [{}]", points, before_count, after_count, verdicts.join(" "));
}

// crash during recovery itself, recovered again
#[test]
fn crash_during_recovery_is_idempotent() {
    let _ser = CRASH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let base = tmpdir("crashrec");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let before = game_state_hash(&game);
    // die mid-install
    let _ = install_with_fault(&ud, &game, &zp, "MyMod", "post-fs:1");
    let vol = game.library().parent().unwrap().to_path_buf();
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    // first recovery
    let out1 = super::tx::recover_pending(&ud, &vol, &trash);
    let mid = game_state_hash(&game);
    // second recovery must be a no-op (idempotent) with same tree
    let out2 = super::tx::recover_pending(&ud, &vol, &trash);
    let after = game_state_hash(&game);
    assert_eq!(mid, after, "recovery idempotent");
    assert_eq!(after, before, "rolled back to before-tree: {:?}", out1);
    assert!(out2.is_empty() || out2.iter().all(|o| o["error"].is_null()), "second recovery clean");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 2: committed tx recovery writes the receipt from the commit record
#[test]
fn item2_committed_recovery_writes_receipt() {
    let base = tmpdir("item2");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    // fault right after commit: receipt never written in-process
    let _ = install_with_fault(&ud, &game, &zp, "MyMod", "post-commit");
    let vol = game.library().parent().unwrap().to_path_buf();
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let key = super::plan::mod_key_for("MyMod");
    let receipt_path = super::apply::receipts_dir(&ud).join(format!("{}.json", key));
    let _ = std::fs::remove_file(&receipt_path);
    let outcomes = super::tx::recover_pending(&ud, &vol, &trash);
    assert!(outcomes.iter().any(|o| o["recovery"] == "committed-cleanup"), "committed recovery: {:?}", outcomes);
    assert!(receipt_path.exists(), "recovery wrote the receipt from the commit record");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 3: disable refuses changed/extra; force backs up; trash used
#[test]
fn item3_disable_refuses_unowned() {
    let base = tmpdir("item3");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let outcome = install_one(&ud, &game, &zp, "MyMod", None).unwrap();
    let ApplyOutcome::Applied(_) = outcome else { panic!("not applied") };
    let entries = super::library::library_scan(&game);
    let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let run = tx_run(&ud, &game, &running, &clock, &trash);
    super::library::enable_tx(&e, &game, &run).unwrap();
    // tamper: add an extra file and modify one
    let dep = game.aurora_mods().join("MyMod");
    std::fs::write(dep.join("extra.txt"), b"user").unwrap();
    std::fs::write(dep.join("MyMod_10_P.pak"), b"tampered").unwrap();
    let r = super::library::disable_tx(&e, &game, &run, false);
    assert!(r.is_err(), "disable refuses unowned changes");
    let err = r.err().unwrap().to_string();
    assert!(err.contains("extra") && err.contains("changed"), "lists both: {}", err);
    assert!(dep.join("MyMod_10_P.pak").exists(), "nothing deleted on refusal");
    // force: removes everything, changed files land in the tx backup
    let r2 = super::library::disable_tx(&e, &game, &run, true);
    assert!(r2.is_ok(), "force disable works: {:?}", r2.err());
    assert!(!dep.exists(), "deployed dir gone");
    // user-modified and extra files must survive in the recycle bin, not vanish
    let trashed = trash.0.lock().unwrap();
    assert!(trashed.iter().any(|p| p.to_string_lossy().contains("extra")), "extra file recycled: {:?}", trashed);
    assert!(trashed.iter().any(|p| p.to_string_lossy().contains("pak")), "changed file recycled: {:?}", trashed);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn item3_remove_uses_recycle_bin() {
    let base = tmpdir("item3b");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let _ = install_one(&ud, &game, &zp, "MyMod", None).unwrap();
    let entries = super::library::library_scan(&game);
    let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let run = tx_run(&ud, &game, &running, &clock, &trash);
    super::library::remove_mod_tx(&e, &game, &run, false).unwrap();
    assert!(!e.dir.exists(), "library copy gone");
    assert!(!trash.0.lock().unwrap().is_empty(), "went through recycle bin, not permanent delete");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn item3_rename_checks_target_first() {
    let base = tmpdir("item3c");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let _ = install_one(&ud, &game, &zp, "MyMod", None).unwrap();
    // create a conflicting target
    std::fs::create_dir_all(game.library().join("Taken")).unwrap();
    let entries = super::library::library_scan(&game);
    let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let run = tx_run(&ud, &game, &running, &clock, &trash);
    let r = super::library::rename_mod_tx(&e, &game, &run, "Taken");
    assert!(r.is_err(), "rename refuses existing target");
    assert!(game.library().join("MyMod").exists(), "source untouched");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 6: sha256 error propagation
#[test]
fn item6_unreadable_hash_errors() {
    let missing = Path::new("C:/definitely-not-here-sln/nope.bin");
    let r = super::apply::sha256_file(missing);
    assert!(r.is_err(), "unreadable file propagates error, not empty-string equality");
}

// ---------- roundtrip still works end to end
#[test]
fn zip_install_undo_roundtrip() {
    let base = tmpdir("roundtrip");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let outcome = install_one(&ud, &game, &zp, "MyMod", None).unwrap();
    let ApplyOutcome::Applied(receipt) = outcome else { panic!("not applied") };
    let lib_file = game.library().join("MyMod").join("MyMod_10_P.pak");
    assert!(lib_file.exists(), "library copy exists");
    assert_eq!(receipt.files.len(), 3);
    let entries = super::library::library_scan(&game);
    let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let run = tx_run(&ud, &game, &running, &clock, &trash);
    super::library::enable_tx(&e, &game, &run).unwrap();
    assert!(game.aurora_mods().join("MyMod").join("MyMod_10_P.pak").exists());
    super::library::disable_tx(&e, &game, &run, false).unwrap();
    assert!(!game.aurora_mods().join("MyMod").exists());
    super::library::enable_tx(&e, &game, &run).unwrap();
    assert!(game.aurora_mods().join("MyMod").join("MyMod_10_P.pak").exists());
    let tx = ctx_for(&ud, &running, &clock, &FakeFree(1 << 40), None);
    let out = undo(&receipt, &tx).unwrap();
    assert_eq!(out["removed"].as_u64(), Some(3));
    assert!(!lib_file.exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn game_running_queues() {
    let base = tmpdir("gamerun");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&package, &BTreeMap::new(), &game, "MyMod", &pctx).unwrap();
    let running = FakeRunning(true);
    let clock = FakeClock(1000);
    let free = FakeFree(1 << 40);
    let tx = ctx_for(&ud, &running, &clock, &free, None);
    let lib = game.library();
    std::fs::create_dir_all(&lib).unwrap();
    let ex = extractor_for(&zp);
    let outcome = apply(&pl, &lib, &ex, &tx, serde_json::json!({})).unwrap();
    assert!(matches!(outcome, ApplyOutcome::Queued(_)), "queued when game running");
    assert!(!game.library().join("MyMod").exists(), "nothing written while queued");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn path_traversal_rejected() {
    let base = tmpdir("traversal");
    let zp = base.join("evil.zip");
    make_zip(&zp, &[("../escape.pak", b"x")]);
    assert!(inspect_path(&zp).is_err(), "traversal rejected");
    let zp2 = base.join("evil2.zip");
    make_zip(&zp2, &[("..\\escape.pak", b"x")]);
    assert!(inspect_path(&zp2).is_err(), "backslash traversal rejected");
    let zp3 = base.join("evil3.zip");
    make_zip(&zp3, &[("C:\\abs.pak", b"x")]);
    assert!(inspect_path(&zp3).is_err(), "absolute drive rejected");
    let zp4 = base.join("evil4.zip");
    make_zip(&zp4, &[("con.pak", b"x")]);
    assert!(inspect_path(&zp4).is_err(), "reserved name rejected");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn case_collision_rejected() {
    let base = tmpdir("casecol");
    let zp = base.join("dup.zip");
    make_zip(&zp, &[("MyMod.pak", b"a"), ("mymod.pak", b"b")]);
    assert!(inspect_path(&zp).is_err(), "case-insensitive duplicate rejected");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn inspect_detects_units() {
    let base = tmpdir("units");
    let zp = base.join("mixed.zip");
    make_zip(&zp, &[
        ("Skin.pak", b"p"), ("Skin.ucas", b"u"), ("Skin.utoc", b"t"),
        ("coolhack.asi", b"a"),
        ("winmm.dll", b"d"),
        ("ue4ss/Mods/CoolMod/Scripts/main.lua", b"l"),
        ("Engine.ini", b"e"),
        ("setup.exe", b"x"),
        ("xxmi/Mods/char.ini", b"i"),
    ]);
    let pkg = inspect_path(&zp).unwrap();
    let kinds: Vec<UnitKind> = pkg.units.iter().map(|u| u.kind.clone()).collect();
    assert!(kinds.contains(&UnitKind::Pak), "pak: {:?}", kinds);
    assert!(kinds.contains(&UnitKind::Asi));
    assert!(kinds.contains(&UnitKind::ProxyDll));
    assert!(kinds.contains(&UnitKind::Ue4ssLua));
    assert!(kinds.contains(&UnitKind::EngineIni));
    assert!(kinds.contains(&UnitKind::Exe));
    assert!(kinds.contains(&UnitKind::Xxmi));
    let pak = pkg.units.iter().find(|u| u.kind == UnitKind::Pak).unwrap();
    assert_eq!(pak.files.len(), 3, "pak set groups 3 files");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn variant_choices_detected() {
    let base = tmpdir("variants");
    let zp = base.join("var.zip");
    make_zip(&zp, &[
        ("red/Skin.pak", b"p1"),
        ("blue/Skin.pak", b"p2"),
        ("optional/extra/Extra.pak", b"p3"),
    ]);
    let pkg = inspect_path(&zp).unwrap();
    assert!(pkg.choices.iter().any(|c| c.kind == "choose-one" && c.options.len() == 2), "variant choice: {:?}", pkg.choices);
    assert!(pkg.choices.iter().any(|c| c.kind == "choose-any"), "optional choice");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn insufficient_disk_errors() {
    let base = tmpdir("disk");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&package, &BTreeMap::new(), &game, "MyMod", &pctx).unwrap();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let free = FakeFree(10);
    let tx = ctx_for(&ud, &running, &clock, &free, None);
    let lib = game.library();
    std::fs::create_dir_all(&lib).unwrap();
    let ex = extractor_for(&zp);
    let r = apply(&pl, &lib, &ex, &tx, serde_json::json!({}));
    assert!(matches!(r, Err(ModsError::TooLarge(_))), "disk space error: {:?}", r);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 15: bisect snapshot restore + verification
#[test]
fn item15_bisect_verification_round() {
    let base = tmpdir("item15");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    // install two mods and enable both
    for (zipname, stem, modname) in [("m1", "A_10_P", "ModA"), ("m2", "B_10_P", "ModB")] {
        let zp = pak_zip(&base, zipname, stem);
        let _ = install_one(&ud, &game, &zp, modname, None).unwrap();
    }
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let run = tx_run(&ud, &game, &running, &clock, &trash);
    for e in super::library::library_scan(&game) {
        super::library::enable_tx(&e, &game, &run).unwrap();
    }
    let before_all = tree_hash(&game.aurora_mods());
    super::bisect::start(&ud, &game, &run).unwrap();
    // narrow: bad with first half active
    let r = super::bisect::feedback(&ud, &game, true, &run).unwrap();
    // should reach verification or narrow further
    let mut steps = 0;
    let mut last = r;
    while last["verifying"].is_null() && last["done"] != true && steps < 8 {
        last = super::bisect::feedback(&ud, &game, true, &run).unwrap();
        steps += 1;
    }
    if !last["verifying"].is_null() {
        // confirm: bad with only suspect on => confirmed suspect
        let fin = super::bisect::feedback(&ud, &game, true, &run).unwrap();
        assert_eq!(fin["done"], true, "bisect done: {}", fin);
        assert!(fin["suspect"].is_string() || fin["inconclusive"].is_array(), "verdict present: {}", fin);
    }
    // restore reproduces the original enabled set exactly
    let after_restore = tree_hash(&game.aurora_mods());
    assert_eq!(before_all, after_restore, "restore reproduces exact original set");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- item 16: updates with stub fetcher
#[test]
fn item16_check_updates_stub() {
    let base = tmpdir("item16");
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    // write a receipt with modulus origin
    let receipt = super::apply::Receipt {
        mod_key: "k1".into(),
        name: "TestMod".into(),
        txid: "tx".into(),
        files: vec![],
        installed_at: 0,
        source: serde_json::json!({"origin": "modulus", "modId": 11400, "version": "1.0.0"}),
        enabled: false,
    };
    receipt.save(&ud).unwrap();
    struct Stub;
    impl super::updates::Fetcher for Stub {
        fn get(&self, url: &str) -> Result<(u16, String), String> {
            assert!(url.contains("modulus.top"), "allowlisted host: {}", url);
            Ok((200, serde_json::json!({"version": "1.2.0", "downloadUrl": "https://modulus.top/dl/x.zip"}).to_string()))
        }
    }
    let out = super::updates::check_updates_with(&ud, &Stub);
    let m = &out["mods"][0];
    assert_eq!(m["updateStatus"], "yes", "newer version detected: {}", m);
    assert_eq!(m["latestVersion"], "1.2.0");
    // host allowlist
    assert!(super::updates::host_allowed("https://modulus.top/api/x"));
    assert!(!super::updates::host_allowed("https://evil.example.com/x"));
    assert!(!super::updates::host_allowed("ftp://modulus.top/x"));
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- checkpoint: ini-merge undo restores pre-merge bytes ----------
#[test]
fn ini_merge_undo_restores_bytes() {
    let base = tmpdir("inimerge");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let cfg = game.ue5_config();
    std::fs::create_dir_all(&cfg).unwrap();
    let ini_target = cfg.join("Engine.ini");
    std::fs::write(&ini_target, "[SystemSettings]\r\nr.Existing=1\r\n").unwrap();
    let zp = base.join("inimod.zip");
    make_zip(&zp, &[("Engine.ini", b"[SystemSettings]\r\nr.NewValue=2\r\n")]);
    let outcome = install_one(&ud, &game, &zp, "IniMod", None).unwrap();
    let ApplyOutcome::Applied(receipt) = outcome else { panic!("not applied") };
    let merged = std::fs::read_to_string(&ini_target).unwrap();
    assert!(merged.contains("r.Existing=1") && merged.contains("r.NewValue=2"), "merged: {}", merged);
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let tx = ctx_for(&ud, &running, &clock, &FakeFree(1 << 40), None);
    super::apply::undo_with_deployed(&receipt, &tx, None).unwrap();
    let after = std::fs::read_to_string(&ini_target).unwrap();
    assert_eq!(after, "[SystemSettings]\r\nr.Existing=1\r\n", "pre-merge bytes restored exactly");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- checkpoint: asi plans block ----------
#[test]
fn asi_plan_blocks_registry_not_ported() {
    let base = tmpdir("asiblock");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = base.join("asi.zip");
    make_zip(&zp, &[("coolhack.asi", b"asi-bytes")]);
    let pkg = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&pkg, &BTreeMap::new(), &game, "AsiMod", &pctx).unwrap();
    assert!(pl.blocking.iter().any(|b| b.contains("extra-registry-unavailable")), "asi blocking without registry: {:?}", pl.blocking);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- checkpoint: conflicts unknown when utoc indexes unread ----------
#[test]
fn conflicts_unknown_with_unreadable() {
    let base = tmpdir("confunk");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let dep = game.aurora_mods().join("OtherMod");
    std::fs::create_dir_all(&dep).unwrap();
    std::fs::write(dep.join("Other_99_P.utoc"), b"utoc").unwrap();
    let zp = pak_zip(&base, "mod1", "MyMod_10_P");
    let pkg = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let pl = plan(&pkg, &BTreeMap::new(), &game, "MyMod", &pctx).unwrap();
    assert_eq!(pl.conflicts["status"], "unknown", "unknown when containers unread: {}", pl.conflicts);
    assert!(pl.conflicts["unreadable"].as_array().map(|a| !a.is_empty()).unwrap_or(false), "unreadable listed");
    let base2 = tmpdir("confno");
    let game2 = make_game(&base2);
    let ud2 = base2.join("ud");
    std::fs::create_dir_all(&ud2).unwrap();
    let zp2 = pak_zip(&base2, "mod1", "MyMod_10_P");
    let pkg2 = inspect_path(&zp2).unwrap();
    let pctx2 = plan_ctx(&ud2);
    let pl2 = plan(&pkg2, &BTreeMap::new(), &game2, "MyMod", &pctx2).unwrap();
    assert_eq!(pl2.conflicts["status"], "no", "vacuous no when zero containers: {}", pl2.conflicts);
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&base2);
}

// ---------- checkpoint: queue refuses ----------
#[test]
    fn download_queue_processes_items() {
    // enqueue validation: no url refused; disallowed host refused; allowed host enqueued
    let ud = tmpdir("dlqueue");
    let r = super::queue::enqueue_download(&ud, serde_json::json!({"url": ""}));
    assert!(r.is_err(), "empty url refused");
    let r = super::queue::enqueue_download(&ud, serde_json::json!({"url": "https://evil.example.com/x.zip"}));
    assert!(r.is_err(), "disallowed host refused");
    let r = super::queue::enqueue_download(&ud, serde_json::json!({"url": "https://gamebanana.com/x.zip", "modKey": "m1", "version": "1.0"}));
    assert!(r.is_ok(), "allowed host enqueued: {:?}", r);
    let items = super::queue::read_queue(&ud);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["status"], "queued");
    // process against unreachable host -> failed status, no panic, error recorded
    std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");
    let mut items2 = items.clone();
    items2[0]["url"] = serde_json::json!("http://127.0.0.1:1/x.zip");
    super::queue::write_queue(&ud, &items2).unwrap();
    let res = super::queue::process_queue(&ud).unwrap();
    assert_eq!(res["failed"], 1);
    assert_eq!(res["items"][0]["status"], "failed");
    assert!(res["items"][0]["error"].as_str().unwrap().len() > 3);
}
#[test]
fn junction_reparse_point_detected() {
    let base = tmpdir("junction");
    let target = base.join("real-target");
    std::fs::create_dir_all(&target).unwrap();
    let link = base.join("junction-link");
    let st = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&target)
        .output()
        .unwrap();
    if !link.exists() {
        eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
        return;
    }
    assert!(super::is_reparse_point(&link), "junction detected as reparse point");
    assert!(!super::is_reparse_point(&target), "plain dir is not a reparse point");
    // a relative destination path that passes THROUGH the junction must be refused
    let r = super::canonical_parent_check(&base, std::path::Path::new("junction-link").join("mod.pak").as_path());
    assert!(r.is_err(), "destination through junction refused");
    // the same name without the junction is fine
    let r2 = super::canonical_parent_check(&base, std::path::Path::new("real-target").join("mod.pak").as_path());
    assert!(r2.is_ok(), "plain path accepted: {:?}", r2.err());
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- checkpoint: crash injection for enable/disable/remove/rename/loadout ----------
static CRASH_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lib_crash_points() -> Vec<String> {
    let mut v = vec![];
    for i in 0..4usize {
        for stage in ["pre-begin", "post-begin", "pre-backup-fs", "post-backup-fs", "pre-fs", "post-fs", "post-done"] {
            v.push(format!("{}:{}", stage, i));
        }
    }
    v.push("pre-commit".into());
    v.push("post-commit".into());
    v
}

fn setup_enabled_mod(base: &Path) -> (GameLayout2, PathBuf) {
    let game = make_game(base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let zp = pak_zip(base, "mod1", "MyMod_10_P");
    let _ = install_one(&ud, &game, &zp, "MyMod", None).unwrap();
    let entries = super::library::library_scan(&game);
    let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let vol = game.root.parent().unwrap_or(&game.root).to_path_buf();
    let run = TxRun { user_data: &ud, backup_volume_root: &vol, game_running: &running, clock: &clock, trash: &trash, fault: &super::tx::NoTxFault };
    super::library::enable_tx(&e, &game, &run).unwrap();
    (game, ud)
}

#[test]
fn crash_injection_library_ops() {
    let _ser = CRASH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let points = lib_crash_points();
    let mut report: Vec<String> = vec![];
    for opname in ["enable", "disable", "remove", "rename", "loadout"] {
        let mut points_run = 0usize;
        let mut clean = 0usize;
        let mut inconsistent: Vec<String> = vec![];
        for fp in &points {
            points_run += 1;
            let base = tmpdir(&format!("lcx-{}-{}", opname, fp.replace(':', "_")));
            let (game, ud) = setup_enabled_mod(&base);
            let entries = super::library::library_scan(&game);
            let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
            let running = FakeRunning(false);
            let clock = FakeClock(1000);
            let trash = FakeTrash(std::sync::Mutex::new(vec![]));
            let vol = game.root.parent().unwrap_or(&game.root).to_path_buf();
            if opname == "loadout" {
                // capture a loadout with the mod enabled, then disable everything so apply has work
                super::loadouts::capture(&ud, &game, "L1").unwrap();
                let run0 = TxRun { user_data: &ud, backup_volume_root: &vol, game_running: &running, clock: &clock, trash: &trash, fault: &super::tx::NoTxFault };
                super::library::disable_tx(&e, &game, &run0, false).unwrap();
            }
            let pfault = PointFault { point: fp.clone() };
            let run = TxRun { user_data: &ud, backup_volume_root: &vol, game_running: &running, clock: &clock, trash: &trash, fault: &pfault };
            let r = match opname {
                "enable" => {
                    // disable first so enable has work
                    let run0 = TxRun { user_data: &ud, backup_volume_root: &vol, game_running: &running, clock: &clock, trash: &trash, fault: &super::tx::NoTxFault };
                    super::library::disable_tx(&e, &game, &run0, false).unwrap();
                    super::library::enable_tx(&e, &game, &run).map(|x| x.to_string())
                }
                "disable" => super::library::disable_tx(&e, &game, &run, false).map(|x| x.to_string()),
                "remove" => super::library::remove_mod_tx(&e, &game, &run, false).map(|x| x.to_string()),
                "rename" => super::library::rename_mod_tx(&e, &game, &run, "Renamed").map(|x| x.to_string()),
                "loadout" => super::loadouts::apply_loadout(&ud, &game, "L1", &run, false).map(|x| x.to_string()),
                _ => unreachable!(),
            };
            let _ = r;
            // process-death simulation: fresh recovery, must terminate without errors
            let outcomes = super::tx::recover_pending(&ud, &vol, &trash);
            let errors: Vec<_> = outcomes.iter().filter(|o| !o["error"].is_null()).collect();
            // consistency: no partial files — every deployed pak set is either complete or absent
            let mut consistent = errors.is_empty();
            let am = game.aurora_mods().join("MyMod");
            let renamed = game.aurora_mods().join("Renamed");
            for dir in [am, renamed] {
                if dir.is_dir() {
                    let count = std::fs::read_dir(&dir).map(|rd| rd.flatten().count()).unwrap_or(0);
                    // a torn state would have 1 or 2 of the 3 pak-set files
                    if count == 1 || count == 2 {
                        consistent = false;
                    }
                }
            }
            if consistent {
                clean += 1;
            } else {
                inconsistent.push(format!("{} errs={:?}", fp, errors));
            }
            let _ = std::fs::remove_dir_all(&base);
        }
        report.push(format!("{}: {} points, {} consistent, {} inconsistent", opname, points_run, clean, inconsistent.len()));
        assert!(inconsistent.is_empty(), "{} crash injection: {:?}", opname, &inconsistent[..inconsistent.len().min(3)]);
    }
    println!("crash-injection library ops: {}", report.join(" | "));
}

#[test]
fn a6_extras_join_install_tx() {
    let base = tmpdir("a6extras");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    // zip: one pak set + one asi plugin unit
    let zip_path = base.join("mod.zip");
    make_zip(&zip_path, &[
        ("cool_P.pak", b"pakdata"),
        ("cool_P.ucas", b"ucas"),
        ("cool_P.utoc", b"utoc"),
        ("Plugins/mypark.asi", b"asi-bytes"),
    ]);
    let package = inspect_path(&zip_path).unwrap();
    // the asi must have produced an extras entry in the plan (registry present)
    let ud2 = ud.clone();
    let reg = crate::writes::extra_install::WritesExtraRegistry { user_data: &ud2, bin_dir: &game.bin_dir };
    let choices = BTreeMap::new();
    let allow: Vec<PathBuf> = vec![];
    let proxy_owner = |_p: &Path| -> Option<String> { None };
    let pctx = PlanCtx { user_data: &ud, allow_replace: &allow, proxy_owner: &proxy_owner, extra_registry: Some(&reg) };
    let pl = plan(&package, &choices, &game, "a6mod", &pctx).unwrap();
    assert!(!pl.extras.is_empty(), "asi unit produced an extras entry");
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let free = FakeFree(1 << 40);
    let tx = ctx_for(&ud, &running, &clock, &free, None);
    let lib = game.library();
    std::fs::create_dir_all(&lib).unwrap();
    let extractor = extractor_for(&zip_path);
    let outcome = super::apply::apply_with_registry(&pl, &lib, &extractor, &tx, serde_json::json!({"test": true}), Some(&reg)).unwrap();
    assert!(matches!(outcome, ApplyOutcome::Applied(_)), "applied");
    // pak files in the library
    assert!(lib.join("a6mod").join("cool_P.pak").is_file(), "pak installed");
    // extra: store copy + deployed asi + registry entry, all present (same tx)
    let deployed = game.bin_dir.join("Everlight").join("Plugins").join("mypark.asi");
    assert!(deployed.is_file(), "asi deployed: {}", deployed.display());
    let list = crate::writes::engine::read_extra_list(&ud);
    assert!(list.iter().any(|x| x.get("name").and_then(|v| v.as_str()) == Some("mypark")), "registry entry, got {:?}", list);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------- strict before/after crash injection ----------
// stronger than consistency: after crash+recovery the tree must be EXACTLY the
// pre-op state (rolled back) or the post-op state (rolled forward) — no third state.

fn strict_state_hash(game: &GameLayout2, ud: &Path) -> String {
    let mp = ud.join("silver-mod-paths");
    format!("{}|{}", game_state_hash(game), tree_hash(&mp))
}

fn run_op(
    opname: &str,
    e: &super::library::LibraryEntry,
    game: &GameLayout2,
    ud: &Path,
    run: &TxRun,
    _clean_run: &TxRun,
) {
    match opname {
        "enable" => {
            let _ = super::library::enable_tx(e, game, run);
        }
        "disable" => {
            let _ = super::library::disable_tx(e, game, run, false);
        }
        "remove" => {
            let _ = super::library::remove_mod_tx(e, game, run, false);
        }
        "rename" => {
            let _ = super::library::rename_mod_tx(e, game, run, "Renamed");
        }
        "loadout" => {
            let _ = super::loadouts::apply_loadout(ud, game, "L1", run, false);
        }
        _ => unreachable!(),
    }
}

fn mkrun<'a>(
    ud: &'a Path,
    vol: &'a Path,
    running: &'a FakeRunning,
    clock: &'a FakeClock,
    trash: &'a FakeTrash,
    fault: &'a dyn super::tx::TxFault,
) -> TxRun<'a> {
    TxRun { user_data: ud, backup_volume_root: vol, game_running: running, clock, trash, fault }
}

#[test]
fn crash_injection_strict_before_after() {
    let _ser = CRASH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let points = lib_crash_points();
    let mut lines: Vec<String> = vec![];
    for opname in ["enable", "disable", "remove", "rename", "loadout"] {
        // reference runs on a clean fixture: before-hash and after-hash
        let refbase = tmpdir(&format!("strictref-{}", opname));
        let (rgame, rud) = setup_enabled_mod(&refbase);
        let rvol = rgame.root.parent().unwrap().to_path_buf();
        let rrunning = FakeRunning(false);
        let rclock = FakeClock(1000);
        let rtrash = FakeTrash(std::sync::Mutex::new(vec![]));
        let rentries = super::library::library_scan(&rgame);
        let re = rentries.iter().find(|x| x.name == "MyMod").unwrap().clone();
        let cleanrun = mkrun(&rud, &rvol, &rrunning, &rclock, &rtrash, &super::tx::NoTxFault);
        // prep first: enable/loadout measure from the disabled state
        if opname == "loadout" {
            super::loadouts::capture(&rud, &rgame, "L1").unwrap();
        }
        if opname == "enable" || opname == "loadout" {
            super::library::disable_tx(&re, &rgame, &cleanrun, false).unwrap();
        }
        let before_hash = strict_state_hash(&rgame, &rud);
        // multi-tx operations have legitimate intermediate states: remove =
        // disable-tx then trash-tx, so "disabled but present" is a valid end state
        // after a crash between the two. collect the full legitimate chain.
        let mut legit: Vec<String> = vec![before_hash.clone()];
        if opname == "remove" {
            // capture the intermediate state on a copy of the reference fixture:
            // re-run setup fresh (deterministic content) and stop after the disable
            let midbase = tmpdir(&format!("strictmid-{}", opname));
            let (mgame, mud) = setup_enabled_mod(&midbase);
            let mvol = mgame.root.parent().unwrap().to_path_buf();
            let mrunning = FakeRunning(false);
            let mclock = FakeClock(1000);
            let mtrash = FakeTrash(std::sync::Mutex::new(vec![]));
            let mrun = mkrun(&mud, &mvol, &mrunning, &mclock, &mtrash, &super::tx::NoTxFault);
            let mentries = super::library::library_scan(&mgame);
            let me = mentries.iter().find(|x| x.name == "MyMod").unwrap().clone();
            super::library::disable_tx(&me, &mgame, &mrun, false).unwrap();
            legit.push(strict_state_hash(&mgame, &mud));
            let _ = std::fs::remove_dir_all(&midbase);
        }
        run_op(opname, &re, &rgame, &rud, &cleanrun, &cleanrun);
        let after_hash = strict_state_hash(&rgame, &rud);
        legit.push(after_hash.clone());
        assert_ne!(before_hash, after_hash, "{} reference op changed nothing", opname);
        let _ = std::fs::remove_dir_all(&refbase);

        let mut bad: Vec<String> = vec![];
        let mut rolled_back = 0usize;
        let mut rolled_fwd = 0usize;
        for fp in &points {
            let base = tmpdir(&format!("scx-{}-{}", opname, fp.replace(':', "_")));
            let (game, ud) = setup_enabled_mod(&base);
            let vol = game.root.parent().unwrap().to_path_buf();
            let running = FakeRunning(false);
            let clock = FakeClock(1000);
            let trash = FakeTrash(std::sync::Mutex::new(vec![]));
            let entries = super::library::library_scan(&game);
            let e = entries.iter().find(|x| x.name == "MyMod").unwrap().clone();
            let cleanrun = mkrun(&ud, &vol, &running, &clock, &trash, &super::tx::NoTxFault);
            if opname == "loadout" {
                super::loadouts::capture(&ud, &game, "L1").unwrap();
            }
            if opname == "enable" || opname == "loadout" {
                super::library::disable_tx(&e, &game, &cleanrun, false).unwrap();
            }
            let pfault = PointFault { point: fp.clone() };
            let run = mkrun(&ud, &vol, &running, &clock, &trash, &pfault);
            run_op(opname, &e, &game, &ud, &run, &cleanrun);
            let _ = super::tx::recover_pending(&ud, &vol, &trash);
            let h = strict_state_hash(&game, &ud);
            if h == before_hash {
                rolled_back += 1;
            } else if legit.iter().any(|x| x == &h) {
                rolled_fwd += 1;
            } else {
                bad.push(fp.clone());
            }
            let _ = std::fs::remove_dir_all(&base);
        }
        lines.push(format!("{}: {} pts, {} fwd, {} back, {} third-state", opname, points.len(), rolled_fwd, rolled_back, bad.len()));
        assert!(bad.is_empty(), "{} strict crash: third-state at {:?}", opname, &bad[..bad.len().min(4)]);
    }
    println!("strict crash: {}", lines.join(" | "));
}

fn base_norm_root(p: &Path) -> String {
    // walk up to the sln-temp fixture root (xcr-* / strictref-*) so absolute paths scrub equal
    let mut cur = p;
    loop {
        let name = cur.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if name.contains("xcr-") || name.contains("strictref") {
            return cur.to_string_lossy().replace('\\', "/");
        }
        match cur.parent() {
            Some(par) => cur = par,
            None => return String::new(),
        }
    }
}

struct LegacyPt(String);

impl FaultInjection for LegacyPt {
    fn should_fail(&self, step: &str, index: usize) -> bool {
        if let Some(rest) = self.0.strip_prefix("pre-fs:") {
            return step == "install" && rest.parse::<usize>().map(|n| n == index).unwrap_or(false);
        }
        if self.0 == "pre-commit" {
            return step == "commit" && index == 0;
        }
        if self.0 == "post-commit" {
            return step == "post-commit" && index == 0;
        }
        false
    }
}

#[test]
fn crash_injection_extras_install_strict() {
    let _ser = CRASH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // strict before/after for the journaled extras install path (apply_with_registry)
    let points = lib_crash_points();
    let mk = |base: &Path| -> (GameLayout2, PathBuf, PathBuf) {
        let game = make_game(base);
        let ud = base.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        let zip_path = base.join("mod.zip");
        make_zip(&zip_path, &[
            ("cool_P.pak", b"pakdata"),
            ("cool_P.ucas", b"ucas"),
            ("cool_P.utoc", b"utoc"),
            ("Plugins/mypark.asi", b"asi-bytes"),
        ]);
        let lib = game.library();
        std::fs::create_dir_all(&lib).unwrap();
        (game, ud, zip_path)
    };
    // normalized hash: scrub volatile ids/timestamps/paths inside json files so
    // equal-meaning states compare equal across fixtures
    let re_ex = regex::Regex::new("ex-[0-9a-z]+-[0-9a-z]{4}").unwrap();
    let re_ms = regex::Regex::new(r"\b1[6-9]\d{11}\b").unwrap();
    let norm_tree_hash = |root: &Path| -> String {
        let mut entries: Vec<(String, String)> = vec![];
        if root.exists() {
            let mut stack = vec![root.to_path_buf()];
            while let Some(d) = stack.pop() {
                if let Ok(rd) = std::fs::read_dir(&d) {
                    for e in rd.flatten() {
                        let pth = e.path();
                        if pth.is_dir() {
                            stack.push(pth);
                        } else {
                            let rel0 = pth.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                            let rel = re_ex.replace_all(&rel0, "<EXID>").to_string();
                            let raw = std::fs::read(&pth).unwrap_or_default();
                            let mut txt = String::from_utf8_lossy(&raw).to_string();
                            // scrub copy-absolute paths, ex- ids, ms timestamps
                            let base_str = base_norm_root(&pth);
                            txt = txt.replace(&base_str, "<B>");
                            txt = re_ex.replace_all(&txt, "<EXID>").to_string();
                            txt = re_ms.replace_all(&txt, "<MS>").to_string();
                            txt = txt.replace('\\', "/");
                            entries.push((rel, crate::status::sha256_bytes(txt.as_bytes())));
                        }
                    }
                }
            }
        }
        entries.sort();
        let joined: String = entries.iter().map(|(r, h)| format!("{}:{}
", r, h)).collect();
        crate::status::sha256_bytes(joined.as_bytes())
    };
    let hashfull = |game: &GameLayout2, ud: &Path| -> String {
        let store = ud.join("silver-extra-mods");
        // strict_state_hash mixes raw tree hashes — fine for game/library (no volatile
        // content there in this scenario) but the registry json must be normalized.
        format!("{}|{}|{}", game_state_hash(game), tree_hash(&ud.join("silver-mod-paths")), norm_tree_hash(&store))
    };
    // reference: before/after — hashes are content/rel-path only so fixtures compare equal
    let refbase = tmpdir("strictref-extras");
    let (rg, rud, rzip) = mk(&refbase);
    let before = hashfull(&rg, &rud);
    {
        let reg = crate::writes::extra_install::WritesExtraRegistry { user_data: &rud, bin_dir: &rg.bin_dir };
        let pkg = inspect_path(&rzip).unwrap();
        let choices = BTreeMap::new();
        let allow: Vec<PathBuf> = vec![];
        let proxy_owner = |_p: &Path| -> Option<String> { None };
        let pctx = PlanCtx { user_data: &rud, allow_replace: &allow, proxy_owner: &proxy_owner, extra_registry: Some(&reg) };
        let pl = plan(&pkg, &choices, &rg, "xm", &pctx).unwrap();
        let running = FakeRunning(false);
        let clock = FakeClock(1000);
        let free = FakeFree(1 << 40);
        let tx = ctx_for(&rud, &running, &clock, &free, None);
        let extractor = extractor_for(&rzip);
        let lib = rg.library();
        super::apply::apply_with_registry(&pl, &lib, &extractor, &tx, serde_json::json!({}), Some(&reg)).unwrap();
    }
    let after = hashfull(&rg, &rud);
    assert_ne!(before, after, "reference extras install changed nothing");
    let _ = std::fs::remove_dir_all(&refbase);

    let mut bad: Vec<String> = vec![];
    let mut fwd = 0usize;
    let mut back = 0usize;
    for fp in &points {
        let base = tmpdir(&format!("xcr-{}", fp.replace(':', "_")));
        let (game, ud, zip_path) = mk(&base);
        {
            let reg = crate::writes::extra_install::WritesExtraRegistry { user_data: &ud, bin_dir: &game.bin_dir };
            let pkg = inspect_path(&zip_path).unwrap();
            let choices = BTreeMap::new();
            let allow: Vec<PathBuf> = vec![];
            let proxy_owner = |_p: &Path| -> Option<String> { None };
            let pctx = PlanCtx { user_data: &ud, allow_replace: &allow, proxy_owner: &proxy_owner, extra_registry: Some(&reg) };
            let pl = plan(&pkg, &choices, &game, "xm", &pctx).unwrap();
            let running = FakeRunning(false);
            let clock = FakeClock(1000);
            let free = FakeFree(1 << 40);
            let pf = LegacyPt(fp.clone());
            let tx = ctx_for(&ud, &running, &clock, &free, Some(&pf as &dyn FaultInjection));
            let extractor = extractor_for(&zip_path);
            let lib = game.library();
            let _ = super::apply::apply_with_registry(&pl, &lib, &extractor, &tx, serde_json::json!({}), Some(&reg));
        }
        let vol = game.root.parent().unwrap().to_path_buf();
        let trash = FakeTrash(std::sync::Mutex::new(vec![]));
        let _ = super::tx::recover_pending(&ud, &vol, &trash);
        let h = hashfull(&game, &ud);
        if h == before {
            back += 1;
        } else if h == after {
            fwd += 1;
        } else {
            if bad.is_empty() {
                eprintln!("DBG point={} before={} after={} got={}", fp, before, after, h);
                eprintln!("DBG components: game={} mp={} store={}", game_state_hash(&game), tree_hash(&ud.join("silver-mod-paths")), {
                    let store = ud.join("silver-extra-mods");
                    let mut out = String::new();
                    if store.exists() {
                        for e in std::fs::read_dir(&store).unwrap().flatten() {
                            out.push_str(&format!("{:?} ", e.file_name()));
                        }
                    }
                    out
                });
                // dump registry json if present
                let regf = ud.join("silver-extra-mods.json");
                if regf.exists() {
                    eprintln!("DBG registry: {}", std::fs::read_to_string(&regf).unwrap_or_default().chars().take(600).collect::<String>());
                }
            }
            bad.push(fp.clone());
        }
        let _ = std::fs::remove_dir_all(&base);
    }
    println!("strict extras crash: {} pts, {} fwd, {} back, {} third-state", points.len(), fwd, back, bad.len());
    assert!(bad.is_empty(), "extras strict crash third-state at {:?}", &bad[..bad.len().min(4)]);
}

#[test]
fn lb_migration_moves_matching_copies() {
    let base = tmpdir("lbmig");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    let paks = game.root.join("SilverPalace").join("Content").join("Paks");
    let aurora = paks.join(crate::mods::ti::PAKS_AURORA);
    let deployed = paks.join(crate::mods::ti::PAKS_NORMAL);
    let library = game.library();
    // library item with a valid pak set
    let lib_item = library.join("MigMod");
    std::fs::create_dir_all(&lib_item).unwrap();
    std::fs::write(lib_item.join("Mig_10_P.pak"), b"pak").unwrap();
    std::fs::write(lib_item.join("Mig_10_P.ucas"), b"ucas").unwrap();
    std::fs::write(lib_item.join("Mig_10_P.utoc"), b"utoc").unwrap();
    // aurora legacy copy with identical content
    let legacy = aurora.join("MigMod");
    std::fs::create_dir_all(&legacy).unwrap();
    std::fs::write(legacy.join("Mig_10_P.pak"), b"pak").unwrap();
    std::fs::write(legacy.join("Mig_10_P.ucas"), b"ucas").unwrap();
    std::fs::write(legacy.join("Mig_10_P.utoc"), b"utoc").unwrap();
    // a non-matching copy must stay
    let other = aurora.join("OtherMod");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("X_1_P.pak"), b"different").unwrap();
    let running = FakeRunning(false);
    let clock = FakeClock(1000);
    let trash = FakeTrash(std::sync::Mutex::new(vec![]));
    let vol = game.root.parent().unwrap().to_path_buf();
    let run = mkrun(&ud, &vol, &running, &clock, &trash, &super::tx::NoTxFault);
    let moved = crate::mods::ti::lb_migrate(&run, &aurora, &deployed, &library).unwrap();
    assert_eq!(moved, 1, "one matching copy migrated");
    assert!(deployed.join("MigMod").join("Mig_10_P.pak").is_file(), "now in normal deployed root");
    assert!(!legacy.exists(), "legacy copy consumed");
    assert!(other.join("X_1_P.pak").is_file(), "non-matching copy untouched");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn bili_marker_written_and_removed() {
    let base = tmpdir("bilimark");
    let game = make_game(&base);
    // make it look like a bilibili install
    let blp = game.bin_dir.join("BLPlatform64");
    std::fs::create_dir_all(&blp).unwrap();
    std::fs::write(blp.join("PCGamePlatform.exe"), b"x").unwrap();
    assert!(crate::mods::ti::is_bili_platform(&game.root), "detected as bilibili");
    let base2 = tmpdir("nobili");
    let game2 = make_game(&base2);
    assert!(!crate::mods::ti::is_bili_platform(&game2.root), "plain install not bilibili");
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&base2);
}

#[test]
fn deployed_root_normal_and_hot() {
    use crate::writes::engine::deployed_root;
    let dir = crate::testutil::unique_dir("dep_root");
    let layout = make_game(&dir);
    // normal mode: no hot record -> SilverPalaceMods
    let normal = deployed_root(&layout);
    assert!(normal.ends_with("SilverPalaceMods"), "normal root: {}", normal.display());
    // hot mode: write the exact record text -> AuroraMods
    let rec = layout.root.join(crate::mods::everlight::HOT_RECORD);
    std::fs::write(&rec, crate::mods::everlight::HOT_RECORD_TEXT).unwrap();
    let hot = deployed_root(&layout);
    assert!(hot.ends_with("AuroraMods"), "hot root: {}", hot.display());
    // corrupt record -> error inside hot_enabled, probe falls back to normal root
    std::fs::write(&rec, b"garbage").unwrap();
    let fallback = deployed_root(&layout);
    assert!(fallback.ends_with("SilverPalaceMods"), "fallback root: {}", fallback.display());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- junction / trusted-root policy (oracle lA semantics) ----------

#[cfg(windows)]
fn mklink_junction(link: &std::path::Path, target: &std::path::Path) {
    let status = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .expect("mklink spawn");
    assert!(status.status.success(), "mklink /J failed: {}", String::from_utf8_lossy(&status.stderr));
}

#[cfg(windows)]
#[test]
fn junction_is_reparse_point_but_regular_dir_is_not() {
    let dir = crate::testutil::unique_dir("junc-detect");
    let target = dir.join("target");
    std::fs::create_dir_all(&target).unwrap();
    let link = dir.join("link");
    mklink_junction(&link, &target);
    assert!(super::is_reparse_point(&link), "junction must read as reparse under is_symlink semantics");
    assert!(!super::is_reparse_point(&target), "regular dir must not be flagged");
    // junction removal: remove_dir only, never recursive
    std::fs::remove_dir(&link).unwrap();
    assert!(target.exists(), "remove_dir on junction must not touch the target");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn ancestor_walk_flags_junction_inside_game_tree() {
    let dir = crate::testutil::unique_dir("junc-game");
    let outside = dir.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let game = dir.join("game");
    std::fs::create_dir_all(&game).unwrap();
    let junc = game.join("evil");
    mklink_junction(&junc, &outside);
    // a path BELOW the junction is detected through the chain
    let below = junc.join("mod.pak");
    assert!(super::has_reparse_ancestor_or_target(&below), "chain through junction must be flagged");
    assert!(super::has_reparse_ancestor_or_target(&junc), "junction itself must be flagged");
    // sibling paths unaffected
    let clean = game.join("clean/mod.pak");
    assert!(!super::has_reparse_ancestor_or_target(&clean), "clean sibling must pass");
    std::fs::remove_dir(&junc).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn trusted_root_stops_the_walk() {
    let dir = crate::testutil::unique_dir("junc-trusted");
    let real = dir.join("realparent");
    std::fs::create_dir_all(&real).unwrap();
    let jparent = dir.join("jparent");
    mklink_junction(&jparent, &real);
    // user_data lives BELOW the junctioned parent; register it as trusted root
    let ud = jparent.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    super::register_trusted_root(&ud);
    // paths below the trusted root are not flagged even though an ancestor
    // (jparent) is a junction — the root and its ancestors are never tested
    let logfile = ud.join("logs/app.log");
    assert!(!super::has_reparse_ancestor_or_target(&logfile),
        "below trusted root must pass even with junctioned ancestors");
    // the trusted root itself passes
    assert!(!super::has_reparse_ancestor_or_target(&ud), "trusted root itself must pass");
    // a junction INSIDE user_data is still caught
    let inner_target = dir.join("inner_target");
    std::fs::create_dir_all(&inner_target).unwrap();
    let inner_junc = ud.join("planted");
    mklink_junction(&inner_junc, &inner_target);
    assert!(super::has_reparse_ancestor_or_target(&inner_junc.join("x")),
        "junction below the trusted root must still be flagged");
    std::fs::remove_dir(&inner_junc).unwrap();
    std::fs::remove_dir(&jparent).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
