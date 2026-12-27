//! Archive-name and manifest compatibility using generated fixtures only.
use silvernia_core::writes::gfx::feedback::{self, MAX_FILE_BYTES};
use std::fs::{self, File, FileTimes};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

struct Fixture(PathBuf);
impl Fixture {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "sln-feedback-contract-{label}-{}-{now}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn file(&self, path: &str, bytes: &[u8]) -> PathBuf {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, bytes).unwrap();
        p
    }
    fn export(&self) -> feedback::FeedbackResult {
        let extra = [("pak-status.json", b"{}".to_vec())];
        feedback::export_feedback_zip(
            &self.0.join("bin"),
            &self.0.join("saved"),
            &self.0.join("data"),
            Some(&self.0.join("local")),
            &self.0.join("báo cáo 反馈.zip"),
            &extra,
        )
        .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn zip_entry(path: &Path, name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut out = Vec::new();
    zip.by_name(name).unwrap().read_to_end(&mut out).unwrap();
    out
}

#[test]
fn electron_member_names_and_non_ascii_summary_path_round_trip() {
    let f = Fixture::new("unicode");
    f.file("bin/fgstats/thử 试看.csv", b"fixture csv");
    f.file("saved/Logs/nhật ký 日志.log", b"fixture log");
    f.file("local/DLSS5-NR/nr-fault.log", b"fixture fault");
    let result = f.export();
    let summary = result.ipc_summary();
    assert_eq!(
        summary["path"],
        f.0.join("báo cáo 反馈.zip").to_str().unwrap()
    );
    assert_eq!(summary["files"], 4);
    for (name, bytes) in [
        ("fgstats/thử 试看.csv", b"fixture csv".as_slice()),
        ("saved/logs/nhật ký 日志.log", b"fixture log".as_slice()),
        ("nr-fault.log", b"fixture fault".as_slice()),
    ] {
        assert_eq!(zip_entry(&result.path, name), bytes, "{name}");
    }
}

#[test]
fn newest_selection_respects_sub_millisecond_timestamps_before_tiebreaking() {
    let f = Fixture::new("mtime");
    let base = SystemTime::UNIX_EPOCH + Duration::from_secs(1_767_000_000);
    for (i, name) in ["a.csv", "b.csv", "c.csv", "x.csv", "y.csv", "z.csv"]
        .iter()
        .enumerate()
    {
        let p = f.file(&format!("bin/fgstats/{name}"), b"csv");
        fs::OpenOptions::new()
            .write(true)
            .open(&p)
            .unwrap()
            .set_times(
                FileTimes::new().set_modified(base + Duration::from_nanos(i as u64 * 100_000)),
            )
            .unwrap();
    }
    let result = f.export();
    let selected: Vec<_> = result
        .files
        .iter()
        .filter(|name| name.ends_with(".csv"))
        .map(|n| n.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(selected, ["z.csv", "y.csv", "x.csv", "c.csv", "b.csv"]);
}

#[test]
fn archived_files_with_same_timestamp_have_stable_relative_path_order() {
    let f = Fixture::new("ties");
    let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_767_000_000);
    for rel in ["z/nhật ký.log", "a/日志.log", "m/test.log"] {
        let p = f.file(&format!("data/toolbox/logs/{rel}"), b"log");
        fs::OpenOptions::new()
            .write(true)
            .open(p)
            .unwrap()
            .set_times(FileTimes::new().set_modified(t))
            .unwrap();
    }
    let result = f.export();
    let actual: Vec<_> = result
        .files
        .iter()
        .filter(|n| n.starts_with("archived-logs/"))
        .map(String::as_str)
        .collect();
    let expected = [
        "archived-logs/a/日志.log",
        "archived-logs/m/test.log",
        "archived-logs/z/nhật ký.log",
    ];
    assert_eq!(actual, expected);
    let helper: Vec<_> = feedback::collect_archived_logs(&f.0.join("data/toolbox"))
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    assert_eq!(helper, expected);
}

#[cfg(windows)]
#[test]
fn omission_manifest_contains_utf8_relative_names_exact_reasons_and_crlf() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new("manifest");
    let p = f.file("bin/dlss5-nr-crash-đỏ 反馈.txt", b"");
    fs::OpenOptions::new()
        .write(true)
        .open(&p)
        .unwrap()
        .set_len(MAX_FILE_BYTES + 1)
        .unwrap();
    let p = f.file("saved/Logs/đang dùng 日志.log", b"fixture busy");
    let hold = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&p)
        .unwrap();
    let result = f.export();
    let note = zip_entry(&result.path, "not-included.txt");
    drop(hold);
    assert_eq!(String::from_utf8(note).unwrap(), format!("game/dlss5-nr-crash-đỏ 反馈.txt: {} bytes, over the per-file size cap\r\nsaved/logs/đang dùng 日志.log: not readable (EBUSY)\r\n", MAX_FILE_BYTES+1));
}
