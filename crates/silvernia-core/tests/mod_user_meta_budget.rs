//! Synthetic-only read budget checks for the user metadata display projection.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
#[allow(unused_imports)]
use silvernia_core::readers;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    fs::{self, File},
    io::{Read, Write},
    path::PathBuf,
    sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
};
#[path = "../src/mods_scan/user_meta_display.rs"]
mod user_meta_display;

// Keep this independent of the production constant so a regression that
// accidentally increases the limit also fails these compatibility checks.
const LIMIT: usize = 16 * 1024 * 1024;
static WATCH: AtomicBool = AtomicBool::new(false);
static LARGEST: AtomicUsize = AtomicUsize::new(0);
static SEQ: AtomicU64 = AtomicU64::new(0);
struct WatchAllocator;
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
    path: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "astra-usermeta-budget-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("silver-mod-meta.json");
        Self { root, path }
    }
    fn write_padded(&self, len: usize, prefix: &[u8], suffix: &[u8], fill: u8) {
        let mut f = File::create(&self.path).unwrap();
        f.write_all(prefix).unwrap();
        let mut left = len.checked_sub(prefix.len() + suffix.len()).unwrap();
        let block = [fill; 8192];
        while left > 0 {
            let n = left.min(block.len());
            f.write_all(&block[..n]).unwrap();
            left -= n;
        }
        f.write_all(suffix).unwrap();
        assert_eq!(f.metadata().unwrap().len(), len as u64);
    }
    fn valid_map(&self, len: usize) {
        self.write_padded(len,
            br#"{"a":{"note":"Keep A","hidden":false},"padding":{"ignored":""#,
            br#""},"b":{"note":"Keep B","hidden":true},"malformed":{"hidden":"false","note":{"toString":1}}}"#,
            b'x');
    }
    fn fingerprint(&self) -> (u64, [u8; 32]) {
        let mut f = File::open(&self.path).unwrap();
        let n = f.metadata().unwrap().len();
        let mut b = [0u8; 8192];
        let mut digest = Sha256::new();
        loop {
            let n = f.read(&mut b).unwrap();
            if n == 0 {
                break;
            }
            digest.update(&b[..n]);
        }
        (n, digest.finalize().into())
    }
    fn measure(&self) -> (Value, usize) {
        let before = self.fingerprint();
        LARGEST.store(0, Ordering::Relaxed);
        WATCH.store(true, Ordering::Relaxed);
        let value = user_meta_display::read(&self.path);
        WATCH.store(false, Ordering::Relaxed);
        let largest = LARGEST.load(Ordering::Relaxed);
        assert_eq!(
            self.fingerprint(),
            before,
            "getter must not change the stored map"
        );
        (value, largest)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn projected() -> Value {
    json!({"a":{"note":"Keep A","hidden":false},"padding":{},
        "b":{"note":"Keep B","hidden":true},"malformed":{}})
}

#[test]
fn valid_metadata_map_just_below_budget_preserves_typed_siblings() {
    let f = Fixture::new();
    f.valid_map(LIMIT - 1);
    assert_eq!(f.measure().0, projected());
}
#[test]
fn valid_metadata_map_at_exact_budget_preserves_typed_siblings() {
    let f = Fixture::new();
    f.valid_map(LIMIT);
    assert_eq!(f.measure().0, projected());
}
#[test]
fn oversized_valid_map_is_rejected_atomically_without_large_input_allocation() {
    let f = Fixture::new();
    f.valid_map(LIMIT + 1);
    let (result, largest) = f.measure();
    eprintln!("largest single read/projection allocation: {largest} bytes");
    assert_eq!(
        result,
        json!({}),
        "oversize map must never produce partial visibility/note values"
    );
    assert!(
        largest < 1024 * 1024,
        "oversize map allocated {largest} bytes"
    );
}
#[test]
fn oversized_invalid_file_is_rejected_without_large_input_allocation() {
    let f = Fixture::new();
    f.write_padded(LIMIT + 1, b"", b"", b'x');
    let (result, largest) = f.measure();
    eprintln!("largest single read/projection allocation: {largest} bytes");
    assert_eq!(result, json!({}));
    assert!(
        largest < 1024 * 1024,
        "oversize invalid file allocated {largest} bytes"
    );
}
