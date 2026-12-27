use serde_json::Value;
use silvernia_core::writes::gfx::feedback;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Local(PathBuf);
impl Local {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "sln-fb-scope-{tag}-{}-{suffix}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Local {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn export(f: &Local) -> PathBuf {
    let out = f.0.join("out.zip");
    feedback::export_feedback_zip(
        &f.0.join("bin"),
        &f.0.join("saved"),
        &f.0.join("data"),
        None,
        &out,
        &[("toolbox-status.json", b"{}".to_vec())],
    )
    .unwrap();
    out
}
fn read_entry(out: &Path, name: &str) -> Option<Vec<u8>> {
    let mut z = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
    let mut item = z.by_name(name).ok()?;
    let mut bytes = Vec::new();
    item.read_to_end(&mut bytes).unwrap();
    Some(bytes)
}
#[test]
fn direct_bin_collection_uses_the_electron_file_allowlist() {
    let f = Local::new("names");
    let bin = f.0.join("bin");
    fs::create_dir(&bin).unwrap();
    for name in [
        "ReShade.log",
        "ReShade.log.1",
        "nr-session.log",
        "dlss5-nr-crash-sample.txt",
    ] {
        fs::write(bin.join(name), b"only a synthetic log").unwrap();
    }
    let out = export(&f);
    assert!(read_entry(&out, "game/ReShade.log").is_some());
    assert!(read_entry(&out, "game/dlss5-nr-crash-sample.txt").is_some());
    assert!(read_entry(&out, "game/ReShade.log.1").is_none());
    assert!(read_entry(&out, "game/nr-session.log").is_none());
}
#[test]
fn filter_status_comes_only_from_the_component_subdirectory() {
    let f = Local::new("filters");
    let bin = f.0.join("bin");
    let filter = bin.join("DLSS5-XeFG-ReShade");
    fs::create_dir_all(&filter).unwrap();
    fs::write(
        bin.join(".sp-filters.json"),
        br#"{"fixture":"unrelated sibling"}"#,
    )
    .unwrap();
    let out = export(&f);
    assert!(read_entry(&out, "game/sp-filters-deploy.json").is_none());
    fs::remove_file(&out).unwrap();
    fs::write(
        filter.join(".sp-filters.json"),
        br#"{"fixture":"intended component"}"#,
    )
    .unwrap();
    let out = export(&f);
    assert_eq!(
        serde_json::from_slice::<Value>(&read_entry(&out, "game/sp-filters-deploy.json").unwrap())
            .unwrap()["fixture"],
        "intended component"
    );
}
#[cfg(windows)]
#[test]
fn a_busy_diagnostic_file_is_named_in_the_omission_manifest_without_its_absolute_path() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Local::new("busy");
    let bin = f.0.join("bin");
    fs::create_dir(&bin).unwrap();
    let name = bin.join("ReShade.ini");
    fs::write(&name, b"synthetic settings").unwrap();
    let _hold = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&name)
        .unwrap();
    let out = export(&f);
    assert!(read_entry(&out, "game/ReShade.ini").is_none());
    let note = String::from_utf8(
        read_entry(&out, "not-included.txt").expect("record unreadable candidates"),
    )
    .unwrap();
    assert!(note.contains("game/ReShade.ini: not readable"));
    assert!(!note.contains("sln-fb-scope-"));
}
#[test]
fn separate_profile_and_toolbox_roots_export_only_the_requested_live_log() {
    let f = Local::new("roots");
    let live = f.0.join("data/logs");
    let archived = f.0.join("data/toolbox/logs/restored-fixture");
    fs::create_dir_all(&live).unwrap();
    fs::create_dir_all(&archived).unwrap();
    fs::write(live.join("toolbox.log"), b"synthetic live").unwrap();
    fs::write(
        live.join("other-component.log"),
        b"synthetic unrelated component",
    )
    .unwrap();
    fs::write(archived.join("ReShade.log"), b"synthetic restored archive").unwrap();
    let out = export(&f);
    assert!(read_entry(&out, "archived-logs/other-component.log").is_none());
    assert!(read_entry(&out, "archived-logs/toolbox.log").is_none());
    assert_eq!(read_entry(&out, "toolbox.log").unwrap(), b"synthetic live");
    assert_eq!(
        read_entry(&out, "archived-logs/restored-fixture/ReShade.log").unwrap(),
        b"synthetic restored archive"
    );
}

#[test]
fn packaged_root_is_executable_relative_and_never_falls_back_to_profile_logs() {
    let f = Local::new("layout");
    let profile = f.0.join("profile/silver");
    let exe = f.0.join("installed/Silvernia.exe");
    assert_eq!(
        feedback::feedback_toolbox_root(&profile, Some(&exe), true),
        Some(f.0.join("installed/silver"))
    );
    assert_eq!(feedback::feedback_toolbox_root(&profile, None, true), None);
    assert_eq!(
        feedback::feedback_toolbox_root(&profile, None, false),
        Some(profile.join("toolbox"))
    );
}
