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
        let fname = super::updates::safe_download_filename(&url, "download.bin");
        let staging = user_data.join("silver").join("mods-v2").join("downloads");
        let _ = std::fs::create_dir_all(&staging);
        let dst = staging.join(&fname);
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enqueue_list_and_read_write_roundtrip() {
        let ud = crate::testutil::unique_dir("queue-rw");
        std::fs::create_dir_all(&ud).unwrap();

        // empty queue baseline
        assert!(read_queue(&ud).is_empty(), "no queue file -> empty");
        let l = list(&ud);
        assert_eq!(l["items"], json!([]));
        assert_eq!(l["applying"], json!(false));
        // process on empty queue is a no-op success
        let p = process_queue(&ud).expect("process empty ok");
        assert_eq!(p["processed"], json!(0));
        assert_eq!(p["failed"], json!(0));
        assert_eq!(p["items"], json!([]));

        // enqueue assigns an mq- id, queued status, and round-trips
        let r = enqueue(&ud, json!({"action": "x"})).expect("enqueue ok");
        let qid = r["queued"].as_str().unwrap().to_string();
        assert!(qid.starts_with("mq-"), "id prefix: {}", qid);
        let items = read_queue(&ud);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["status"], json!("queued"));
        assert_eq!(items[0]["action"], json!("x"));
        assert_eq!(items[0]["id"], json!(qid));

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn enqueue_download_validates_url_and_host_allowlist() {
        let ud = crate::testutil::unique_dir("queue-dl");
        std::fs::create_dir_all(&ud).unwrap();

        // missing url -> Invalid
        let r = enqueue_download(&ud, json!({"modKey": "k"}));
        assert!(matches!(r, Err(super::super::ModsError::Invalid(_))), "no url -> Invalid");

        // disallowed host -> Unsafe
        let r = enqueue_download(&ud, json!({"url": "https://evil.example.com/a.zip"}));
        assert!(matches!(r, Err(super::super::ModsError::Unsafe(_))), "evil host -> Unsafe");

        // non-https on an allowed host -> Unsafe (https required)
        let r = enqueue_download(&ud, json!({"url": "http://gamebanana.com/dl/1"}));
        assert!(matches!(r, Err(super::super::ModsError::Unsafe(_))), "http -> Unsafe");

        // permitted https host -> Ok, item stored as a queued download
        let r = enqueue_download(&ud, json!({"url": "https://gamebanana.com/dl/12345", "modKey": "k", "version": "1"}));
        assert!(r.is_ok(), "permitted host accepted: {:?}", r);
        let items = read_queue(&ud);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["kind"], json!("download"));
        assert_eq!(items[0]["status"], json!("queued"));

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn process_queue_marks_disallowed_url_failed_and_never_escapes_staging() {
        let ud = crate::testutil::unique_dir("queue-safe-fn");
        std::fs::create_dir_all(&ud).unwrap();

        // a raw queued item with a disallowed host + traversal-shaped tail:
        // download() refuses it inside the net layer, and even before that the
        // destination filename is sanitized so nothing lands outside staging.
        enqueue(&ud, json!({"url": "https://evil.example.com/../../escape.bin"})).unwrap();
        let res = process_queue(&ud).unwrap();
        assert_eq!(res["failed"], json!(1), "disallowed host fails: {}", res);
        assert_eq!(res["processed"], json!(0));
        assert!(!ud.join("escape.bin").exists(), "no escape file in user_data root");
        assert!(!ud.join("silver").join("mods-v2").join("escape.bin").exists(), "no escape file in mods-v2");

        let _ = std::fs::remove_dir_all(&ud);
    }
}
