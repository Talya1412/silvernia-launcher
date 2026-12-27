//! Generated-only event log resource bounds. No real profile/log/game.
use serde_json::Value;
use silvernia_core::readers::{event_log, Ctx};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
};

struct WatchAllocator;
static WATCH: AtomicBool = AtomicBool::new(false);
static LARGEST: AtomicUsize = AtomicUsize::new(0);
fn observe(n: usize) {
    if WATCH.load(Ordering::Relaxed) {
        LARGEST.fetch_max(n, Ordering::Relaxed);
    }
}
unsafe impl GlobalAlloc for WatchAllocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        observe(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        observe(n);
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOC: WatchAllocator = WatchAllocator;

struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "silvernia-event-bound-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir_all(root.join("silver/logs")).unwrap();
        Self { root }
    }
    fn log(&self) -> std::fs::File {
        std::fs::File::create(self.root.join("silver/logs/toolbox.log")).unwrap()
    }
    fn read(&self) -> Vec<Value> {
        event_log(&Ctx {
            user_data: self.root.clone(),
            game: None,
        })
        .as_array()
        .unwrap()
        .clone()
    }
    fn measure(&self) -> (Vec<Value>, usize) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                WATCH.store(false, Ordering::Relaxed)
            }
        }
        LARGEST.store(0, Ordering::Relaxed);
        WATCH.store(true, Ordering::Relaxed);
        let guard = Reset;
        let rows = self.read();
        drop(guard);
        let largest = LARGEST.load(Ordering::Relaxed);
        (rows, largest)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn row_text(v: &[Value]) -> Vec<&str> {
    v.iter()
        .map(|x| x["text"]["zh"].as_str().unwrap())
        .collect()
}
const PREFIX: &str = "2026-01-02T00:00:01.000Z";

#[test]
fn huge_header_does_not_allocate_whole_log_and_valid_neighbors_survive() {
    let f = Fixture::new();
    let mut log = f.log();
    writeln!(log, "{} before", PREFIX).unwrap();
    write!(log, "{} ", PREFIX).unwrap();
    for _ in 0..1024 {
        log.write_all(&[b'x'; 8192]).unwrap();
    }
    log.write_all(b"\nsuppressed continuation\n").unwrap();
    writeln!(log, "{} after", PREFIX).unwrap();
    drop(log);
    let (rows, largest) = f.measure();
    eprintln!("largest single allocation: {largest} bytes");
    assert!(
        largest < 2 * 1024 * 1024,
        "largest single allocation was {largest}"
    );
    assert_eq!(row_text(&rows), vec!["before", "after"]);
}

#[test]
fn oversized_continuation_discards_whole_event_not_its_neighbor() {
    let f = Fixture::new();
    let mut log = f.log();
    writeln!(log, "{} earlier", PREFIX).unwrap();
    writeln!(log, "{} bad event", PREFIX).unwrap();
    for _ in 0..9 {
        log.write_all(&[b'z'; 8192]).unwrap();
    }
    log.write_all(b"\nnot a new event\n").unwrap();
    writeln!(log, "{} later", PREFIX).unwrap();
    drop(log);
    assert_eq!(row_text(&f.read()), vec!["earlier", "later"]);
}

#[test]
fn cumulative_body_limit_accepts_exact_boundary_and_discards_overflow() {
    let f = Fixture::new();
    let mut log = f.log();
    // 32767 bytes, one line separator, 32768 bytes = exactly 64 KiB.
    writeln!(log, "{} {}", PREFIX, "a".repeat(32767)).unwrap();
    writeln!(log, "{}", "b".repeat(32768)).unwrap();
    writeln!(log, "{} {}", PREFIX, "c".repeat(40000)).unwrap();
    writeln!(log, "{}", "d".repeat(40000)).unwrap();
    writeln!(log, "{} final", PREFIX).unwrap();
    drop(log);
    let rows = f.read();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["text"]["zh"].as_str().unwrap().len(), 64 * 1024);
    assert_eq!(rows[1]["text"]["zh"], "final");
}

#[test]
fn many_small_valid_records_keep_only_recent_100_without_full_file_alloc() {
    let f = Fixture::new();
    let mut log = f.log();
    for i in 0..65000 {
        writeln!(log, "{} row-{:05}", PREFIX, i).unwrap();
    }
    drop(log);
    let (rows, largest) = f.measure();
    eprintln!("largest single allocation: {largest} bytes");
    assert!(
        largest < 2 * 1024 * 1024,
        "largest single allocation was {largest}"
    );
    assert_eq!(rows.len(), 100);
    assert_eq!(rows[0]["text"]["zh"], "row-64900");
    assert_eq!(rows[99]["text"]["zh"], "row-64999");
}

#[test]
fn exact_line_boundary_and_utf8_expansion_do_not_bypass_limits() {
    let f = Fixture::new();
    let mut log = f.log();
    let exact = 64 * 1024 - PREFIX.len() - 1;
    writeln!(log, "{} {}", PREFIX, "a".repeat(exact)).unwrap();
    writeln!(log, "{} {}", PREFIX, "b".repeat(exact + 1)).unwrap();
    write!(log, "{} ", PREFIX).unwrap();
    log.write_all(&vec![0xff; 30000]).unwrap();
    log.write_all(b"\n").unwrap();
    writeln!(log, "{} tail", PREFIX).unwrap();
    drop(log);
    let rows = f.read();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["text"]["zh"].as_str().unwrap().len(), exact);
    assert_eq!(rows[1]["text"]["zh"], "tail");
}

// The bound applies to line content, excluding an LF or CRLF terminator.
#[test]
fn lf_and_crlf_have_the_same_content_byte_limit() {
    for terminator in [&b"\n"[..], &b"\r\n"[..]] {
        let f = Fixture::new();
        let mut log = f.log();
        for (length, byte) in [(65535, b'a'), (65536, b'b'), (65537, b'c')] {
            write!(log, "{} ", PREFIX).unwrap();
            log.write_all(&vec![byte; length - PREFIX.len() - 1]).unwrap();
            log.write_all(terminator).unwrap();
        }
        writeln!(log, "{} tail", PREFIX).unwrap();
        drop(log);
        let rows = f.read();
        assert_eq!(rows.len(), 3);
        assert_eq!(row_text(&rows), [
            "a".repeat(65535 - PREFIX.len() - 1),
            "b".repeat(65536 - PREFIX.len() - 1),
            "tail".into(),
        ]);
    }
}

#[test]
fn line_at_cap_with_crlf_split_across_reads_is_not_lost() {
    let f = Fixture::new();
    let mut log = f.log();
    // With the usual 8-KiB BufReader, CR is the final byte of a chunk.
    log.write_all(&vec![b'x'; 8190]).unwrap();
    log.write_all(b"\n").unwrap();
    write!(log, "{} ", PREFIX).unwrap();
    let body = "v".repeat(65536 - PREFIX.len() - 1);
    log.write_all(body.as_bytes()).unwrap();
    log.write_all(b"\r\n").unwrap();
    drop(log);
    assert_eq!(row_text(&f.read()), [body.as_str()]);
}

#[test]
fn only_the_cr_of_a_real_crlf_is_exempt_from_the_limit() {
    let f = Fixture::new();
    let mut log = f.log();
    let body = "v".repeat(65535 - PREFIX.len() - 1) + "\r";
    write!(log, "{} {}\r\n", PREFIX, body).unwrap();
    // An overflowing nonfinal CR is data, not a delimiter.
    write!(log, "{} {}\rx\n", PREFIX, "w".repeat(65536 - PREFIX.len() - 1)).unwrap();
    writeln!(log, "{} tail", PREFIX).unwrap();
    // A bare CR at EOF is data too. Never accept a truncated record.
    write!(log, "{} {}\r", PREFIX, "z".repeat(65536 - PREFIX.len() - 1)).unwrap();
    drop(log);
    assert_eq!(row_text(&f.read()), [body.as_str(), "tail"]);
}
