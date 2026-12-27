//! Oversized record behavior with generated history files only.
use serde_json::{json, Value};
use silvernia_core::{readers::Ctx, repair::auto_repair_log};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
};

const RECORD_BYTES: usize = 1024 * 1024;
static TRACK: AtomicBool = AtomicBool::new(false);
static LARGEST: AtomicUsize = AtomicUsize::new(0);
struct TrackingAllocator;
fn observe(n: usize) {
    if TRACK.load(Ordering::Relaxed) {
        LARGEST.fetch_max(n, Ordering::Relaxed);
    }
}
unsafe impl GlobalAlloc for TrackingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        observe(layout.size());
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        observe(layout.size());
        System.alloc_zeroed(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        observe(size);
        System.realloc(ptr, layout, size)
    }
}
#[global_allocator]
static ALLOCATOR: TrackingAllocator = TrackingAllocator;

struct Fixture {
    root: PathBuf,
    path: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "sln-history-budget-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("silver/logs/auto-repair.log");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        Self { root, path }
    }
    fn read(&self) -> Value {
        auto_repair_log(&Ctx {
            user_data: self.root.clone(),
            game: None,
        })
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn pad(f: &mut fs::File, n: usize, byte: u8) {
    let buf = [byte; 8192];
    let mut rest = n;
    while rest > 0 {
        let take = rest.min(buf.len());
        f.write_all(&buf[..take]).unwrap();
        rest -= take;
    }
}
fn row(f: &mut fs::File, value: u8, payload: usize, endl: &[u8]) {
    f.write_all(&[value]).unwrap();
    pad(f, payload - 1, b' ');
    f.write_all(endl).unwrap();
}

#[test]
fn exact_record_limit_accepts_lf_crlf_and_unterminated_json() {
    let p = Fixture::new();
    for sep in [b"\n".as_slice(), b"\r\n", b""] {
        let mut f = fs::File::create(&p.path).unwrap();
        f.write_all(b"1\n").unwrap();
        row(&mut f, b'2', RECORD_BYTES, sep);
        drop(f);
        assert_eq!(p.read(), json!([2, 1]));
    }
}

#[test]
fn one_byte_over_limit_is_skipped_whole_including_crlf_and_eof() {
    let p = Fixture::new();
    for sep in [b"\n".as_slice(), b"\r\n", b""] {
        let mut f = fs::File::create(&p.path).unwrap();
        f.write_all(b"1\n").unwrap();
        row(&mut f, b'2', RECORD_BYTES + 1, sep);
        drop(f);
        assert_eq!(p.read(), json!([1]));
    }
}

#[test]
fn oversized_recent_row_uses_one_slot_without_excluding_valid_neighbors() {
    let p = Fixture::new();
    let mut f = fs::File::create(&p.path).unwrap();
    for n in 1..=19 {
        writeln!(f, "{n}").unwrap();
    }
    row(&mut f, b'7', RECORD_BYTES + 1, b"\r\n");
    f.write_all(b"20\r\n\r\n").unwrap();
    drop(f);
    assert_eq!(p.read(), json!((2..=20).rev().collect::<Vec<_>>()));
}

#[test]
fn oversized_malformed_line_does_not_emit_valid_looking_suffix() {
    let p = Fixture::new();
    let mut f = fs::File::create(&p.path).unwrap();
    f.write_all(b"1\n").unwrap();
    pad(&mut f, RECORD_BYTES + 1, b'x');
    f.write_all(b"{\"never_emit\":true}\r\n3\n").unwrap();
    drop(f);
    assert_eq!(p.read(), json!([3, 1]));
}

#[test]
fn huge_selected_row_has_bounded_largest_single_allocation() {
    let p = Fixture::new();
    let mut f = fs::File::create(&p.path).unwrap();
    f.write_all(b"1\n").unwrap();
    row(&mut f, b'7', 16 * RECORD_BYTES, b"\n");
    f.write_all(b"3\n").unwrap();
    drop(f);
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) {
            TRACK.store(false, Ordering::Relaxed);
        }
    }
    LARGEST.store(0, Ordering::Relaxed);
    TRACK.store(true, Ordering::Relaxed);
    let guard = Stop;
    let got = p.read();
    drop(guard);
    let peak = LARGEST.load(Ordering::Relaxed);
    println!("largest single allocation in synthetic getter: {peak}");
    // This measures allocation requests, not total memory or IO byte count.
    assert!(
        peak <= 4 * RECORD_BYTES,
        "largest single read-side allocation: {peak}"
    );
    assert_eq!(got, json!([3, 1]));
}
