//! Integration tests for set-frame-source / set-reshade-proxy /
//! export-feedback / relaunch-admin.

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::writes::gfx::dlss5::PR;
use silvernia_core::writes::gfx::{feedback, frame_proxy, orch};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-xchan-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup_game(base: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let root = base.join("game");
    let bin = root.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin).unwrap();
    let data = base.join("userdata").join("silver");
    std::fs::create_dir_all(&data).unwrap();
    (root, bin, data)
}

fn mark_dlss5_installed(bin: &Path) {
    let rec = json!({
        "schemaVersion": 3,
        "package": "SP-DLSS5",
        "status": "installed",
        "files": []
    });
    std::fs::write(bin.join("sp-dlss5-install.json"), serde_json::to_string_pretty(&rec).unwrap()).unwrap();
}

fn memo_of(data_dir: &Path, root: &Path) -> serde_json::Value {
    orch::MsConfig::load(data_dir).memo(&root.to_string_lossy())
}

fn ok_install() -> PR<()> {
    Ok(())
}

fn fail_install() -> PR<()> {
    Err(silvernia_core::writes::gfx::dlss5::P::new("io", "zh fail", "en fail"))
}

#[test]
fn frame_source_roundtrip_and_rollback() {
    let base = unique_dir("framesrc");
    let (root, bin, data) = setup_game(&base);
    let root_s = root.to_string_lossy().to_string();

    let err = frame_proxy::set_frame_source(&root_s, &bin, &data, "bogus", false, ok_install, ok_install).unwrap_err();
    assert_eq!(err.code, "validation");
    assert_eq!(err.zh, "invalid enum value");
    assert!(!bin.join(".sp-toolbox-operation.lock").exists(), "lock never taken for validation failure");

    let err = frame_proxy::set_frame_source(&root_s, &bin, &data, "none", true, ok_install, ok_install).unwrap_err();
    assert_eq!(err.code, "game-running");

    let mut cfg = orch::MsConfig::load(&data);
    let mut patch = serde_json::Map::new();
    patch.insert("frameSource".into(), json!("none"));
    cfg.set_memo(&root_s, &patch).unwrap();
    let err = frame_proxy::set_frame_source(&root_s, &bin, &data, "dlss5", false, fail_install, ok_install).unwrap_err();
    assert_eq!(err.code, "io");
    let memo = memo_of(&data, &root);
    assert_eq!(memo.get("frameSource").and_then(|v| v.as_str()), Some("none"), "memo rolled back on install failure");

    frame_proxy::set_frame_source(&root_s, &bin, &data, "dlss5", false, ok_install, ok_install).expect("install ok");
    let memo = memo_of(&data, &root);
    assert_eq!(memo.get("frameSource").and_then(|v| v.as_str()), Some("dlss5"));

    mark_dlss5_installed(&bin);
    let called = Arc::new(AtomicBool::new(false));
    let c2 = called.clone();
    let install = move || -> PR<()> {
        c2.store(true, Ordering::SeqCst);
        Ok(())
    };
    frame_proxy::set_frame_source(&root_s, &bin, &data, "dlss5", false, install, ok_install).expect("no-op install");
    assert!(!called.load(Ordering::SeqCst), "install must not run when already installed");

    let asided = Arc::new(AtomicBool::new(false));
    let a2 = asided.clone();
    let aside = move || -> PR<()> {
        a2.store(true, Ordering::SeqCst);
        Ok(())
    };
    frame_proxy::set_frame_source(&root_s, &bin, &data, "none", false, ok_install, aside).expect("aside ok");
    assert!(asided.load(Ordering::SeqCst), "aside must run for mode none");
    let memo = memo_of(&data, &root);
    assert_eq!(memo.get("frameSource").and_then(|v| v.as_str()), Some("none"));

    assert!(!bin.join(".sp-toolbox-operation.lock").exists(), "lock released after success");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn reshade_proxy_switch_noop_rollback_and_running() {
    let base = unique_dir("proxy");
    let (root, bin, data) = setup_game(&base);
    let root_s = root.to_string_lossy().to_string();

    let err = frame_proxy::set_reshade_proxy(&root_s, &bin, &data, "dxvk.dll", None, false, ok_install).unwrap_err();
    assert_eq!(err.code, "validation");

    let err = frame_proxy::set_reshade_proxy(&root_s, &bin, &data, "dxgi.dll", None, true, ok_install).unwrap_err();
    assert_eq!(err.code, "game-running");
    assert_eq!(err.zh, "游戏正在运行，请退出后再切换 ReShade 加载方式。");
    assert_eq!(err.en, "Hãy thoát game trước khi đổi cách nạp ReShade.");

    let changed = frame_proxy::set_reshade_proxy(&root_s, &bin, &data, "d3d12.dll", None, false, ok_install).expect("noop");
    assert!(!changed);
    let memo = memo_of(&data, &root);
    assert!(memo.get("reshadeProxy").is_none(), "no memo written for no-op");

    let reinstall_called = Arc::new(AtomicBool::new(false));
    let r2 = reinstall_called.clone();
    let reinstall = move || -> PR<()> {
        r2.store(true, Ordering::SeqCst);
        Ok(())
    };
    let changed = frame_proxy::set_reshade_proxy(&root_s, &bin, &data, "dxgi.dll", None, false, reinstall).expect("switch");
    assert!(changed);
    assert!(!reinstall_called.load(Ordering::SeqCst), "no reinstall when dlss5 absent");
    let memo = memo_of(&data, &root);
    assert_eq!(memo.get("reshadeProxy").and_then(|v| v.as_str()), Some("dxgi.dll"));

    mark_dlss5_installed(&bin);
    let err = frame_proxy::set_reshade_proxy(&root_s, &bin, &data, "d3d12.dll", None, false, fail_install).unwrap_err();
    assert_eq!(err.code, "io");
    let memo = memo_of(&data, &root);
    assert_eq!(memo.get("reshadeProxy").and_then(|v| v.as_str()), Some("dxgi.dll"), "memo rolled back");

    let reinstall_called2 = Arc::new(AtomicBool::new(false));
    let r3 = reinstall_called2.clone();
    let reinstall2 = move || -> PR<()> {
        r3.store(true, Ordering::SeqCst);
        Ok(())
    };
    let changed = frame_proxy::set_reshade_proxy(&root_s, &bin, &data, "d3d12.dll", None, false, reinstall2).expect("switch back");
    assert!(changed);
    assert!(reinstall_called2.load(Ordering::SeqCst), "reinstall ran when installed");
    let memo = memo_of(&data, &root);
    assert_eq!(memo.get("reshadeProxy").and_then(|v| v.as_str()), Some("d3d12.dll"));

    assert!(!bin.join(".sp-toolbox-operation.lock").exists());

    let _ = std::fs::remove_dir_all(&base);
}

fn decode_encoded_command(args: &[String]) -> String {
    let pos = args.iter().position(|a| a == "-EncodedCommand").expect("EncodedCommand present");
    let encoded = &args[pos + 1];
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).expect("valid base64");
    let u16s: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16(&u16s).expect("valid utf16")
}

#[test]
fn relaunch_admin_behavior_with_recording_host() {
    let host = RecordingHost::new();
    let r = frame_proxy::relaunch_admin(&host, true, "C:\\app\\sln.exe", &[], "silver").expect("already elevated");
    assert!(!r);
    assert_eq!(host.recorded().len(), 0, "no host calls when already elevated");

    let host2 = RecordingHost::new();
    let args = vec!["--game=old".to_string(), "--foo".to_string(), "it's".to_string()];
    let r = frame_proxy::relaunch_admin(&host2, false, "C:\\app\\sln.exe", &args, "silver").expect("elevate");
    assert!(r);
    let rec = host2.recorded();
    assert_eq!(rec.len(), 2, "spawn + quit");
    assert_eq!(rec[0].op, "spawn");
    let spawn_args: Vec<String> = rec[0].args["args"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect();
    assert_eq!(rec[0].args["exe"], json!("powershell.exe"));
    assert!(spawn_args.contains(&"-NoProfile".to_string()));
    assert!(spawn_args.contains(&"-NonInteractive".to_string()));
    let script = decode_encoded_command(&spawn_args);
    assert!(script.contains("--game=silver"), "game tag appended: {}", script);
    assert!(!script.contains("--game=old"), "old game tag stripped: {}", script);
    assert!(script.contains("-Verb RunAs"), "elevation verb: {}", script);
    assert!(script.contains("'C:\\app\\sln.exe'"), "exe quoted: {}", script);
    assert!(script.contains("'--foo'"), "plain arg quoted: {}", script);
    assert!(script.contains("'it''s'"), "single quote escaped: {}", script);
    assert_eq!(rec[1].op, "quit");
    assert_eq!(rec[1].args["exit_code"], json!(0));

    let host3 = RecordingHost::with_script("spawn", json!(1));
    let r = frame_proxy::relaunch_admin(&host3, false, "C:\\app\\sln.exe", &[], "silver").expect("failed spawn");
    assert!(!r);
    let rec = host3.recorded();
    assert_eq!(rec.len(), 1, "only spawn recorded, no quit");
    assert_eq!(rec[0].op, "spawn");
}

fn read_zip_names(path: &Path) -> Vec<String> {
    let f = std::fs::File::open(path).unwrap();
    let mut za = zip::ZipArchive::new(f).unwrap();
    let mut names = Vec::new();
    for i in 0..za.len() {
        names.push(za.by_index(i).unwrap().name().to_string());
    }
    names
}

fn read_zip_entry(path: &Path, name: &str) -> Vec<u8> {
    use std::io::Read;
    let f = std::fs::File::open(path).unwrap();
    let mut za = zip::ZipArchive::new(f).unwrap();
    let mut e = za.by_name(name).unwrap();
    let mut buf = Vec::new();
    e.read_to_end(&mut buf).unwrap();
    buf
}

#[test]
fn export_feedback_zip_collect_sanitize_truncate_and_empty() {
    let base = unique_dir("feedback");
    let (_root, bin, data) = setup_game(&base);
    let saved = _root.join("SilverPalace").join("Saved");
    let out = base.join("out").join("feedback.zip");

    let err = feedback::export_feedback_zip(&bin, &saved, &data, None, &out, &[]).unwrap_err();
    assert_eq!(err.code, "not-installed");
    assert_eq!(err.zh, "没有可导出的日志，请先玩一次游戏。");
    assert!(!out.exists(), "no zip written on error");

    std::fs::write(bin.join("ReShade.ini"), "[GENERAL]\r\nPresetPath=x.ini\r\n").unwrap();
    let rec = json!({"schemaVersion":3,"status":"installed","files":[]});
    std::fs::write(bin.join("sp-dlss5-install.json"), serde_json::to_string_pretty(&rec).unwrap()).unwrap();
    std::fs::write(bin.join("dlss5-nr-crash-20260101.txt"), b"crash dump").unwrap();
    let big = vec![b'x'; 3_300_000];
    std::fs::write(bin.join("ReShade.log"), &big).unwrap();
    let fg = bin.join("fgstats");
    std::fs::create_dir_all(&fg).unwrap();
    for i in 0..7 {
        std::fs::write(fg.join(format!("stats-{}.csv", i)), format!("csv-{}", i)).unwrap();
    }
    let cfg = saved.join("Config").join("WindowsClient");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(cfg.join("GameUserSettings.ini"), "sg=1").unwrap();
    std::fs::write(cfg.join("Engine.ini"), "r=1").unwrap();
    let lc = saved.join("LocalCache");
    std::fs::create_dir_all(&lc).unwrap();
    std::fs::write(lc.join("GraphicsQuality.json"), "{}").unwrap();
    let logs = saved.join("Logs");
    std::fs::create_dir_all(&logs).unwrap();
    for i in 0..4 {
        std::fs::write(logs.join(format!("game-{}.log", i)), format!("log-{}", i)).unwrap();
    }
    let alog = data.join("toolbox").join("logs").join("restored-20260101");
    std::fs::create_dir_all(&alog).unwrap();
    std::fs::write(alog.join("ReShade.log"), b"archived").unwrap();

    let status = json!({
        "game": {"exe": "D:\\Games\\SilverPalace\\SilverPalaceClient.exe", "source": "manual"},
        "launcher": {"exe": "C:\\Launcher\\launcher.exe"},
        "other": 1
    });
    let sanitized = feedback::sanitize_status_for_feedback(&status);
    assert_eq!(sanitized["game"]["exe"], json!("<game>/SilverPalaceClient.exe"));
    assert_eq!(sanitized["game"]["source"], json!("manual"));
    assert_eq!(sanitized["launcher"]["exe"], json!("<launcher>/launcher.exe"));
    assert_eq!(sanitized["other"], json!(1), "unrelated keys untouched");

    let extra: Vec<(&str, Vec<u8>)> = vec![
        ("toolbox-status.json", serde_json::to_vec_pretty(&sanitized).unwrap()),
        ("toolbox.log", b"live toolbox log".to_vec()),
    ];
    let res = feedback::export_feedback_zip(&bin, &saved, &data, None, &out, &extra).expect("export");
    assert!(out.is_file(), "zip exists");
    assert_eq!(res.path, out);

    let names = read_zip_names(&out);
    for expected in [
        "toolbox-status.json",
        "toolbox.log",
        "game/ReShade.ini",
        "game/sp-dlss5-install.json",
        "game/dlss5-nr-crash-20260101.txt",
        "game/ReShade.log",
        "saved/GameUserSettings.ini",
        "saved/Engine.ini",
        "saved/GraphicsQuality.json",
        "archived-logs/restored-20260101/ReShade.log",
    ] {
        assert!(names.contains(&expected.to_string()), "missing entry {} in {:?}", expected, names);
    }
    let fg_entries: Vec<&String> = names.iter().filter(|n| n.starts_with("fgstats/")).collect();
    assert_eq!(fg_entries.len(), 5, "fgstats limited to 5, got {:?}", fg_entries);
    let saved_entries: Vec<&String> = names.iter().filter(|n| n.starts_with("saved/logs/")).collect();
    assert_eq!(saved_entries.len(), 3, "saved logs limited to 3, got {:?}", saved_entries);

    let status_bytes = read_zip_entry(&out, "toolbox-status.json");
    let parsed: serde_json::Value = serde_json::from_slice(&status_bytes).unwrap();
    assert_eq!(parsed["game"]["exe"], json!("<game>/SilverPalaceClient.exe"));

    let big_log = read_zip_entry(&out, "game/ReShade.log");
    let expected_len = feedback::LOG_HEAD_BYTES + feedback::TRUNC_MARKER.len() + feedback::LOG_TAIL_BYTES;
    assert_eq!(big_log.len(), expected_len, "truncated length");
    let marker_pos = big_log.windows(feedback::TRUNC_MARKER.len()).position(|w| w == feedback::TRUNC_MARKER);
    assert_eq!(marker_pos, Some(feedback::LOG_HEAD_BYTES), "marker directly after head");

    assert!(res.files.contains(&"toolbox-status.json".to_string()));
    assert!(res.files.contains(&"game/ReShade.log".to_string()));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn export_feedback_not_included_manifest_and_archived_cap() {
    let base = unique_dir("fbcaps");
    let (_root, bin, data) = setup_game(&base);
    let saved = _root.join("SilverPalace").join("Saved");
    let out = base.join("feedback.zip");

    let alog = data.join("toolbox").join("logs");
    std::fs::create_dir_all(&alog).unwrap();
    for i in 0..30 {
        std::fs::write(alog.join(format!("old-{:02}.log", i)), format!("x{}", i)).unwrap();
    }
    std::fs::write(bin.join("ReShade.ini"), "x").unwrap();
    let res = feedback::export_feedback_zip(&bin, &saved, &data, None, &out, &[]).expect("export");
    let names = read_zip_names(&out);
    let archived: Vec<&String> = names.iter().filter(|n| n.starts_with("archived-logs/")).collect();
    assert_eq!(archived.len(), 24, "archived logs capped at 24, got {}", archived.len());
    assert!(res.files.len() >= 24);

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn export_feedback_bounds_the_live_log_from_disk() {
    let base = unique_dir("live-log-limit");
    let (root, bin, data) = setup_game(&base);
    let saved = root.join("SilverPalace").join("Saved");
    let logs = data.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let live = logs.join("toolbox.log");
    let extra = [("toolbox-status.json", b"{}".to_vec())];
    let small = base.join("small.zip");
    std::fs::write(&live, b"live bytes").unwrap();
    feedback::export_feedback_zip(&bin, &saved, &data, None, &small, &extra).unwrap();
    assert_eq!(read_zip_entry(&small, "toolbox.log"), b"live bytes");

    // File length, not a large in-memory fixture; no payload should be read.
    let size = feedback::MAX_FILE_BYTES + 1;
    std::fs::OpenOptions::new().write(true).open(&live).unwrap().set_len(size).unwrap();
    let large = base.join("large.zip");
    let result = feedback::export_feedback_zip(&bin, &saved, &data, None, &large, &extra).unwrap();
    assert!(!result.files.iter().any(|name| name == "toolbox.log"));
    let omissions = String::from_utf8(read_zip_entry(&large, "not-included.txt")).unwrap();
    assert!(omissions.lines().any(|line| line == format!("toolbox.log: {} bytes, over the per-file size cap", size)));

    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn feedback_ipc_returns_count_including_the_omission_manifest() {
    let result = feedback::FeedbackResult {
        path: PathBuf::from("feedback.zip"),
        files: vec!["toolbox-status.json".into(), "not-included.txt".into()],
    };
    assert_eq!(result.ipc_summary(), json!({"path": "feedback.zip", "files": 2}));
}
