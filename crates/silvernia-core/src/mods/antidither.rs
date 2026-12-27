//! `K()` — the bundled Anti-Dither PAK injection after loader enable
//! (Electron 1.7.6.11): imports the verified payload from resources/anti-dither
//! into `<library>/功能 Mod/功能-反虚化v1.1`, enables it, and writes the
//! `<game>/.sp-anti-dither-added` marker. Every step is hash-verified and the
//! copies go through run_tx; a payload hash mismatch bails silently before the
//! marker write, exactly as Electron.

use super::everlight::Resources;
use super::ti::sha256_file;
use super::tiops::TiEnv;
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::json;
use std::path::{Path, PathBuf};

pub const AD_NAME: &str = "功能-反虚化v1.1";
pub const AD_STEM: &str = "Anticensor_999_P";
pub const AD_GROUP: &str = "功能 Mod";
pub const AD_MARKER: &str = ".sp-anti-dither-added";

/// filename → sha256, exactly the bundle's JM table.
pub const AD_FILES: [(&str, &str); 4] = [
    ("Anticensor_999_P.pak", "75e7144577253917f6da7312ef5e585b12fb728226a22b0938323751a6b555cd"),
    ("Anticensor_999_P.ucas", "9b804955904bf6e9f99e7a2667f1a1dba00dc214a9e99b4eea28e1cce290fb70"),
    ("Anticensor_999_P.utoc", "eae0640fc611671fb79502cd02166ac0ed4578e7d613a3f976264dfe701d500c"),
    ("preview_SP.png", "10c4d27cf7fa6c55d327df730e9c01a79ec70502fb6cd3a20f96dbf4aceef4ae"),
];

/// Returns true when the pak was injected+enabled this call.
pub fn inject(ti: &TiEnv, run: &TxRun, resources: &Resources) -> ModsResult<bool> {
    let game_root = ti.game_root();
    let library = ti.library_path();
    let marker = game_root.join(AD_MARKER);
    if super::ti::lexists(&marker) {
        return Ok(false);
    }
    // name/stem clash scan over library + deployed trees (the scan/unmanaged
    // equivalent, structurally: any item dir with the same name in either tree)
    let grp_lib = library.join(AD_GROUP).join(AD_NAME);
    let dep = ti.deployed_root().join(AD_GROUP).join(AD_NAME);
    let stem_clash = ti.stem_clash(AD_STEM, AD_NAME)?;
    if stem_clash || super::ti::lexists(&grp_lib) || super::ti::lexists(&dep) {
        write_marker(&marker);
        return Ok(false);
    }
    let src_dir = resources.root.join("anti-dither");
    // verify every payload hash first; any mismatch/absence bails silently
    // (Electron returns before the marker write).
    let mut verified: Vec<(PathBuf, String)> = Vec::new();
    for (fname, want) in AD_FILES {
        let f = src_dir.join(fname);
        let got = sha256_file(&f).unwrap_or_default();
        if got != want {
            return Ok(false);
        }
        verified.push((f, want.to_string()));
    }
    // Dt: copy the pak-set + preview into the library group folder via run_tx
    let mut ops = vec![FsOp::MkDir { path: grp_lib.clone() }];
    for (f, sha) in &verified {
        ops.push(FsOp::CopyVerified { from: f.clone(), to: grp_lib.join(f.file_name().unwrap()), sha256: sha.clone() });
    }
    run_tx(run, &ops, json!({"anti-dither": true}), json!({"kind": "import", "name": AD_NAME}))?;
    // b(_, {stem, folder}): enable it
    ti.enable(AD_NAME, Some((AD_STEM, AD_GROUP)))?;
    write_marker(&marker);
    Ok(true)
}

fn write_marker(marker: &Path) {
    if super::has_reparse_ancestor_or_target(marker) {
        return;
    }
    // wx semantics: never overwrite an existing marker
    if super::ti::lexists(marker) {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).create_new(true).open(marker) {
        let _ = f.write_all(AD_STEM.as_bytes());
    }
}

pub fn invariant_check() -> ModsResult<()> {
    if AD_FILES[0].0 != format!("{}.pak", AD_STEM) {
        return Err(ModsError::Invalid("ad table".into()));
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invariant_check_and_ad_files_table_valid() {
        assert!(invariant_check().is_ok(), "invariant holds");
        assert_eq!(AD_FILES.len(), 4, "pak+ucas+utoc+preview");
        for (fname, sha) in AD_FILES {
            assert_eq!(sha.len(), 64, "{} sha len", fname);
            assert!(sha.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{} lowercase hex", fname);
        }
    }

    #[test]
    fn write_marker_creates_once_and_never_overwrites() {
        let dir = crate::testutil::unique_dir("antidither-marker");
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join(AD_MARKER);

        // first call creates with AD_STEM contents
        write_marker(&marker);
        assert!(marker.exists(), "marker created");
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), AD_STEM);

        // overwrite externally, second call must not clobber (wx / create_new semantics)
        std::fs::write(&marker, "custom").unwrap();
        write_marker(&marker);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "custom", "never overwritten");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
