use serde_json::{json, Value};
use silvernia_core::readers::{backup_list, Ctx};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static N: AtomicU64 = AtomicU64::new(0);
struct Fake(PathBuf);
impl Fake {
    fn new() -> Self {
        let d = std::env::temp_dir().join(format!(
            "sln-backuplist-synthetic-{}-{}-{}",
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
    fn root(&self) -> PathBuf {
        self.0.join("snapshots")
    }
    fn result(&self) -> Value {
        backup_list(&Ctx {
            user_data: self.0.clone(),
            game: None,
        })
    }
    fn manifest(&self, id: &str, raw: &[u8]) {
        let d = self.root().join(id);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("manifest.json"), raw).unwrap()
    }
    fn value(&self, id: &str, v: &Value) {
        self.manifest(id, &serde_json::to_vec(v).unwrap())
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn snap(id: &str, time: &str, label: &str) -> Value {
    json!({"id":id,"createdAt":time,"label":label,"fileCount":2,"totalBytes":1550,"enabledModCount":1,"files":[{"key":"prefs","rel":"safe/synthetic.ini"}],"enabledMods":["Example"]})
}
#[test]
fn missing_snapshot_root_is_empty_and_is_not_created() {
    let f = Fake::new();
    let v = f.result();
    assert_eq!(v["ok"], true);
    assert_eq!(v["items"], json!([]));
    assert_eq!(Path::new(v["dir"].as_str().unwrap()), f.root());
    assert!(!f.root().exists());
}
#[test]
fn returns_the_full_manifest_used_by_renderer_instead_of_directory_stat() {
    let f = Fake::new();
    let id = "backup-Abcd_123";
    let v = snap(id, "2026-01-03T12:00:00.000Z", "Sao lưu thử");
    f.value(id, &v);
    let r = f.result();
    assert_eq!(r["items"], json!([v]));
    assert!(r["items"][0].get("mtimeMs").is_none());
}
#[test]
fn sorts_newest_first_by_manifest_time_not_folder_name() {
    let f = Fake::new();
    let old = snap("backup-zzzzzz", "2026-03-01T00:00:00.000Z", "old");
    let new = snap("backup-aaaaaa", "2026-03-07T00:00:00.000Z", "new");
    f.value("backup-zzzzzz", &old);
    f.value("backup-aaaaaa", &new);
    assert_eq!(f.result()["items"], json!([new, old]));
}
#[test]
fn ignores_non_snapshots_and_malformed_or_unowned_manifests() {
    let f = Fake::new();
    let real = snap("backup-test01", "2026-04-01T00:00:00.000Z", "good");
    f.value("backup-test01", &real);
    f.value("not-a-snapshot", &real);
    f.manifest("backup-test02", b"{bad");
    f.value("backup-test03", &json!({"label":"missing id"}));
    f.value("backup-test04", &json!({"id":null}));
    f.value("backup-test05", &json!({"id":"backup-test01"}));
    fs::write(f.root().join("backup-test06"), b"ordinary file").unwrap();
    fs::create_dir_all(f.root().join("backup-test07/manifest.json")).unwrap();
    assert_eq!(f.result()["items"], json!([real]));
}
#[test]
fn read_only_inventory_preserves_manifest_payload_and_other_files() {
    let f = Fake::new();
    let id = "backup-test08";
    let v = snap(id, "2026-04-01T00:00:00.000Z", "keep");
    f.value(id, &v);
    let d = f.root().join(id);
    fs::write(d.join("owned-marker"), b"never read").unwrap();
    let before = fs::read(d.join("manifest.json")).unwrap();
    assert_eq!(f.result()["items"][0]["id"], id);
    assert_eq!(fs::read(d.join("manifest.json")).unwrap(), before);
    assert_eq!(fs::read(d.join("owned-marker")).unwrap(), b"never read");
}

// Manifest metadata includes fixed file entries and user-visible mod names;
// normal inventories are far smaller than this generous read-only ceiling.
const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;

fn padded_manifest(v: &Value, len: usize) -> Vec<u8> {
    let mut data = serde_json::to_vec(v).unwrap();
    assert!(data.len() <= len);
    data.resize(len, b' '); // Legal trailing JSON whitespace.
    data
}

#[test]
fn accepts_a_complete_manifest_exactly_at_the_display_limit() {
    let f = Fake::new();
    let id = "backup-limit1";
    let v = snap(id, "2026-04-01T00:00:00.000Z", "at limit");
    f.manifest(id, &padded_manifest(&v, MAX_MANIFEST_BYTES));
    assert_eq!(f.result()["items"], json!([v]));
}

#[test]
fn oversized_manifest_is_ignored_without_hiding_valid_siblings() {
    let f = Fake::new();
    let large = snap("backup-limit2", "2026-04-02T00:00:00.000Z", "oversized");
    let good = snap("backup-limit3", "2026-04-01T00:00:00.000Z", "valid");
    f.manifest(
        "backup-limit2",
        &padded_manifest(&large, MAX_MANIFEST_BYTES + 1),
    );
    f.value("backup-limit3", &good);
    assert_eq!(f.result()["items"], json!([good]));
    assert_eq!(
        fs::metadata(f.root().join("backup-limit2/manifest.json"))
            .unwrap()
            .len(),
        (MAX_MANIFEST_BYTES + 1) as u64
    );
}

#[test]
fn oversized_json_string_never_reaches_the_display_wire_payload() {
    let f = Fake::new();
    let mut v = snap("backup-limit4", "2026-04-01T00:00:00.000Z", "huge label");
    v["label"] = json!("x".repeat(MAX_MANIFEST_BYTES + 1));
    f.value("backup-limit4", &v);
    let got = f.result();
    // Avoid printing the intentionally large synthetic value on a baseline failure.
    assert_eq!(got["items"].as_array().unwrap().len(), 0);
}
