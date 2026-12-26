use super::ModsResult;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn queue_path(user_data: &Path) -> PathBuf {
    user_data.join("silver").join("mods-v2").join("queue.json")
}

pub fn read_queue(user_data: &Path) -> Vec<Value> {
    crate::readers::read_json_file(&queue_path(user_data))
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

pub fn write_queue(user_data: &Path, items: &[Value]) -> ModsResult<()> {
    let p = queue_path(user_data);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&json!(items)).unwrap_or_default())?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

pub fn enqueue(user_data: &Path, item: Value) -> ModsResult<Value> {
    let mut items = read_queue(user_data);
    let id = format!("mq-{}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0), items.len());
    let mut item = item;
    item["id"] = json!(id);
    item["status"] = json!("queued");
    items.push(item);
    write_queue(user_data, &items)?;
    Ok(json!({"queued": id}))
}

pub fn list(user_data: &Path) -> Value {
    json!({"items": read_queue(user_data), "applying": false})
}

/// enqueue a download item: {url, modKey, version, size?, sha256?}.
/// Validated eagerly (host allowlist) so bad items never enter the queue.
pub fn enqueue_download(user_data: &Path, item: Value) -> ModsResult<Value> {
    let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("");
    if url.is_empty() {
        return Err(super::ModsError::Invalid("download item has no url".into()));
    }
    if !crate::net::url_permitted(url) {
        return Err(super::ModsError::Unsafe(format!("download url not permitted: {}", url)));
    }
    let mut it = item.clone();
    it["kind"] = json!("download");
    enqueue(user_data, it)
}

/// process the queue: each queued download item is fetched through
/// core::net::download (.part/Range+ETag resume, 5 tries backoff, concurrency 2,
/// size+hash verification — all inside the manager). Successful downloads land in
/// the 2-version store when they carry modKey+version, else in the downloads
/// staging dir. Failed items stay in the queue with status failed + message.
pub fn process_queue(user_data: &Path) -> ModsResult<Value> {
    let items = read_queue(user_data);
    if items.is_empty() {
        return Ok(json!({"processed": 0, "failed": 0, "items": []}));
    }
    let mut out_items: Vec<Value> = vec![];
    let mut processed = 0i64;
    let mut failed = 0i64;
    for item in items {
        if item.get("status").and_then(|v| v.as_str()) != Some("queued") {
            out_items.push(item);
            continue;
        }
        let url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let fname = url.rsplit('/').next().unwrap_or("download.bin").split('?').next().unwrap_or("download.bin").to_string();
        let staging = user_data.join("silver").join("mods-v2").join("downloads");
        let _ = std::fs::create_dir_all(&staging);
        let dst = staging.join(if fname.is_empty() { "download.bin".to_string() } else { fname });
        let mut opts = crate::net::DownloadOpts::new(&url, &dst);
        opts.expected_size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        opts.expected_sha256 = item.get("sha256").and_then(|v| v.as_str()).map(String::from);
        let mut it = item.clone();
        match crate::net::download(&opts) {
            Ok(size) => {
                processed += 1;
                it["status"] = json!("done");
                it["bytes"] = json!(size);
                it["file"] = json!(dst.to_string_lossy());
                if let (Some(mk), Some(ver)) = (
                    item.get("modKey").and_then(|v| v.as_str()),
                    item.get("version").and_then(|v| v.as_str()),
                ) {
                    if let Ok(stored) = super::updates::store_version(user_data, mk, ver, &dst) {
                        it["storedArchive"] = json!(stored.to_string_lossy());
                    }
                }
            }
            Err(e) => {
                failed += 1;
                it["status"] = json!("failed");
                it["error"] = json!(e.chars().take(200).collect::<String>());
            }
        }
        out_items.push(it);
    }
    write_queue(user_data, &out_items)?;
    Ok(json!({"processed": processed, "failed": failed, "items": out_items}))
}
