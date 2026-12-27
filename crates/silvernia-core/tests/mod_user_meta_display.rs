use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
#[path = "../src/mods_scan/user_meta_display.rs"]
mod user_meta_display;

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "astra-user-meta-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn data(&self, bytes: &[u8]) -> Value {
        let p = self.0.join("silver-mod-meta.json");
        fs::write(&p, bytes).unwrap();
        let got = user_meta_display::read(&p);
        assert_eq!(fs::read(&p).unwrap(), bytes);
        got
    }
    fn json(&self, v: Value) -> Value {
        self.data(&serde_json::to_vec(&v).unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn preserves_valid_typed_metadata_and_exact_keys() {
    let v = json!({"demo":{"hidden":true,"note":"Vietnamese: Ghi chú 👋 "},
        "unicode_語":{"hidden":false}, "MixedCase":{"note":"keep the exact key"},
        "empty":{"note":""}});
    assert_eq!(Fixture::new().json(v.clone()), v);
}
#[test]
fn false_like_nonboolean_hidden_values_never_hide_cards() {
    let result = Fixture::new().json(json!({"a":{"hidden":"false","note":"ok"},
        "b":{"hidden":"true"},"c":{"hidden":1},"d":{"hidden":[]},"e":{"hidden":{}}}));
    assert_eq!(
        result,
        json!({"a":{"note":"ok"},"b":{},"c":{},"d":{},"e":{}})
    );
}
#[test]
fn object_note_cannot_throw_during_renderer_string_interpolation() {
    let result = Fixture::new().json(json!({"demo":{"note":{"toString":1},"hidden":false},
        "n":{"note":true},"arr":{"note":[]},"nil":{"note":null}}));
    assert_eq!(
        result,
        json!({"demo":{"hidden":false},"n":{},"arr":{},"nil":{}})
    );
}
#[test]
fn note_text_cap_is_400_utf16_units_without_broken_scalars() {
    let f = Fixture::new();
    let astral = "🌙".repeat(200);
    let result = f.json(json!({"a":{"note":format!("{astral}x")},
        "b":{"note":format!("{}🌙","a".repeat(399))},
        "c":{"note":"語".repeat(400)}}));
    assert_eq!(result["a"]["note"], astral);
    assert_eq!(result["b"]["note"], "a".repeat(399));
    assert_eq!(result["c"]["note"], "語".repeat(400));
}
#[test]
fn drop_non_display_fields_and_malformed_entries_without_losing_other_notes() {
    let result = Fixture::new().json(json!({"bad":17,"null":null,"array":[1],
        "example":{"note":"memo","hidden":false,"unused":{"arbitrary":"fixture"}}}));
    assert_eq!(result, json!({"example":{"note":"memo","hidden":false}}));
}
#[test]
fn missing_corrupt_and_nonobject_roots_produce_empty_map() {
    let f = Fixture::new();
    assert_eq!(
        user_meta_display::read(&f.0.join("missing.json")),
        json!({})
    );
    for raw in [b"broken".as_slice(), b"null", b"[]", br#""string""#] {
        assert_eq!(f.data(raw), json!({}));
    }
    assert!(!f.0.join("missing.json").exists());
}
