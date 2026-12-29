use serde_json::{json, Value};

pub const GH_STAR_REPO: &str = "Talya1412/silvernia-launcher";

fn read_enc_file(fp: &std::path::Path) -> String {
    let Ok(raw) = std::fs::read_to_string(fp) else { return String::new() };
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    let token = if let Some(enc) = raw.strip_prefix("enc:") {
        crate::dpapi::decrypt_base64(enc).map(|s| s.trim().to_string()).unwrap_or_default()
    } else {
        raw.to_string()
    };
    // The token is interpolated into an `Authorization: Bearer` header verbatim by
    // both gh_star paths. A token carrying CR/LF or other control/whitespace chars
    // (corrupted or attacker-planted github-token.txt) would smuggle extra headers,
    // so reject anything that is not clean printable token material.
    if token.is_empty()
        || token.len() > 512
        || token.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return String::new();
    }
    token
}

/// gh probes go through the Host seam like every other spawn — recorded in
/// test builds, real in production. The host has no timeout semantics; the
/// electron 4s/5s timeouts only matter when gh hangs, documented deviation.
fn gh_cli_ok(host: &dyn crate::host::Host, args: &[&str], _timeout_ms: u64) -> Result<(), i32> {
    let req = crate::host::SpawnRequest {
        exe: "gh".into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        elevated: false,
        wait: true,
    };
    match host.spawn(&req) {
        Ok(Some(0)) => Ok(()),
        Ok(Some(c)) => Err(c),
        Ok(None) => Err(-1),
        Err(_) => Err(-1),
    }
}

fn gh_has_auth(host: &dyn crate::host::Host) -> bool {
    gh_cli_ok(host, &["auth", "status"], 4000).is_ok()
}

pub fn gh_star_status(ctx: &crate::readers::Ctx, host: &dyn crate::host::Host) -> Value {
    let state_file = ctx.user_data.join("silvernia-star.json");
    let local_starred = std::fs::read_to_string(&state_file)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("starred").and_then(|x| x.as_bool()))
        .unwrap_or(false);
    let pat = read_enc_file(&ctx.user_data.join("github-token.txt"));
    if !pat.is_empty() {
        let url = format!("https://api.github.com/user/starred/{}", GH_STAR_REPO);
        let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_millis(8000))).build().new_agent();
        if let Ok(resp) = agent
            .get(&url)
            .header("Authorization", &format!("Bearer {}", pat))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", &format!("SilverniaLauncher/{}", crate::status::APP_VERSION))
            .call()
        {
            match resp.status().as_u16() {
                204 => return json!({"starred": true, "method": "pat", "canDirect": true}),
                404 => return json!({"starred": false, "method": "pat", "canDirect": true}),
                _ => {}
            }
        }
    }
    if gh_has_auth(host) {
        return match gh_cli_ok(host, &["api", &format!("user/starred/{}", GH_STAR_REPO)], 5000) {
            Ok(()) => json!({"starred": true, "method": "gh", "canDirect": true}),
            Err(code) => {
                let mut o = json!({"starred": false, "method": "gh", "canDirect": true});
                o["status"] = json!(if code > 0 { code } else { 404 });
                o
            }
        };
    }
    json!({"starred": local_starred, "method": "browser", "canDirect": false})
}

pub fn user_data_dir() -> std::path::PathBuf {
    #[cfg(debug_assertions)]
    if let Some(p) = crate::testenv::var("AZUR_USERDATA") {
        if !p.is_empty() {
            return std::path::PathBuf::from(p.replace('/', "\\"));
        }
    }
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("SilverPalaceToolbox")
}

type P = crate::writes::gfx::dlss5::P;

/// silver:gh-star-repo — port of main_full.cjs @1745232. Tries the stored PAT
/// (PUT /user/starred, 204|304 = success), then the gh CLI, then the browser
/// fallback. Every path records silvernia-star.json and never hard-fails.
pub fn gh_star_repo_with(ctx: &crate::readers::Ctx, host: &dyn crate::host::Host, try_network: bool) -> Value {
    let state_file = ctx.user_data.join("silvernia-star.json");
    let now = crate::repair::auto_repair_scan_iso();
    let write_state = |body: Value| {
        let _ = std::fs::create_dir_all(&ctx.user_data);
        let _ = std::fs::write(&state_file, serde_json::to_string_pretty(&body).unwrap_or_default());
    };
    if try_network {
        let pat = read_enc_file(&ctx.user_data.join("github-token.txt"));
        if !pat.is_empty() {
            let url = format!("https://api.github.com/user/starred/{}", GH_STAR_REPO);
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(std::time::Duration::from_millis(8000)))
                .build()
                .new_agent();
            let resp = agent
                .put(&url)
                .header("Authorization", &format!("Bearer {}", pat))
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", &format!("SilverniaLauncher/{}", crate::status::APP_VERSION))
                .send_empty();
            if let Ok(r) = resp {
                let code = r.status().as_u16();
                if code == 204 || code == 304 {
                    write_state(json!({"starred": true, "at": now, "method": "pat"}));
                    return json!({"ok": true, "starred": true, "method": "pat"});
                }
            }
        }
        if gh_has_auth(host) && gh_cli_ok(host, &["api", "-X", "PUT", &format!("user/starred/{}", GH_STAR_REPO)], 8000).is_ok() {
            write_state(json!({"starred": true, "at": now, "method": "gh"}));
            return json!({"ok": true, "starred": true, "method": "gh"});
        }
    }
    let url = format!("https://github.com/{}", GH_STAR_REPO);
    let _ = host.open_url(&url);
    write_state(json!({"starred": false, "openedAt": now, "method": "browser"}));
    json!({"ok": true, "starred": false, "method": "browser", "opened": true})
}

pub fn gh_star_repo(ctx: &crate::readers::Ctx, host: &dyn crate::host::Host) -> Value {
    gh_star_repo_with(ctx, host, true)
}

/// Electron `VA()` — the update-server network error envelope.
fn va_err() -> Value {
    P::new(
        "network",
        "无法连接更新服务器或更新数据无效。请稍后重试。",
        "Could not reach the update server, or the update data is invalid. Try again later.",
    )
    .envelope()
}

/// sp:toolbox:open-download — port of `Jn` (main_full.cjs @350735) + openDownload
/// (@1539145). Validates the URL against the quark/github allowlist and opens it
/// with the host; anything else is the network error envelope.
pub fn open_download(args: &Value, host: &dyn crate::host::Host) -> Value {
    let kind = args.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let raw = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
    let valid = validate_download_url(kind, raw);
    if !valid {
        return va_err();
    }
    match host.open_url(raw) {
        Ok(()) => Value::Null,
        Err(e) => P::new("io", format!("无法打开：{}", e), format!("Không mở được: {}", e)).envelope(),
    }
}

fn validate_download_url(kind: &str, raw: &str) -> bool {
    if kind != "quark" && kind != "github" {
        return false;
    }
    if raw.is_empty()
        || !raw.starts_with("https://")
        || raw.contains('#')
        || raw.contains('\\')
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return false;
    }
    let rest = &raw["https://".len()..];
    // split authority from the path/query remainder at the first '/' or '?'
    let sep = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..sep];
    let tail = &rest[sep..];
    // pathname is the pure path with any ?query stripped (default "/")
    let pathname = if tail.starts_with('/') {
        tail.split('?').next().unwrap_or("/")
    } else {
        "/"
    };
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let host_name = if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        h.to_lowercase()
    } else {
        authority.to_lowercase()
    };
    match kind {
        "quark" => host_name == "pan.quark.cn",
        _ => {
            if host_name != "github.com" {
                return false;
            }
            // Electron `Jn` regex: /^\/[^/]+\/[^/]+\/(releases(\/|$)|archive\/)/
            let segs: Vec<&str> = pathname.split('/').filter(|s| !s.is_empty()).collect();
            if segs.len() < 3 {
                return false;
            }
            segs[2] == "releases" || (segs[2] == "archive" && (segs.len() >= 4 || pathname.ends_with("/archive/")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_download_url_enforces_quark_and_github_allowlists() {
        // unknown kinds never pass
        assert!(!validate_download_url("other", "https://pan.quark.cn/s/abc"));
        // must be non-empty https without fragment or userinfo
        assert!(!validate_download_url("quark", ""));
        assert!(!validate_download_url("quark", "http://pan.quark.cn/s/1"));
        assert!(!validate_download_url("quark", "https://pan.quark.cn/s/1#a"));
        assert!(!validate_download_url("quark", "https://evil@pan.quark.cn/s/1"));
        // quark: exact host pan.quark.cn (case-insensitive)
        assert!(validate_download_url("quark", "https://pan.quark.cn/s/abc"));
        assert!(validate_download_url("quark", "https://PAN.QUARK.CN/s/abc?pwd=1"));
        assert!(!validate_download_url("quark", "https://evil.quark.cn/s/abc"));
        // github: owner/repo/releases|archive path shapes only
        assert!(validate_download_url("github", "https://github.com/o/r/releases"));
        assert!(validate_download_url("github", "https://github.com/o/r/releases/download/v1/a.zip"));
        assert!(validate_download_url("github", "https://github.com/o/r/archive/refs/tags/v1.zip"));
        assert!(validate_download_url("github", "https://github.com/o/r/archive/"));
        assert!(!validate_download_url("github", "https://github.com/o/r/archive"));
        assert!(!validate_download_url("github", "https://github.com/o/r/issues/1"));
        assert!(!validate_download_url("github", "https://github.com/o/r"));
        assert!(!validate_download_url("github", "https://evil.com/o/r/releases"));
    }

    #[test]
    fn open_download_rejects_invalid_and_delegates_valid_to_host() {
        let host = crate::host::RecordingHost::new();
        // invalid url -> bilingual network error envelope, no host interaction
        let r = open_download(&json!({"type": "quark", "url": "https://evil.com/x"}), &host);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["code"], "network");
        assert!(host.recorded().is_empty());
        // valid quark url -> host open_url, Null result on success
        let r = open_download(&json!({"type": "quark", "url": "https://pan.quark.cn/s/abc"}), &host);
        assert!(r.is_null());
        let rec = host.recorded();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].op, "open_url");
        assert_eq!(rec[0].args["url"], "https://pan.quark.cn/s/abc");
    }

    #[test]
    fn gh_star_repo_with_offline_opens_browser_and_writes_state_file() {
        let ud = crate::testutil::unique_dir("misc-star");
        let ctx = crate::readers::Ctx { user_data: ud.clone(), game: None };
        let host = crate::host::RecordingHost::new();
        // try_network=false skips PAT/gh entirely: browser fallback path
        let r = gh_star_repo_with(&ctx, &host, false);
        assert_eq!(r["ok"], true);
        assert_eq!(r["starred"], false);
        assert_eq!(r["method"], "browser");
        assert_eq!(r["opened"], true);
        let rec = host.recorded();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].op, "open_url");
        assert_eq!(rec[0].args["url"], format!("https://github.com/{}", GH_STAR_REPO));
        // state file records the browser attempt
        let state: Value = serde_json::from_str(&std::fs::read_to_string(ud.join("silvernia-star.json")).unwrap()).unwrap();
        assert_eq!(state["starred"], false);
        assert_eq!(state["method"], "browser");
        assert!(state["openedAt"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn validate_download_url_rejects_backslash_and_bad_port_bypasses() {
        assert!(validate_download_url("quark", "https://pan.quark.cn/s/abc"));
        assert!(validate_download_url("github", "https://github.com/owner/repo/releases/tag/v1"));
        assert!(validate_download_url("github", "https://github.com:443/owner/repo/releases"));
        assert!(!validate_download_url("quark", r"https://pan.quark.cn:443\evil.com"));
        assert!(!validate_download_url("github", r"https://github.com:443\evil.com/a/b/releases"));
        assert!(!validate_download_url("quark", "https://pan.quark.cn:abc/s/1"));
        assert!(!validate_download_url("quark", "https://pan.quark.cn/s/1\n"));
        assert!(!validate_download_url("quark", "https://pan.quark.cn@evil.com/s/1"));
    }
}
