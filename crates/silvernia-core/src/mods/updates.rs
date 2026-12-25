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

// item 16 unfinished parts refuse: no download with Range/ETag resume yet
pub fn download_update(_user_data: &Path, _mod_key: &str) -> ModsResult<Value> {
    Err(super::ModsError::Unsupported("not-implemented: update download (Range/ETag resume, hash+size verification) is not implemented".into()))
}
