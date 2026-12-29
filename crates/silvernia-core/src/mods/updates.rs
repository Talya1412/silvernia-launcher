use super::apply::{receipts_dir, Receipt};
use super::ModsResult;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn workshop_installed(user_data: &Path) -> Value {
    crate::readers::read_json_file(&user_data.join("silver-workshop-installed.json")).unwrap_or_else(|| json!({}))
}

pub fn read_receipts(user_data: &Path) -> Vec<Receipt> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(receipts_dir(user_data)) {
        for e in rd.flatten() {
            if e.path().extension().map(|x| x == "json").unwrap_or(false) {
                if let Some(v) = crate::readers::read_json_file(&e.path()) {
                    out.push(Receipt::from_json(&v));
                }
            }
        }
    }
    out
}

// injectable fetcher: given a url, returns (status, body). production uses ureq,
// tests use a local HTTP server or a stub.
pub trait Fetcher {
    fn get(&self, url: &str) -> Result<(u16, String), String>;
}

pub struct UreqFetcher;

impl Fetcher for UreqFetcher {
    fn get(&self, url: &str) -> Result<(u16, String), String> {
        let resp = ureq::get(url).call().map_err(|e| e.to_string())?;
        let status: u16 = resp.status().into();
        let body = resp.into_body().read_to_string().map_err(|e| e.to_string())?;
        Ok((status, body))
    }
}

pub const ALLOWED_HOSTS: [&str; 4] = ["modulus.top", "gamebanana.com", "nexusmods.com", "dl.modulus.top"];

pub fn host_allowed(url: &str) -> bool {
    // Canonicalize first (oracle new URL().href): spaces percent-encode and
    // `'` passes; control chars, backslash, quotes, angles and backtick reject.
    let Some(canonical) = crate::net::canonical_href(url) else {
        return false;
    };
    let lower = canonical.to_lowercase();
    let rest = if let Some(r) = lower.strip_prefix("https://") {
        r
    } else if let Some(r) = lower.strip_prefix("http://") {
        r
    } else {
        return false;
    };
    // backslash is a path separator for many URL parsers: it must terminate the
    // authority or `evil.com\modulus.top` would smuggle a fake host boundary.
    let auth_end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    // userinfo (`user@host`) makes the real host the part after `@` — reject
    // outright so `modulus.top@evil.com` cannot pass as an allowed host.
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    // Validate a port suffix strictly: `host:` with an empty or non-numeric port
    // must not silently degrade to the bare host and pass the allowlist.
    let host = if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        h
    } else {
        authority
    };
    if host.is_empty() || host.starts_with('.') || host.ends_with('.') || host.contains("..") {
        return false;
    }
    ALLOWED_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{}", h)))
}

fn version_newer(candidate: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim_start_matches('v')
            .split(['.', '-', '_'])
            .map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0))
            .collect()
    };
    let a = parse(candidate);
    let b = parse(current);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

// check updates against catalogue data via the injectable fetcher. modulus mods
// query the modulus api; other origins report unknown unless a catalog entry matches.
pub fn check_updates_with(user_data: &Path, fetcher: &dyn Fetcher) -> Value {
    let receipts = read_receipts(user_data);
    let mut results = vec![];
    for r in receipts {
        let src = &r.source;
        let origin = src["origin"].as_str().unwrap_or("unknown").to_string();
        let current = src["version"].as_str().unwrap_or("").to_string();
        let mod_id = src["modId"].as_u64().or_else(|| src["id"].as_u64());
        let mut entry = json!({
            "modKey": r.mod_key,
            "name": r.name,
            "origin": origin,
            "currentVersion": current,
        });
        match (origin.as_str(), mod_id) {
            ("modulus", Some(id)) => {
                let url = format!("https://modulus.top/api/mods/{}", id);
                match fetcher.get(&url) {
                    Ok((200, body)) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&body) {
                            let latest = v["version"].as_str().or_else(|| v["data"]["version"].as_str()).unwrap_or("").to_string();
                            let newer = !latest.is_empty() && version_newer(&latest, &current);
                            entry["updateStatus"] = json!(if newer { "yes" } else { "no" });
                            entry["latestVersion"] = json!(latest);
                            entry["checked"] = json!(true);
                            if newer {
                                entry["downloadUrl"] = v["downloadUrl"].clone();
                            }
                        } else {
                            entry["updateStatus"] = json!("unknown");
                            entry["reason"] = json!("unparseable catalogue response");
                        }
                    }
                    Ok((st, _)) => {
                        entry["updateStatus"] = json!("unknown");
                        entry["reason"] = json!(format!("catalogue http {}", st));
                    }
                    Err(e) => {
                        entry["updateStatus"] = json!("unknown");
                        entry["reason"] = json!(e);
                    }
                }
            }
            _ => {
                entry["updateStatus"] = json!("unknown");
                entry["checked"] = json!(false);
                entry["reason"] = json!("no catalogue source for this origin");
            }
        }
        results.push(entry);
    }
    json!({"mods": results})
}

pub fn check_updates(user_data: &Path) -> Value {
    check_updates_with(user_data, &UreqFetcher)
}

// 2-version store: <userData>/silver/mods-v2/versions/<modKey>/<version>/ holds
// the downloaded archive of each version, so update rollback reinstalls the
// previous one.
/// Validate a remote-controlled value used as ONE filesystem segment
/// (mod key or version tag). Rejects traversal, separators, reserved device
/// names, trailing dots/spaces and control characters through sanitize_rel.
fn safe_segment(s: &str, label: &str) -> ModsResult<()> {
    if s.is_empty() || s.contains(['/', '\\']) || super::sanitize_rel(s).is_err() {
        return Err(super::ModsError::Invalid(format!("invalid {}: {}", label, s)));
    }
    Ok(())
}

/// Extract a single safe filename from a download URL, falling back to
/// `fallback` if the tail segment is empty, contains separators, or fails
/// `sanitize_rel` (traversal, reserved Windows device names, trailing dots/spaces, etc.).
pub(crate) fn safe_download_filename(url: &str, fallback: &str) -> String {
    let no_query = url.split(['?', '#']).next().unwrap_or("");
    let cand = no_query.rsplit(['/', '\\']).next().unwrap_or("");
    if !cand.is_empty() && !cand.contains(['/', '\\']) && super::sanitize_rel(cand).is_ok() {
        cand.to_string()
    } else {
        fallback.to_string()
    }
}

pub fn versions_dir(user_data: &Path, mod_key: &str) -> PathBuf {
    user_data.join("silver").join("mods-v2").join("versions").join(mod_key)
}

pub fn store_version(user_data: &Path, mod_key: &str, version: &str, archive: &Path) -> ModsResult<PathBuf> {
    safe_segment(mod_key, "mod_key")?;
    safe_segment(version, "version")?;
    let dir = versions_dir(user_data, mod_key).join(version);
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(archive.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| "archive.bin".into()));
    std::fs::copy(archive, &target)?;
    // keep at most 2 versions: current + previous
    let mut versions: Vec<PathBuf> = std::fs::read_dir(versions_dir(user_data, mod_key))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    // only real directories: never prune through a symlink/junction,
                    // or remove_dir_all would delete the target outside the store.
                    std::fs::symlink_metadata(p)
                        .map(|m| m.is_dir() && !m.file_type().is_symlink())
                        .unwrap_or(false)
                        && !super::is_reparse_point(p)
                })
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    while versions.len() > 2 {
        if let Some(old) = versions.first() {
            let _ = std::fs::remove_dir_all(old);
        }
        versions.remove(0);
    }
    Ok(target)
}

pub fn previous_version(user_data: &Path, mod_key: &str, current: &str) -> Option<PathBuf> {
    if safe_segment(mod_key, "mod_key").is_err() {
        return None;
    }
    let dir = versions_dir(user_data, mod_key);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let p = e.path();
                    std::fs::symlink_metadata(&p)
                        .map(|m| m.is_dir() && !m.file_type().is_symlink())
                        .unwrap_or(false)
                        && !super::is_reparse_point(&p)
                })
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    versions.sort();
    versions.retain(|v| v != current);
    let prev = versions.pop()?;
    let vdir = dir.join(&prev);
    let first = std::fs::read_dir(&vdir).ok()?.flatten().next()?.path();
    Some(first)
}

/// download_update: resolve the latest version for an installed mod through the
/// catalogue (injectable fetcher for tests), download it through core::net::download
/// (.part/Range/ETag/resume/verify inside), store it in the 2-version store and
/// return the stored path + version. The caller decides when to apply it.
pub fn download_update_with(user_data: &Path, mod_key: &str, fetcher: &dyn Fetcher) -> ModsResult<Value> {
    let receipts = read_receipts(user_data);
    let r = receipts
        .iter()
        .find(|r| r.mod_key == mod_key)
        .ok_or_else(|| super::ModsError::Invalid(format!("no receipt for {}", mod_key)))?;
    let src = &r.source;
    let origin = src["origin"].as_str().unwrap_or("unknown");
    let mod_id = src["modId"].as_u64().or_else(|| src["id"].as_u64());
    if origin != "modulus" || mod_id.is_none() {
        return Err(super::ModsError::Unsupported(format!(
            "update download for origin '{}' is not available (no catalogue source)",
            origin
        )));
    }
    let id = mod_id.unwrap();
    let url = format!("https://modulus.top/api/mods/{}", id);
    let (status, body) = fetcher.get(&url).map_err(super::ModsError::Io)?;
    if status != 200 {
        return Err(super::ModsError::Io(format!("catalogue http {}", status)));
    }
    let v: Value = serde_json::from_str(&body).map_err(|e| super::ModsError::Io(e.to_string()))?;
    let latest = v["version"].as_str().or_else(|| v["data"]["version"].as_str()).unwrap_or("").to_string();
    if latest.is_empty() {
        return Err(super::ModsError::Io("catalogue response has no version".into()));
    }
    let dl_url = v["downloadUrl"]
        .as_str()
        .or_else(|| v["data"]["downloadUrl"].as_str())
        .ok_or_else(|| super::ModsError::Io("catalogue response has no downloadUrl".into()))?
        .to_string();
    let size = v["size"].as_u64().or_else(|| v["data"]["size"].as_u64()).unwrap_or(0);
    let sha = v["sha256"].as_str().or_else(|| v["data"]["sha256"].as_str()).map(String::from);
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let staging = std::env::temp_dir().join(format!(
        "sln-upd-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() % 1_000_000_000,
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let fname = safe_download_filename(&dl_url, "update.bin");
    let dst = staging.join(&fname);
    let _ = std::fs::create_dir_all(&staging);
    // RAII: any early `?` return below (download failure, hash mismatch, unsafe
    // store path) still removes the staging dir — no orphaned temp copies.
    struct StagingGuard(PathBuf);
    impl Drop for StagingGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _staging_guard = StagingGuard(staging.clone());
    let mut opts = crate::net::DownloadOpts::new(&dl_url, &dst);
    opts.expected_size = size;
    opts.expected_sha256 = sha;
    crate::net::download(&opts).map_err(super::ModsError::Io)?;
    let stored = store_version(user_data, mod_key, &latest, &dst)?;
    Ok(json!({
        "modKey": mod_key,
        "version": latest,
        "storedArchive": stored.to_string_lossy(),
        "previous": previous_version(user_data, mod_key, &latest).map(|p| p.to_string_lossy().to_string()),
    }))
}

pub fn download_update(user_data: &Path, mod_key: &str) -> ModsResult<Value> {
    download_update_with(user_data, mod_key, &UreqFetcher)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_allowed_and_version_newer() {
        // host_allowed
        assert!(host_allowed("https://modulus.top/api/1"));
        assert!(host_allowed("https://files.gamebanana.com/x"));
        assert!(host_allowed("https://cdn.nexusmods.com/a"));
        assert!(host_allowed("http://dl.modulus.top/a"), "subdomain + http both pass the host check");
        assert!(!host_allowed("https://evil.com/a"));
        assert!(!host_allowed("ftp://modulus.top/a"), "non-http(s) scheme rejected");
        assert!(!host_allowed("https://notmodulus.top/a"), "suffix without dot boundary rejected");

        // version_newer
        assert!(version_newer("1.2.0", "1.1.9"));
        assert!(version_newer("v2.0", "1.9.9"), "v-prefix stripped");
        assert!(!version_newer("1.0.0", "1.0.0"), "equal not newer");
        assert!(!version_newer("1.0", "1.0.1"), "shorter older");
        assert!(version_newer("1.10", "1.2"), "numeric not lexical compare");
    }

    #[test]
    fn store_version_keeps_two_and_previous_version_finds_prior() {
        let ud = crate::testutil::unique_dir("updates-store");
        std::fs::create_dir_all(&ud).unwrap();
        let arc = ud.join("mod.zip");
        std::fs::write(&arc, b"zipdata").unwrap();

        store_version(&ud, "mk1", "1.0", &arc).expect("store 1.0");
        store_version(&ud, "mk1", "1.1", &arc).expect("store 1.1");
        store_version(&ud, "mk1", "1.2", &arc).expect("store 1.2");

        // at most 2 versions kept: 1.0 pruned, 1.1 + 1.2 remain
        let mut dirs: Vec<String> = std::fs::read_dir(versions_dir(&ud, "mk1"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        dirs.sort();
        assert_eq!(dirs, vec!["1.1".to_string(), "1.2".to_string()], "kept 2 newest: {:?}", dirs);

        // previous_version(1.2) -> 1.1/mod.zip
        let p = previous_version(&ud, "mk1", "1.2").expect("prev of 1.2");
        assert_eq!(p.parent().unwrap().file_name().unwrap().to_string_lossy(), "1.1");
        assert_eq!(p.file_name().unwrap().to_string_lossy(), "mod.zip");

        // previous_version(1.1) -> 1.2 (the other remaining)
        let p2 = previous_version(&ud, "mk1", "1.1").expect("prev of 1.1");
        assert_eq!(p2.parent().unwrap().file_name().unwrap().to_string_lossy(), "1.2");

        // unknown mod key -> None
        assert!(previous_version(&ud, "mk_none", "1.0").is_none());

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn check_updates_with_handles_modulus_and_non_modulus_receipts() {
        let ud = crate::testutil::unique_dir("updates-check");
        let rd = crate::mods::apply::receipts_dir(&ud);
        std::fs::create_dir_all(&rd).unwrap();
        std::fs::write(
            rd.join("m1.json"),
            serde_json::to_string(&json!({"modKey":"m1","name":"Mod1","txid":"t1","files":[],"installedAt":1,"source":{"origin":"modulus","modId":42,"version":"1.0"},"enabled":true})).unwrap(),
        )
        .unwrap();
        std::fs::write(
            rd.join("l1.json"),
            serde_json::to_string(&json!({"modKey":"l1","name":"Local1","txid":"t2","files":[],"installedAt":1,"source":{"origin":"local","version":"1.0"},"enabled":true})).unwrap(),
        )
        .unwrap();

        struct StubFetcher;
        impl Fetcher for StubFetcher {
            fn get(&self, _url: &str) -> Result<(u16, String), String> {
                Ok((200, r#"{"version":"1.2","downloadUrl":"https://dl.modulus.top/42.zip"}"#.to_string()))
            }
        }

        let res = check_updates_with(&ud, &StubFetcher);
        let mods = res["mods"].as_array().expect("mods array");
        let m1 = mods.iter().find(|m| m["modKey"] == "m1").expect("m1 entry");
        assert_eq!(m1["updateStatus"], json!("yes"), "newer available");
        assert_eq!(m1["latestVersion"], json!("1.2"));
        assert_eq!(m1["checked"], json!(true));
        assert_eq!(m1["downloadUrl"], json!("https://dl.modulus.top/42.zip"));

        let l1 = mods.iter().find(|m| m["modKey"] == "l1").expect("l1 entry");
        assert_eq!(l1["updateStatus"], json!("unknown"), "non-modulus -> unknown");
        assert_eq!(l1["checked"], json!(false));

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn store_version_and_previous_version_reject_traversal_and_skip_junctions() {
        let ud = crate::testutil::unique_dir("updates-sec");
        std::fs::create_dir_all(&ud).unwrap();
        let arc = ud.join("mod.zip");
        std::fs::write(&arc, b"zipdata").unwrap();

        // traversal / reserved / separator segments rejected before touching disk
        assert!(matches!(store_version(&ud, "../evil", "1.0", &arc), Err(crate::mods::ModsError::Invalid(_))), "mod_key traversal");
        assert!(matches!(store_version(&ud, "mk1", "../../evil", &arc), Err(crate::mods::ModsError::Invalid(_))), "version traversal");
        assert!(matches!(store_version(&ud, "mk1", "CON", &arc), Err(crate::mods::ModsError::Invalid(_))), "reserved device");
        assert!(matches!(store_version(&ud, "mk1", "a/b", &arc), Err(crate::mods::ModsError::Invalid(_))), "separator");
        assert!(previous_version(&ud, "../evil", "1.0").is_none(), "previous traversal -> None");
        assert!(!ud.join("evil").exists(), "no escape dir created");

        // junction protection during prune
        let outside = ud.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("keep.txt"), b"keep").unwrap();
        store_version(&ud, "mk1", "1.1", &arc).unwrap();
        store_version(&ud, "mk1", "1.2", &arc).unwrap();
        let junc = versions_dir(&ud, "mk1").join("0.0");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping junction sub-check: {}", String::from_utf8_lossy(&st.stderr));
        } else {
            // storing a third version triggers pruning of the oldest entries; the
            // junction "0.0" sorts first but must never be followed or deleted.
            store_version(&ud, "mk1", "1.3", &arc).unwrap();
            assert!(outside.join("keep.txt").is_file(), "junction target content must survive pruning");
            let _ = std::fs::remove_dir(&junc);
        }

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn host_allowed_rejects_userinfo_backslash_and_safe_download_filename_sanitizes() {
        // userinfo smuggling: the real host is after '@' — must not match allowlist
        assert!(!host_allowed("https://modulus.top@evil.com/a.zip"), "userinfo before evil host");
        assert!(!host_allowed("https://evil.com@modulus.top/a.zip"), "userinfo before allowed host");
        // backslash smuggling in either direction must be rejected
        assert!(!host_allowed("https://evil.com\\modulus.top/a.zip"), "backslash smuggle before allowed host");
        assert!(!host_allowed("https://modulus.top\\evil.com/a.zip"), "backslash smuggle after allowed host");
        // control / whitespace rejected
        assert!(!host_allowed("https://modulus.top/a\nb"), "newline in url");
        // legitimate hosts still pass
        assert!(host_allowed("https://modulus.top/api/1"), "apex allowed");
        assert!(host_allowed("https://files.gamebanana.com/x/y.zip"), "subdomain allowed");

        // strict port validation: empty or non-numeric port must not degrade to bare host
        assert!(host_allowed("https://modulus.top:443/api/1"), "explicit numeric port still passes");
        assert!(host_allowed("https://files.gamebanana.com:8443/x"), "subdomain with numeric port passes");
        assert!(!host_allowed("https://modulus.top:abc/api/1"), "non-numeric port rejected");
        // WHATWG canonicalization drops an empty port (`new URL` accepts and
        // normalizes it), so the canonical form is the plain allowed host
        assert!(host_allowed("https://modulus.top:/api/1"), "empty port canonicalizes to bare host");
        assert!(!host_allowed("https://modulus.top:443a/api/1"), "trailing-alpha port rejected");
        // quote/angle/backtick injection in the raw url rejected
        assert!(!host_allowed("https://modulus.top/\"x"), "quote in path rejected");
        assert!(!host_allowed("https://modulus.top/<x"), "angle bracket rejected");
        // oversize url rejected
        let long = format!("https://modulus.top/{}", "x".repeat(2048));
        assert!(!host_allowed(&long), "oversize url rejected");

        // safe_download_filename: normal tail preserved
        assert_eq!(
            safe_download_filename("https://dl.modulus.top/files/mod_v2.zip?token=1#frag", "update.bin"),
            "mod_v2.zip"
        );
        // traversal / reserved / trailing-dot tails fall back
        assert_eq!(safe_download_filename("https://dl.modulus.top/..", "update.bin"), "update.bin");
        assert_eq!(safe_download_filename("https://dl.modulus.top/CON?x=1", "update.bin"), "update.bin");
        assert_eq!(safe_download_filename("https://dl.modulus.top/bad.", "update.bin"), "update.bin");
        // backslash-separated tail: last segment extracted and validated
        assert_eq!(
            safe_download_filename("https://dl.modulus.top/foo/..\\..\\evil.dll", "update.bin"),
            "evil.dll"
        );
        // empty tail falls back
        assert_eq!(safe_download_filename("https://dl.modulus.top/", "update.bin"), "update.bin");
    }
}
