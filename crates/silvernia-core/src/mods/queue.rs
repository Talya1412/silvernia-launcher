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

// the download/update queue (Range/ETag resume, retry/backoff, concurrency) is not
// implemented; any attempt to enqueue downloads or process the queue must refuse
// rather than half-work.
pub fn process_queue(_user_data: &Path) -> ModsResult<Value> {
    Err(super::ModsError::Unsupported("not-implemented: queue processing (download/resume/verify) is not implemented".into()))
}

pub fn enqueue_download(_user_data: &Path, _item: Value) -> ModsResult<Value> {
    Err(super::ModsError::Unsupported("not-implemented: download queue is not implemented".into()))
}
