//! Integration tests for sp:presets:* (`writes::gfx::presetops`).

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::writes::gfx::{filterops, orch, presetops};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-presets-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup(base: &Path) -> (orch::GfxPaths, PathBuf, PathBuf, PathBuf) {
    let ud = base.join("userdata");
    let game = base.join("game");
    let bin = game.join("SilverPalace").join("Binaries").join("Win64");
    let user_dir = base.join("presets");
    let shared_dir = base.join("shared");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&ud).unwrap();
    (orch::GfxPaths::for_user_data(&ud), bin, user_dir, shared_dir)
}

fn write_reshade(bin: &Path, dlss5_body: &str) {
    std::fs::write(
        bin.join("ReShade.ini"),
        format!("[GENERAL]\r\nPresetPath=.\\DLSS5-XeFG-ReShade\\Presets\\Disabled.ini\r\n\r\n[RenoDX.DLSS5]\r\n{}\r\n", dlss5_body),
    )
    .unwrap();
}

#[test]
fn save_current_dlss5_and_full_roundtrip() {
    let base = unique_dir("savecur");
    let (paths, bin, user_dir, shared_dir) = setup(&base);
    write_reshade(&bin, "NRStyle=2\r\nNRToggleKey=35,0,0,0\r\nNRUiRenderer=1\r\nNRPasses=2\r\nUiLanguage=0\r\n");

    let host = RecordingHost::new();
    let fctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin),
        game_running: false,
    };
    let pctx = presetops::PresetOpsCtx {
        filters: &fctx,
        user_dir,
        shared_dir,
        engine: Some("dlss5".into()),
        max_multiplier: 4,
    };
    let ev = orch::Events::noop();

    let arg = json!({"kind":"dlss5","name":"My Preset","note":"ghi chú","author":"me"});
    let res = presetops::save_current(&pctx, &ev, &arg).expect("save_current");
    let preset = res.get("preset").expect("preset key");
    assert_eq!(preset.get("name").and_then(|v| v.as_str()), Some("My Preset"));
    assert_eq!(preset.get("kind").and_then(|v| v.as_str()), Some("dlss5"));
    assert_eq!(preset.get("source").and_then(|v| v.as_str()), Some("user"));
    let id = preset.get("id").and_then(|v| v.as_str()).unwrap();
    assert!(id.starts_with("dlss5/"));

    let fp = preset.get("filePath").and_then(|v| v.as_str()).unwrap();
    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fp).unwrap()).unwrap();
    let dlss5 = written.get("dlss5").and_then(|v| v.as_object()).unwrap();
    assert!(dlss5.contains_key("NRStyle"));
    assert!(!dlss5.contains_key("NRToggleKey"));
    assert!(!dlss5.contains_key("NRUiRenderer"));
    assert!(!dlss5.contains_key("UiLanguage"));
    assert!(dlss5.contains_key("NRPasses"));
    assert_eq!(written.get("note").and_then(|v| v.as_str()), Some("ghi chú"));

    let res2 = presetops::save_current(&pctx, &ev, &arg).expect("save collision");
    let id2 = res2.get("preset").and_then(|p| p.get("id")).and_then(|v| v.as_str()).unwrap();
    assert!(id2.contains(" 2"), "collision suffix, got {}", id2);

    let arg_full = json!({"kind":"full","name":"Full One"});
    let res3 = presetops::save_current(&pctx, &ev, &arg_full).expect("save full");
    let fp3 = res3.get("preset").and_then(|p| p.get("filePath")).and_then(|v| v.as_str()).unwrap();
    let written3: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fp3).unwrap()).unwrap();
    let filter = written3.get("filter").expect("full preset has filter");
    assert_eq!(filter.get("file").and_then(|v| v.as_str()), Some("Disabled.ini"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn apply_builtin_and_full_preset_patches_reshade_and_shared() {
    let base = unique_dir("apply");
    let (paths, bin, user_dir, shared_dir) = setup(&base);
    write_reshade(&bin, "NRFrameGen=0\r\nNRStyle=9\r\n");

    let host = RecordingHost::new();
    let fctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin.clone()),
        game_running: false,
    };
    let pctx = presetops::PresetOpsCtx {
        filters: &fctx,
        user_dir: user_dir.clone(),
        shared_dir: shared_dir.clone(),
        engine: Some("dlss5".into()),
        max_multiplier: 4,
    };
    let ev = orch::Events::noop();

    let res = presetops::apply(&pctx, &ev, "builtin/1pass-balanced.sppreset.json").expect("apply builtin");
    assert_eq!(res.pointer("/applied/id").and_then(|v| v.as_str()), Some("builtin/1pass-balanced.sppreset.json"));
    let ini = std::fs::read_to_string(bin.join("ReShade.ini")).unwrap();
    assert!(ini.contains("LookPreset=1层DLSS5白银之城均衡"));
    assert!(ini.contains("NRStyle=2"));
    assert!(ini.contains("NRPasses=1"));

    let full_dir = user_dir.join("Full");
    std::fs::create_dir_all(&full_dir).unwrap();
    let full_payload = json!({
        "schemaVersion": 1,
        "product": "silverpalace-preset",
        "kind": "full",
        "name": "Cinematic",
        "createdAt": "2026-12-20T00:00:00.000Z",
        "updatedAt": "2026-12-20T00:00:00.000Z",
        "dlss5": {"NRStyle": "3", "NRPasses": "2"},
        "filter": {"file": "User/Cinematic.ini", "name": "Cinematic", "iniContent": "Techniques=Cinematic@cin.fx\r\nTechniqueSorting=\r\n"}
    });
    std::fs::write(full_dir.join("Cinematic.sppreset.json"), serde_json::to_string_pretty(&full_payload).unwrap()).unwrap();
    let res2 = presetops::apply(&pctx, &ev, "full/Cinematic.sppreset.json").expect("apply full");
    assert!(res2.get("applied").is_some());
    let user_filter_copy = fctx.user_root().join("Presets").join("Cinematic.ini");
    assert!(user_filter_copy.is_file(), "custom filter saved to user_root/Presets");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn export_import_sync_adopt_remove_and_open_folder() {
    let base = unique_dir("expimp");
    let (paths, bin, user_dir, shared_dir) = setup(&base);
    let host = RecordingHost::new();
    let fctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin),
        game_running: false,
    };
    let pctx = presetops::PresetOpsCtx {
        filters: &fctx,
        user_dir: user_dir.clone(),
        shared_dir: shared_dir.clone(),
        engine: Some("dlss5".into()),
        max_multiplier: 4,
    };
    let ev = orch::Events::noop();

    let dlss5_dir = user_dir.join("DLSS5");
    std::fs::create_dir_all(&dlss5_dir).unwrap();
    let payload = json!({
        "schemaVersion": 1,
        "product": "silverpalace-preset",
        "kind": "dlss5",
        "name": "SyncMe",
        "createdAt": "2026-12-20T00:00:00.000Z",
        "updatedAt": "2026-12-20T00:00:00.000Z",
        "dlss5": {"NRStyle": "7", "NRToggleKey": "35,0,0,0"}
    });
    std::fs::write(dlss5_dir.join("SyncMe.sppreset.json"), serde_json::to_string_pretty(&payload).unwrap()).unwrap();

    // export
    let dest = base.join("out").join("export.sppreset.json");
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    let exp = presetops::export_to(&pctx, &ev, "dlss5/SyncMe.sppreset.json", &dest.to_string_lossy()).expect("export");
    assert!(Path::new(exp["path"].as_str().unwrap()).is_file());

    // import native ini into second user dir
    let user_dir2 = base.join("presets2");
    let pctx2 = presetops::PresetOpsCtx {
        filters: &fctx,
        user_dir: user_dir2.clone(),
        shared_dir: shared_dir.clone(),
        engine: Some("dlss5".into()),
        max_multiplier: 4,
    };
    let native = base.join("native.ini");
    std::fs::write(&native, "[RenoDX DLSS5 preset]\r\nName=NativeOne\r\nVersion=1\r\nNRStyle=5\r\nNRPasses=1\r\n").unwrap();
    let imp = presetops::import_files(&pctx2, &ev, &[dest.to_string_lossy().to_string(), native.to_string_lossy().to_string()]).expect("import");
    assert_eq!(imp["imported"].as_array().unwrap().len(), 2);

    // sync to shared + adopt
    let synced = presetops::sync_to_shared(&pctx, &ev, "dlss5/SyncMe.sppreset.json").expect("sync_to_shared");
    let spath = PathBuf::from(synced["path"].as_str().unwrap());
    assert!(spath.is_file());
    let shared_fname = spath.file_name().unwrap().to_string_lossy().to_string();
    let adopted = presetops::adopt_shared(&pctx, &ev, &format!("shared/{}", shared_fname)).expect("adopt_shared");
    assert_eq!(adopted["preset"]["name"], "SyncMe");

    // remove guards + user delete
    assert_eq!(presetops::remove(&pctx, &ev, "builtin/1pass-balanced.sppreset.json").unwrap_err().code, "unsupported");
    assert_eq!(presetops::remove(&pctx, &ev, &format!("shared/{}", shared_fname)).unwrap_err().code, "unsupported");
    presetops::remove(&pctx, &ev, "dlss5/SyncMe.sppreset.json").expect("remove user");
    assert!(!dlss5_dir.join("SyncMe.sppreset.json").exists());

    // open_folder
    assert_eq!(presetops::open_folder(&pctx, "user").unwrap(), serde_json::Value::Null);
    assert_eq!(presetops::open_folder(&pctx, "shared").unwrap(), serde_json::Value::Null);
    assert_eq!(presetops::open_folder(&pctx, "nope").unwrap_err().code, "invalid-path");
    let opens: Vec<_> = host.recorded().into_iter().filter(|c| c.op == "open_target").collect();
    assert_eq!(opens.len(), 2);

    let _ = std::fs::remove_dir_all(&base);
}
