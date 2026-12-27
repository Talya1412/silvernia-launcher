//! Synthetic diagnostics strings only. No game process or real profile is read.
use serde_json::Value;
use silvernia_core::diagnostics::{gh, lh, vh};

fn title(v: &Value) -> &str {
    v["title"]["zh"].as_str().unwrap_or("")
}
fn has(v: &[Value], t: &str) -> bool {
    v.iter().any(|v| title(v) == t)
}
const REQUIRES_NR: &str = "画质增强（NR）已关闭，插件帧生成无法运行";
const START: &str = "[DLSS5 NR] NR-SETTINGS v1 event=change NRFrameGen:0->1";

#[test]
fn absent_nr_state_does_not_claim_it_is_disabled() {
    assert!(!has(&lh(START, false), REQUIRES_NR));
}

#[test]
fn explicitly_disabled_nr_is_remembered_at_the_enable_attempt() {
    let t = format!(
        "[DLSS5 NR] NR-SETTINGS v1 event=effective settings enabled=0\n{}",
        START
    );
    assert!(has(&lh(&t, false), REQUIRES_NR));
}

#[test]
fn malformed_nr_token_is_not_treated_as_explicit_off() {
    let t = format!(
        "[DLSS5 NR] NR-SETTINGS v1 event=effective settings enabled=10\n{}",
        START
    );
    // '10' must not be seen as enabled=1, nor as explicitly disabled.
    assert!(!has(&lh(&t, false), REQUIRES_NR));
    for malformed in ["01", "0.5", "false", "9"] {
        let t = format!("[DLSS5 NR] NR-SETTINGS v1 event=effective settings enabled={}\n{}\n[DLSS5 NR] comp=fg event=rate sample frames=1 sample presented=1 sample phase=Idle",malformed,START);
        assert!(!has(&lh(&t, false), REQUIRES_NR));
    }
}

#[test]
fn abnormal_exit_reported_but_ordinary_terminate_omitted() {
    let a = lh("[DLSS5 NR] NR-EXIT v1 event=unexpected_exit", false);
    assert!(a
        .iter()
        .any(|v| v["level"] == "bad" && title(v).contains("unexpected_exit")));
    let b = lh("[DLSS5 NR] NR-EXIT v1 event=terminate", false);
    assert!(!b.iter().any(|v| title(v).contains("terminate")));
}

#[test]
fn latest_nr_error_code_replaces_old_code_and_success_clears_reason() {
    let a = lh(
        "NR-CREATE result=0xbad00000 code=OLD\nNR-CREATE result=0xbad00001 code=NEW",
        false,
    );
    assert!(a[0]["detail"]["en"].as_str().unwrap().contains("NEW"));
    assert!(!a[0]["detail"]["en"].as_str().unwrap().contains("OLD"));
    let b = lh(
        "NR-CREATE result=0xbad00000 code=OLD\nNR-CREATE result=0x1\nNR-CREATE result=0xbad00001",
        false,
    );
    assert!(!b[0]["detail"]["en"].as_str().unwrap().contains("OLD"));
    let c = lh(
        "NR-CREATE result=0xbad00000 code=OLD\nDLSS-NR: feature created_diagnostic",
        false,
    );
    assert_eq!(c[0]["level"], "bad");
}

#[test]
fn absent_or_invalid_plugin_setting_does_not_report_two_generators_on() {
    let g = Some(r#"{"FGMode":1}"#);
    for unknown in [None, Some(""), Some("garbage"), Some("9")] {
        let v = gh(g, None, unknown);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0]["level"], "info");
        assert!(v[0].get("gameFg").is_none());
    }
    assert_eq!(gh(g, None, Some("0"))[0]["level"], "ok");
    assert_eq!(gh(g, None, Some("1"))[0]["level"], "warn");
    assert_eq!(gh(g, None, Some("2"))[0]["level"], "warn");
}

#[test]
fn integral_json_float_fg_mode_is_equivalent_to_integer() {
    assert_eq!(
        gh(Some(r#"{"FGMode":1}"#), None, Some("0")),
        gh(Some(r#"{"FGMode":1.0}"#), None, Some("0"))
    );
    assert!(gh(Some(r#"{"FGMode":"1"}"#), None, Some("0")).is_empty());
}

#[test]
fn missing_real_setting_in_synthetic_ini_is_unknown() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "silvernia-diagnostics-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&root).unwrap();
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _fixture = Fixture(root.clone());
    let (bin, _, saved) = silvernia_core::deploy::ua_layout(&root);
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(saved.join("LocalCache")).unwrap();
    std::fs::write(bin.join("ReShade.ini"), "[RenoDX.DLSS5]\n").unwrap();
    std::fs::write(
        saved.join("LocalCache/GraphicsQuality.json"),
        r#"{"FGMode":1}"#,
    )
    .unwrap();
    let v = vh(&root);
    let checks = v["checks"].as_array().unwrap();
    assert!(checks.iter().all(|v| v["level"] != "ok"));
    assert!(has(checks, "建议使用游戏内置帧生成"));
    std::fs::write(bin.join("ReShade.log"), b"\xffNR-CREATE result=0xbad00001").unwrap();
    let read = vh(&root);
    assert!(read["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|x| x["level"] == "bad"));
}
