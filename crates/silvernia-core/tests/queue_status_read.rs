use serde_json::{json, Value};
use silvernia_core::{readers::Ctx, writes::queue};
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};
static N: AtomicU64 = AtomicU64::new(0);
static LOCK: Mutex<()> = Mutex::new(());
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let d = std::env::temp_dir().join(format!(
            "sln-queue-reader-fixture-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&d).unwrap();
        Self(d)
    }
    fn file(&self) -> PathBuf {
        self.0.join("silver-mod-queue.json")
    }
    fn reply(&self, applying: bool, restarting: bool, running: bool) -> Value {
        // Flags are private to this isolated test process, and reset on panic.
        let _g = LOCK.lock().unwrap_or_else(|p| p.into_inner());
        struct Reset(bool, bool);
        impl Drop for Reset {
            fn drop(&mut self) {
                queue::QUEUE_APPLYING.store(self.0, Ordering::SeqCst);
                queue::QUEUE_RESTARTING.store(self.1, Ordering::SeqCst);
            }
        }
        let _reset = Reset(
            queue::QUEUE_APPLYING.swap(applying, Ordering::SeqCst),
            queue::QUEUE_RESTARTING.swap(restarting, Ordering::SeqCst),
        );
        queue::queue_snapshot(
            &Ctx {
                user_data: self.0.clone(),
                game: None,
            },
            running,
        )
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn idle_without_queue_file_reports_not_busy_without_creating_a_file() {
    let f = Fixture::new();
    assert_eq!(
        f.reply(false, false, false),
        json!({"items":[],"applying":false,"gameRunning":false})
    );
    assert!(!f.file().exists());
}
#[test]
fn applying_without_restart_reports_busy() {
    let f = Fixture::new();
    assert_eq!(f.reply(true, false, false)["applying"], true);
}
#[test]
fn restarting_without_apply_reports_busy() {
    let f = Fixture::new();
    assert_eq!(f.reply(false, true, false)["applying"], true);
}
#[test]
fn simultaneous_flags_signal_one_busy_boolean() {
    let f = Fixture::new();
    assert_eq!(f.reply(true, true, false)["applying"], true);
}
#[test]
fn game_running_is_a_separate_flag_not_queue_activity() {
    let f = Fixture::new();
    assert_eq!(
        f.reply(false, false, true),
        json!({"items":[],"applying":false,"gameRunning":true})
    );
}
#[test]
fn array_order_and_unknown_item_fields_are_preserved_without_writing() {
    let f = Fixture::new();
    let bytes =
        br#"[{"modName":"b","enabled":true,"extra":"fixture"},{"modName":"a","enabled":false}]"#;
    fs::write(f.file(), bytes).unwrap();
    let expected: Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(f.reply(true, false, true)["items"], expected);
    assert_eq!(fs::read(f.file()).unwrap(), bytes);
}
#[test]
fn malformed_or_nonarray_queue_reads_as_empty_and_is_left_alone() {
    let f = Fixture::new();
    for bytes in [b"{invalid".as_slice(), b"{\"items\":[]}", b"null"] {
        fs::write(f.file(), bytes).unwrap();
        assert_eq!(f.reply(false, false, false)["items"], json!([]));
        assert_eq!(fs::read(f.file()).unwrap(), bytes);
    }
}
