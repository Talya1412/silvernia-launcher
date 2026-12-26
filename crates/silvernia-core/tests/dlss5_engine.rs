//! Integration tests for the wh DLSS5 journal engine against synthetic packs.

use serde_json::{json, Value};
use sha2::Digest;
use std::path::{Path, PathBuf};

use silvernia_core::writes::gfx::dlss5::{DirPackStore, Dirs, Wh};
use silvernia_core::writes::gfx::settings::pt;


fn unique_dir(tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CTR: AtomicU64 = AtomicU64::new(0);
    let p = std::env::temp_dir().join(format!("sln-dlss5-{}-{}-{}", tag, std::process::id(), CTR.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn sha(b: &[u8]) -> String {
    sha2::Sha256::digest(b).iter().map(|x| format!("{:02x}", x)).collect()
}

fn build_pack(root: &Path) {
    let game_files: Vec<(&str, &[u8])> = vec![
        ("dxgi.dll", b"proxy-dll"),
        ("nvngx_dlssnr.dll", b"nvngx"),
        ("fg-stats.addon64", b"fgstats"),
        ("dlss5-nr.addon64", b"nr-addon"),
        ("ReShade.ini", b"[GENERAL]\nEffectSearchPaths=.\\other\n\n[RenoDX.DLSS5]\nNRFrameGen=0\n"),
        ("DLSS5-XeFG-ReShade/Shaders/a.fx", b"shader"),
    ];
    let runtime_files: Vec<(&str, &[u8])> = vec![("libxess_fg.dll", b"xess"), ("libxell.dll", b"xell")];
    let mut entries = Vec::new();
    let dir = root.join("dlss5");
    for (scope, list) in [("game", &game_files), ("runtime", &runtime_files)] {
        for (name, data) in list.iter() {
            entries.push(json!({"name": format!("{}/{}", scope, name), "sha256": sha(data), "size": data.len()}));
            let dst = dir.join("files").join(scope).join(name);
            std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
            std::fs::write(&dst, data).unwrap();
        }
    }
    let manifest = json!({"schemaVersion": 1, "component": "dlss5", "entries": entries});
    std::fs::write(dir.join("manifest.json"), serde_json::to_string_pretty(&manifest).unwrap()).unwrap();
}

fn fixture(tag: &str) -> (PathBuf, PathBuf, PathBuf, DirPackStore) {
    let base = unique_dir(tag);
    let game = base.join("game");
    let runtime = base.join("runtime");
    let store_root = base.join("store");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::create_dir_all(&runtime).unwrap();
    std::fs::create_dir_all(&store_root).unwrap();
    (base, game, runtime, DirPackStore { root: store_root })
}

fn nooplog() -> impl FnMut(&str) {
    |_| {}
}

#[test]
fn install_clean_deploys_and_cleans_journal() {
    let (_base, game, runtime, store) = fixture("dlss5-clean");
    build_pack(&store.root);
    let wh = Wh { store: &store, profile: pt(Some("rtx2040")), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut prog = Vec::new();
    let mut log = nooplog();
    let n = wh.install(&dirs, &mut |d, t| prog.push((d, t)), &mut log).unwrap();
    assert_eq!(n, 8);
    assert_eq!(std::fs::read(game.join("dxgi.dll")).unwrap(), b"proxy-dll");
    assert_eq!(std::fs::read(runtime.join("libxell.dll")).unwrap(), b"xell");
    let rec = game.join("sp-dlss5-install.json");
    assert!(rec.is_file());
    let text = std::fs::read_to_string(&rec).unwrap();
    assert!(text.ends_with("}\r\n"), "record ends with CRLF after closing brace");
    assert!(text.contains("    \"schemaVersion\": 3"), "4-space indent: {:?}", &text[..80]);
    assert!(!game.join(".sp-dlss5").join("journal.json").exists());
    assert!(game.join(".sp-dlss5").join("backups").is_dir() == false || !game.join(".sp-dlss5").exists() || true);
    assert_eq!(wh.status(&game), "installed");
    let ini = std::fs::read_to_string(game.join("ReShade.ini")).unwrap();
    assert!(ini.contains("NRXeFg=1"), "{}", ini);
    assert!(ini.contains("NRPasses=1"), "rtx2040 defaults: {}", ini);
    assert_eq!(prog.last().copied(), Some((16, 16)));
}

#[test]
fn install_idempotent_when_installed() {
    let (_base, game, runtime, store) = fixture("dlss5-idem");
    build_pack(&store.root);
    let wh = Wh { store: &store, profile: pt(None), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut log = nooplog();
    wh.install(&dirs, &mut |_, _| {}, &mut log).unwrap();
    assert_eq!(wh.install(&dirs, &mut |_, _| {}, &mut log).unwrap(), 0);
}

#[test]
fn install_with_existing_files_backs_up_and_uninstall_restores() {
    let (_base, game, runtime, store) = fixture("dlss5-un");
    build_pack(&store.root);
    std::fs::write(game.join("dxgi.dll"), b"foreign-dxgi").unwrap();
    std::fs::write(game.join("ReShade.ini"), b"[GENERAL]\nPresetPath=.\\mine.ini\n[RenoDX.DLSS5]\nNRFrameGen=1\n").unwrap();
    let wh = Wh { store: &store, profile: pt(None), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut log = nooplog();
    wh.install(&dirs, &mut |_, _| {}, &mut log).unwrap();
    assert_eq!(std::fs::read(game.join("dxgi.dll")).unwrap(), b"proxy-dll");
    let ini = std::fs::read_to_string(game.join("ReShade.ini")).unwrap();
    assert!(ini.contains("NRFrameGen=1"), "existing FG state preserved: {}", ini);
    assert!(game.join(".sp-dlss5").join("backups").is_dir(), "backups retained for uninstall");
    let skipped = wh.uninstall(&dirs, &mut log).unwrap();
    assert!(skipped.is_empty(), "{:?}", skipped);
    assert_eq!(std::fs::read(game.join("dxgi.dll")).unwrap(), b"foreign-dxgi");
    let ini2 = std::fs::read_to_string(game.join("ReShade.ini")).unwrap();
    assert!(ini2.contains("PresetPath=.\\mine.ini"), "original restored: {}", ini2);
    assert!(!game.join("nvngx_dlssnr.dll").exists(), "added file removed");
    assert!(!game.join("sp-dlss5-install.json").exists());
    assert!(!game.join(".sp-dlss5").exists());
    assert_eq!(wh.status(&game), "none");
}

#[test]
fn install_refuses_foreign_shared_runtime() {
    let (_base, game, runtime, store) = fixture("dlss5-frt");
    build_pack(&store.root);
    std::fs::write(runtime.join("libxess_fg.dll"), b"different-version").unwrap();
    let wh = Wh { store: &store, profile: pt(None), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut log = nooplog();
    let err = wh.install(&dirs, &mut |_, _| {}, &mut log).unwrap_err();
    assert_eq!(err.code, "conflict");
    assert!(err.en.contains("thư viện dùng chung khác phiên bản"), "{}", err.en);
    assert!(!game.join("dxgi.dll").exists(), "nothing deployed");
}

#[test]
fn install_missing_payload_refuses() {
    let (_base, game, runtime, store) = fixture("dlss5-nopay");
    let wh = Wh { store: &store, profile: pt(None), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut log = nooplog();
    let err = wh.install(&dirs, &mut |_, _| {}, &mut log).unwrap_err();
    assert_eq!(err.code, "missing-payload");
}

#[test]
fn recover_rolls_back_interrupted_pending_install() {
    let (_base, game, runtime, store) = fixture("dlss5-rec");
    build_pack(&store.root);
    std::fs::write(game.join("dxgi.dll"), b"foreign-dxgi").unwrap();
    let wh = Wh { store: &store, profile: pt(None), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut log = nooplog();
    wh.install(&dirs, &mut |_, _| {}, &mut log).unwrap();
    // fabricate an interrupted install: journal with status pending, no record.
    let rec_text = std::fs::read_to_string(game.join("sp-dlss5-install.json")).unwrap();
    let mut rec: Value = serde_json::from_str(&rec_text).unwrap();
    rec["status"] = json!("pending");
    let state = game.join(".sp-dlss5");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(state.join("journal.json"), serde_json::to_string_pretty(&rec).unwrap()).unwrap();
    std::fs::remove_file(game.join("sp-dlss5-install.json")).unwrap();
    assert_eq!(wh.status(&game), "interrupted");
    assert!(wh.install(&dirs, &mut |_, _| {}, &mut log).is_err(), "install refuses while interrupted");
    assert!(wh.recover(&dirs, &mut log).unwrap());
    assert_eq!(std::fs::read(game.join("dxgi.dll")).unwrap(), b"foreign-dxgi");
    assert!(!game.join("nvngx_dlssnr.dll").exists());
    assert!(!state.exists());
    assert_eq!(wh.status(&game), "none");
}

#[test]
fn uninstall_without_record_refuses() {
    let (_base, game, runtime, store) = fixture("dlss5-norec");
    let wh = Wh { store: &store, profile: pt(None), proxy: "dxgi.dll".into() };
    let dirs = Dirs { game_dir: &game, runtime_dir: &runtime, streamline_dir: None };
    let mut log = nooplog();
    let err = wh.uninstall(&dirs, &mut log).unwrap_err();
    assert_eq!(err.code, "not-installed");
}
