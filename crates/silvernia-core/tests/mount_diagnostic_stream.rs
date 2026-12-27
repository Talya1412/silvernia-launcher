//! Detect a full-log allocation in the read-only PAK diagnostics path.
//! All inputs are generated here. No mount, install, game, shell or GUI calls.
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
struct Watching;
static WATCH: AtomicBool = AtomicBool::new(false);
static LARGEST: AtomicUsize = AtomicUsize::new(0);
fn observe(n: usize) {
    if WATCH.load(Ordering::Relaxed) {
        LARGEST.fetch_max(n, Ordering::Relaxed);
    }
}
unsafe impl GlobalAlloc for Watching {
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
static A: Watching = Watching;
#[test]
fn ordinary_mount_records_after_an_oversized_noise_line_are_read_without_a_full_file_allocation() {
    let dir = std::env::temp_dir().join(format!(
        "sln-mount-diagnostic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let mut log = std::fs::File::create(dir.join("sp_pak_mount.log")).unwrap();
    let noise = [b'x'; 8192];
    for _ in 0..512 {
        log.write_all(&noise).unwrap();
    }
    log.write_all(b"\nMount(auto) D:/Synthetic/Example.pak -> FAILED\r\nMount(auto) D:/Synthetic/Example.pak -> OK\r\nsummary: found_mods=7\r\n").unwrap();
    drop(log);
    LARGEST.store(0, Ordering::Relaxed);
    WATCH.store(true, Ordering::Relaxed);
    let data = silvernia_core::deploy::read_mounts(&dir, 1);
    WATCH.store(false, Ordering::Relaxed);
    let largest = LARGEST.load(Ordering::Relaxed);
    eprintln!("largest single allocation in diagnostic fixture: {largest} bytes");
    let _ = std::fs::remove_file(dir.join("sp_pak_mount.log"));
    let _ = std::fs::remove_dir(&dir);
    let data = data.unwrap();
    assert_eq!(data["found"], 7);
    assert_eq!(data["mounted"], serde_json::json!(["Example.pak"]));
    assert_eq!(data["failed"], serde_json::json!([]));
    assert!(
        largest < 2 * 1024 * 1024,
        "largest single allocation was {largest} bytes"
    );
}
#[test]
fn streamed_and_reference_parsers_match_on_ordinary_mixed_records() {
    let dir = std::env::temp_dir().join(format!("sln-mount-diagnostic-cmp-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let text="OK already mounted: aa.pak order=1\r\nMount(auto) D:/Mods/BB.pak -> FAILED\nMount(auto) D:/Mods/bb.pak -> OK\nMount(auto) D:/Mods/cc.pak -> FAILED\nsummary: found_mods=9\r\nsummary: found_mods=2";
    std::fs::write(dir.join("sp_pak_mount.log"), text).unwrap();
    let expected = silvernia_core::deploy::parse_mount_log(text);
    let actual = silvernia_core::deploy::read_mounts(&dir, 1).unwrap();
    let _ = std::fs::remove_file(dir.join("sp_pak_mount.log"));
    let _ = std::fs::remove_dir(&dir);
    assert_eq!(actual["found"], expected.found);
    assert_eq!(actual["mounted"], serde_json::json!(expected.mounted));
    assert_eq!(actual["failed"], serde_json::json!(expected.failed));
}

#[test]
fn invalid_utf8_in_an_ordinary_record_preserves_the_prior_empty_fallback() {
    let dir = std::env::temp_dir().join(format!(
        "sln-mount-diagnostic-invalid-{}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(
        dir.join("sp_pak_mount.log"),
        b"summary: found_mods=2\n\xff\n",
    )
    .unwrap();
    let actual = silvernia_core::deploy::read_mounts(&dir, 1).unwrap();
    let _ = std::fs::remove_file(dir.join("sp_pak_mount.log"));
    let _ = std::fs::remove_dir(&dir);
    assert_eq!(actual["found"], 0);
    assert_eq!(actual["mounted"], serde_json::json!([]));
}

#[test]
fn snapshot_accepts_a_record_at_the_limit_and_skips_the_next_oversized_record_whole() {
    const LIMIT: usize = 256 * 1024;
    let dir =
        std::env::temp_dir().join(format!("sln-mount-diagnostic-bound-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("sp_pak_mount.log");
    let mut log = std::fs::File::create(&path).unwrap();
    for (size, tail) in [
        (LIMIT, b"summary: found_mods=9\n".as_slice()),
        (LIMIT + 1, b"summary: found_mods=99\n".as_slice()),
    ] {
        log.write_all(&vec![b' '; size - tail.len()]).unwrap();
        log.write_all(tail).unwrap();
    }
    log.write_all(b"summary: found_mods=3").unwrap();
    drop(log);
    let actual = silvernia_core::deploy::read_mounts(&dir, 1).unwrap();
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    assert_eq!(actual["found"], 9);
}
