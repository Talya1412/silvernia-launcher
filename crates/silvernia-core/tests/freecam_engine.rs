//! Integration tests for the FreeCamDither deployment engine (`CM`/`pM` port).
//! Synthetic fixtures: a fake game root with SilverPalace/Binaries/Win64 and a
//! synthetic resources tree mirroring the bundled freecam-dither payload.

use serde_json::json;
use silvernia_core::writes::gfx::freecam;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-freecam-test-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Build a synthetic game root: `<root>/SilverPalace/Binaries/Win64` exists.
fn make_game_root(base: &Path) -> PathBuf {
    let root = base.join("game");
    let bin = root.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin).unwrap();
    root
}

fn bin_dir(root: &Path) -> PathBuf {
    root.join("SilverPalace").join("Binaries").join("Win64")
}

const BUNDLED_INI: &str = "; FreeCamDither default config\r\nkey_toggle=F9\r\nkey_dither=F8\r\nkey_lock=F11\r\nkey_forward=UP\r\nkey_back=DOWN\r\nkey_left=LEFT\r\nkey_right=RIGHT\r\nkey_up=SPACE\r\nkey_down=LCTRL\r\nkey_fast=SHIFT\r\nsensitivity=0.1\r\nspeed=600\r\nfast=4\r\nanti_dither=1\r\nkeyboard_hook=1\r\n";

/// Build a synthetic resources tree `<res>/freecam-dither/...` mirroring the
/// real bundle layout. Returns the resources dir.
fn make_resources(base: &Path) -> PathBuf {
    let res = base.join("resources");
    let fd = res.join("freecam-dither");
    for rel in freecam::BASE_FILES {
        let p = fd.join(rel.replace('/', "\\"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, format!("binary-{}", rel)).unwrap();
    }
    for rel in freecam::MOD_FILES {
        let p = fd.join("ue4ss").join("Mods").join(freecam::MOD_NAME).join(rel.replace('/', "\\"));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, format!("modfile-{}", rel)).unwrap();
    }
    let ini = fd.join("ue4ss").join("Mods").join(freecam::MOD_NAME).join("freecam.ini");
    std::fs::write(&ini, BUNDLED_INI).unwrap();
    res
}

fn valid_input() -> serde_json::Value {
    json!({
        "key_toggle": "F9",
        "key_dither": "F8",
        "key_lock": "F11",
        "key_forward": "UP",
        "key_back": "DOWN",
        "key_left": "LEFT",
        "key_right": "RIGHT",
        "key_up": "SPACE",
        "key_down": "LCTRL",
        "key_fast": "SHIFT",
        "sensitivity": 0.1,
        "speed": 600,
        "fast": 4,
        "anti_dither": true,
        "keyboard_hook": true,
    })
}

fn sha(p: &Path) -> String {
    silvernia_core::deploy::file_sha256(p).unwrap()
}

#[test]
fn enable_and_disable_clean_roundtrip() {
    let base = unique_dir("roundtrip");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);

    // enable on a clean tree
    let r = freecam::set_freecam_dither(&root, &res, true, None, false).expect("enable should succeed");
    assert!(r.enabled);
    assert!(r.saved_ini.is_none());

    // every base file deployed byte-identical
    for rel in freecam::BASE_FILES {
        let target = bin.join(rel.replace('/', "\\"));
        assert!(target.is_file(), "missing deployed {}", rel);
        let source = res.join("freecam-dither").join(rel.replace('/', "\\"));
        assert_eq!(sha(&target), sha(&source), "{} content mismatch", rel);
    }
    // mod files deployed
    let mod_dir = bin.join("ue4ss").join("Mods").join(freecam::MOD_NAME);
    for rel in freecam::MOD_FILES {
        assert!(mod_dir.join(rel.replace('/', "\\")).is_file(), "missing mod file {}", rel);
    }
    // ini is the bundled default
    let ini = std::fs::read_to_string(mod_dir.join("freecam.ini")).unwrap();
    assert_eq!(ini, BUNDLED_INI);
    // mods.txt has exactly the enable line with CRLF
    let mods_txt = std::fs::read_to_string(bin.join("ue4ss").join("Mods").join("mods.txt")).unwrap();
    assert_eq!(mods_txt, "FreeCamDither : 1\r\n");
    // record exists with all base files
    let rec_text = std::fs::read_to_string(bin.join("ue4ss").join(freecam::RECORD_FILE)).unwrap();
    let rec: serde_json::Value = serde_json::from_str(&rec_text).unwrap();
    assert_eq!(rec.get("schemaVersion").and_then(|v| v.as_i64()), Some(1));
    let added: Vec<&str> = rec.get("addedBase").unwrap().as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    assert_eq!(added.len(), freecam::BASE_FILES.len());
    assert!(freecam::is_installed(&root));

    // disable
    let r2 = freecam::set_freecam_dither(&root, &res, false, None, false).expect("disable should succeed");
    assert!(!r2.enabled);
    // saved ini returned (it was the bundled one we deployed)
    assert_eq!(r2.saved_ini.as_deref(), Some(BUNDLED_INI));
    // everything removed: mod dir, base files, mods.txt, record
    assert!(!mod_dir.exists());
    for rel in freecam::BASE_FILES {
        assert!(!bin.join(rel.replace('/', "\\")).exists(), "{} should be removed", rel);
    }
    assert!(!bin.join("ue4ss").exists(), "ue4ss dir should be pruned when empty");
    assert!(!freecam::is_installed(&root));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn foreign_dwmapi_preserved_across_enable_disable() {
    let base = unique_dir("foreign");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);

    // pre-existing foreign dwmapi.dll
    std::fs::write(bin.join("dwmapi.dll"), b"FOREIGN-DLL-BYTES").unwrap();

    freecam::set_freecam_dither(&root, &res, true, None, false).expect("enable");
    // foreign file NOT overwritten
    assert_eq!(std::fs::read(bin.join("dwmapi.dll")).unwrap(), b"FOREIGN-DLL-BYTES");

    freecam::set_freecam_dither(&root, &res, false, None, false).expect("disable");
    // foreign file NOT deleted
    assert_eq!(std::fs::read(bin.join("dwmapi.dll")).unwrap(), b"FOREIGN-DLL-BYTES");
    // other files we added are gone
    assert!(!bin.join("ue4ss").join("UE4SS.dll").exists());

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn other_ue4ss_mod_preserves_base_on_disable() {
    let base = unique_dir("othermod");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);

    // another mod dir exists before enabling
    let other = bin.join("ue4ss").join("Mods").join("SomeOtherMod");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("dummy.lua"), "-- other").unwrap();

    freecam::set_freecam_dither(&root, &res, true, None, false).expect("enable");
    freecam::set_freecam_dither(&root, &res, false, None, false).expect("disable");

    // FreeCamDither mod dir removed
    assert!(!bin.join("ue4ss").join("Mods").join(freecam::MOD_NAME).exists());
    // other mod dir still there
    assert!(other.join("dummy.lua").is_file());
    // base files NOT removed because other mods exist
    assert!(bin.join("ue4ss").join("UE4SS.dll").is_file(), "UE4SS base must survive when other mods present");
    // mods.txt rewritten without the FreeCamDither line
    let mods_txt = std::fs::read_to_string(bin.join("ue4ss").join("Mods").join("mods.txt")).unwrap();
    assert!(!mods_txt.to_lowercase().contains("freecamdither"));
    assert!(!freecam::is_installed(&root));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn save_config_uninstalled_then_installed_memo_roundtrip() {
    let base = unique_dir("memo");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);

    let mut input = valid_input();
    input["key_toggle"] = json!("F5");
    input["speed"] = json!(800);
    input["anti_dither"] = json!(false);

    // save BEFORE install: expect saved_ini returned, installed=false
    let r = freecam::save_freecam_config(&root, Some(&res), &input, None).expect("save uninstalled");
    assert!(r.saved_ini.is_some(), "must return memo ini text when not installed");
    assert_eq!(r.config.get("installed").and_then(|v| v.as_bool()), Some(false));
    let memo_ini = r.saved_ini.clone().unwrap();
    assert!(memo_ini.contains("key_toggle=F5"), "memo ini must carry the new key, got: {}", memo_ini);
    assert!(memo_ini.contains("speed=800"));
    assert!(memo_ini.contains("anti_dither=0"));
    assert!(memo_ini.ends_with("\r\n"));
    // bundled defaults preserved for untouched values
    assert!(memo_ini.contains("key_dither=F8"));
    // nothing written into the game tree
    assert!(!bin.join("ue4ss").exists());

    // enable WITH the memo ini: game ini must be the memo content, not bundled
    let r2 = freecam::set_freecam_dither(&root, &res, true, Some(&memo_ini), false).expect("enable");
    assert!(r2.enabled);
    let mod_dir = bin.join("ue4ss").join("Mods").join(freecam::MOD_NAME);
    let on_disk = std::fs::read_to_string(mod_dir.join("freecam.ini")).unwrap();
    assert_eq!(on_disk, memo_ini);

    // save WHILE installed: writes in place, no saved_ini returned
    let mut input2 = valid_input();
    input2["key_toggle"] = json!("F6");
    let r3 = freecam::save_freecam_config(&root, Some(&res), &input2, None).expect("save installed");
    assert!(r3.saved_ini.is_none());
    assert_eq!(r3.config.get("installed").and_then(|v| v.as_bool()), Some(true));
    let on_disk2 = std::fs::read_to_string(mod_dir.join("freecam.ini")).unwrap();
    assert!(on_disk2.contains("key_toggle=F6"), "in-place update, got: {}", on_disk2);
    // comment line preserved
    assert!(on_disk2.contains("; FreeCamDither default config"));

    // read_dither_state parsing
    let state = mod_dir.join("dither_state.txt");
    std::fs::write(&state, "1\r\n").unwrap();
    assert_eq!(freecam::read_dither_state(&bin), Some(true));
    std::fs::write(&state, "0").unwrap();
    assert_eq!(freecam::read_dither_state(&bin), Some(false));
    std::fs::write(&state, "2").unwrap();
    assert_eq!(freecam::read_dither_state(&bin), None);
    std::fs::write(&state, "1\r\n\r\n").unwrap();
    assert_eq!(freecam::read_dither_state(&bin), None, "double newline must not parse");
    std::fs::remove_file(&state).ok();

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn save_config_rejects_invalid_inputs() {
    let base = unique_dir("reject");
    let root = make_game_root(&base);
    let res = make_resources(&base);

    let bad_key = {
        let mut v = valid_input();
        v["key_toggle"] = json!("@@");
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &bad_key, None).unwrap_err();
    assert_eq!(err.code, "io");
    let issues: serde_json::Value = serde_json::from_str(&err.zh).unwrap();
    assert_eq!(issues[0]["code"], "custom");

    let bad_sens = {
        let mut v = valid_input();
        v["sensitivity"] = json!(2.0);
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &bad_sens, None).unwrap_err();
    assert_eq!(err.code, "io");

    let bad_speed_frac = {
        let mut v = valid_input();
        v["speed"] = json!(100.5);
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &bad_speed_frac, None).unwrap_err();
    assert_eq!(err.code, "io");

    let bad_speed_range = {
        let mut v = valid_input();
        v["speed"] = json!(10);
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &bad_speed_range, None).unwrap_err();
    assert_eq!(err.code, "io");

    let bad_fast = {
        let mut v = valid_input();
        v["fast"] = json!(30);
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &bad_fast, None).unwrap_err();
    assert_eq!(err.code, "io");

    let unknown_field = {
        let mut v = valid_input();
        v["hax"] = json!(true);
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &unknown_field, None).unwrap_err();
    assert_eq!(err.code, "io");
    let issues: serde_json::Value = serde_json::from_str(&err.zh).unwrap();
    assert_eq!(issues[0]["code"], "unrecognized_keys");

    let missing_field = {
        let mut v = valid_input();
        v.as_object_mut().unwrap().remove("key_toggle");
        v
    };
    let err = freecam::save_freecam_config(&root, Some(&res), &missing_field, None).unwrap_err();
    assert_eq!(err.code, "io");
    let issues: serde_json::Value = serde_json::from_str(&err.zh).unwrap();
    assert_eq!(issues[0]["code"], "invalid_type");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn refuses_game_running_and_missing_payload() {
    let base = unique_dir("refuse");
    let root = make_game_root(&base);
    let res = make_resources(&base);

    // game running
    let err = freecam::set_freecam_dither(&root, &res, true, None, true).unwrap_err();
    assert_eq!(err.code, "game-running");

    // missing payload: remove one bundled file
    std::fs::remove_file(res.join("freecam-dither").join("ue4ss").join("UE4SS.dll")).unwrap();
    let err = freecam::set_freecam_dither(&root, &res, true, None, false).unwrap_err();
    assert_eq!(err.code, "missing-payload");

    // invalid game root
    let bogus = base.join("not-a-game");
    std::fs::create_dir_all(&bogus).unwrap();
    let err = freecam::set_freecam_dither(&bogus, &res, true, None, false).unwrap_err();
    assert_eq!(err.code, "invalid-path");
    let err = freecam::save_freecam_config(&bogus, Some(&res), &valid_input(), None).unwrap_err();
    assert_eq!(err.code, "invalid-path");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn ini_parse_and_update_semantics() {
    // comments preserved, spacing preserved, keys replaced in place
    let text = "; header comment\r\nkey_toggle = F9  ; trailing note\r\n\r\nspeed=600\r\nunknown_key=zzz\r\n";
    let parsed = freecam::parse_freecam_ini(Some(text));
    assert_eq!(parsed.key_toggle, "F9");
    assert_eq!(parsed.speed, 600);

    let vals = freecam::FreeCamValues {
        key_toggle: "F3".into(),
        speed: 700,
        anti_dither: false,
        ..Default::default()
    };
    let out = freecam::update_freecam_ini(Some(text), &vals);
    // trailing comment + spacing preserved on replaced line
    assert!(out.contains("key_toggle = F3  ; trailing note"), "got: {}", out);
    assert!(out.contains("speed=700"));
    assert!(out.contains("unknown_key=zzz"));
    assert!(out.contains("; header comment"));
    assert!(out.ends_with("\r\n"));
    // keys missing from the file are appended
    assert!(out.contains("key_dither=F8"));
    assert!(out.contains("anti_dither=0"));

    // empty input -> all keys appended
    let out2 = freecam::update_freecam_ini(None, &vals);
    assert!(out2.contains("key_toggle=F3"));
    assert!(out2.ends_with("\r\n"));

    // mods.txt enable/disable
    assert_eq!(freecam::mods_txt_set("", true), "FreeCamDither : 1\r\n");
    assert_eq!(freecam::mods_txt_set("FreeCamDither : 1\r\n", false), "");
    assert_eq!(
        freecam::mods_txt_set("OtherMod : 1\r\nFreeCamDither : 1\r\n", false),
        "OtherMod : 1\r\n"
    );
    assert_eq!(
        freecam::mods_txt_set("OtherMod : 1\r\n", true),
        "OtherMod : 1\r\nFreeCamDither : 1\r\n"
    );
    assert!(freecam::mods_txt_has_enabled("FreeCamDither : 1\r\n"));
    assert!(!freecam::mods_txt_has_enabled("FreeCamDither : 0\r\n"));
    assert!(freecam::mods_txt_has_enabled("FreeCamDither : 1 ; note\r\n"));
    assert!(freecam::mods_txt_has_other_mods("OtherMod : 1\r\nFreeCamDither : 1\r\n"));
    assert!(!freecam::mods_txt_has_other_mods("FreeCamDither : 1\r\n"));
    assert!(!freecam::mods_txt_has_other_mods("; comment\r\n# comment\r\nFreeCamDither : 1\r\n"));

    // key validation
    for k in ["F9", "F12", "A", "0", "Z", "UP", "LCTRL", "NUMPAD5", "SPACE", "120", "254"] {
        assert!(freecam::is_valid_key(k), "{} should be valid", k);
    }
    for k in ["", "F13", "F0", "@@", "up", "f9", "NUMPAD", "255"] {
        assert!(!freecam::is_valid_key(k), "{} should be invalid", k);
    }
    assert!(freecam::is_valid_key("0"), "single digit 0 valid per [A-Z0-9]");
}

#[test]
fn failed_backup_keeps_deployed_config_and_releases_the_game_lock() {
    let base = unique_dir("backup-failed");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    let ini = bin_dir(&root).join("ue4ss/Mods/FreeCamDither/freecam.ini");
    let before = std::fs::read_to_string(&ini).unwrap();
    let failed = freecam::set_freecam_with_backup(&root, &res, false, None, false, |text| {
        assert_eq!(text, before);
        Err(silvernia_core::writes::gfx::dlss5::P::new("backup", "test", "test"))
    });
    assert_eq!(failed.err().unwrap().code, "backup");
    assert_eq!(std::fs::read_to_string(&ini).unwrap(), before);
    freecam::set_freecam_with_backup(&root, &res, false, None, false, |text| {
        assert_eq!(text, before);
        Ok(())
    }).unwrap();
    assert!(!ini.exists());
    std::fs::remove_dir_all(base).unwrap();
}

// User-owned content may stay in place or be moved to an on-disk backup.
fn contains_preserved_file(dir: &Path, relative: &Path, expected: &[u8]) -> bool {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return false,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        if std::fs::read(path.join(relative)).ok().as_deref() == Some(expected) {
            return true;
        }
    }
    false
}

#[test]
fn disable_preserves_user_files_inside_freecam_directory() {
    let base = unique_dir("disable-user-files");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let mods = bin_dir(&root).join("ue4ss").join("Mods");
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    let dir = mods.join(freecam::MOD_NAME);
    std::fs::create_dir_all(dir.join("user/nested")).unwrap();
    std::fs::write(dir.join("notes.txt"), b"user notes").unwrap();
    std::fs::write(dir.join("user/nested/custom.lua"), b"custom script").unwrap();
    freecam::set_freecam_dither(&root, &res, false, None, false).unwrap();
    assert!(contains_preserved_file(&mods, Path::new("notes.txt"), b"user notes"));
    assert!(contains_preserved_file(&mods, Path::new("user/nested/custom.lua"), b"custom script"));
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn reenable_preserves_user_files_inside_freecam_directory() {
    let base = unique_dir("reenable-user-files");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let mods = bin_dir(&root).join("ue4ss").join("Mods");
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    let dir = mods.join(freecam::MOD_NAME);
    std::fs::create_dir_all(dir.join("user/nested")).unwrap();
    std::fs::write(dir.join("notes.txt"), b"user notes").unwrap();
    std::fs::write(dir.join("user/nested/custom.lua"), b"custom script").unwrap();
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    assert!(contains_preserved_file(&mods, Path::new("notes.txt"), b"user notes"));
    assert!(contains_preserved_file(&mods, Path::new("user/nested/custom.lua"), b"custom script"));
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn disable_preserves_a_modified_previously_deployed_base_dll() {
    let base = unique_dir("modified-base-dll");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let dll = bin_dir(&root).join("dwmapi.dll");
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    std::fs::write(&dll, b"user-modified DLL").unwrap();
    freecam::set_freecam_dither(&root, &res, false, None, false).unwrap();
    assert_eq!(std::fs::read(&dll).unwrap(), b"user-modified DLL");
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn save_rejects_game_lock_contention_without_changing_ini() {
    let base = unique_dir("save-locked");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    let ini = bin.join("ue4ss/Mods/FreeCamDither/freecam.ini");
    let before = std::fs::read(&ini).unwrap();
    let lock = silvernia_core::writes::gfx::orch::GameLock::acquire(&bin).unwrap();
    let mut input = valid_input();
    input["speed"] = json!(1234);
    let result = freecam::save_freecam_config(&root, Some(&res), &input, None);
    assert_eq!(result.expect_err("save must fail while locked").code, "locked");
    assert_eq!(std::fs::read(&ini).unwrap(), before);
    lock.release();
    let _ = std::fs::remove_dir_all(base);
}

#[test]
fn profile_toggle_and_save_preserve_user_settings_and_refuse_corrupt_config() {
    let base = unique_dir("profile-toggle");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let data = base.join("profile");
    std::fs::create_dir_all(&data).unwrap();
    let cfg = data.join("config.json");
    let ini = bin_dir(&root).join("ue4ss/Mods/FreeCamDither/freecam.ini");
    let mut input = valid_input();
    input["speed"] = json!(1250);
    std::fs::write(&cfg, r#"{"custom":42,"games":{}}"#).unwrap();
    freecam::save_for_profile(&root, Some(&res), &data, &input).unwrap();
    freecam::toggle_for_profile(&root, &res, &data, true, false).unwrap();
    assert!(std::fs::read_to_string(&ini).unwrap().contains("speed=1250"));
    input["speed"] = json!(1570);
    freecam::save_for_profile(&root, Some(&res), &data, &input).unwrap();
    freecam::toggle_for_profile(&root, &res, &data, false, false).unwrap();
    assert!(!ini.exists());
    let persisted = std::fs::read_to_string(&cfg).unwrap();
    assert_eq!(serde_json::from_str::<serde_json::Value>(&persisted).unwrap()["custom"], 42);
    freecam::toggle_for_profile(&root, &res, &data, true, false).unwrap();
    let original = std::fs::read_to_string(&ini).unwrap();
    assert!(original.contains("speed=1570"));
    for broken in ["{", r#"{"games":false}"#] {
        std::fs::write(&cfg, broken).unwrap();
        let err = freecam::toggle_for_profile(&root, &res, &data, false, false).unwrap_err();
        assert_eq!(err.code, "config");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), broken);
        assert_eq!(std::fs::read_to_string(&ini).unwrap(), original);
    }
    std::fs::write(&cfg, persisted).unwrap();
    freecam::toggle_for_profile(&root, &res, &data, false, false).unwrap();
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn failed_staging_restores_base_files_and_record() {
    let base = unique_dir("staging-failure");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);
    let bad = res.join("freecam-dither/ue4ss/Mods/FreeCamDither/spfc.dll");
    std::fs::remove_file(&bad).unwrap();
    std::fs::create_dir(&bad).unwrap();
    std::fs::write(bin.join("dwmapi.dll"), b"previous").unwrap();
    assert!(freecam::set_freecam_dither(&root, &res, true, None, false).is_err());
    assert_eq!(std::fs::read(bin.join("dwmapi.dll")).unwrap(), b"previous");
    assert!(!bin.join("ue4ss/UE4SS.dll").exists());
    assert!(!bin.join("ue4ss").join(freecam::RECORD_FILE).exists());
    assert!(!bin.join("ue4ss/Mods/FreeCamDither").exists());
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn standalone_disable_never_discards_a_custom_ini_without_a_backup() {
    let base = unique_dir("custom-ini");
    let root = make_game_root(&base);
    let res = make_resources(&base);
    let bin = bin_dir(&root);
    freecam::set_freecam_dither(&root, &res, true, None, false).unwrap();
    let ini = bin.join("ue4ss/Mods/FreeCamDither/freecam.ini");
    let text = "; custom settings\r\nspeed=1620\r\n";
    std::fs::write(&ini, text).unwrap();
    let failure = freecam::set_freecam_dither(&root, &res, false, None, false).unwrap_err();
    assert_eq!(failure.code, "backup");
    assert_eq!(std::fs::read_to_string(&ini).unwrap(), text);
    freecam::set_freecam_dither(&root, &res, false, Some(text), false).unwrap();
    assert!(!ini.exists());
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn saves_to_distinct_games_do_not_clobber_a_shared_profile() {
    let base = unique_dir("shared-profile");
    let data = base.join("profile");
    let res = make_resources(&base);
    let games: Vec<_> = (0..8).map(|i| make_game_root(&base.join(i.to_string()))).collect();
    let barrier = std::sync::Barrier::new(games.len());
    std::thread::scope(|scope| {
        for root in &games {
            scope.spawn(|| {
                barrier.wait();
                freecam::save_for_profile(root, Some(&res), &data, &valid_input()).unwrap();
            });
        }
    });
    let cfg = silvernia_core::writes::gfx::orch::MsConfig::load(&data);
    for root in &games {
        assert!(cfg.memo_get(&root.to_string_lossy(), "freeCamIni").is_some());
    }
    std::fs::remove_dir_all(base).unwrap();
}
