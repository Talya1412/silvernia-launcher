//! Integration tests for silver:* system/settings write channels.

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::readers::Ctx;
use silvernia_core::writes::engine::WriteEnv;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-syschan-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ctx_for(ud: &Path) -> Ctx {
    Ctx {
        user_data: ud.to_path_buf(),
        game: None,
    }
}

#[test]
fn gemini_key_set_valid_invalid_and_clear() {
    let saved_env = std::env::var("GEMINI_API_KEY").ok();
    std::env::remove_var("GEMINI_API_KEY");
    let ud = unique_dir("gemini");
    let ctx = ctx_for(&ud);
    let host = RecordingHost::new();
    let env = WriteEnv::new(&ctx, &host);
    let fp = ud.join("gemini-api-key.txt");

    let valid = "AIzaSyD-testkey-1234567890";
    let r = silvernia_core::writes::gfx::shell_small::gemini_key_set(&env, &json!(valid));
    assert_eq!(r, json!({"ok": true, "hasKey": true}));
    assert_eq!(std::fs::read_to_string(&fp).unwrap(), valid);
    let got = silvernia_core::readers::gemini_key_get(&ctx);
    assert_eq!(got["hasKey"], true);

    let r = silvernia_core::writes::gfx::shell_small::gemini_key_set(&env, &json!("short"));
    assert_eq!(r["ok"], false);
    assert_eq!(r["error"]["message"]["zh"], "API key Gemini không hợp lệ.");
    assert_eq!(r["error"]["message"]["en"], "API key Gemini không hợp lệ.");

    let bad = format!("{} {}", "a".repeat(16), "b");
    let r = silvernia_core::writes::gfx::shell_small::gemini_key_set(&env, &json!(bad));
    assert_eq!(r["ok"], false);

    let r = silvernia_core::writes::gfx::shell_small::gemini_key_set(&env, &json!("x".repeat(201)));
    assert_eq!(r["ok"], false);

    assert_eq!(std::fs::read_to_string(&fp).unwrap(), valid);

    let r = silvernia_core::writes::gfx::shell_small::gemini_key_set(&env, &json!("   "));
    assert_eq!(r, json!({"ok": true, "hasKey": false}));
    assert!(!fp.exists());
    let got = silvernia_core::readers::gemini_key_get(&ctx);
    assert_eq!(got["hasKey"], false);

    if let Some(v) = saved_env {
        std::env::set_var("GEMINI_API_KEY", v);
    }
    let _ = std::fs::remove_dir_all(&ud);
}

#[test]
fn app_update_prefs_get_and_set_roundtrip() {
    let ud = unique_dir("upprefs");
    let ctx = ctx_for(&ud);

    let d = silvernia_core::readers::app_update_prefs_get(&ctx);
    assert_eq!(d, json!({"autoCheck": true, "autoDownload": false}));

    let r = silvernia_core::update::app_update_prefs_set(&ctx, &json!({"autoDownload": true}));
    assert_eq!(r, json!({"autoCheck": true, "autoDownload": true}));
    let fp = ud.join("silvernia-update.json");
    let on_disk: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&fp).unwrap()).unwrap();
    assert_eq!(on_disk, json!({"autoCheck": true, "autoDownload": true}));

    let back = silvernia_core::readers::app_update_prefs_get(&ctx);
    assert_eq!(back, json!({"autoCheck": true, "autoDownload": true}));

    let r = silvernia_core::update::app_update_prefs_set(&ctx, &json!({"autoCheck": false, "junk": 1}));
    assert_eq!(r, json!({"autoCheck": false, "autoDownload": true}));

    std::fs::write(&fp, "{not json").unwrap();
    let d = silvernia_core::readers::app_update_prefs_get(&ctx);
    assert_eq!(d, json!({"autoCheck": true, "autoDownload": false}));

    let _ = std::fs::remove_dir_all(&ud);
}

#[test]
fn agent_bridge_set_enabled_starts_and_stops() {
    let ud = unique_dir("bridge");
    let ctx = ctx_for(&ud);

    let r = silvernia_core::agentbridge::set_enabled(&ctx, true);
    let prefs: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ud.join("silvernia-agent.json")).unwrap()).unwrap();
    assert_eq!(prefs, json!({"enabled": true}));
    assert_eq!(r["running"], true);
    assert!(r["port"].as_u64().unwrap_or(0) > 0);
    assert_eq!(r["host"], "127.0.0.1");
    assert!(ud.join("agent-bridge.json").exists());
    assert!(!r["startedAt"].as_str().unwrap_or("").is_empty());

    let r = silvernia_core::agentbridge::set_enabled(&ctx, false);
    assert_eq!(r, json!({"enabled": false, "running": false, "host": "127.0.0.1", "port": 0, "startedAt": ""}));
    assert!(!ud.join("agent-bridge.json").exists());
    let prefs: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ud.join("silvernia-agent.json")).unwrap()).unwrap();
    assert_eq!(prefs, json!({"enabled": false}));

    silvernia_core::agentbridge::stop(&ctx);

    let _ = std::fs::remove_dir_all(&ud);
}

#[test]
fn gh_star_repo_browser_fallback_records_host_and_state() {
    let ud = unique_dir("ghstar");
    let ctx = ctx_for(&ud);
    let host = RecordingHost::new();

    let r = silvernia_core::misc::gh_star_repo_with(&ctx, &host, false);
    assert_eq!(r, json!({"ok": true, "starred": false, "method": "browser", "opened": true}));

    let rec = host.recorded();
    assert_eq!(rec.len(), 1);
    assert_eq!(rec[0].op, "open_url");
    assert_eq!(rec[0].args["url"], "https://github.com/Talya1412/silvernia-launcher");

    let state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(ud.join("silvernia-star.json")).unwrap()).unwrap();
    assert_eq!(state["starred"], false);
    assert_eq!(state["method"], "browser");
    assert!(state["openedAt"].as_str().unwrap_or("").len() > 10);

    let _ = std::fs::remove_dir_all(&ud);
}

#[test]
fn open_download_allowlist_quark_github_and_rejects_evil() {
    let host = RecordingHost::new();
    let network_zh = "无法连接更新服务器或更新数据无效。请稍后重试。";

    let r = silvernia_core::misc::open_download(&json!({"type": "quark", "url": "https://pan.quark.cn/s/abc123"}), &host);
    assert_eq!(r, serde_json::Value::Null);
    for u in [
        "https://github.com/org/repo/releases/tag/v1",
        "https://github.com/org/repo/releases",
        "https://github.com/org/repo/archive/refs/heads/main.zip",
        "https://github.com/org/repo/releases?foo=1",
    ] {
        let r = silvernia_core::misc::open_download(&json!({"type": "github", "url": u}), &host);
        assert_eq!(r, serde_json::Value::Null, "{}", u);
    }
    let rec = host.recorded();
    assert_eq!(rec.iter().filter(|c| c.op == "open_url").count(), 5);
    assert_eq!(rec[0].args["url"], "https://pan.quark.cn/s/abc123");

    let host2 = RecordingHost::new();
    for (t, u) in [
        ("quark", "http://pan.quark.cn/s/abc"),
        ("quark", "https://pan.quark.cn/s/abc#frag"),
        ("quark", "https://user@pan.quark.cn/s/abc"),
        ("quark", "https://evil.example.com/s/abc"),
        ("github", "https://github.com/org/repo/issues/1"),
        ("github", "https://github.com/org/repo"),
        ("github", "https://github.com/onlyone"),
        ("github", "https://github.com/org/repo/archive"),
        ("web", "https://github.com/org/repo/releases"),
        ("quark", "https://pan.quark.cn.evil.com/s/abc"),
    ] {
        let r = silvernia_core::misc::open_download(&json!({"type": t, "url": u}), &host2);
        assert_eq!(r["ok"], false, "{} {}", t, u);
        assert_eq!(r["error"]["code"], "network");
        assert_eq!(r["error"]["message"]["zh"], network_zh);
        assert_eq!(
            r["error"]["message"]["en"],
            "Could not reach the update server, or the update data is invalid. Try again later."
        );
    }
    assert!(host2.recorded().is_empty());
}
