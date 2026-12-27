use super::*;
use crate::mods::tx::NoTxFault;
use crate::mods::{Clock, GameRunning};

struct FakeRunning(bool);
impl GameRunning for FakeRunning {
    fn running(&self) -> bool {
        self.0
    }
}
struct FakeClock(u64);
impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.0
    }
}
struct FakeTrash;
impl crate::mods::tx::TrashBin for FakeTrash {
    fn trash(&self, path: &Path) -> ModsResult<()> {
        let bin = path.parent().unwrap().join(".fake-trash");
        std::fs::create_dir_all(&bin).unwrap();
        let name = path.file_name().unwrap();
        std::fs::rename(path, bin.join(name)).map_err(|e| ModsError::Io(e.to_string()))
    }
}

fn base_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "sln-ti-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

struct Fixture {
    base: PathBuf,
    game_root: PathBuf,
    library: PathBuf,
    ud: PathBuf,
}

fn fixture(tag: &str) -> Fixture {
    let base = base_dir(tag);
    let game_root = base.join("game");
    let paks = game_root.join("SilverPalace").join("Content").join("Paks");
    std::fs::create_dir_all(&paks).unwrap();
    std::fs::create_dir_all(game_root.join("SilverPalace").join("Binaries").join("Win64")).unwrap();
    std::fs::write(game_root.join("SilverPalaceClient.exe"), b"x").unwrap();
    let library = base.join("game.ToolboxMods");
    std::fs::create_dir_all(&library).unwrap();
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    Fixture { base, game_root, library, ud }
}

fn add_lib_mod(fx: &Fixture, name: &str, stem: &str, pure: bool) {
    let dir = fx.library.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{}.pak", stem)), format!("pak-{}", stem)).unwrap();
    if !pure {
        std::fs::write(dir.join(format!("{}.ucas", stem)), format!("ucas-{}", stem)).unwrap();
        std::fs::write(dir.join(format!("{}.utoc", stem)), format!("utoc-{}", stem)).unwrap();
    }
}

fn txrun<'a>(fx: &'a Fixture, running: &'a FakeRunning, clock: &'a FakeClock, trash: &'a FakeTrash) -> TxRun<'a> {
    TxRun {
        user_data: &fx.ud,
        backup_volume_root: &fx.base,
        game_running: running,
        clock,
        trash,
        fault: &NoTxFault,
    }
}

fn deployed(fx: &Fixture, hot: bool) -> PathBuf {
    fx.game_root.join("SilverPalace").join("Content").join("Paks").join(if hot { PAKS_AURORA } else { PAKS_NORMAL })
}

fn env_for<'a>(fx: &Fixture, run: TxRun<'a>) -> TiEnv<'a> {
    TiEnv::new(&fx.game_root, fx.library.clone(), run).unwrap()
}

fn setup(_fx: &Fixture) -> (FakeRunning, FakeClock, FakeTrash) {
    (FakeRunning(false), FakeClock(1), FakeTrash)
}

#[test]
fn enable_normal_copies_pak_set() {
    let fx = fixture("en1");
    add_lib_mod(&fx, "Alpha", "Alpha_10_P", false);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Alpha", None).unwrap();
    let dep = deployed(&fx, false).join("Alpha");
    for ext in ["pak", "ucas", "utoc"] {
        assert!(dep.join(format!("Alpha_10_P.{}", ext)).exists(), "missing {}", ext);
    }
    assert_eq!(std::fs::read(dep.join("Alpha_10_P.pak")).unwrap(), b"pak-Alpha_10_P");
    assert!(fx.library.join("Alpha").join("Alpha_10_P.pak").exists());
    assert!(!fx.game_root.join(format!(".sp-enable-{}-Alpha", std::process::id())).exists());
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn enable_pure_pak_goes_to_splocal() {
    let fx = fixture("en2");
    add_lib_mod(&fx, "Beta", "Beta_99_P", true);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Beta", None).unwrap();
    let sp = fx
        .game_root
        .join("SilverPalace")
        .join("Mods")
        .join("SpLocalContent")
        .join("Content")
        .join("Paks")
        .join("WindowsClient")
        .join("Beta_99_P.pak");
    assert!(sp.exists(), "pure pak in SpLocalContent");
    assert!(fx.game_root.join("SilverPalace").join("Mods").join("SpLocalContent").join("SpLocalContent.uplugin").exists());
    assert!(!deployed(&fx, false).join("Beta").exists(), "not in deployed root");
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn disable_normal_removes_deployed() {
    let fx = fixture("dis1");
    add_lib_mod(&fx, "Alpha", "Alpha_10_P", false);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Alpha", None).unwrap();
    env.disable_or_delete("Alpha", false).unwrap();
    assert!(!deployed(&fx, false).join("Alpha").exists());
    assert!(fx.library.join("Alpha").exists(), "library copy kept on disable");
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn disable_hot_renames_to_disabled() {
    let fx = fixture("dis2");
    add_lib_mod(&fx, "Alpha", "Alpha_10_P", false);
    std::fs::write(fx.game_root.join(HOT_RELOAD_MARK), HOT_RELOAD_RECORD).unwrap();
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    assert!(env.hot());
    env.enable("Alpha", None).unwrap();
    let dep = deployed(&fx, true).join("Alpha");
    assert!(dep.join("Alpha_10_P.pak").exists(), "enabled in aurora dir when hot");
    env.disable_or_delete("Alpha", false).unwrap();
    assert!(!dep.join("Alpha_10_P.pak").exists());
    assert!(dep.join("Alpha_10_P.pak.disabled").exists(), "renamed, not removed");
    env.enable("Alpha", None).unwrap();
    assert!(dep.join("Alpha_10_P.pak").exists());
    assert!(!dep.join("Alpha_10_P.pak.disabled").exists());
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn delete_trashes_library_and_removes_deployed() {
    let fx = fixture("del1");
    add_lib_mod(&fx, "Alpha", "Alpha_10_P", false);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Alpha", None).unwrap();
    env.disable_or_delete("Alpha", true).unwrap();
    assert!(!fx.library.join("Alpha").exists(), "library trashed");
    assert!(fx.library.join(".fake-trash").join("Alpha").exists(), "in bin");
    assert!(!deployed(&fx, false).join("Alpha").exists(), "deployed removed");
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn disable_refuses_changed_copy() {
    let fx = fixture("dis3");
    add_lib_mod(&fx, "Alpha", "Alpha_10_P", false);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Alpha", None).unwrap();
    std::fs::write(deployed(&fx, false).join("Alpha").join("Alpha_10_P.pak"), b"tampered").unwrap();
    let res = env.disable_or_delete("Alpha", false);
    assert!(res.is_err(), "changed copy refuses: {:?}", res);
    assert!(deployed(&fx, false).join("Alpha").exists());
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn move_folder_moves_both_copies() {
    let fx = fixture("mv1");
    add_lib_mod(&fx, "Alpha", "Alpha_10_P", false);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Alpha", None).unwrap();
    env.move_folder("Alpha", "outfits").unwrap();
    assert!(fx.library.join("outfits").join("Alpha").join("Alpha_10_P.pak").exists());
    assert!(deployed(&fx, false).join("outfits").join("Alpha").join("Alpha_10_P.pak").exists());
    assert!(!fx.library.join("Alpha").exists());
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn stem_clash_blocks_enable() {
    let fx = fixture("clash1");
    add_lib_mod(&fx, "Alpha", "Shared_10_P", false);
    add_lib_mod(&fx, "Beta", "Shared_10_P", false);
    let (running, clock, trash) = setup(&fx);
    let run = txrun(&fx, &running, &clock, &trash);
    let env = env_for(&fx, run);
    env.enable("Alpha", None).unwrap();
    let res = env.enable("Beta", None);
    assert!(res.is_err(), "same-stem enabled mod blocks: {:?}", res);
    let _ = std::fs::remove_dir_all(&fx.base);
}

// ---------- preset / relocate / recover ----------

#[test]
fn preset_applies_desired_set() {
    let fx = fixture("preset");
    let (r, c, t) = setup(&fx);
    let run = txrun(&fx, &r, &c, &t);
    let ti = env_for(&fx, run);
    add_lib_mod(&fx, "Alpha", "alpha_P", false);
    add_lib_mod(&fx, "Beta", "beta_P", false);
    // enable both, then preset to only Alpha enabled
    ti.enable("Alpha", None).unwrap();
    ti.enable("Beta", None).unwrap();
    let auto_off = ti.apply_preset(&["Alpha".to_string()]).unwrap();
    assert!(auto_off.iter().any(|n| n == "Beta"), "Beta auto-disabled: {:?}", auto_off);
    let dep = deployed(&fx, false);
    assert!(dep.join("Alpha").join("alpha_P.pak").is_file());
    assert!(!dep.join("Beta").exists(), "Beta undeployed");
    // preset to empty: disables Alpha too
    ti.apply_preset(&[]).unwrap();
    assert!(!dep.join("Alpha").exists());
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn preset_missing_mod_refuses() {
    let fx = fixture("preset-miss");
    let (r, c, t) = setup(&fx);
    let run = txrun(&fx, &r, &c, &t);
    let ti = env_for(&fx, run);
    add_lib_mod(&fx, "Alpha", "alpha_P", false);
    let err = ti.apply_preset(&["Alpha".to_string(), "Ghost".to_string()]).unwrap_err();
    assert!(format!("{}", err).contains("Ghost"), "{}", err);
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn relocate_moves_library_and_writes_settings() {
    let fx = fixture("reloc");
    let (r, c, t) = setup(&fx);
    let run = txrun(&fx, &r, &c, &t);
    add_lib_mod(&fx, "Alpha", "alpha_P", false);
    add_lib_mod(&fx, "Beta", "beta_P", false);
    let new_lib = fx.base.join("newlib");
    let items = vec![
        ("Alpha".to_string(), String::new()),
        ("Beta".to_string(), String::new()),
    ];
    let retained = crate::mods::relocate::change(&run, &fx.game_root, &fx.library, &new_lib, &items).unwrap();
    assert!(!retained, "no retained originals");
    assert!(new_lib.join("Alpha").join("alpha_P.pak").is_file());
    assert!(new_lib.join("Beta").join("beta_P.ucas").is_file());
    assert!(!fx.library.join("Alpha").exists(), "originals gone");
    // settings file: JSON string of the new library path
    let sf = crate::mods::modpaths::game_file(&fx.ud, &fx.game_root);
    let body = std::fs::read_to_string(&sf).unwrap();
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let want = crate::mods::modpaths::resolve_str(&new_lib);
    assert_eq!(v.as_str().unwrap(), want, "settings redirect");
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn relocate_rejects_overlap_with_game() {
    let fx = fixture("reloc-ovl");
    let (r, c, t) = setup(&fx);
    let run = txrun(&fx, &r, &c, &t);
    let inside_game = fx.game_root.join("mods-here");
    let res = crate::mods::relocate::change(&run, &fx.game_root, &fx.library, &inside_game, &[]);
    assert!(res.is_err(), "overlap rejected");
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn recover_reimports_deployed_copy() {
    let fx = fixture("recover");
    let (r, c, t) = setup(&fx);
    let run = txrun(&fx, &r, &c, &t);
    let ti = env_for(&fx, run);
    add_lib_mod(&fx, "Alpha", "alpha_P", false);
    ti.enable("Alpha", None).unwrap();
    // simulate library loss: drop the library dir, deployed copy remains
    std::fs::remove_dir_all(fx.library.join("Alpha")).unwrap();
    let ti2 = env_for(&fx, txrun(&fx, &r, &c, &t));
    ti2.recover("", "Alpha").unwrap();
    assert!(fx.library.join("Alpha").join("alpha_P.pak").is_file(), "re-imported");
    assert!(fx.library.join("Alpha").join("alpha_P.utoc").is_file());
    let _ = std::fs::remove_dir_all(&fx.base);
}

#[test]
fn collect_all_files_and_dirs_skip_windows_junction_cycles() {
    let dir = crate::testutil::unique_dir("tiops-collect-junc");
    let root = dir.join("root");
    let outside = dir.join("outside");
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(root.join("sub").join("a.pak"), b"a").unwrap();
    std::fs::write(outside.join("secret.pak"), b"s").unwrap();

    let ext = root.join("ext");
    let loop_junc = root.join("sub").join("loop_back");
    let mut made = true;
    for (link, target) in [(&ext, &outside), (&loop_junc, &root)] {
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .expect("mklink spawn");
        if !link.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            made = false;
            break;
        }
    }
    if !made {
        let _ = std::fs::remove_dir(&ext);
        let _ = std::fs::remove_dir(&loop_junc);
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }

    let mut files = vec![];
    collect_all_files(&root, &mut files);
    assert_eq!(files.len(), 1, "only real file collected: {:?}", files);
    assert!(files[0].ends_with("a.pak"));
    assert!(!files.iter().any(|p| p.ends_with("secret.pak")), "no external escape");

    let mut dirs = vec![];
    collect_all_dirs(&root, &mut dirs);
    assert!(!dirs.iter().any(|d| d.ends_with("ext") || d.ends_with("loop_back")), "junctions never enqueued: {:?}", dirs);
    assert_eq!(dirs.last(), Some(&root), "root is last (post-order)");
    assert!(dirs.iter().any(|d| d.ends_with("sub")), "real subdir present");

    let _ = std::fs::remove_dir(&loop_junc);
    let _ = std::fs::remove_dir(&ext);
    let _ = std::fs::remove_dir_all(&dir);
}
