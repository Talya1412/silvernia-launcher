use serde_json::{json, Value};

pub const SU_REPO: &str = "Talya1412/silvernia-launcher";

/// `_suState` — in-memory update session state (main_full.cjs @1670050).
#[derive(Default, Clone)]
struct SuState {
    latest: Option<Value>,
    downloaded_path: String,
    downloaded_ver: String,
    downloaded_sha: String,
    downloading: bool,
}

fn su_state() -> &'static std::sync::Mutex<SuState> {
    static REAL: std::sync::OnceLock<std::sync::Mutex<SuState>> = std::sync::OnceLock::new();
    REAL.get_or_init(|| std::sync::Mutex::new(SuState::default()))
}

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
    let info = json!({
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
    });
    // Electron `_suState.latest = info` before returning.
    if let Ok(mut g) = su_state().lock() {
        g.latest = Some(info.clone());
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

/// silver:app-update-prefs-set — port of `_suWritePrefs` merge semantics
/// (main_full.cjs @1670257): only boolean keys present in the patch merge onto
/// the current prefs; the file is written JSON.stringify(next, null, 2) and the
/// merged object is returned.
pub fn app_update_prefs_set(ctx: &crate::readers::Ctx, patch: &Value) -> Value {
    let cur = crate::readers::app_update_prefs_get(ctx);
    let mut auto_check = cur.get("autoCheck").and_then(|v| v.as_bool()).unwrap_or(true);
    let mut auto_download = cur.get("autoDownload").and_then(|v| v.as_bool()).unwrap_or(false);
    if let Some(b) = patch.get("autoCheck").and_then(|v| v.as_bool()) {
        auto_check = b;
    }
    if let Some(b) = patch.get("autoDownload").and_then(|v| v.as_bool()) {
        auto_download = b;
    }
    let next = json!({"autoCheck": auto_check, "autoDownload": auto_download});
    let fp = ctx.user_data.join("silvernia-update.json");
    if let Some(dir) = fp.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&fp, serde_json::to_string_pretty(&next).unwrap_or_default());
    next
}

// ---------- app-update download/apply write channels ----------
// Ports of `silver:app-update-download` (main_full.cjs @1675399) and
// `silver:app-update-apply` (@1678640): staged streaming download with sha256
// verification into the temp stage dir, then a detached PowerShell relaunch
// script that waits for this process to exit before starting the new binary.

pub fn stage_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("SilverniaLauncher-Update")
}

/// `_suAssertHttpsHost` plus a loopback relaxation used ONLY by tests.
fn assert_https_host_with(raw: &str, allow_loopback: bool) -> Result<String, String> {
    if allow_loopback {
        let lower = raw.to_lowercase();
        if lower.starts_with("http://127.0.0.1") || lower.starts_with("http://localhost") {
            return Ok(raw.to_string());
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
    let name_re = regex::Regex::new(r"(?i)^SilverniaLauncher-[\d.]+\.exe$").unwrap();
    if !name_re.is_match(asset_name) {
        return Err("Blocked unexpected update asset filename.".into());
    }
    let latest_ver = info.get("latestVersion").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let expected_sha = info.get("expectedSha").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();

    std::fs::create_dir_all(stage).map_err(|e| e.to_string())?;
    let target = stage.join(asset_name);
    let part = {
        let mut s = target.as_os_str().to_os_string();
        s.push(".part");
        std::path::PathBuf::from(s)
    };

    let result = (|| -> Result<Value, String> {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_millis(300_000)))
            .build()
            .new_agent();
        let mut resp = agent
            .get(&url)
            .header("User-Agent", &ua())
            .call()
            .map_err(|e| {
                if let ureq::Error::StatusCode(code) = e {
                    format!("Download HTTP {}", code)
                } else {
                    e.to_string()
                }
            })?;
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
        let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut reader = resp.body_mut().as_reader();
        let mut buf = [0u8; 65536];
        let mut got: u64 = 0;
        let mut first_two: Option<[u8; 2]> = None;
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            if first_two.is_none() && n >= 2 {
                first_two = Some([buf[0], buf[1]]);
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
        if first_two != Some([0x4d, 0x5a]) {
            let _ = std::fs::remove_file(&part);
            return Err("Downloaded file is not a valid Windows executable (MZ).".into());
        }
        let actual_sha = hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect::<String>();
        if !expected_sha.is_empty() && actual_sha != expected_sha {
            let _ = std::fs::remove_file(&part);
            let exp12: String = expected_sha.chars().take(12).collect();
            let act12: String = actual_sha.chars().take(12).collect();
            return Err(format!("SHA-256 mismatch! Expected {}…, got {}…", exp12, act12));
        }
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
        on_progress(json!({"pct": 100, "bytes": got, "total": got, "version": latest_ver}));
        Ok(json!({
            "ready": true,
            "path": target.to_string_lossy(),
            "version": latest_ver,
            "sha256": actual_sha,
            "verified": !expected_sha.is_empty(),
        }))
    })();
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
        g.latest.clone()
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
    if fp.is_empty() || !std::path::Path::new(fp).is_file() {
        return Err("No downloaded update binary found.".into());
    }
    let _ = std::fs::create_dir_all(stage);
    let script_path = stage.join("apply-update.ps1");
    let cur_pid = std::process::id();
    let esc = fp.replace('\'', "''");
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
    let fp = su_state().lock().map(|g| g.downloaded_path.clone()).unwrap_or_default();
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
}
