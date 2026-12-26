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
    let lower = url.to_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return false;
    }
    let host = lower
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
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
pub fn versions_dir(user_data: &Path, mod_key: &str) -> PathBuf {
    user_data.join("silver").join("mods-v2").join("versions").join(mod_key)
}

pub fn store_version(user_data: &Path, mod_key: &str, version: &str, archive: &Path) -> ModsResult<PathBuf> {
    let dir = versions_dir(user_data, mod_key).join(version);
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(archive.file_name().map(|n| n.to_os_string()).unwrap_or_else(|| "archive.bin".into()));
    std::fs::copy(archive, &target)?;
    // keep at most 2 versions: current + previous
    let mut versions: Vec<PathBuf> = std::fs::read_dir(versions_dir(user_data, mod_key))
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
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
    let dir = versions_dir(user_data, mod_key);
    let mut versions: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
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
    let staging = std::env::temp_dir().join(format!(
        "sln-upd-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() % 1_000_000_000
    ));
    let fname = dl_url.rsplit('/').next().unwrap_or("update.bin").split('?').next().unwrap_or("update.bin").to_string();
    let dst = staging.join(if fname.is_empty() { "update.bin".to_string() } else { fname });
    let _ = std::fs::create_dir_all(&staging);
    let mut opts = crate::net::DownloadOpts::new(&dl_url, &dst);
    opts.expected_size = size;
    opts.expected_sha256 = sha;
    crate::net::download(&opts).map_err(super::ModsError::Io)?;
    let stored = store_version(user_data, mod_key, &latest, &dst)?;
    let _ = std::fs::remove_dir_all(&staging);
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
