//! Integration tests for the MFG 6x install/uninstall port (`writes::gfx::mfg6x`).

use serde_json::json;
use silvernia_core::writes::gfx::mfg6x;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-mfg-test-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn bin_dir(root: &Path) -> PathBuf {
    root.join("SilverPalace").join("Binaries").join("Win64")
}

fn make_mfg_resources(base: &Path) -> PathBuf {
    let res = base.join("resources");
    let mfg = res.join("mfg6x");
    let files = [
        "SilverPalace/Binaries/Win64/renodx-mfgunlock.addon64",
        "SilverPalace/Binaries/Win64/MFGAdaUnlock.ini",
        "SilverPalace/Binaries/Win64/dlss5-nr.addon64",
        "Engine/Plugins/SilverPalace/StreamlineCore/Binaries/ThirdParty/Win64/sl.interposer.dll",
        "Engine/Plugins/SilverPalace/StreamlineCore/Binaries/ThirdParty/Win64/sl.nvngx.dll",
    ];
    for rel in files {
        let p = mfg.join(rel.replace('/', "\\"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, format!("mfg-payload-{}", rel)).unwrap();
    }
    res
}

fn make_game_root(base: &Path) -> PathBuf {
    let root = base.join("game");
    let bin = bin_dir(&root);
    std::fs::create_dir_all(&bin).unwrap();
    root
}

fn sha(p: &Path) -> String {
    silvernia_core::status::sha256_file(p)
}

#[test]
fn install_and_uninstall_roundtrip_with_backup() {
    let base = unique_dir("roundtrip");
    let root = make_game_root(&base);
    let res = make_mfg_resources(&base);
    let bin = bin_dir(&root);
    std::fs::write(bin.join("nvngx_dlssnr.dll"), b"nr-runtime").unwrap();
    std::fs::write(bin.join("renodx-mfgunlock.addon64"), b"OLD-USER-ADDON").unwrap();
    std::fs::write(bin.join("ReShade.ini"), "[GENERAL]\r\nPresetPath=test.ini\r\n").unwrap();

    let mc = mfg6x::MfgCtx {
        game_root: &root,
        bin_dir: &bin,
        resources_dir: &res,
        game_running: false,
    };
    mfg6x::install_files(&mc).expect("install");

    let deployed = bin.join("renodx-mfgunlock.addon64");
    assert!(deployed.is_file());
    assert_eq!(
        sha(&deployed),
        sha(&res.join("mfg6x").join("SilverPalace").join("Binaries").join("Win64").join("renodx-mfgunlock.addon64"))
    );
    assert!(bin.join("dlss5-nr.addon64").is_file(), "nr addon must deploy when NR present");

    let ptr = std::fs::read_to_string(root.join("_Backups").join("latest-mfg6x-backup.txt")).unwrap();
    let bdir = PathBuf::from(ptr.trim());
    assert!(bdir.is_dir());
    let manifest_text = std::fs::read_to_string(bdir.join("backup-manifest.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest_text).unwrap();
    let backed: Vec<&str> = manifest["backedUp"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert!(backed.contains(&"SilverPalace/Binaries/Win64/renodx-mfgunlock.addon64"), "old user addon backed up");
    assert!(backed.contains(&"SilverPalace/Binaries/Win64/ReShade.ini"));
    let backup_addon = std::fs::read(bdir.join("SilverPalace").join("Binaries").join("Win64").join("renodx-mfgunlock.addon64")).unwrap();
    assert_eq!(backup_addon, b"OLD-USER-ADDON");

    let ini = std::fs::read_to_string(bin.join("ReShade.ini")).unwrap();
    assert!(ini.contains("[RenoDX.MFGUnlock]"), "got: {}", ini);
    assert!(ini.contains("Enabled=1"), "got: {}", ini);
    assert!(ini.contains("ForceMultiplier=6"));
    assert!(ini.contains("ReflexVrrHeadroomBasisPoints=300"));
    assert!(ini.contains("[RenoDX.DLSS5]"));
    assert!(ini.contains("NRResolutionScale=0.50"));

    mfg6x::uninstall(&mc).expect("uninstall");
    let restored = std::fs::read(bin.join("renodx-mfgunlock.addon64")).unwrap();
    assert_eq!(restored, b"OLD-USER-ADDON", "original user file restored from backup");
    assert!(!bin.join("dlss5-nr.addon64").exists(), "added file removed on uninstall");
    assert!(!root.join("_Backups").join("latest-mfg6x-backup.txt").exists());

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn skips_dlss5_nr_addon_when_nr_absent_and_includes_when_present() {
    let base = unique_dir("nrfilter");
    let root = make_game_root(&base);
    let res = make_mfg_resources(&base);
    let bin = bin_dir(&root);

    let mc = mfg6x::MfgCtx {
        game_root: &root,
        bin_dir: &bin,
        resources_dir: &res,
        game_running: false,
    };
    mfg6x::install_files(&mc).expect("install without nr");
    assert!(!bin.join("dlss5-nr.addon64").exists(), "nr addon skipped when NR runtime absent");
    assert!(bin.join("renodx-mfgunlock.addon64").is_file(), "other payloads still deploy");

    let base2 = unique_dir("nrfilter2");
    let root2 = make_game_root(&base2);
    let res2 = make_mfg_resources(&base2);
    let bin2 = bin_dir(&root2);
    std::fs::write(bin2.join("dlss5-nr.addon64"), b"existing-nr").unwrap();
    let mc2 = mfg6x::MfgCtx {
        game_root: &root2,
        bin_dir: &bin2,
        resources_dir: &res2,
        game_running: false,
    };
    mfg6x::install_files(&mc2).expect("install with nr");
    let after = std::fs::read(bin2.join("dlss5-nr.addon64")).unwrap();
    assert_eq!(after, b"mfg-payload-SilverPalace/Binaries/Win64/dlss5-nr.addon64", "nr addon replaced by bundle version when NR present");

    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&base2);
}

#[test]
fn uninstall_discovers_latest_backup_and_falls_back_without_manifest() {
    let base = unique_dir("discover");
    let root = make_game_root(&base);
    let res = make_mfg_resources(&base);
    let bin = bin_dir(&root);
    std::fs::write(bin.join("nvngx_dlssnr.dll"), b"nr").unwrap();
    std::fs::write(bin.join("renodx-mfgunlock.addon64"), b"USER-BYTES").unwrap();

    let mc = mfg6x::MfgCtx {
        game_root: &root,
        bin_dir: &bin,
        resources_dir: &res,
        game_running: false,
    };
    mfg6x::install_files(&mc).expect("install");
    std::fs::remove_file(root.join("_Backups").join("latest-mfg6x-backup.txt")).unwrap();
    mfg6x::uninstall(&mc).expect("uninstall via scan");
    assert_eq!(std::fs::read(bin.join("renodx-mfgunlock.addon64")).unwrap(), b"USER-BYTES");

    let base2 = unique_dir("fallback");
    let root2 = make_game_root(&base2);
    let res2 = make_mfg_resources(&base2);
    let bin2 = bin_dir(&root2);
    std::fs::write(bin2.join("renodx-mfgunlock.addon64"), b"payload").unwrap();
    std::fs::write(bin2.join("MFGAdaUnlock.ini"), b"ini").unwrap();
    std::fs::write(bin2.join("ReShade.ini"), "[RenoDX.MFGUnlock]\r\nEnabled=1\r\n").unwrap();
    let mc2 = mfg6x::MfgCtx {
        game_root: &root2,
        bin_dir: &bin2,
        resources_dir: &res2,
        game_running: false,
    };
    mfg6x::uninstall(&mc2).expect("fallback uninstall");
    assert!(!bin2.join("renodx-mfgunlock.addon64").exists());
    assert!(!bin2.join("MFGAdaUnlock.ini").exists());
    let ini = std::fs::read_to_string(bin2.join("ReShade.ini")).unwrap();
    assert!(ini.contains("Enabled=0"), "got: {}", ini);

    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&base2);
}

#[test]
fn timestamp_format_and_json_stringify4() {
    let ts = mfg6x::utc_timestamp_14();
    assert_eq!(ts.len(), 14);
    assert!(ts.chars().all(|c| c.is_ascii_digit()));
    let s = mfg6x::json_stringify4(&json!({"a": 1, "b": [true]}));
    assert!(s.contains("    \"a\": 1"), "{}", s);
}
