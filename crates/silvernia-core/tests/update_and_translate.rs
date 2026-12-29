//! Integration tests for silver:app-update-download / silver:app-update-apply
//! and silver:workshop-translate.

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::readers::Ctx;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-updtr-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(data).iter().map(|b| format!("{:02x}", b)).collect()
}

fn serve_once(body: Vec<u8>) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let mut req = Vec::new();
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        req.extend_from_slice(&buf[..n]);
                        if req.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
            let _ = stream.flush();
        }
    });
    (format!("http://127.0.0.1:{}/SilverniaLauncher-9.9.9.exe", port), handle)
}

fn mz_payload(len: usize) -> Vec<u8> {
    let mut v = vec![0x4d, 0x5a];
    v.extend(std::iter::repeat_n(0x90, len.saturating_sub(2)));
    v
}

fn info_for(url: &str, asset_size: u64, expected_sha: &str) -> serde_json::Value {
    json!({
        "available": true,
        "downloadUrl": url,
        "assetName": "SilverniaLauncher-9.9.9.exe",
        "assetSize": asset_size,
        "latestVersion": "9.9.9",
        "expectedSha": expected_sha,
    })
}

fn noop_progress() -> impl FnMut(serde_json::Value) {
    |_v| {}
}

#[test]
fn app_update_download_loopback_verifies_mz_sha_and_emits_progress() {
    let base = unique_dir("dllocal");
    let stage = base.join("stage");
    let payload = mz_payload(256);
    let sha = sha256_hex(&payload);
    let (url, server) = serve_once(payload.clone());

    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let events2 = events.clone();
    let info = info_for(&url, payload.len() as u64, &sha);
    let r = silvernia_core::update::app_update_download_with(&info, &stage, 64, true, move |v| {
        events2.lock().unwrap().push(v);
    });
    server.join().unwrap();

    let v = r.unwrap_or_else(|e| panic!("download failed: {}", e));
    assert_eq!(v["ready"], true);
    assert_eq!(v["verified"], true);
    assert_eq!(v["version"], "9.9.9");
    assert_eq!(v["sha256"], sha);
    let target = stage.join("SilverniaLauncher-9.9.9.exe");
    assert!(target.is_file());
    assert_eq!(std::fs::read(&target).unwrap(), payload);
    let part = {
        let mut s = target.as_os_str().to_os_string();
        s.push(".part");
        PathBuf::from(s)
    };
    assert!(!part.exists(), "part file must be renamed away");

    let evs = events.lock().unwrap();
    assert!(!evs.is_empty());
    let last = evs.last().unwrap();
    assert_eq!(last["pct"], 100);
    assert_eq!(last["version"], "9.9.9");
    for e in evs.iter().take(evs.len().saturating_sub(1)) {
        assert!(e["pct"].as_u64().unwrap() <= 99);
    }

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn app_update_download_rejects_bad_filename_non_mz_small_and_sha_mismatch() {
    let base = unique_dir("dlreject");
    let stage = base.join("stage");

    let r = silvernia_core::update::app_update_download_with(&json!({"available": false}), &stage, 64, true, noop_progress());
    assert_eq!(r.unwrap_err(), "No newer release ready to download.");

    let mut info = info_for("http://127.0.0.1:1/x.exe", 100, "");
    info["assetName"] = json!("evil-setup.exe");
    let r = silvernia_core::update::app_update_download_with(&info, &stage, 64, true, noop_progress());
    assert_eq!(r.unwrap_err(), "Blocked unexpected update asset filename.");

    let (url, server) = serve_once(vec![b'Z'; 200]);
    let info = info_for(&url, 200, "");
    let r = silvernia_core::update::app_update_download_with(&info, &stage, 64, true, noop_progress());
    server.join().unwrap();
    assert_eq!(r.unwrap_err(), "Downloaded file is not a valid Windows executable (MZ).");
    assert!(!stage.join("SilverniaLauncher-9.9.9.exe.part").exists() && !stage.join("SilverniaLauncher-9.9.9.exe").exists());

    let payload = mz_payload(100);
    let (url, server) = serve_once(payload);
    let info = info_for(&url, 100, "");
    let r = silvernia_core::update::app_update_download_with(&info, &stage, 500, true, noop_progress());
    server.join().unwrap();
    assert_eq!(r.unwrap_err(), "Downloaded update file is unexpectedly small.");

    let payload = mz_payload(256);
    let wrong = "0".repeat(64);
    let (url, server) = serve_once(payload);
    let info = info_for(&url, 256, &wrong);
    let r = silvernia_core::update::app_update_download_with(&info, &stage, 64, true, noop_progress());
    server.join().unwrap();
    let err = r.unwrap_err();
    assert!(err.starts_with("SHA-256 mismatch! Expected 000000000000…, got "), "{}", err);
    assert!(err.ends_with('…'));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn app_update_apply_writes_ps1_spawns_and_quits() {
    let base = unique_dir("apply");
    let stage = base.join("stage");
    std::fs::create_dir_all(&stage).unwrap();
    let fake_exe = stage.join("SilverniaLauncher-9.9.9.exe");
    std::fs::write(&fake_exe, b"MZ fake").unwrap();
    let fp = fake_exe.to_string_lossy().to_string();
    let host = RecordingHost::new();

    let r = silvernia_core::update::app_update_apply_with(&fp, &stage, &host, Some(0)).unwrap();
    assert_eq!(r, json!({"launching": true, "path": fp}));

    let script = stage.join("apply-update.ps1");
    assert!(script.is_file());
    let text = std::fs::read_to_string(&script).unwrap();
    assert!(text.starts_with("Start-Sleep -Milliseconds 600\n"), "{}", text);
    assert!(text.contains("Get-Process -Id"));
    assert!(text.contains(&format!("Start-Process -FilePath '{}'", fp.replace('\'', "''"))));

    let rec = host.recorded();
    let spawn = rec.iter().find(|c| c.op == "spawn").expect("spawn recorded");
    assert_eq!(spawn.args["exe"], "powershell.exe");
    let args: Vec<String> = spawn.args["args"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    assert_eq!(&args[..6], ["-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File"]);
    assert!(args[6].ends_with("apply-update.ps1"));
    assert_eq!(spawn.args["elevated"], false);
    assert_eq!(spawn.args["wait"], false);
    let quit = rec.iter().find(|c| c.op == "quit").expect("quit recorded");
    assert_eq!(quit.args["exit_code"], 0);

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn app_update_apply_missing_binary_errors() {
    let base = unique_dir("applymiss");
    let stage = base.join("stage");
    let host = RecordingHost::new();
    let r = silvernia_core::update::app_update_apply_with("C:\\no\\such\\update.exe", &stage, &host, Some(0));
    assert_eq!(r.unwrap_err(), "No downloaded update binary found.");
    let r = silvernia_core::update::app_update_apply_with("", &stage, &host, Some(0));
    assert_eq!(r.unwrap_err(), "No downloaded update binary found.");
    assert!(host.recorded().is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn workshop_translate_returns_cached_overlay_without_network() {
    let base = unique_dir("wstr");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let ctx = Ctx {
        user_data: ud.clone(),
        game: None,
    };

    // restore() requires the stamped cache shape (oracle: channel "toolbox" +
    // state "ready" + items array) — bare {"items": ...} is not a cache file.
    let snap = json!({
        "channel": "toolbox",
        "state": "ready",
        "items": [
            {"id": 101, "name": "Cool Bikini", "description": "A cool bikini mod", "gameId": "silver-palace", "version": "1.0", "updatedAt": "2024-01-01"},
            {"id": 202, "name": "Shader Pack", "description": "ReShade shaders", "gameId": "silver-palace", "version": "1.0", "updatedAt": "2024-01-02"}
        ]
    });
    std::fs::write(ud.join("silver-workshop-cache.json"), serde_json::to_string_pretty(&snap).unwrap()).unwrap();
    let sig101 = format!("v4|{}|{}|{}", "2024-01-01", "Cool Bikini", "");
    let sig202 = format!("v4|{}|{}|{}", "2024-01-02", "Shader Pack", "");
    let vi = json!({
        "101": {"sig": sig101, "nameVi": "Bikini tuyệt đẹp", "descVi": "Mod bikini ngầu"},
        "202": {"sig": sig202, "nameVi": "Gói shader", "descVi": "Shader ReShade"},
    });
    std::fs::write(ud.join("silver-workshop-vi-cache.json"), serde_json::to_string_pretty(&vi).unwrap()).unwrap();

    let out = silvernia_core::workshop::workshop_translate(&ctx, false);
    assert_eq!(out["state"], "ready");
    let items = out["items"].as_array().expect("items array");
    let m101 = items.iter().find(|m| m["id"].as_u64() == Some(101)).expect("id 101 present");
    assert_eq!(m101["nameVi"], "Bikini tuyệt đẹp");
    assert_eq!(m101["descriptionVi"], "Mod bikini ngầu");

    let leftovers: Vec<_> = std::fs::read_dir(&ud)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with("silver-workshop-tr-in-"))
        .collect();
    assert!(leftovers.is_empty());

    let _ = std::fs::remove_dir_all(&base);
}
