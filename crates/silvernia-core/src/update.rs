use serde_json::{json, Value};

#[path = "update_delta.rs"]
mod update_delta;

pub const SU_REPO: &str = "Talya1412/silvernia-launcher";

/// `_suState` — in-memory update session state (main_full.cjs @1670050).
#[derive(Default, Clone)]
struct SuState {
    latest: Option<Value>,
    channel: Option<(std::path::PathBuf, bool)>,
    downloaded_path: String,
    downloaded_ver: String,
    downloaded_sha: String,
    downloading: bool,
}

impl SuState {
    // Download/apply IPC takes no arguments. Re-check the opt-in even when
    // the renderer still has an old release card.
    fn checked_release(&self) -> Option<&Value> {
        let (root, preview) = self.channel.as_ref()?;
        if *preview != (crate::update_prefs::get(root)["channel"] == "preview") {
            return None;
        }
        self.latest.as_ref().filter(|info| info["available"] == true)
    }
}

fn su_state() -> &'static std::sync::Mutex<SuState> {
    static REAL: std::sync::OnceLock<std::sync::Mutex<SuState>> = std::sync::OnceLock::new();
    REAL.get_or_init(|| std::sync::Mutex::new(SuState::default()))
}

fn allowed_host(host: &str) -> bool {
    matches!(host, "api.github.com" | "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com")
}

fn parse_authority_host(rest: &str) -> Result<String, String> {
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    if authority.is_empty() || authority.contains('@') {
        return Err("Blocked invalid update URL authority.".into());
    }
    let host = if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Blocked invalid update URL port.".into());
        }
        h.to_ascii_lowercase()
    } else {
        authority.to_ascii_lowercase()
    };
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return Err(format!("Blocked untrusted update host: {}", host));
    }
    Ok(host)
}

fn assert_https_host(raw: &str) -> Result<String, String> {
    if raw.len() > 2048
        || raw.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '\'' | '<' | '>' | '`'))
    {
        return Err("Blocked invalid update URL.".into());
    }
    let rest = raw
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &raw[8..])
        .ok_or_else(|| "Blocked non-HTTPS update URL.".to_string())?;
    let host = parse_authority_host(rest)?;
    if !allowed_host(&host) {
        return Err(format!("Blocked untrusted update host: {}", host));
    }
    Ok(raw.to_string())
}

fn resolve_update_redirect(current: &str, location: &str) -> Result<String, String> {
    let loc = location.trim();
    if loc.is_empty()
        || loc.len() > 2048
        || loc.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '\'' | '<' | '>' | '`'))
    {
        return Err("Blocked invalid redirect location.".into());
    }
    if loc.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://"))
        || loc.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("http://"))
    {
        return Ok(loc.to_string());
    }
    if loc.starts_with("//") {
        let scheme = current.split("://").next().unwrap_or("https");
        return Ok(format!("{}:{}", scheme, loc));
    }
    if loc.starts_with('/') {
        let Some(pos) = current.find("://") else {
            return Err("Blocked invalid redirect base URL.".into());
        };
        let rest = &current[pos + 3..];
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let origin = &current[..pos + 3 + end];
        return Ok(format!("{}{}", origin, loc));
    }
    Err(format!("Blocked unsupported redirect location: {}", loc))
}

fn get_with_validated_redirects(
    url: &str,
    timeout_ms: u64,
    accept: Option<&str>,
    allow_loopback: bool,
) -> Result<ureq::http::Response<ureq::Body>, String> {
    let mut cur = assert_https_host_with(url, allow_loopback)?;
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_millis(timeout_ms)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .new_agent();
    for hop in 0..=8u8 {
        let mut req = agent.get(&cur).header("User-Agent", &ua());
        if let Some(a) = accept {
            req = req.header("Accept", a);
        }
        let resp = req.call().map_err(|e| e.to_string())?;
        let st = resp.status().as_u16();
        if matches!(st, 301 | 302 | 303 | 307 | 308) {
            if hop == 8 {
                return Err("Blocked too many update redirects.".into());
            }
            let loc = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| format!("Update HTTP {} without Location header", st))?;
            let next = resolve_update_redirect(&cur, loc)?;
            cur = assert_https_host_with(&next, allow_loopback)?;
            continue;
        }
        return Ok(resp);
    }
    Err("Blocked too many update redirects.".into())
}

fn ua() -> String {
    format!("SilverniaLauncher/{}", crate::status::APP_VERSION)
}

fn fetch_json(url: &str, timeout_ms: u64) -> Result<Value, String> {
    const MAX_JSON: u64 = 2 * 1024 * 1024;
    let resp = get_with_validated_redirects(url, timeout_ms, Some("application/vnd.github+json"), false)?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("GitHub API HTTP {}", status));
    }
    use std::io::Read;
    let mut buf = Vec::new();
    resp.into_body()
        .into_reader()
        .take(MAX_JSON + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > MAX_JSON {
        return Err("GitHub API response too large.".into());
    }
    serde_json::from_slice::<Value>(&buf).map_err(|e| e.to_string())
}

fn fetch_text(url: &str, timeout_ms: u64) -> String {
    const MAX_TEXT: u64 = 65536;
    let Ok(resp) = get_with_validated_redirects(url, timeout_ms, None, false) else {
        return String::new();
    };
    if resp.status().as_u16() != 200 {
        return String::new();
    }
    use std::io::Read;
    let mut buf = Vec::new();
    if resp.into_body().into_reader().take(MAX_TEXT + 1).read_to_end(&mut buf).is_err() {
        return String::new();
    }
    if buf.len() as u64 > MAX_TEXT {
        return String::new();
    }
    String::from_utf8(buf).unwrap_or_default()
}

// Silvernia publishes numeric stable versions (including legacy four-part
// builds) and -preview.N. Unknown suffixes must never be treated as stable.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Track {
    Preview(u64),
    Stable,
}

fn version_key(version: &str) -> Option<([u64; 4], Track)> {
    fn number(s: &str) -> Option<u64> {
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    }
    let (core, track) = match version.split_once("-preview.") {
        Some((core, n)) => (core, Track::Preview(number(n)?)),
        None => (version, Track::Stable),
    };
    let mut parts = core.split('.');
    let major = number(parts.next()?)?;
    let minor = number(parts.next()?)?;
    let patch = number(parts.next().unwrap_or("0"))?;
    let build = number(parts.next().unwrap_or("0"))?;
    parts.next().is_none().then_some(([major, minor, patch, build], track))
}

fn cmp_ver(a: &str, b: &str) -> i64 {
    let key = |v: &str| version_key(v.strip_prefix(['v', 'V']).unwrap_or(v));
    match (key(a), key(b)) {
        (Some(a), Some(b)) => a.cmp(&b) as i64,
        _ => 0, // fail closed on an unknown local version
    }
}

fn select_release(feed: &Value, preview: bool) -> Option<(&Value, &str)> {
    let releases = feed.as_array().map(Vec::as_slice).unwrap_or(std::slice::from_ref(feed));
    releases.iter().filter_map(|rel| {
        if rel["draft"] != false {
            return None;
        }
        let tag = rel["tag_name"].as_str()?;
        let version = tag.strip_prefix(['v', 'V']).unwrap_or(tag);
        let key = version_key(version)?;
        if version.split('-').next()?.split('.').count() < 3
            || (key.1 == Track::Stable && rel["prerelease"] != false)
            || (!preview && key.1 != Track::Stable)
        {
            return None;
        }
        Some((key, rel, version))
    }).max_by(|a, b| a.0.cmp(&b.0)).map(|(_, rel, version)| (rel, version))
}

fn launcher_asset(name: &str, version: &str) -> bool {
    version_key(version).is_some() && name.eq_ignore_ascii_case(&format!("SilverniaLauncher-{version}.exe"))
}

fn preview_enabled(ctx: &crate::readers::Ctx) -> bool {
    crate::update_prefs::get(&ctx.user_data)["channel"] == "preview"
}

pub fn app_update_check(ctx: &crate::readers::Ctx) -> Result<Value, String> {
    let current_version = crate::status::APP_VERSION;
    let preview = preview_enabled(ctx);
    let suffix = if preview { "?per_page=30" } else { "/latest" };
    let api_url = format!("https://api.github.com/repos/{SU_REPO}/releases{suffix}");
    let feed = fetch_json(&api_url, 12000)?;
    let (rel, latest_version) = select_release(&feed, preview)
        .ok_or("No published release on this channel.")?;
    let empty: Vec<Value> = vec![];
    let assets = rel.get("assets").and_then(|x| x.as_array()).unwrap_or(&empty);
    let exe_asset = assets
        .iter()
        .find(|x| launcher_asset(x["name"].as_str().unwrap_or(""), latest_version));
    let mut expected_sha = String::new();
    if let Some(asset) = exe_asset {
        let digest = asset.get("digest").and_then(|x| x.as_str()).unwrap_or("");
        let dm = regex::Regex::new(r"(?i)^sha256:([0-9a-f]{64})$").unwrap();
        if let Some(c) = dm.captures(digest) {
            expected_sha = c[1].to_lowercase();
        }
    }
    let available = cmp_ver(latest_version, current_version) > 0;
    if available && expected_sha.is_empty() {
        let sidecar = format!("SilverniaLauncher-{latest_version}.exe.sha256");
        let sum_asset = assets.iter().find(|x| x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&sidecar)))
            .or_else(|| assets.iter().find(|x| x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case("SHA256SUMS.txt"))));
        if let (Some(sum), Some(exe)) = (sum_asset, exe_asset) {
            if let Some(dl) = sum.get("browser_download_url").and_then(|x| x.as_str()) {
                let txt = fetch_text(dl, 10000);
                let lm = regex::Regex::new(r"(?i)^([0-9a-f]{64})\s+\*?(.+)$").unwrap();
                let exe_name = exe.get("name").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                for ln in txt.lines() {
                    if let Some(c) = lm.captures(ln.trim()) {
                        // package-release.sh runs sha256sum with an absolute path.
                        if c[2].trim().rsplit(['/', '\\']).next().is_some_and(|n| n.eq_ignore_ascii_case(&exe_name)) {
                            expected_sha = c[1].to_lowercase();
                            break;
                        }
                    }
                }
            }
        }
    }
    let dl_url = exe_asset.and_then(|x| x.get("browser_download_url")).and_then(|x| x.as_str()).unwrap_or("");
    let download_url = if available {
        if expected_sha.is_empty() {
            return Err("No matching launcher with a SHA-256 digest.".into());
        }
        assert_https_host(dl_url)?
    } else {
        String::new()
    };
    let mut delta_url = String::new();
    let mut delta_name = String::new();
    let mut delta_size = 0u64;
    let mut delta_sha = String::new();
    let mut delta_from = String::new();
    if available {
        let wanted = update_delta::asset_name(current_version, latest_version);
        if let Some(asset) = assets.iter().find(|x| x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&wanted))) {
            let digest = asset.get("digest").and_then(|x| x.as_str()).unwrap_or("");
            let dm = regex::Regex::new(r"(?i)^sha256:([0-9a-f]{64})$").unwrap();
            if let Some(c) = dm.captures(digest) {
                if let Some(raw_url) = asset.get("browser_download_url").and_then(|x| x.as_str()) {
                    if let Ok(url) = assert_https_host(raw_url) {
                        let size = asset.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
                        if size > 0 && size <= 256 * 1024 * 1024 {
                            delta_url = url;
                            delta_name = wanted;
                            delta_size = size;
                            delta_sha = c[1].to_lowercase();
                            delta_from = current_version.to_string();
                        }
                    }
                }
            }
        }
    }
    let release_url = match rel.get("html_url").and_then(|x| x.as_str()) {
        Some(u) => assert_https_host(u).unwrap_or_else(|_| format!("https://github.com/{}/releases", SU_REPO)),
        None => format!("https://github.com/{}/releases", SU_REPO),
    };
    let state = read_update_state(ctx);
    let dl_path = state.get("downloadedPath").and_then(|x| x.as_str()).unwrap_or("");
    let dl_ver = state.get("downloadedVer").and_then(|x| x.as_str()).unwrap_or("");
    let ready = available && dl_ver == latest_version && state["downloadedSha"] == expected_sha
        && std::path::Path::new(dl_path).is_file();
    let downloaded_sha = if ready { expected_sha.as_str() } else { "" };
    let info = json!({
        "currentVersion": current_version,
        "latestVersion": latest_version,
        "available": available,
        "assetName": exe_asset.and_then(|x| x.get("name")).and_then(|x| x.as_str()).unwrap_or(""),
        "assetSize": exe_asset.and_then(|x| x.get("size")).and_then(|x| x.as_i64()).unwrap_or(0),
        "downloadUrl": download_url,
        "releaseUrl": release_url,
        "expectedSha": expected_sha,
        "deltaUrl": delta_url,
        "deltaName": delta_name,
        "deltaSize": delta_size,
        "deltaSha256": delta_sha,
        "deltaFromVersion": delta_from,
        "notes": rel.get("body").and_then(|x| x.as_str()).unwrap_or("").chars().take(8000).collect::<String>(),
        "publishedAt": rel.get("published_at").and_then(|x| x.as_str()).unwrap_or(""),
        "ready": ready,
        "downloadedSha": downloaded_sha,
    });
    // Electron `_suState.latest = info` before returning.
    if preview != preview_enabled(ctx) {
        return Err("Release channel changed. Check again.".into());
    }
    if let Ok(mut g) = su_state().lock() {
        g.latest = Some(info.clone());
        g.channel = Some((ctx.user_data.clone(), preview));
    }
    Ok(info)
}

fn read_update_state(_ctx: &crate::readers::Ctx) -> Value {
    let s = su_state().lock().map(|g| g.clone()).unwrap_or_default();
    json!({
        "downloadedPath": s.downloaded_path,
        "downloadedVer": s.downloaded_ver,
        "downloadedSha": s.downloaded_sha,
    })
}

/// Use the same atomic partial merge as the app's preference IPC.
pub fn app_update_prefs_set(ctx: &crate::readers::Ctx, patch: &Value) -> Value {
    crate::update_prefs::set(&ctx.user_data, Some(patch))
        .unwrap_or_else(|e| crate::writes::err_vi(&e.to_string()))
}

// ---------- app-update download/apply write channels ----------
// Ports of `silver:app-update-download` (main_full.cjs @1675399) and
// `silver:app-update-apply` (@1678640): staged streaming download with sha256
// verification into the temp stage dir, then a detached PowerShell relaunch
// script that waits for this process to exit before starting the new binary.

fn is_symlink_or_reparse(p: &std::path::Path) -> bool {
    crate::mods::is_reparse_point(p)
        || std::fs::symlink_metadata(p)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
}

pub fn stage_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("SilverniaLauncher-Update")
}

/// `_suAssertHttpsHost` plus a loopback relaxation used ONLY by tests.
fn assert_https_host_with(raw: &str, allow_loopback: bool) -> Result<String, String> {
    if allow_loopback {
        if raw.len() > 2048
            || raw.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '\'' | '<' | '>' | '`'))
        {
            return Err("Blocked invalid update URL.".into());
        }
        if let Some(rest) = raw.get(..7).filter(|p| p.eq_ignore_ascii_case("http://")).map(|_| &raw[7..]) {
            let host = parse_authority_host(rest)?;
            if host == "127.0.0.1" || host == "localhost" {
                return Ok(raw.to_string());
            }
            return Err(format!("Blocked untrusted update host: {}", host));
        }
    }
    assert_https_host(raw)
}

/// Testable download core. `min_bytes` is 10 MiB in production; tests shrink it.
pub fn app_update_download_with(
    info: &Value,
    stage: &std::path::Path,
    min_bytes: u64,
    allow_loopback: bool,
    mut on_progress: impl FnMut(Value),
) -> Result<Value, String> {
    use sha2::Digest;
    use std::io::{Read, Write};

    let dl_url = info.get("downloadUrl").and_then(|x| x.as_str()).unwrap_or("");
    let available = info.get("available").and_then(|x| x.as_bool()).unwrap_or(false);
    if !available || dl_url.is_empty() {
        return Err("No newer release ready to download.".into());
    }
    let url = assert_https_host_with(dl_url, allow_loopback)?;
    let asset_name = info.get("assetName").and_then(|x| x.as_str()).unwrap_or("");
    let latest_ver = info.get("latestVersion").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if !launcher_asset(asset_name, &latest_ver) {
        return Err("Blocked unexpected update asset filename.".into());
    }
    if cmp_ver(&latest_ver, crate::status::APP_VERSION) <= 0 {
        return Err("No newer release ready to download.".into());
    }
    let expected_sha = info.get("expectedSha").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
    if !allow_loopback && (expected_sha.len() != 64 || !expected_sha.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("Missing or invalid SHA-256 digest.".into());
    }

    if crate::mods::has_reparse_ancestor_or_target(stage) {
        return Err("Refusing to use symlink or junction update stage directory.".into());
    }
    std::fs::create_dir_all(stage).map_err(|e| e.to_string())?;
    let target = stage.join(asset_name);
    if is_symlink_or_reparse(&target) {
        return Err("Refusing to write update binary through symlink.".into());
    }
    if target.exists() {
        let mut reusable = false;
        if !expected_sha.is_empty() {
            if let Ok(md) = std::fs::metadata(&target) {
                let strict_size = info.get("assetSize").and_then(|x| x.as_u64()).map_or(true, |n| n == 0 || n == md.len());
                if md.is_file()
                    && md.len() >= min_bytes
                    && strict_size
                    && crate::status::sha256_file_strict(&target).is_ok_and(|sha| sha == expected_sha)
                {
                    reusable = true;
                }
            }
        }
        if reusable {
            on_progress(json!({"pct": 100, "bytes": 0, "total": 0, "version": latest_ver}));
            return Ok(json!({
                "ready": true,
                "path": target.to_string_lossy(),
                "version": latest_ver,
                "sha256": expected_sha,
                "verified": true,
            }));
        }
        return Err("Staged update file already exists; refusing to overwrite.".into());
    }
    if crate::game::game_running() {
        return Err("Close the game before updating the launcher.".into());
    }
    match update_delta::try_download_and_apply(
        info,
        stage,
        &target,
        &expected_sha,
        min_bytes,
        allow_loopback,
        &mut on_progress,
    ) {
        Ok(Some(v)) => return Ok(v),
        Ok(None) => {}
        Err(e) => return Err(e),
    }
    let part = {
        // Unpredictable pid-nanos part name: the previous fixed `<target>.part`
        // path was pre-plantable as a symlink redirecting the download write.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut s = target.as_os_str().to_os_string();
        s.push(format!(".part-{}-{}", std::process::id(), nanos));
        std::path::PathBuf::from(s)
    };
    if is_symlink_or_reparse(&target) || is_symlink_or_reparse(&part) {
        return Err("Refusing to write update binary through symlink.".into());
    }

    let result = (|| -> Result<Value, String> {
        let mut resp = get_with_validated_redirects(&url, 300_000, None, allow_loopback)?;
        if resp.status().as_u16() != 200 {
            return Err(format!("Download HTTP {}", resp.status().as_u16()));
        }
        let total: u64 = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse().ok())
            .or_else(|| info.get("assetSize").and_then(|x| x.as_u64()))
            .unwrap_or(0);
        if total > 500 * 1024 * 1024 {
            return Err("Update binary exceeds 500 MB safety limit.".into());
        }
        let mut hasher = sha2::Sha256::new();
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)
            .map_err(|e| e.to_string())?;
        let mut reader = resp.body_mut().as_reader();
        let mut buf = [0u8; 65536];
        let mut got: u64 = 0;
        let mut mz: Vec<u8> = Vec::with_capacity(2);
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if mz.len() < 2 {
                let take = (2 - mz.len()).min(n);
                mz.extend_from_slice(&buf[..take]);
            }
            got += n as u64;
            if got > 500 * 1024 * 1024 {
                drop(out);
                let _ = std::fs::remove_file(&part);
                return Err("Update binary exceeds 500 MB safety limit.".into());
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            if total > 0 {
                let pct = (((got as f64 / total as f64) * 100.0).round() as u64).min(99);
                on_progress(json!({"pct": pct, "bytes": got, "total": total, "version": latest_ver}));
            }
        }
        out.flush().map_err(|e| e.to_string())?;
        drop(out);

        if got < min_bytes {
            let _ = std::fs::remove_file(&part);
            return Err("Downloaded update file is unexpectedly small.".into());
        }
        if mz.as_slice() != b"MZ" {
            let _ = std::fs::remove_file(&part);
            return Err("Downloaded file is not a valid Windows executable (MZ).".into());
        }
        let actual_sha = hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect::<String>();
        if actual_sha != expected_sha {
            let _ = std::fs::remove_file(&part);
            let exp12: String = expected_sha.chars().take(12).collect();
            let act12: String = actual_sha.chars().take(12).collect();
            return Err(format!("SHA-256 mismatch! Expected {}…, got {}…", exp12, act12));
        }
        // Re-check after the multi-second download: the .part file or target
        // could have been swapped for a symlink mid-transfer (TOCTOU). Verify
        // before the rename ever crosses a junction boundary.
        if is_symlink_or_reparse(&target) || is_symlink_or_reparse(&part) {
            let _ = std::fs::remove_file(&part);
            return Err("Refusing to write update binary through symlink.".into());
        }
        if target.exists() {
            let _ = std::fs::remove_file(&part);
            return Err("Staged update file already exists; refusing to overwrite.".into());
        }
        if let Err(e) = std::fs::hard_link(&part, &target) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Could not stage update without overwriting: {}", e));
        }
        let _ = std::fs::remove_file(&part);
        on_progress(json!({"pct": 100, "bytes": got, "total": got, "version": latest_ver}));
        Ok(json!({
            "ready": true,
            "path": target.to_string_lossy(),
            "version": latest_ver,
            "sha256": actual_sha,
            "verified": true,
        }))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// `silver:app-update-download` — guards the downloading flag and latest info,
/// mirrors the Electron thrown-Error strings through the qS io envelope.
pub fn app_update_download(on_progress: impl FnMut(Value)) -> Value {
    let info = {
        let Ok(mut g) = su_state().lock() else {
            return crate::writes::err_vi("Update download already in progress.");
        };
        if g.downloading {
            return crate::writes::err_vi("Update download already in progress.");
        }
        g.downloading = true;
        g.checked_release().cloned()
    };
    let finish = |v: Value| -> Value {
        if let Ok(mut g) = su_state().lock() {
            g.downloading = false;
        }
        v
    };
    let Some(info) = info else {
        return finish(crate::writes::err_vi("No newer release ready to download."));
    };
    match app_update_download_with(&info, &stage_dir(), 10 * 1024 * 1024, false, on_progress) {
        Ok(v) => {
            if let Ok(mut g) = su_state().lock() {
                g.downloading = false;
                g.downloaded_path = v.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string();
                g.downloaded_ver = v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string();
                g.downloaded_sha = v.get("sha256").and_then(|x| x.as_str()).unwrap_or("").to_string();
            }
            v
        }
        Err(msg) => finish(crate::writes::err_vi(&msg)),
    }
}

/// Testable apply core: writes apply-update.ps1, spawns powershell detached,
/// then quits. quit_delay_ms Some(0) quits synchronously for deterministic tests.
pub fn app_update_apply_with(
    fp: &str,
    stage: &std::path::Path,
    host: &dyn crate::host::Host,
    quit_delay_ms: Option<u64>,
) -> Result<Value, String> {
    if fp.is_empty() || fp.chars().any(|c| c.is_control()) {
        return Err("No downloaded update binary found.".into());
    }
    let fp_path = std::path::Path::new(fp);
    let Ok(md) = std::fs::symlink_metadata(fp_path) else {
        return Err("No downloaded update binary found.".into());
    };
    if md.file_type().is_symlink() || crate::mods::has_reparse_ancestor_or_target(fp_path) || !md.is_file() {
        return Err("No downloaded update binary found.".into());
    }
    let _ = std::fs::create_dir_all(stage);
    let script_path = stage.join("apply-update.ps1");
    let cur_pid = std::process::id();
    let mut esc = String::with_capacity(fp.len());
    for c in fp.chars() {
        match c {
            '\'' => esc.push_str("''"),
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => {
                use std::fmt::Write as _;
                let _ = write!(esc, "'+[char]0x{:04x}+'", c as u32);
            }
            _ => esc.push(c),
        }
    }
    let ps = format!(
        "Start-Sleep -Milliseconds 600\nfor ($i=0; $i -lt 40; $i++) {{ if (-not (Get-Process -Id {} -ErrorAction SilentlyContinue)) {{ break }}; Start-Sleep -Milliseconds 250 }}\nStart-Process -FilePath '{}'\n",
        cur_pid, esc
    );
    std::fs::write(&script_path, &ps).map_err(|e| e.to_string())?;
    let _ = host.spawn(&crate::host::SpawnRequest {
        exe: "powershell.exe".into(),
        args: vec![
            "-NoProfile".into(),
            "-WindowStyle".into(),
            "Hidden".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            script_path.to_string_lossy().to_string(),
        ],
        elevated: false,
        wait: false,
    });
    match quit_delay_ms {
        Some(0) => {
            let _ = host.quit(0);
        }
        Some(ms) => {
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                std::process::exit(0);
            });
        }
        None => {}
    }
    Ok(json!({"launching": true, "path": fp}))
}

/// `silver:app-update-apply` — reads the staged path from `_suState`.
pub fn app_update_apply(host: &dyn crate::host::Host) -> Value {
    if crate::game::game_running() {
        return crate::writes::err_vi("Close the game before applying the launcher update.");
    }
    let staged = su_state().lock().ok().and_then(|g| {
        let info = g.checked_release()?;
        (!g.downloading && info["latestVersion"] == g.downloaded_ver
            && info["expectedSha"] == g.downloaded_sha && !g.downloaded_sha.is_empty())
            .then(|| (g.downloaded_path.clone(), g.downloaded_sha.clone()))
    });
    let Some((fp, expected)) = staged else {
        return crate::writes::err_vi("No verified update for this channel. Check again.");
    };
    let path = std::path::Path::new(&fp);
    if crate::mods::has_reparse_ancestor_or_target(path)
        || crate::status::sha256_file_strict(path) != Ok(expected)
    {
        return crate::writes::err_vi("Staged update failed SHA-256 verification.");
    }
    match app_update_apply_with(&fp, &stage_dir(), host, Some(350)) {
        Ok(v) => v,
        Err(e) => crate::writes::err_vi(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_for(ud: &std::path::Path) -> crate::readers::Ctx {
        crate::readers::Ctx { user_data: ud.to_path_buf(), game: None }
    }

    #[test]
    fn allowed_host_assert_https_host_and_cmp_ver() {
        // allowlist: exact github infrastructure hosts only
        assert!(allowed_host("api.github.com"));
        assert!(allowed_host("github.com"));
        assert!(allowed_host("objects.githubusercontent.com"));
        assert!(allowed_host("release-assets.githubusercontent.com"));
        assert!(!allowed_host("evil.com"));
        assert!(!allowed_host("sub.github.com"));
        // https required, host must be allowlisted
        assert!(assert_https_host("https://api.github.com/repos/x").is_ok());
        let e = assert_https_host("http://github.com/x").unwrap_err();
        assert!(e.contains("HTTPS"), "got: {}", e);
        let e = assert_https_host("https://evil.com/x").unwrap_err();
        assert!(e.contains("untrusted"), "got: {}", e);
        // loopback relaxation is opt-in only
        assert!(assert_https_host_with("http://127.0.0.1:8080/a.exe", true).is_ok());
        assert!(assert_https_host_with("http://127.0.0.1:8080/a.exe", false).is_err());
        // version comparison: v-prefix stripped, numeric, 4 segments deep
        assert_eq!(cmp_ver("v2.0.0", "2.0.0"), 0);
        assert!(cmp_ver("1.10.0", "1.2.9") > 0);
        assert!(cmp_ver("1.7.6.11", "1.7.6.2") > 0);
        assert!(cmp_ver("1.0.0", "1.0.0.1") < 0);
        assert!(cmp_ver("V2.1", "2.0.9.9") > 0);
        assert!(cmp_ver("v2.0.0-preview.10", "2.0.0-preview.3") > 0);
        assert!(cmp_ver("2.0.0-preview.3", "2.0.0-preview.10") < 0);
        assert!(cmp_ver("2.0.0", "2.0.0-preview.10") > 0);
        assert!(cmp_ver("2.0.0-preview.10", "2.0.0") < 0);
        assert!(cmp_ver("1.7.6.11", "2.0.0-preview.3") < 0);
    }

    #[test]
    fn release_selection_is_numeric_and_channel_scoped() {
        let feed = json!([
            {"tag_name":"v3.0.0","draft":true,"prerelease":false},
            {"tag_name":"v2.0.0-preview.3","draft":false,"prerelease":true},
            {"tag_name":"v2.0.0-preview.10","draft":false,"prerelease":true},
            {"tag_name":"v2.0.0-preview.9","draft":false,"prerelease":false},
            {"tag_name":"v3.0.0-unknown","draft":false,"prerelease":false},
            {"tag_name":"1.7.6.11","draft":false,"prerelease":false}
        ]);
        assert_eq!(select_release(&feed, false).unwrap().1, "1.7.6.11");
        assert_eq!(select_release(&feed, true).unwrap().1, "2.0.0-preview.10");
        assert!(select_release(&feed[1], false).is_none());
        let version = "2.0.0-preview.10";
        assert!(launcher_asset("SilverniaLauncher-2.0.0-preview.10.exe", version));
        assert!(!launcher_asset("SilverniaLauncher-2.0.0.exe", version));
        assert!(!launcher_asset("SilverniaLauncher-2.0.0-preview.3.exe", version));
        assert!(!launcher_asset("setup.exe", version));
        assert!(!launcher_asset("SilverniaLauncher-../evil.exe", "../evil"));
    }

    #[test]
    fn update_download_rejects_missing_hash_and_downgrades_before_staging() {
        let stage = crate::testutil::unique_dir("upd-no-hash").join("stage");
        for (version, reason) in [("99.0.0-preview.10", "SHA-256"), ("1.0.0", "No newer")] {
            let info = json!({
                "available": true,
                "latestVersion": version,
                "assetName": format!("SilverniaLauncher-{version}.exe"),
                "downloadUrl": "https://github.com/"
            });
            let err = app_update_download_with(&info, &stage, 1, false, |_| {}).unwrap_err();
            assert!(err.contains(reason), "{err}");
            assert!(!stage.exists());
        }
        let _ = std::fs::remove_dir_all(stage.parent().unwrap());
    }

    #[test]
    fn app_update_prefs_set_merges_only_present_booleans_and_persists() {
        let ud = crate::testutil::unique_dir("upd-prefs");
        let ctx = ctx_for(&ud);
        // empty patch keeps the defaults
        let out = app_update_prefs_set(&ctx, &json!({}));
        assert_eq!(out, json!({"autoCheck": true, "autoDownload": false}));
        // only boolean keys present in the patch merge
        let out = app_update_prefs_set(&ctx, &json!({"autoCheck": false}));
        assert_eq!(out, json!({"autoCheck": false, "autoDownload": false}));
        let out = app_update_prefs_set(&ctx, &json!({"autoDownload": true, "autoCheck": "not-a-bool"}));
        assert_eq!(out, json!({"autoCheck": false, "autoDownload": true}));
        // merged state persists to disk
        assert_eq!(
            crate::readers::app_update_prefs_get(&ctx),
            json!({"autoCheck": false, "autoDownload": true})
        );
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn app_update_download_with_rejects_unavailable_bad_host_and_bad_filename() {
        let ud = crate::testutil::unique_dir("upd-dl");
        let stage = ud.join("stage");
        let noop = |_| {};
        // unavailable / empty url reject before any network access
        let r = app_update_download_with(&json!({"available": false}), &stage, 1, false, noop);
        assert_eq!(r.unwrap_err(), "No newer release ready to download.");
        let r = app_update_download_with(&json!({"available": true, "downloadUrl": ""}), &stage, 1, false, noop);
        assert_eq!(r.unwrap_err(), "No newer release ready to download.");
        // untrusted host rejected by the allowlist
        let r = app_update_download_with(
            &json!({"available": true, "downloadUrl": "https://evil.com/a.exe"}),
            &stage,
            1,
            false,
            noop,
        );
        assert!(r.unwrap_err().contains("untrusted"));
        // asset filename must match the launcher pattern
        let r = app_update_download_with(
            &json!({
                "available": true,
                "downloadUrl": "https://github.com/o/r/releases/download/v1/evil.bat",
                "assetName": "evil.bat"
            }),
            &stage,
            1,
            false,
            noop,
        );
        assert_eq!(r.unwrap_err(), "Blocked unexpected update asset filename.");
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn app_update_apply_with_validates_file_writes_script_spawns_and_quits() {
        let ud = crate::testutil::unique_dir("upd-apply");
        let stage = ud.join("stage");
        let host = crate::host::RecordingHost::new();
        // empty path and missing file both reject
        assert_eq!(
            app_update_apply_with("", &stage, &host, Some(0)).unwrap_err(),
            "No downloaded update binary found."
        );
        assert_eq!(
            app_update_apply_with(&ud.join("missing.exe").to_string_lossy(), &stage, &host, Some(0)).unwrap_err(),
            "No downloaded update binary found."
        );
        assert!(host.recorded().is_empty());
        // path with a single quote exercises PowerShell escaping
        let sub = ud.join("it's");
        std::fs::create_dir_all(&sub).unwrap();
        let exe = sub.join("SilverniaLauncher-2.1.0.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let fp = exe.to_string_lossy().to_string();
        let r = app_update_apply_with(&fp, &stage, &host, Some(0)).unwrap();
        assert_eq!(r["launching"], true);
        assert_eq!(r["path"], json!(fp));
        // script written with the quote escaped and this process id embedded
        let script = std::fs::read_to_string(stage.join("apply-update.ps1")).unwrap();
        assert!(script.contains("it''s"), "script missing escaped quote: {}", script);
        assert!(script.contains(&std::process::id().to_string()));
        // spawn (powershell, detached) then synchronous quit
        let rec = host.recorded();
        assert_eq!(rec.len(), 2);
        assert_eq!(rec[0].op, "spawn");
        assert_eq!(rec[0].args["exe"], "powershell.exe");
        assert_eq!(rec[0].args["wait"], false);
        assert_eq!(rec[1].op, "quit");
        assert_eq!(rec[1].args["exit_code"], 0);
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn assert_https_host_rejects_userinfo_backslash_and_loopback_prefix_smuggling() {
        for url in [
            "https://github.com:443@evil.com/a.exe",
            "https://github.com@evil.com/a.exe",
            "https://github.com\\evil.com/a.exe",
            "https://evil.com\\github.com/a.exe",
            "https://evil.com?x=github.com",
            "https://github.com:badport/a.exe",
            "https://github.com\n/a.exe",
        ] {
            assert!(assert_https_host(url).is_err(), "accepted {}", url.escape_debug());
        }
        for url in [
            "http://127.0.0.1.evil.com/a.exe",
            "http://localhost.evil.com/a.exe",
            "http://127.0.0.1@evil.com/a.exe",
            "http://127.0.0.1\\evil.com/a.exe",
        ] {
            assert!(assert_https_host_with(url, true).is_err(), "loopback relaxation accepted {}", url.escape_debug());
        }
        assert!(assert_https_host_with("http://127.0.0.1:8080/a.exe", true).is_ok());
        assert!(assert_https_host_with("http://localhost/a.exe", true).is_ok());
    }

    #[test]
    fn app_update_download_blocks_untrusted_redirect_and_apply_escapes_unicode_quotes() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let ud = crate::testutil::unique_dir("upd-redir-apply");
        let stage = ud.join("stage");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut req = [0u8; 4096];
                let _ = stream.read(&mut req);
                let _ = stream.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: https://evil.example.com/SilverniaLauncher-2.0.0.exe\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        });

        let url = format!("http://127.0.0.1:{}/dl", port);
        let result = app_update_download_with(
            &json!({
                "available": true,
                "downloadUrl": url,
                "assetName": "SilverniaLauncher-2.0.0.exe",
                "latestVersion": "2.0.0"
            }),
            &stage,
            1,
            true,
            |_| {},
        );
        let err = result.unwrap_err();
        assert!(err.contains("untrusted"), "unexpected error: {}", err);
        assert!(!stage.join("SilverniaLauncher-2.0.0.exe.part").exists());

        let host = crate::host::RecordingHost::new();
        assert!(app_update_apply_with("C:\\bad\npath.exe", &stage, &host, Some(0)).is_err());

        let sub = ud.join("O\u{2019}Brien");
        std::fs::create_dir_all(&sub).unwrap();
        let exe = sub.join("SilverniaLauncher-2.2.0.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let fp = exe.to_string_lossy().to_string();
        app_update_apply_with(&fp, &stage, &host, Some(0)).unwrap();
        let script = std::fs::read_to_string(stage.join("apply-update.ps1")).unwrap();
        assert!(script.contains("'+[char]0x2019+'"), "script missing unicode quote escape: {}", script);
        let _ = std::fs::remove_dir_all(&ud);
    }
}
