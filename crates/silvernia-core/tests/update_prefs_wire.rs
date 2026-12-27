use serde_json::{json, Value};
use silvernia_core::update_prefs::{get, set};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
static N: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "silvernia-synthetic-prefs-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn prefs(&self) -> PathBuf {
        self.0.join("silvernia-update.json")
    }
    fn seed(&self, v: &Value) {
        std::fs::write(self.prefs(), serde_json::to_vec(v).unwrap()).unwrap();
    }
    fn legacy(&self, v: &Value) {
        std::fs::create_dir(self.0.join("silver")).unwrap();
        std::fs::write(
            self.0.join("silver/config.json"),
            serde_json::to_vec(v).unwrap(),
        )
        .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn vals(c: bool, d: bool) -> Value {
    json!({"autoCheck":c,"autoDownload":d})
}
#[test]
fn clean_profile_defaults_are_read_only() {
    let f = Fixture::new();
    assert_eq!(get(&f.0), vals(true, false));
    assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 0);
}
#[test]
fn canonical_file_respects_old_electron_opt_out() {
    let f = Fixture::new();
    f.seed(&vals(false, true));
    assert_eq!(get(&f.0), vals(false, true));
}
#[test]
fn canonical_file_wins_over_conflicting_rust_settings() {
    let f = Fixture::new();
    f.seed(&vals(false, false));
    f.legacy(&json!({"updateAutoCheck":true,"updateAutoDownload":true}));
    assert_eq!(get(&f.0), vals(false, false));
}
#[test]
fn no_electron_file_preserves_old_rust_opt_out_without_writing() {
    let f = Fixture::new();
    f.legacy(&json!({"updateAutoCheck":false,"updateAutoDownload":true}));
    assert_eq!(get(&f.0), vals(false, true));
    assert!(!f.prefs().exists());
}
#[test]
fn independent_partial_toggles_round_trip() {
    let f = Fixture::new();
    assert_eq!(
        set(&f.0, Some(&json!({"autoCheck":false}))).unwrap(),
        vals(false, false)
    );
    assert_eq!(
        set(&f.0, Some(&json!({"autoDownload":true}))).unwrap(),
        vals(false, true)
    );
    assert_eq!(get(&f.0), vals(false, true));
    assert_eq!(
        serde_json::from_slice::<Value>(&std::fs::read(f.prefs()).unwrap()).unwrap(),
        vals(false, true)
    );
}
#[test]
fn only_bool_fields_are_accepted() {
    let f = Fixture::new();
    f.seed(&vals(false, false));
    for patch in [
        Value::Null,
        json!({"autoCheck":"true","autoDownload":1,"url":"ignored"}),
        json!([true]),
    ] {
        assert_eq!(set(&f.0, Some(&patch)).unwrap(), vals(false, false));
    }
    assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 1);
}
#[test]
fn interrupted_or_invalid_preferences_do_not_enable_download() {
    let f = Fixture::new();
    std::fs::write(f.prefs(), b"{broken").unwrap();
    assert_eq!(get(&f.0), vals(true, false));
    f.seed(&json!({"autoCheck":false,"autoDownload":"false"}));
    assert_eq!(get(&f.0), vals(false, false));
}
#[test]
fn preferences_only_write_canonical_file() {
    let f = Fixture::new();
    f.legacy(&json!({"updateAutoCheck":false,"unchanged":"sentinel"}));
    let old = std::fs::read(f.0.join("silver/config.json")).unwrap();
    set(&f.0, Some(&json!({"autoDownload":true}))).unwrap();
    assert_eq!(get(&f.0), vals(false, true));
    assert_eq!(std::fs::read(f.0.join("silver/config.json")).unwrap(), old);
}
#[test]
fn filesystem_failure_does_not_report_success_or_remove_target() {
    let f = Fixture::new();
    std::fs::create_dir(f.prefs()).unwrap();
    assert!(set(&f.0, Some(&json!({"autoDownload":true}))).is_err());
    assert!(f.prefs().is_dir());
    assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 1);
}
#[test]
fn simultaneous_partial_changes_do_not_overwrite_each_other() {
    let f = Fixture::new();
    let start = std::sync::Arc::new(std::sync::Barrier::new(3));
    let mut jobs = vec![];
    for patch in [json!({"autoCheck":false}), json!({"autoDownload":true})] {
        let s = start.clone();
        let root = f.0.clone();
        jobs.push(std::thread::spawn(move || {
            s.wait();
            set(&root, Some(&patch)).unwrap();
        }));
    }
    start.wait();
    for j in jobs {
        j.join().unwrap();
    }
    assert_eq!(get(&f.0), vals(false, true));
}

#[test]
fn ipc_methods_wrap_the_persisted_result_and_ignore_unrelated_channels() {
    use silvernia_core::update_prefs::Method;
    let f = Fixture::new();
    assert!(Method::parse("silver:app-update-apply").is_none());
    let put = Method::parse("silver:app-update-prefs-set").unwrap();
    let read = Method::parse("silver:app-update-prefs-get").unwrap();
    let expected = json!({"ok":true,"value":{"autoCheck":false,"autoDownload":false}});
    assert_eq!(put.reply(&f.0, Some(&json!({"autoCheck":false}))), expected);
    assert_eq!(read.reply(&f.0, None), expected);
}
#[test]
fn ipc_io_failure_is_not_wrapped_as_success() {
    use silvernia_core::update_prefs::Method;
    let f = Fixture::new();
    std::fs::create_dir(f.prefs()).unwrap();
    let response = Method::parse("silver:app-update-prefs-set")
        .unwrap()
        .reply(&f.0, Some(&json!({"autoCheck":false})));
    assert_eq!(response["ok"], false);
    assert_eq!(response["error"]["code"], "io");
    assert!(response.get("value").is_none());
}

#[test]
fn flat_legacy_profile_keeps_the_old_getter_fallback() {
    let f = Fixture::new();
    std::fs::write(
        f.0.join("config.json"),
        br#"{"updateAutoCheck":false,"updateAutoDownload":true}"#,
    )
    .unwrap();
    assert_eq!(get(&f.0), vals(false, true));
    assert!(!f.prefs().exists());
}

#[test]
fn corrupt_canonical_file_does_not_reenable_an_existing_opt_out() {
    let f = Fixture::new();
    f.legacy(&json!({"updateAutoCheck":false,"updateAutoDownload":true}));
    std::fs::write(f.prefs(), b"{broken").unwrap();
    assert_eq!(get(&f.0), vals(false, false));
}
