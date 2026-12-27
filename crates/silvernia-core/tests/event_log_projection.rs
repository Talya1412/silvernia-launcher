//! Synthetic event strings and one local fixture file; never reads a user log.
use serde_json::Value;
use silvernia_core::readers::{event_log, Ctx};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new(bytes: &[u8]) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "silvernia-event-parse-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir_all(root.join("silver/logs")).unwrap();
        std::fs::write(root.join("silver/logs/toolbox.log"), bytes).unwrap();
        Self { root }
    }
    fn parse(&self) -> Vec<Value> {
        let ctx = Ctx {
            user_data: self.root.clone(),
            game: None,
        };
        event_log(&ctx).as_array().unwrap().clone()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn events(text: &str) -> Vec<Value> {
    Fixture::new(text.as_bytes()).parse()
}
fn ts(i: usize) -> String {
    format!("2026-01-02T00:{:02}:{:02}.000Z", i / 60, i % 60)
}

#[test]
fn tail_cap_counts_valid_entries_before_deduplication() {
    let mut text = String::new();
    for i in 0..101 {
        text.push_str(&format!("{} valid-{i}\n", ts(i)));
    }
    for i in 101..130 {
        text.push_str(&format!("{} undefined\n", ts(i)));
    }
    let r = events(&text);
    assert_eq!(r.len(), 100);
    assert_eq!(r[0]["text"]["zh"], "valid-1");
    assert_eq!(r[99]["text"]["zh"], "valid-100");
}

#[test]
fn header_optional_separator_and_exact_whitespace() {
    let r =
        events("2026-01-02T00:00:01.000ZFirst | 一\r\n2026-01-02T00:00:02.000Z   Second | 二\r\n");
    assert_eq!(r[0]["time"], "2026-01-02T00:00:01.000Z");
    assert_eq!(r[0]["text"]["en"], "First");
    assert_eq!(r[1]["text"]["en"], "  Second");
}

#[test]
fn malformed_header_remains_continuation_not_another_event() {
    let r = events("2026-01-02T00:00:01.000Z heading\n2026-aa-bbTcc:dd:eeZ not a header\n");
    assert_eq!(r.len(), 1);
    assert_eq!(
        r[0]["text"]["zh"],
        "heading\n2026-aa-bbTcc:dd:eeZ not a header"
    );
}

#[test]
fn bilingual_empty_undefined_and_multiline_have_distinct_meanings() {
    let r=events("2026-01-02T00:00:01.000Z  | 文\n2026-01-02T00:00:02.000Z undefined | 字\n2026-01-02T00:00:03.000Z line 1\nline 2 | 多行\n");
    assert_eq!(r[0]["text"], serde_json::json!({"zh":"文","en":""}));
    assert_eq!(r[1]["text"], serde_json::json!({"zh":"字","en":"字"}));
    assert_eq!(
        r[2]["text"],
        serde_json::json!({"zh":"多行","en":"line 1\nline 2"})
    );
}

#[test]
fn stable_duplicate_order_and_last_100_cap_before_dedup() {
    let mut text = String::new();
    text.push_str(&format!("{} too-early\n", ts(0)));
    text.push_str(&format!(
        "{} first | 相同\n{} second | 相同\n",
        ts(2),
        ts(2)
    ));
    for i in 3..101 {
        text.push_str(&format!("{} val-{i}\n", ts(i)));
    }
    let r = events(&text);
    assert_eq!(r.len(), 99);
    assert_eq!(r[0]["text"]["en"], "first");
    assert!(!r.iter().any(|e| e["text"]["zh"] == "too-early"));
}

#[test]
fn invalid_utf8_does_not_discard_subsequent_valid_lines() {
    let fixture = Fixture::new(
        b"2026-01-02T00:00:01.000Z before\xff after\n2026-01-02T00:00:02.000Z intact\n",
    );
    let r = fixture.parse();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0]["text"]["en"], "before� after");
    assert_eq!(r[1]["text"]["zh"], "intact");
}
