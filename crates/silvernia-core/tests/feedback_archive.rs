use serde_json::{json, Value};
use silvernia_core::writes::gfx::feedback;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Fixture(PathBuf);
impl Fixture {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "silvernia-fb-status-{label}-{}-{t}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn read_json(file: &Path, name: &str) -> Value {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(file).unwrap()).unwrap();
    let mut bytes = Vec::new();
    zip.by_name(name)
        .expect("expected feedback member")
        .read_to_end(&mut bytes)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}
#[test]
fn selected_zip_contains_deployment_and_sanitized_toolbox_snapshots() {
    let f = Fixture::new("selected");
    let root = f.0.join("fixture-game");
    let mods = root.join("SilverPalace/Content/Paks/SilverPalaceMods/Sample");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("Synthetic.pak"), b"fixture").unwrap();
    let v = root.join("SilverPalace/Saved/Version");
    std::fs::create_dir_all(&v).unwrap();
    std::fs::write(v.join("Version.txt"), "1.2.3").unwrap();
    let profile = f.0.join("fixture-profile");
    let zip = f.0.join("diagnostics.zip");
    let status =
        json!({"game":{"exe":"D:/private/Game/Silver.exe","source":"manual","root":"D:/private"}});
    let bin = root.join("SilverPalace/Binaries/Win64");
    let extra = feedback::feedback_status_entries(&root, &status).unwrap();
    let res = feedback::export_feedback_zip(
        &bin,
        &root.join("SilverPalace/Saved"),
        &profile,
        None,
        &zip,
        &extra,
    )
    .unwrap();
    assert_eq!(
        read_json(&zip, "toolbox-status.json")["game"],
        json!({"exe":"<game>/Silver.exe","source":"manual"})
    );
    let pak = read_json(&zip, "pak-status.json");
    assert_eq!(pak["resourceVersion"], "1.2.3");
    assert_eq!(pak["paks"], 1);
    assert_eq!(pak["installed"], false);
    assert_eq!(pak["reloadMode"], "off");
    assert_eq!(
        pak["files"][0]["path"],
        "SilverPalaceMods/Sample/Synthetic.pak"
    );
    assert_eq!(pak["files"][0]["bytes"], 7);
    assert_eq!(res.ipc_summary()["files"], 2);
}
#[test]
fn pak_status_records_stable_error_codes_without_private_absolute_paths() {
    let f = Fixture::new("unavailable");
    let missing = f.0.join("not-present");
    let non_dir = f.0.join("not-a-folder");
    std::fs::write(&non_dir, b"sample").unwrap();
    for (root, code) in [(missing, "ENOENT"), (non_dir, "ENOTDIR")] {
        let entries = feedback::feedback_status_entries(&root, &json!({})).unwrap();
        assert_eq!(entries[1].0, "pak-status.json");
        assert_eq!(
            serde_json::from_slice::<Value>(&entries[1].1).unwrap(),
            json!({"inspectionError":code})
        );
    }
}
#[test]
fn unknown_optional_fields_are_absent_but_explicit_nulls_remain() {
    let f = Fixture::new("empty");
    let entries = feedback::feedback_status_entries(&f.0, &json!({})).unwrap();
    let status: Value = serde_json::from_slice(&entries[1].1).unwrap();
    for key in [
        "resourceVersion",
        "engineLog",
        "lastAntiDither",
        "configuredFolder",
    ] {
        assert!(
            !status.as_object().unwrap().contains_key(key),
            "{key} is undefined in Electron"
        );
    }
    assert!(status.as_object().unwrap().contains_key("logTime"));
    assert!(status["logTime"].is_null());
    let c = status["components"].as_array().unwrap();
    assert!(!c.is_empty());
    assert!(c.iter().all(|v| v["present"] == false
        && v.as_object().unwrap().contains_key("sha256")
        && v["sha256"].is_null()));
    assert!(!String::from_utf8_lossy(&entries[1].1).contains("silvernia-fb-status-"));
}
