//! Local-only regression checks for the feedback ZIP writer. Never opens a picker.
use silvernia_core::host::RecordingHost;
use silvernia_core::writes::gfx::dlss5::PR;
use silvernia_core::writes::gfx::feedback::{self, FeedbackResult};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Scratch(PathBuf);
impl Scratch {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let tick = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "fb-integrity-{tag}-{}-{tick}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn export(&self, out: &Path, extra: &[(&str, Vec<u8>)]) -> PR<FeedbackResult> {
        feedback::export_feedback_zip_in_layout(
            &self.0.join("bin"),
            &self.0.join("saved"),
            &self.0.join("profile"),
            None,
            None,
            out,
            extra,
        )
    }
    fn no_partial_files(&self) {
        for e in fs::read_dir(&self.0).unwrap() {
            assert!(!e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".sp-feedback-"));
        }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cancel_leaves_existing_destination_and_sibling_untouched() {
    let s = Scratch::new("cancel");
    let dst = s.0.join("report.zip");
    let sibling = s.0.join("sibling.txt");
    fs::write(&dst, b"old destination").unwrap();
    fs::write(&sibling, b"old sibling").unwrap();
    let host = RecordingHost::new();
    let res = feedback::with_save_choice(&host, "report.zip", |chosen| {
        s.export(chosen, &[("one.txt", vec![1])])
    })
    .unwrap();
    assert!(res.is_none());
    assert_eq!(fs::read(&dst).unwrap(), b"old destination");
    assert_eq!(fs::read(&sibling).unwrap(), b"old sibling");
    s.no_partial_files();
}

#[test]
fn duplicate_entry_error_preserves_existing_archive_and_cleans_temporary_file() {
    let s = Scratch::new("duplicate");
    let dst = s.0.join("report.zip");
    fs::write(&dst, b"preexisting").unwrap();
    let e = s
        .export(
            &dst,
            &[
                ("status.json", b"first".to_vec()),
                ("status.json", b"second".to_vec()),
            ],
        )
        .unwrap_err();
    assert_eq!(e.code, "io");
    assert_eq!(fs::read(&dst).unwrap(), b"preexisting");
    s.no_partial_files();
}

#[test]
fn invalid_destination_directory_is_preserved_and_temporary_archive_is_removed() {
    let s = Scratch::new("directory");
    let dst = s.0.join("report.zip");
    fs::create_dir(&dst).unwrap();
    let marker = dst.join("keep.txt");
    fs::write(&marker, b"keep").unwrap();
    assert!(s.export(&dst, &[("status.json", b"{}".to_vec())]).is_err());
    assert!(dst.is_dir());
    assert_eq!(fs::read(marker).unwrap(), b"keep");
    s.no_partial_files();
}

#[test]
fn a_file_instead_of_the_parent_directory_is_never_overwritten() {
    let s = Scratch::new("parent");
    let parent = s.0.join("not-a-directory");
    fs::write(&parent, b"keep").unwrap();
    let dst = parent.join("report.zip");
    assert!(s.export(&dst, &[("status.json", b"{}".to_vec())]).is_err());
    assert_eq!(fs::read(&parent).unwrap(), b"keep");
    assert!(!dst.exists());
    s.no_partial_files();
}

#[cfg(windows)]
#[test]
fn busy_existing_destination_is_preserved_on_failed_replace() {
    use std::os::windows::fs::OpenOptionsExt;
    let s = Scratch::new("busy");
    let dst = s.0.join("report.zip");
    fs::write(&dst, b"prior").unwrap();
    let hold = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&dst)
        .unwrap();
    assert!(s.export(&dst, &[("status.json", b"{}".to_vec())]).is_err());
    drop(hold);
    assert_eq!(fs::read(&dst).unwrap(), b"prior");
    s.no_partial_files();
}

#[test]
fn successful_explicit_replace_yields_one_complete_zip_and_preserves_neighbors() {
    let s = Scratch::new("replace");
    let dst = s.0.join("report.zip");
    let neighbor = s.0.join("neighbor.zip");
    fs::write(&dst, b"old").unwrap();
    fs::write(&neighbor, b"other").unwrap();
    let host = RecordingHost::with_script("save_feedback_zip", serde_json::json!(dst));
    let res = feedback::with_save_choice(&host, "report.zip", |chosen| {
        s.export(
            chosen,
            &[
                ("toolbox-status.json", b"{}".to_vec()),
                ("pak-status.json", b"[]".to_vec()),
            ],
        )
    })
    .unwrap()
    .unwrap();
    assert_eq!(res.path, dst);
    assert_eq!(res.files, ["toolbox-status.json", "pak-status.json"]);
    assert_eq!(res.ipc_summary()["files"], 2);
    let mut z = zip::ZipArchive::new(fs::File::open(dst).unwrap()).unwrap();
    assert_eq!(z.len(), 2);
    for (n, expected) in [("toolbox-status.json", "{}"), ("pak-status.json", "[]")] {
        let mut item = z.by_name(n).unwrap();
        assert_eq!(item.enclosed_name().unwrap(), Path::new(n));
        let mut content = String::new();
        item.read_to_string(&mut content).unwrap();
        assert_eq!(content, expected);
    }
    assert_eq!(fs::read(neighbor).unwrap(), b"other");
    s.no_partial_files();
}
