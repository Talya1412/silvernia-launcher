//! Metadata ranking fixtures only. Generates records lazily; no filesystem.
use silvernia_core::readers::rank_screenshot_metadata;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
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

type Meta = (String, u64, f64);
fn previous_full_sort(mut rows: Vec<Meta>) -> Vec<Meta> {
    rows.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    rows.truncate(200);
    rows
}
fn bits(rows: Vec<Meta>) -> Vec<(String, u64, u64)> {
    rows.into_iter()
        .map(|(n, s, t)| (n, s, t.to_bits()))
        .collect()
}

#[test]
fn mixed_repeated_ties_match_previous_stable_sort() {
    let rows: Vec<_> = (0..1600u64)
        .map(|i| {
            (
                format!("ảnh-{:03}.png", (i * 73 + 17) % 37),
                i,
                ((i * 57) % 23) as f64 - 11.0,
            )
        })
        .collect();
    assert_eq!(
        rank_screenshot_metadata(rows.clone()),
        previous_full_sort(rows)
    );
}

#[test]
fn equal_time_and_exact_rank_ties_stay_deterministic_at_cutoff() {
    let rows: Vec<_> = (0..350u64)
        .rev()
        .map(|i| (format!("{i:03}.png"), i, 3.0))
        .collect();
    let ranked = rank_screenshot_metadata(rows);
    assert_eq!(ranked.len(), 200);
    assert_eq!(ranked[0].0, "000.png");
    assert_eq!(ranked[199].0, "199.png");
    let dupes: Vec<_> = (0..225u64).map(|i| ("same.png".into(), i, 1.0)).collect();
    let result = rank_screenshot_metadata(dupes);
    assert_eq!(result[0].1, 0);
    assert_eq!(result[199].1, 199);
}

#[test]
fn empty_small_negative_and_special_numbers_match_total_cmp() {
    assert!(rank_screenshot_metadata(Vec::<Meta>::new()).is_empty());
    let rows = vec![
        ("a.png".into(), 1, -0.0),
        ("a.png".into(), 2, 0.0),
        ("b.jpg".into(), 3, f64::INFINITY),
        ("c.jpg".into(), 4, f64::NEG_INFINITY),
        ("same.png".into(), 5, f64::NAN),
        ("a.png".into(), 6, -17.0),
        ("same.png".into(), 7, f64::NAN),
    ];
    assert_eq!(
        bits(rank_screenshot_metadata(rows.clone())),
        bits(previous_full_sort(rows))
    );
}

#[test]
fn two_hundred_thousand_generated_rows_keep_bounded_ranking_memory() {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            WATCH.store(false, Ordering::Relaxed)
        }
    }
    let count = std::cell::Cell::new(0u64);
    LARGEST.store(0, Ordering::Relaxed);
    WATCH.store(true, Ordering::Relaxed);
    let guard = Reset;
    let result = rank_screenshot_metadata((0..200000u64).map(|i| {
        count.set(count.get() + 1);
        (format!("shot-{i:06}.png"), i, i as f64)
    }));
    drop(guard);
    let largest = LARGEST.load(Ordering::Relaxed);
    eprintln!("largest metadata-ranking allocation: {largest} bytes");
    assert!(largest < 1024 * 1024, "largest allocation was {largest}");
    assert_eq!(count.get(), 200000);
    assert_eq!(result.len(), 200);
    assert_eq!(result[0].1, 199999);
    assert_eq!(result[199].1, 199800);
}
