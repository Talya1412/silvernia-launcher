//! Integration tests for sp:toolbox:vi-* (`writes::vichan`).

use serde_json::json;
use silvernia_core::writes::vichan;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-vichan-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn ms_require_game_returns_ver_game_root_or_invalid_path() {
    let err = vichan::ms_require_game(None).unwrap_err();
    assert_eq!(err.code, "invalid-path");
    assert_eq!(err.zh, "请先选择《白银之城》的游戏位置。");
    assert_eq!(err.en, "Hãy chọn thư mục Silver Palace trước.");

    let got = vichan::ms_require_game(Some(Path::new("C:\\Games\\SP"))).unwrap();
    assert_eq!(got, "C:\\Games\\SP");
}

#[test]
fn vi_config_set_args_builds_exact_helper_args_and_defaults() {
    let argv = vichan::vi_config_set_args(&json!({}));
    let expect: Vec<String> = vec![
        "vi-config-set".into(),
        "--uid-hide".into(),
        "0".into(),
        "--uid-replace".into(),
        "0".into(),
        "--uid-text".into(),
        "".into(),
        "--font-kind".into(),
        "stock".into(),
        "--font-id".into(),
        "be-vietnam-pro".into(),
        "--font-path".into(),
        "".into(),
        "--font-size".into(),
        "100".into(),
    ];
    assert_eq!(argv, expect);

    let args = json!({
        "uidHide": true,
        "uidReplace": true,
        "uidText": "123",
        "fontKind": "custom",
        "fontId": "x",
        "fontPath": "C:\\f.ttf",
        "fontSizePct": 115
    });
    let argv = vichan::vi_config_set_args(&args);
    let pos = |flag: &str| argv.iter().position(|a| a == flag).unwrap() + 1;
    assert_eq!(argv[pos("--uid-hide")], "1");
    assert_eq!(argv[pos("--uid-replace")], "1");
    assert_eq!(argv[pos("--uid-text")], "123");
    assert_eq!(argv[pos("--font-kind")], "custom");
    assert_eq!(argv[pos("--font-id")], "x");
    assert_eq!(argv[pos("--font-path")], "C:\\f.ttf");
    assert_eq!(argv[pos("--font-size")], "115");

    // fontSizePct 0 collapses to 100
    let argv = vichan::vi_config_set_args(&json!({"fontSizePct": 0}));
    assert_eq!(argv[pos("--font-size")], "100");
}

#[test]
fn vi_helper_missing_payload_error_exact_bilingual() {
    let base = unique_dir("missing");
    let empty_resources = base.join("resources-silver");
    std::fs::create_dir_all(&empty_resources).unwrap();

    for err in [
        vichan::vi_setup(&empty_resources).unwrap_err(),
        vichan::vi_open_app(&empty_resources).unwrap_err(),
        vichan::vi_enable(&empty_resources, "C:\\Game").unwrap_err(),
        vichan::vi_disable(&empty_resources, "C:\\Game").unwrap_err(),
        vichan::vi_config_get(&empty_resources, None).unwrap_err(),
        vichan::vi_config_set(&empty_resources, "C:\\Game", &json!({})).unwrap_err(),
    ] {
        assert_eq!(err.code, "missing-payload");
        assert_eq!(err.zh, "未找到内置 Rust 核心助手（sp-helper.exe）。");
        assert_eq!(err.en, "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm.");
    }

    let _ = std::fs::remove_dir_all(&base);
}
