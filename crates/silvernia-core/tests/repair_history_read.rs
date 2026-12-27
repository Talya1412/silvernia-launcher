use serde_json::{json, Value};
use silvernia_core::{readers::Ctx, repair::auto_repair_log};
use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};

const CASES: &str = include_str!("../../../tools/contract/repair-history-cases.json");
static N: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("silvernia-history-test-{}-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            N.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}
fn run(name: &str) {
    let cases: Vec<Value> = serde_json::from_str(CASES).unwrap();
    let case = cases.iter().find(|c| c["name"] == name).unwrap();
    let root = Fixture::new();
    let logdir = root.0.join("silver").join("logs");
    let path = logdir.join("auto-repair.log");
    if let Some(raw) = case["raw"].as_str() {
        fs::create_dir_all(&logdir).unwrap();
        fs::write(&path, raw).unwrap();
    }
    let ctx = Ctx { user_data: root.0.clone(), game: None };
    assert_eq!(json!({"ok": true, "value": auto_repair_log(&ctx)}), json!({"ok": true, "value": case["expected"]}));
    if let Some(raw) = case["raw"].as_str() {
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
    } else {
        assert!(!logdir.exists(), "read-only getter must not create log directories");
    }
}
macro_rules! cases { ($($name:ident),* $(,)?) => { $(#[test] fn $name() { run(stringify!($name)); })* }; }
cases!(missing_history, latest_first, max_20, blank_lines_do_not_count, malformed_nonempty_lines_count, json_truthiness, equal_or_missing_times_keep_file_recency, empty_or_invalid);

fn history_bytes(raw: &[u8]) -> Value {
    let root = Fixture::new();
    let dir = root.0.join("silver").join("logs");
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("auto-repair.log");
    fs::write(&log, raw).unwrap();
    let result = auto_repair_log(&Ctx { user_data: root.0.clone(), game: None });
    assert_eq!(fs::read(log).unwrap(), raw, "history getter changed the fixture");
    result
}

#[test]
fn old_invalid_utf8_cannot_blank_twenty_recent_entries() {
    let mut raw = vec![0xff, b'\n'];
    for i in 1..=21 {
        raw.extend_from_slice(format!("{{\"n\":{i}}}\n").as_bytes());
    }
    assert_eq!(history_bytes(&raw), json!((2..=21).rev().map(|n| json!({"n":n})).collect::<Vec<_>>()));
}

#[test]
fn damaged_utf8_inside_json_string_matches_node_replacement() {
    let raw = b"{\"m\":\"older\"}\r\n{\"m\":\"ab\xffc\"}\n\n";
    assert_eq!(history_bytes(raw), json!([{"m":"ab\u{fffd}c"}, {"m":"older"}]));
}

#[test]
fn damaged_nonempty_recent_record_uses_a_slot_but_not_the_whole_history() {
    let mut raw = Vec::new();
    for i in 1..=20 {
        raw.extend_from_slice(format!("{i}\r\n").as_bytes());
    }
    raw.extend_from_slice(b"\xf0\x9f");
    assert_eq!(history_bytes(&raw), json!((2..=20).rev().collect::<Vec<_>>()));
}

#[test]
fn recent_multibyte_record_survives_reverse_block_boundaries() {
    let m = "Việt 🌙".repeat(2100);
    let raw = format!("{{\"tag\":\"older\"}}\r\n\r\n{{\"m\":{}}}\r\n", json!(m));
    assert_eq!(history_bytes(raw.as_bytes()), json!([{"m":m},{"tag":"older"}]));
}

#[test]
fn lone_trailing_carriage_return_counts_as_nonempty_unterminated_row() {
    let mut raw = String::new();
    for i in 1..=20 { raw.push_str(&format!("{i}\n")); }
    raw.push('\r');
    assert_eq!(history_bytes(raw.as_bytes()), json!((2..=20).rev().collect::<Vec<_>>()));
}
