//! Install-time conflict detection tests: the staged containers of the incoming
//! mod must be indexed together with the enabled library mods so asset overlaps
//! are detected before anything is written (Electron parity: `_wsModConflicts`).

use super::inspect::inspect_path;
use super::plan::{finalize_plan_conflicts, plan, GameLayout2};
use super::tests::{extractor_for, make_game, make_zip, plan_ctx, tmpdir};
use std::collections::BTreeMap;
use std::path::Path;

/// An enabled library mod: valid pak set in the library plus the identical
/// deployed copy under SilverPalaceMods (non-hot default). The `.utoc` bytes
/// carry the given asset names so the latin1 index scan can find them.
fn add_enabled_mod(game: &GameLayout2, name: &str, stem: &str, assets: &[&str]) {
    let mut utoc = Vec::new();
    utoc.extend_from_slice(b"utoc-mock-header");
    for a in assets {
        utoc.extend_from_slice(a.as_bytes());
        utoc.push(0);
    }
    let files: Vec<(String, Vec<u8>)> = vec![
        (format!("{}.pak", stem), b"pakdata-pak".to_vec()),
        (format!("{}.ucas", stem), b"pakdata-ucas".to_vec()),
        (format!("{}.utoc", stem), utoc),
    ];
    let lib_mod = game.library().join(name);
    std::fs::create_dir_all(&lib_mod).unwrap();
    for (fname, bytes) in &files {
        std::fs::write(lib_mod.join(fname), bytes).unwrap();
    }
    // non-hot deployed copy: SilverPalaceMods/<name>/<files> byte-identical
    let dep = game
        .root
        .join("SilverPalace")
        .join("Content")
        .join("Paks")
        .join("SilverPalaceMods")
        .join(name);
    std::fs::create_dir_all(&dep).unwrap();
    for (fname, bytes) in &files {
        std::fs::write(dep.join(fname), bytes).unwrap();
    }
}

/// zip whose pak set carries the given asset names in the utoc.
fn pak_zip_assets(dir: &Path, name: &str, stem: &str, assets: &[&str]) -> std::path::PathBuf {
    let mut utoc = Vec::new();
    utoc.extend_from_slice(b"utoc-mock-header");
    for a in assets {
        utoc.extend_from_slice(a.as_bytes());
        utoc.push(0);
    }
    let zp = dir.join(format!("{}.zip", name));
    make_zip(
        &zp,
        &[
            (&format!("{}.pak", stem), b"pakdata-pak"),
            (&format!("{}.ucas", stem), b"pakdata-ucas"),
            (&format!("{}.utoc", stem), &utoc),
        ],
    );
    zp
}

#[test]
fn finalize_plan_detects_conflict_with_enabled_mod() {
    let base = tmpdir("fpc1");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    add_enabled_mod(&game, "ExistingMod", "Existing_10_P", &["SK_Munin_Body.uasset"]);
    let zp = pak_zip_assets(&base, "incoming", "Incoming_50_P", &["SK_Munin_Body.uasset"]);
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let mut pl = plan(&package, &BTreeMap::new(), &game, "Incoming", &pctx).unwrap();
    let ex = extractor_for(&zp);
    finalize_plan_conflicts(&mut pl, &ex, &game, &ud).unwrap();
    assert_eq!(pl.conflicts["status"], "yes", "conflict expected: {}", pl.conflicts);
    let groups = pl.conflicts["groups"].as_array().expect("groups array");
    assert_eq!(groups.len(), 1, "exactly one conflict group: {}", pl.conflicts);
    let stems: Vec<String> = groups[0]["mods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["stem"].as_str().unwrap_or("").to_string())
        .collect();
    assert!(stems.iter().any(|s| s == "Existing_10_P"), "existing in group: {:?}", stems);
    assert!(stems.iter().any(|s| s == "Incoming_50_P"), "incoming in group: {:?}", stems);
    assert_eq!(groups[0]["winner"].as_str().unwrap_or(""), "Incoming_50_P", "higher priority wins");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn finalize_plan_no_conflict_when_disjoint_assets() {
    let base = tmpdir("fpc2");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    add_enabled_mod(&game, "ExistingMod", "Existing_10_P", &["SK_Munin_Body.uasset"]);
    let zp = pak_zip_assets(&base, "incoming", "Incoming_50_P", &["SK_Flora_Hair.uasset"]);
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let mut pl = plan(&package, &BTreeMap::new(), &game, "Incoming", &pctx).unwrap();
    let ex = extractor_for(&zp);
    finalize_plan_conflicts(&mut pl, &ex, &game, &ud).unwrap();
    assert_eq!(pl.conflicts["status"], "no", "no conflict expected: {}", pl.conflicts);
    let groups = pl.conflicts["groups"].as_array().expect("groups array");
    assert!(groups.is_empty(), "no groups: {}", pl.conflicts);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn finalize_plan_does_not_self_conflict_on_replace() {
    let base = tmpdir("fpc3");
    let game = make_game(&base);
    let ud = base.join("ud");
    std::fs::create_dir_all(&ud).unwrap();
    // the library already carries "ExistingMod"; an update archive for the SAME
    // mod name must not conflict with itself
    add_enabled_mod(&game, "ExistingMod", "Existing_10_P", &["SK_Munin_Body.uasset"]);
    let zp = pak_zip_assets(&base, "update", "Existing_99_P", &["SK_Munin_Body.uasset"]);
    let package = inspect_path(&zp).unwrap();
    let pctx = plan_ctx(&ud);
    let mut pl = plan(&package, &BTreeMap::new(), &game, "ExistingMod", &pctx).unwrap();
    let ex = extractor_for(&zp);
    finalize_plan_conflicts(&mut pl, &ex, &game, &ud).unwrap();
    assert_eq!(pl.conflicts["status"], "no", "self-conflict must not happen: {}", pl.conflicts);
    let groups = pl.conflicts["groups"].as_array().expect("groups array");
    assert!(groups.is_empty(), "no groups on self-replace: {}", pl.conflicts);
    let _ = std::fs::remove_dir_all(&base);
}
