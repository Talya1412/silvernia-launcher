#[path = "../src/mods_scan/display_manifest.rs"]
mod display_manifest;

use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "astra-displaymeta-{}-{}-{}",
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
    fn data(&self, bytes: &[u8]) -> Option<Value> {
        let p = self.0.join("mod.json");
        fs::write(&p, bytes).unwrap();
        let got = display_manifest::read(&p);
        assert_eq!(fs::read(&p).unwrap(), bytes);
        got
    }
    fn json(&self, v: Value) -> Option<Value> {
        self.data(&serde_json::to_vec(&v).unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn projects_only_renderer_fields_and_aliases_support_url() {
    let got=Fixture::new().json(json!({"name":"Example","author":"A","version":42,
        "description":"A note","url":"  https://docs.example.invalid/mod  ","junk":{"nested":"private fixture"}}));
    assert_eq!(
        got,
        Some(
            json!({"name":"Example","author":"A","version":"42","description":"A note",
        "supportUrl":"https://docs.example.invalid/mod","requiresRestart":false})
        )
    );
}
#[test]
fn unsafe_support_values_are_omitted_instead_of_becoming_renderer_links() {
    let f = Fixture::new();
    for candidate in [
        "file://example.invalid/note",
        "not a web URL",
        "https://",
        "https://docs.example.invalid\\other",
        "https://person@docs.example.invalid",
    ] {
        let v = f.json(json!({"supportUrl":candidate})).unwrap();
        assert_eq!(v["supportUrl"], "");
    }
}
#[test]
fn supports_old_link_alias_but_does_not_override_explicit_support_url() {
    let f = Fixture::new();
    let v = f
        .json(json!({"supportUrl":"", "link":"https://docs.example.invalid/a"}))
        .unwrap();
    assert_eq!(v["supportUrl"], "https://docs.example.invalid/a");
    let v=f.json(json!({"supportUrl":"https://docs.example.invalid/b","url":"https://docs.example.invalid/a"})).unwrap();
    assert_eq!(v["supportUrl"], "https://docs.example.invalid/b");
    let v = f
        .json(json!({"supportUrl":{"unexpected":1},"url":"https://docs.example.invalid/a"}))
        .unwrap();
    assert_eq!(v["supportUrl"], "");
}
#[test]
fn exact_file_cap_accepted_and_oversize_ignored() {
    let f = Fixture::new();
    let mut b = br#"{"name":"Edge"}"#.to_vec();
    b.resize(65536, b' ');
    assert_eq!(f.data(&b).unwrap()["name"], "Edge");
    b.push(b' ');
    assert!(f.data(&b).is_none());
}
#[test]
fn invalid_json_scalar_missing_and_directory_not_manifests() {
    let f = Fixture::new();
    assert!(display_manifest::read(&f.0.join("missing.json")).is_none());
    assert!(display_manifest::read(&f.0).is_none());
    for x in [b"broken".as_slice(), b"null", br#""text""#, b"42"] {
        assert!(f.data(x).is_none());
    }
}
#[test]
fn display_text_lengths_use_utf16_units_without_splitting_characters() {
    let f = Fixture::new();
    let v = f
        .json(json!({"name":"語".repeat(121),"author":"🌙".repeat(41),
        "version":"v".repeat(41),"description":format!("{}🌙","x".repeat(299))}))
        .unwrap();
    assert_eq!(v["name"], "語".repeat(120));
    assert_eq!(v["author"], "🌙".repeat(40));
    assert_eq!(v["version"], "v".repeat(40));
    assert_eq!(v["description"], "x".repeat(299));
}
#[test]
fn restart_remains_strictly_boolean() {
    let f = Fixture::new();
    for v in [
        json!("false"),
        json!("true"),
        json!(1),
        json!(true),
        json!(false),
        json!(null),
    ] {
        let out = f.json(json!({"requiresRestart":v})).unwrap();
        assert_eq!(out["requiresRestart"], v.as_bool().unwrap_or(false));
    }
}
#[test]
fn handle_array_and_nonscalar_display_labels_without_leaking_structures() {
    let f = Fixture::new();
    assert_eq!(
        f.json(json!([])).unwrap(),
        json!({"name":"","author":"","version":"","description":"","supportUrl":"","requiresRestart":false})
    );
    let v=f.json(json!({"name":{"internal":"not returned"},"description":["not returned"],"version":false})).unwrap();
    assert_eq!(v["name"], "");
    assert_eq!(v["description"], "");
    assert_eq!(v["version"], "");
}
#[test]
fn invalid_utf8_within_a_string_preserves_safe_display_text() {
    let f = Fixture::new();
    let result = f.data(b"{\"author\":\"Tea\xffm\"}").unwrap();
    assert_eq!(result["author"], "Tea\u{fffd}m");
}
