use serde_json::{json, Value};

pub const SU_REPO: &str = "Talya1412/silvernia-launcher";

fn allowed_host(host: &str) -> bool {
    matches!(host, "api.github.com" | "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com")
}

fn assert_https_host(raw: &str) -> Result<String, String> {
    let lower = raw.to_lowercase();
    if !lower.starts_with("https://") {
        return Err("Blocked non-HTTPS update URL.".into());
    }
    let host = lower.trim_start_matches("https://").split('/').next().unwrap_or("").split(':').next().unwrap_or("").to_string();
    if !allowed_host(&host) {
        return Err(format!("Blocked untrusted update host: {}", host));
    }
    Ok(raw.to_string())
}

fn ua() -> String {
    format!("SilverniaLauncher/{}", crate::status::APP_VERSION)
}

fn fetch_json(url: &str, timeout_ms: u64) -> Result<Value, String> {
    let safe = assert_https_host(url)?;
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_millis(timeout_ms))).build().new_agent();
    let mut resp = agent
        .get(&safe)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", &ua())
        .call()
        .map_err(|e| e.to_string())?;
    if resp.status() != 200 {
        return Err(format!("GitHub API HTTP {}", resp.status()));
    }
    resp.body_mut().read_json::<Value>().map_err(|e| e.to_string())
}

fn fetch_text(url: &str, timeout_ms: u64) -> String {
    let safe = match assert_https_host(url) {
        Ok(s) => s,
        Err(_) => return String::new(),
    };
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_millis(timeout_ms))).build().new_agent();
    let Ok(mut resp) = agent.get(&safe).header("User-Agent", &ua()).call() else { return String::new() };
    if resp.status() != 200 {
        return String::new();
    }
    let Ok(txt) = resp.body_mut().read_to_string() else { return String::new() };
    if txt.len() <= 65536 { txt } else { String::new() }
}

fn cmp_ver(a: &str, b: &str) -> i64 {
    let pa: Vec<i64> = a.trim_start_matches(['v', 'V']).split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let pb: Vec<i64> = b.trim_start_matches(['v', 'V']).split('.').map(|x| x.parse().unwrap_or(0)).collect();
    let n = pa.len().max(pb.len()).max(4);
    for i in 0..n {
        let d = pa.get(i).copied().unwrap_or(0) - pb.get(i).copied().unwrap_or(0);
        if d != 0 {
            return d;
        }
    }
    0
}

pub fn app_update_check(ctx: &crate::readers::Ctx) -> Result<Value, String> {
    let current_version = crate::status::APP_VERSION;
    let api_url = format!("https://api.github.com/repos/{}/releases/latest", SU_REPO);
    let rel = fetch_json(&api_url, 12000)?;
    let tag = rel.get("tag_name").or_else(|| rel.get("name")).and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let re = regex::Regex::new(r"(?i)^v?(\d+\.\d+\.\d+(?:\.\d+)?)(?:-[A-Za-z0-9._-]+)?$").unwrap();
    let latest_version = re.captures(&tag).map(|c| c[1].to_string()).unwrap_or_default();
    if latest_version.is_empty() {
        return Err("Invalid release version tag.".into());
    }
    let empty: Vec<Value> = vec![];
    let assets = rel.get("assets").and_then(|x| x.as_array()).unwrap_or(&empty);
    let exe_re = regex::Regex::new(r"(?i)^SilverniaLauncher-[\d.]+\.exe$").unwrap();
    let any_exe = regex::Regex::new(r"(?i)\.exe$").unwrap();
    let exe_asset = assets
        .iter()
        .find(|x| exe_re.is_match(x.get("name").and_then(|n| n.as_str()).unwrap_or("")))
        .or_else(|| assets.iter().find(|x| any_exe.is_match(x.get("name").and_then(|n| n.as_str()).unwrap_or(""))));
    let mut expected_sha = String::new();
    if let Some(asset) = exe_asset {
        let digest = asset.get("digest").and_then(|x| x.as_str()).unwrap_or("");
        let dm = regex::Regex::new(r"(?i)^sha256:([0-9a-f]{64})$").unwrap();
        if let Some(c) = dm.captures(digest) {
            expected_sha = c[1].to_lowercase();
        }
    }
    if expected_sha.is_empty() {
        let sum_asset = assets.iter().find(|x| x.get("name").and_then(|n| n.as_str()).map(|n| n.to_lowercase().contains("sha256")).unwrap_or(false));
        if let (Some(sum), Some(exe)) = (sum_asset, exe_asset) {
            if let Some(dl) = sum.get("browser_download_url").and_then(|x| x.as_str()) {
                let txt = fetch_text(dl, 10000);
                let lm = regex::Regex::new(r"(?i)^([0-9a-f]{64})\s+\*?(.+)$").unwrap();
                let exe_name = exe.get("name").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                for ln in txt.lines() {
                    if let Some(c) = lm.captures(ln.trim()) {
                        if c[2].trim().to_lowercase() == exe_name {
                            expected_sha = c[1].to_lowercase();
                            break;
                        }
                    }
                }
            }
        }
    }
    if expected_sha.is_empty() {
        let body = rel.get("body").and_then(|x| x.as_str()).unwrap_or("");
        let bm = regex::Regex::new(r"(?i)sha256[:=\s`]+([0-9a-f]{64})").unwrap();
        if let Some(c) = bm.captures(body) {
            expected_sha = c[1].to_lowercase();
        }
    }
    let dl_url = exe_asset.and_then(|x| x.get("browser_download_url")).and_then(|x| x.as_str()).unwrap_or("");
    let available = cmp_ver(&latest_version, current_version) > 0 && !dl_url.is_empty();
    let download_url = if !dl_url.is_empty() { assert_https_host(dl_url).unwrap_or_default() } else { String::new() };
    let release_url = match rel.get("html_url").and_then(|x| x.as_str()) {
        Some(u) => assert_https_host(u).unwrap_or_else(|_| format!("https://github.com/{}/releases", SU_REPO)),
        None => format!("https://github.com/{}/releases", SU_REPO),
    };
    let state = read_update_state(ctx);
    let dl_path = state.get("downloadedPath").and_then(|x| x.as_str()).unwrap_or("");
    let dl_ver = state.get("downloadedVer").and_then(|x| x.as_str()).unwrap_or("");
    let ready = dl_ver == latest_version && !dl_path.is_empty() && std::path::Path::new(dl_path).is_file();
    let downloaded_sha = if dl_ver == latest_version { state.get("downloadedSha").and_then(|x| x.as_str()).unwrap_or("").to_string() } else { String::new() };
    Ok(json!({
        "currentVersion": current_version,
        "latestVersion": latest_version,
        "available": available,
        "assetName": exe_asset.and_then(|x| x.get("name")).and_then(|x| x.as_str()).unwrap_or(""),
        "assetSize": exe_asset.and_then(|x| x.get("size")).and_then(|x| x.as_i64()).unwrap_or(0),
        "downloadUrl": download_url,
        "releaseUrl": release_url,
        "expectedSha": expected_sha,
        "notes": rel.get("body").and_then(|x| x.as_str()).unwrap_or("").chars().take(8000).collect::<String>(),
        "publishedAt": rel.get("published_at").and_then(|x| x.as_str()).unwrap_or(""),
        "ready": ready,
        "downloadedSha": downloaded_sha,
    }))
}

fn read_update_state(_ctx: &crate::readers::Ctx) -> Value {
    json!({})
}
