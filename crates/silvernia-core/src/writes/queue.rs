//! silver-mod-queue: translated from the Electron `_wsReadQueue`/`_wsWriteQueue`/
//! `_wsEnqueue`/`_wsFlushQueue`/watcher logic. The apply step of each op kind
//! routes through the same implementations as the live channels.
use super::{read_json, write_json};
use crate::readers::Ctx;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub static QUEUE_APPLYING: AtomicBool = AtomicBool::new(false);
pub static QUEUE_RESTARTING: AtomicBool = AtomicBool::new(false);

pub fn queue_file(ctx: &Ctx) -> PathBuf {
    ctx.user_data.join("silver-mod-queue.json")
}

pub fn read_queue(ctx: &Ctx) -> Vec<Value> {
    match read_json(&queue_file(ctx), json!([])) {
        Value::Array(a) => a,
        _ => Vec::new(),
    }
}

/// Electron `_wsWriteQueue`: write, then ensure/stop watcher by length.
/// The watcher itself lives in the app crate (needs a timer + event emit);
/// it is started there when items exist.
pub fn write_queue(ctx: &Ctx, q: &[Value]) -> std::io::Result<()> {
    write_json(&queue_file(ctx), &Value::Array(q.to_vec()))
}

fn queue_key(op: &Value) -> String {
    if let Some(x) = op.get("extraId").and_then(|v| v.as_str()) {
        if !x.is_empty() {
            return format!("ex:{}", x);
        }
    }
    if let Some(x) = op.get("modName").and_then(|v| v.as_str()) {
        if !x.is_empty() {
            return format!("mod:{}", x.to_lowercase());
        }
    }
    format!("id:{}", op.get("modId").and_then(|v| v.as_i64()).unwrap_or(0))
}

fn now_iso() -> String {
    // ISO-8601 UTC like new Date().toISOString()
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    iso_from_unix(now.as_secs() as i64, now.subsec_millis())
}

pub fn iso_from_unix(secs: i64, millis: u32) -> String {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
        millis
    )
}

pub fn iso_now() -> String {
    now_iso()
}

/// civil date (y,m,d) from days since epoch — exposed for backup ids
pub fn iso_from_unix_civil(days: i64) -> (i64, u32, u32) {
    civil_from_days(days)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Electron `_wsEnqueue`: dedupe/merge rules per op kind.
pub fn enqueue(ctx: &Ctx, op: Value) -> Result<Vec<Value>, String> {
    let q = read_queue(ctx);
    let key = queue_key(&op);
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    // Electron: `mq-${Date.now().toString(36)}-${Math.random().toString(36).slice(2,6)}`
    let id = format!("mq-{}-{}", base36(millis as u64), rand_base36_4());
    // id goes FIRST in Electron: {id: ..., ...op, queuedAt: ...}
    let mut ordered = serde_json::Map::new();
    ordered.insert("id".to_string(), json!(id));
    if let Some(o) = op.as_object() {
        for (k, v) in o {
            ordered.insert(k.clone(), v.clone());
        }
    }
    ordered.insert("queuedAt".to_string(), json!(now_iso()));
    let item = Value::Object(ordered);

    let kind = op.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let mut filtered: Vec<Value> = Vec::new();
    for x in q {
        if queue_key(&x) != key {
            filtered.push(x);
            continue;
        }
        // A label reused by a different workshop item must not silently
        // supersede that item's queued operation.
        if let (Some(old), Some(new)) = (x.get("modId"), op.get("modId")) {
            if old != new {
                return Err("Workshop identity conflict: queued owner differs".into());
            }
        }
        if kind == "delete" || kind == "extra-delete" {
            continue; // a fresh delete replaces anything queued for the same target
        }
        let xk = x.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        if xk == kind {
            continue; // same kind replaces
        }
        if (kind == "toggle" || kind == "extra-toggle") && (xk == "delete" || xk == "extra-delete") {
            continue; // toggle after delete supersedes the delete
        }
        filtered.push(x);
    }
    filtered.push(item);
    write_queue(ctx, &filtered).map_err(|e| e.to_string())?;
    Ok(filtered)
}

fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        let d = (n % 36) as u8;
        out.push(if d < 10 { b'0' + d } else { b'a' + (d - 10) });
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn rand_base36_4() -> String {
    // Math.random().toString(36).slice(2,6): four chars, uniform over [0-9a-z].
    let mut out = String::new();
    while out.len() < 4 {
        for b in rand_u16().to_le_bytes() {
            // rejection sampling: accept bytes < 252 (36*7) so mod-36 is uniform
            if b < 252 {
                let d = b % 36;
                out.push(if d < 10 { (b'0' + d) as char } else { (b'a' + (d - 10)) as char });
                if out.len() == 4 {
                    break;
                }
            }
        }
    }
    out
}

fn rand_u16() -> u16 {
    use std::sync::atomic::AtomicU64;
    static CTR: AtomicU64 = AtomicU64::new(0);
    let c = CTR.fetch_add(0x9E37, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos();
    ((c ^ nanos as u64) & 0xffff) as u16
}

/// silver:mod-queue-get
pub fn queue_get(ctx: &Ctx) -> Value {
    queue_snapshot(ctx, super::game_running_check())
}

/// Read the queue without changing job state. The process-state value can come
/// from an injected source in tests, so no real process enumeration is needed.
pub fn queue_snapshot(ctx: &Ctx, game_running: bool) -> Value {
    json!({
        "items": read_queue(ctx),
        "applying": QUEUE_APPLYING.load(Ordering::SeqCst) || QUEUE_RESTARTING.load(Ordering::SeqCst),
        "gameRunning": game_running,
    })
}

/// silver:mod-queue-remove {id?, clearAll?}
pub fn queue_remove(ctx: &Ctx, args: &Value) -> Value {
    let clear_all = args.get("clearAll").and_then(|v| v.as_bool()).unwrap_or(false);
    let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let q = if clear_all {
        Vec::new()
    } else {
        read_queue(ctx)
            .into_iter()
            .filter(|x| x.get("id").and_then(|v| v.as_str()) != Some(id))
            .collect()
    };
    if write_queue(ctx, &q).is_err() {
        return super::err_vi("queue write failed");
    }
    json!({
        "items": q,
        "applying": QUEUE_APPLYING.load(Ordering::SeqCst) || QUEUE_RESTARTING.load(Ordering::SeqCst),
        "gameRunning": super::game_running_check(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tctx() -> (PathBuf, Ctx) {
        let dir = std::env::temp_dir().join(format!("sln-qtest-{}-{}", std::process::id(), rand_u16()));
        std::fs::create_dir_all(&dir).unwrap();
        (dir.clone(), Ctx { user_data: dir, game: None })
    }

    #[test]
    fn enqueue_dedupes_by_key_and_kind() {
        let (dir, ctx) = tctx();
        let _ = enqueue(&ctx, json!({"kind":"toggle","modName":"Alpha","enabled":true})).unwrap();
        let q = enqueue(&ctx, json!({"kind":"toggle","modName":"alpha","enabled":false})).unwrap();
        assert_eq!(q.len(), 1, "same kind+key replaces");
        assert_eq!(q[0]["enabled"], false);
        // delete supersedes the toggle
        let q = enqueue(&ctx, json!({"kind":"delete","modName":"Alpha"})).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0]["kind"], "delete");
        // toggle after delete supersedes the delete
        let q = enqueue(&ctx, json!({"kind":"toggle","modName":"Alpha","enabled":true})).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0]["kind"], "toggle");
        // different key coexists
        let q = enqueue(&ctx, json!({"kind":"toggle","modName":"Beta","enabled":true})).unwrap();
        assert_eq!(q.len(), 2);
        // id key shape: id first, then op keys, then queuedAt
        let keys: Vec<&String> = q[0].as_object().unwrap().keys().collect();
        assert_eq!(keys[0], "id");
        assert_eq!(keys.last().unwrap().as_str(), "queuedAt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn queue_remove_clears() {
        let (dir, ctx) = tctx();
        let q = enqueue(&ctx, json!({"kind":"toggle","modName":"Alpha","enabled":true})).unwrap();
        let id = q[0]["id"].as_str().unwrap().to_string();
        let res = queue_remove(&ctx, &json!({"id": id}));
        assert_eq!(res["items"].as_array().unwrap().len(), 0);
        let _ = enqueue(&ctx, json!({"kind":"toggle","modName":"Alpha","enabled":true})).unwrap();
        let res = queue_remove(&ctx, &json!({"clearAll": true}));
        assert_eq!(res["items"].as_array().unwrap().len(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
