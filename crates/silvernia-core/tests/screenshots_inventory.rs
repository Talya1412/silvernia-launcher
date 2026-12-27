//! Metadata-only synthetic screenshot listings; no image contents are decoded.
use serde_json::{json, Value};
use silvernia_core::{
    game::GameLayout,
    readers::{screenshots_list, Ctx},
};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, UNIX_EPOCH},
};

struct Fixture {
    root: PathBuf,
    ctx: Ctx,
}
impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "silvernia-shot-list-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        let bin = root.join("fixture-images");
        std::fs::create_dir(&bin).unwrap();
        let ctx = Ctx {
            user_data: root.join("profile-never-read"),
            game: Some(GameLayout {
                root: root.clone(),
                exe: root.join("nonexistent.exe"),
                bin_dir: bin,
                launcher: None,
            }),
        };
        Self { root, ctx }
    }
    fn bin(&self) -> &Path {
        &self.ctx.game.as_ref().unwrap().bin_dir
    }
    fn file(&self, name: &str, seconds: u64) {
        let path = self.bin().join(name);
        std::fs::write(&path, b"synthetic bytes").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }
    fn result(&self) -> Value {
        screenshots_list(&self.ctx)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn names(v: &Value) -> Vec<&str> {
    v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap())
        .collect()
}

#[test]
fn no_game_is_successful_empty_gallery() {
    let ctx = Ctx {
        user_data: PathBuf::new(),
        game: None,
    };
    assert_eq!(
        screenshots_list(&ctx),
        json!({"ok":true,"dir":"","items":[]})
    );
}

#[test]
fn supported_regular_images_only_and_metadata() {
    let f = Fixture::new();
    let t = 1_700_000_000u64;
    for (n, delta) in [
        ("Ảnh.PNG", 1),
        ("a.JpG", 2),
        ("b.JPEG", 3),
        ("c.WebP", 4),
        ("x.png.bak", 5),
        ("z.gif", 6),
    ] {
        f.file(n, t + delta);
    }
    std::fs::create_dir(f.bin().join("camera.png")).unwrap();
    let v = f.result();
    assert_eq!(v["ok"], true);
    assert_eq!(v["dir"], f.bin().to_string_lossy().as_ref());
    assert_eq!(names(&v), vec!["c.WebP", "b.JPEG", "a.JpG", "Ảnh.PNG"]);
    assert_eq!(v["items"][0]["size"], 15);
    assert_eq!(
        v["items"][0]["mtimeMs"].as_f64().unwrap(),
        (t + 4) as f64 * 1000.0
    );
}

#[test]
fn cap_returns_200_newest_not_60() {
    let f = Fixture::new();
    let t = 1_700_000_000u64;
    for i in 0..205 {
        f.file(&format!("shot-{i:03}.png"), t + i);
    }
    let v = f.result();
    let n = names(&v);
    assert_eq!(n.len(), 200);
    assert_eq!(n.first(), Some(&"shot-204.png"));
    assert_eq!(n.last(), Some(&"shot-005.png"));
}

#[test]
fn deterministic_equal_times_and_missing_empty_directory() {
    let f = Fixture::new();
    let t = 1_700_000_000u64;
    for name in ["z.png", "a.png", "b.png"] {
        f.file(name, t);
    }
    let first = f.result();
    let second = f.result();
    assert_eq!(names(&first), vec!["a.png", "b.png", "z.png"]);
    assert_eq!(first, second);
    let missing = Ctx {
        user_data: f.root.clone(),
        game: Some(GameLayout {
            root: f.root.clone(),
            exe: f.root.join("none.exe"),
            bin_dir: f.root.join("missing"),
            launcher: None,
        }),
    };
    assert_eq!(screenshots_list(&missing)["items"], json!([]));
    assert_eq!(screenshots_list(&missing)["ok"], true);
}
