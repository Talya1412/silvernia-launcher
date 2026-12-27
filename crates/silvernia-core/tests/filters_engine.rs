//! Integration tests for sp:filters:* (`writes::gfx::filterops` + `writes::gfx::filters`).

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::writes::gfx::{filterops, filters, orch};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-filters-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup(base: &Path) -> (orch::GfxPaths, PathBuf) {
    let ud = base.join("userdata");
    let game = base.join("game");
    let bin = game.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&ud).unwrap();
    let paths = orch::GfxPaths::for_user_data(&ud);
    (paths, bin)
}

fn write_reshade(bin: &Path) {
    std::fs::write(
        bin.join("ReShade.ini"),
        "[GENERAL]\r\nPresetPath=.\\DLSS5-XeFG-ReShade\\Presets\\Disabled.ini\r\nEffectSearchPaths=.\\DLSS5-XeFG-ReShade\\Shaders\\**\r\nTextureSearchPaths=.\\DLSS5-XeFG-ReShade\\Textures\\**\r\n\r\n[INPUT]\r\nKeyOverlay=36,0,0,0\r\n",
    )
    .unwrap();
}

fn sha256_bytes(data: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(data).iter().map(|b| format!("{:02x}", b)).collect()
}

fn make_sppack(path: &Path, mut header: serde_json::Value, payloads: &[(&str, &[u8])]) {
    let mut blob = Vec::new();
    let mut entries: Vec<serde_json::Value> = vec![];
    for (name, data) in payloads {
        entries.push(json!({
            "component": "filters",
            "name": name,
            "sha256": sha256_bytes(data),
            "size": data.len(),
            "offset": blob.len(),
        }));
        blob.extend_from_slice(data);
    }
    header["schemaVersion"] = json!(1);
    header["entries"] = json!(entries);
    let hbytes = serde_json::to_string(&header).unwrap().into_bytes();
    let mut out = Vec::new();
    out.extend_from_slice(b"SPPACK01");
    out.extend_from_slice(&(hbytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&hbytes);
    out.extend_from_slice(&blob);
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn import_pack_full_syncs_and_rejects_bad_packs() {
    let base = unique_dir("importpack");
    let (paths, bin) = setup(&base);
    write_reshade(&bin);
    let host = RecordingHost::new();
    let ctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin.clone()),
        game_running: false,
    };
    let ev = orch::Events::noop();

    let preset = b"Techniques=Cinematic@packfx.fx\r\nTechniqueSorting=\r\n";
    let shader = b"// pack shader\n";
    let pack_file = base.join("filters.sppack");
    make_sppack(
        &pack_file,
        json!({"product": "sp-filters", "id": "reshade-filters", "version": "1.0.0", "edition": "full"}),
        &[("Presets/Cinematic.ini", preset), ("Shaders/packfx.fx", shader)],
    );

    // preexisting unmanaged shader must be backed up
    let fa = bin.join("DLSS5-XeFG-ReShade");
    std::fs::create_dir_all(fa.join("Shaders")).unwrap();
    std::fs::write(fa.join("Shaders").join("legacy.fx"), "// legacy\n").unwrap();

    filterops::import_pack(&ctx, &ev, &pack_file.to_string_lossy()).expect("import ok");
    let lib = paths.modules_dir.join("reshade-filters");
    assert!(lib.join("pack.json").is_file());
    assert!(fa.join("Presets").join("Cinematic.ini").is_file());
    assert!(fa.join("Shaders").join("packfx.fx").is_file());
    assert!(!fa.join("Shaders").join("legacy.fx").exists());
    assert!(fa.join(".sp-filters-backup").join("Shaders").join("legacy.fx").is_file());

    // sp-module pack -> unsupported
    let module_file = base.join("module.sppack");
    make_sppack(
        &module_file,
        json!({"product": "sp-module", "id": "quality-rtx2040", "version": "1.0.0"}),
        &[("Presets/X.ini", b"x")],
    );
    let err = filterops::import_pack(&ctx, &ev, &module_file.to_string_lossy()).unwrap_err();
    assert_eq!(err.code, "unsupported");
    assert_eq!(err.zh, "这是显卡画质包，请在「软件更新」页导入。");

    // wrong ext -> invalid-path
    let txt = base.join("pack.txt");
    std::fs::copy(&pack_file, &txt).unwrap();
    let err = filterops::import_pack(&ctx, &ev, &txt.to_string_lossy()).unwrap_err();
    assert_eq!(err.code, "invalid-path");

    // corrupt -> integrity
    let corrupt = base.join("corrupt.sppack");
    std::fs::write(&corrupt, b"SPPACK01garbage").unwrap();
    let err = filterops::import_pack(&ctx, &ev, &corrupt.to_string_lossy()).unwrap_err();
    assert_eq!(err.code, "integrity");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn import_pack_delta_patch_and_version_mismatch() {
    let base = unique_dir("patch");
    let (paths, bin) = setup(&base);
    write_reshade(&bin);
    let host = RecordingHost::new();
    let ctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin),
        game_running: false,
    };
    let ev = orch::Events::noop();

    let preset_v1 = b"Techniques=Cinematic@packfx.fx\r\n";
    let shader = b"// pack shader\n";
    let shader_sha = sha256_bytes(shader);
    let full_file = base.join("full.sppack");
    make_sppack(
        &full_file,
        json!({"product": "sp-filters", "id": "reshade-filters", "version": "1.0.0", "edition": "presets"}),
        &[("Presets/Cinematic.ini", preset_v1), ("Shaders/packfx.fx", shader)],
    );
    filterops::import_pack(&ctx, &ev, &full_file.to_string_lossy()).expect("v1 install");

    let preset_v2 = b"Techniques=Cinematic@packfx.fx\r\n// v2 tweak\r\n";
    let preset_v2_sha = sha256_bytes(preset_v2);
    let patch_file = base.join("patch.sppatch");
    make_sppack(
        &patch_file,
        json!({
            "product": "sp-filters-patch",
            "id": "reshade-filters",
            "version": "1.0.1",
            "from": "1.0.0",
            "targetFiles": [
                {"name": "Presets/Cinematic.ini", "sha256": preset_v2_sha, "size": preset_v2.len()},
                {"name": "Shaders/packfx.fx", "sha256": shader_sha, "size": shader.len()},
            ],
        }),
        &[("Presets/Cinematic.ini", preset_v2)],
    );
    filterops::import_pack(&ctx, &ev, &patch_file.to_string_lossy()).expect("patch install");
    let lib = paths.modules_dir.join("reshade-filters");
    assert_eq!(filters::library_read(&paths.modules_dir).unwrap().version, "1.0.1");
    assert_eq!(std::fs::read(lib.join("files").join("Presets").join("Cinematic.ini")).unwrap(), preset_v2);
    assert_eq!(std::fs::read(lib.join("files").join("Shaders").join("packfx.fx")).unwrap(), shader);

    // wrong `from` -> state error
    let wrong_patch = base.join("wrong.sppatch");
    make_sppack(
        &wrong_patch,
        json!({
            "product": "sp-filters-patch",
            "id": "reshade-filters",
            "version": "1.0.2",
            "from": "1.0.0",
            "targetFiles": [{"name": "Shaders/packfx.fx", "sha256": shader_sha, "size": shader.len()}],
        }),
        &[],
    );
    let err = filterops::import_pack(&ctx, &ev, &wrong_patch.to_string_lossy()).unwrap_err();
    assert_eq!(err.code, "state");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn browse_pack_and_remove_pack() {
    let base = unique_dir("browsem");
    let (paths, bin) = setup(&base);
    write_reshade(&bin);
    let ev = orch::Events::noop();

    let pack_file = base.join("filters.sppack");
    make_sppack(
        &pack_file,
        json!({"product": "sp-filters", "id": "reshade-filters", "version": "1.0.0"}),
        &[("Presets/Cinematic.ini", b"Techniques=X\r\n"), ("Shaders/packfx.fx", b"// s\n")],
    );

    let host_cancel = RecordingHost::new();
    let ctx_cancel = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host_cancel,
        game_bin_dir: Some(bin.clone()),
        game_running: false,
    };
    assert_eq!(filterops::browse_pack(&ctx_cancel, &ev).unwrap(), serde_json::Value::Null);

    let host = RecordingHost::with_script("pick", json!([pack_file.to_string_lossy()]));
    let ctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin.clone()),
        game_running: false,
    };
    filterops::browse_pack(&ctx, &ev).expect("browse import ok");
    assert!(filters::library_read(&paths.modules_dir).is_some());
    assert!(bin.join("DLSS5-XeFG-ReShade").join("Presets").join("Cinematic.ini").is_file());

    filterops::remove_pack(&ctx, &ev).expect("remove ok");
    assert!(filters::library_read(&paths.modules_dir).is_none());
    assert!(bin.join("DLSS5-XeFG-ReShade").join("Presets").join("Cinematic.ini").is_file(), "game files stay");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn download_pack_with_local_http_and_patch_fallback() {
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ENV_LOCK.lock().unwrap();
    std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");

    let base = unique_dir("dlpack");
    let (paths, bin) = setup(&base);
    write_reshade(&bin);
    let host = RecordingHost::new();
    let ctx = filterops::FilterOpsCtx {
        paths: &paths,
        host: &host,
        game_bin_dir: Some(bin),
        game_running: false,
    };
    let ev = orch::Events::noop();

    let preset_v1 = b"Techniques=Cinematic@packfx.fx\r\n";
    let shader = b"// pack shader\n";
    let shader_sha = sha256_bytes(shader);
    let full_v1 = base.join("full-v1.sppack");
    make_sppack(
        &full_v1,
        json!({"product": "sp-filters", "id": "reshade-filters", "version": "1.0.0"}),
        &[("Presets/Cinematic.ini", preset_v1), ("Shaders/packfx.fx", shader)],
    );
    filterops::import_pack(&ctx, &ev, &full_v1.to_string_lossy()).expect("v1 install");

    let preset_v2 = b"Techniques=Cinematic@packfx.fx\r\n// v2\r\n";
    let preset_v2_sha = sha256_bytes(preset_v2);
    let patch_bytes_path = base.join("serve-patch.sppatch");
    make_sppack(
        &patch_bytes_path,
        json!({
            "product": "sp-filters-patch",
            "id": "reshade-filters",
            "version": "1.0.1",
            "from": "1.0.0",
            "targetFiles": [
                {"name": "Presets/Cinematic.ini", "sha256": preset_v2_sha, "size": preset_v2.len()},
                {"name": "Shaders/packfx.fx", "sha256": shader_sha, "size": shader.len()},
            ],
        }),
        &[("Presets/Cinematic.ini", preset_v2)],
    );
    let full_v2_path = base.join("serve-full.sppack");
    make_sppack(
        &full_v2_path,
        json!({"product": "sp-filters", "id": "reshade-filters", "version": "1.0.1"}),
        &[("Presets/Cinematic.ini", preset_v2), ("Shaders/packfx.fx", shader)],
    );
    let patch_bytes = std::fs::read(&patch_bytes_path).unwrap();
    let full_bytes = std::fs::read(&full_v2_path).unwrap();
    let patch_size = patch_bytes.len() as i64;
    let full_size = full_bytes.len() as i64;
    let patch_sha = sha256_bytes(&patch_bytes);
    let full_sha = sha256_bytes(&full_bytes);

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let _server = std::thread::spawn(move || {
        use std::io::{Read as R, Write as W};
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { break };
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
            let (body, status) = match path.split('?').next().unwrap_or("") {
                "/filters/patch.sppatch" => (patch_bytes.clone(), "200 OK"),
                "/filters/full.sppack" => (full_bytes.clone(), "200 OK"),
                _ => (Vec::new(), "404 Not Found"),
            };
            let head = format!("HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", status, body.len());
            let _ = s.write_all(head.as_bytes());
            let _ = s.write_all(&body);
        }
    });

    // tamper local shader so patch merge hits integrity and falls back to full pack
    let lib_shader = paths.modules_dir.join("reshade-filters").join("files").join("Shaders").join("packfx.fx");
    std::fs::write(&lib_shader, b"// tampered\n").unwrap();

    let base_url = format!("http://127.0.0.1:{}/", port);
    let offer = silvernia_core::catalog::CatalogEntry {
        id: "reshade-filters".to_string(),
        version: "1.0.1".to_string(),
        size: full_size,
        sha256: full_sha,
        path: "filters/full.sppack".to_string(),
        min_app: "1.0.0".to_string(),
        quark: None,
        notes: None,
        changes: None,
        edition: Some("presets".to_string()),
        patches: vec![json!({"from": "1.0.0", "size": patch_size, "sha256": patch_sha, "path": "filters/patch.sppatch"})],
    };

    filterops::download_with_catalog(&ctx, &ev, None, "1.7.6", vec![offer], &base_url).expect("download fallback ok");
    let lib = paths.modules_dir.join("reshade-filters");
    assert_eq!(filters::library_read(&paths.modules_dir).unwrap().version, "1.0.1");
    assert_eq!(std::fs::read(lib.join("files").join("Presets").join("Cinematic.ini")).unwrap(), preset_v2);
    assert_eq!(std::fs::read(lib.join("files").join("Shaders").join("packfx.fx")).unwrap(), shader);

    std::env::remove_var("SILVERNIA_DL_EXTRA_HOSTS");
    let _ = std::fs::remove_dir_all(&base);
}
