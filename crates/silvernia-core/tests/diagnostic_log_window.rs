//! Size/window behavior through the read-only diagnostics projection. All paths are synthetic.
use serde_json::Value;
use silvernia_core::{deploy::ua_layout, diagnostics::vh};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const FULL: usize = 4 * 1024 * 1024;
const TAIL: usize = 256 * 1024;
const PARTIAL_ZH: &str = "日志过大：仅显示末尾记录";

struct Fixture {
    root: PathBuf,
    log: PathBuf,
    saved: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let root = std::env::temp_dir().join(format!(
            "sl-tail-{}-{}-{}",
            std::process::id(),
            now.as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let (bin, _, saved) = ua_layout(&root);
        fs::create_dir_all(&bin).unwrap();
        Self {
            root,
            log: bin.join("ReShade.log"),
            saved,
        }
    }
    // Absolute byte lengths allow testing both edges without touching any existing log.
    fn log(&self, len: usize, suffix: &[u8]) {
        assert!(suffix.len() <= len);
        let mut f = fs::File::create(&self.log).unwrap();
        let padding = [b' '; 8192];
        let mut n = len - suffix.len();
        while n > 0 {
            let k = n.min(padding.len());
            f.write_all(&padding[..k]).unwrap();
            n -= k;
        }
        f.write_all(suffix).unwrap();
    }
    fn read(&self) -> Value {
        vh(&self.root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}
fn partial(v: &Value) -> &str {
    assert_eq!(v["logPartial"], true);
    let row = &v["checks"][0];
    assert_eq!(row["level"], "info");
    assert_eq!(row["title"]["zh"], PARTIAL_ZH);
    row["detail"]["en"].as_str().unwrap()
}
#[test]
fn exact_budget_preserves_full_semantics_including_unterminated_last_record() {
    let f = Fixture::new();
    let signal = b"\n\xffNR-CREATE result=0xbad00001 code=TEST_ONLY";
    f.log(signal.len(), signal);
    let small = f.read();
    f.log(FULL, signal);
    let got = f.read();
    assert!(got.get("logPartial").is_none());
    assert_eq!(small["checks"], got["checks"]);
    assert!(got["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["level"] == "bad"));
}
#[test]
fn one_byte_over_is_marked_partial_and_uses_last_recognized_complete_record() {
    let f = Fixture::new();
    f.log(FULL+1,b"\nNR-CREATE result=0xbad00001 code=PRIVATE_TEST_DATA\r\nDLSS-NR: feature created\r\nNR-EXIT v1 event=unexpected_exit");
    let got = f.read();
    let msg = partial(&got);
    assert!(msg.contains("DLSS-NR: feature created"));
    assert!(!got.to_string().contains("PRIVATE_TEST_DATA"));
    assert!(!msg.contains("unexpected_exit"));
    assert_eq!(got["checks"].as_array().unwrap().len(), 1);
    assert!(got["time"].is_string());
}
#[test]
fn accepts_explicit_code_without_echoing_free_text_or_interpreting_it_as_current_status() {
    let f = Fixture::new();
    f.log(
        FULL + 1,
        b"\nNR-CREATE result=0xBaD00001 code=SECRET_FIXTURE why=PRIVATE\n",
    );
    let got = f.read();
    let msg = partial(&got);
    assert!(msg.contains("0xbad00001"));
    assert!(!got.to_string().contains("SECRET_FIXTURE"));
    assert!(!got.to_string().contains("PRIVATE"));
}
#[test]
fn window_start_exactly_on_line_boundary_retains_the_event() {
    let f = Fixture::new();
    let mut s = b"\nNR-EXIT v1 event=unexpected_exit\n".to_vec();
    s.resize(TAIL + 1, b' ');
    f.log(FULL + 1, &s);
    let got = f.read();
    assert!(partial(&got).contains("unexpected_exit"));
}
#[test]
fn ignores_cut_leading_record_and_incomplete_final_record() {
    let f = Fixture::new();
    let mut s = b"xNR-EXIT v1 event=unexpected_exit\n".to_vec();
    s.resize(TAIL + 1 - b"\nNR-EXIT v1 event=terminate".len(), b' ');
    s.extend_from_slice(b"\nNR-EXIT v1 event=terminate");
    f.log(FULL + 1, &s);
    let got = f.read();
    let msg = partial(&got);
    assert!(!msg.contains("unexpected_exit") && !msg.contains("terminate"));
    assert!(msg.contains("Không tìm thấy"));
}
#[test]
fn partial_window_does_not_infer_missing_startup_and_keeps_independent_settings() {
    let f = Fixture::new();
    let settings = f.saved.join("Config/WindowsClient/GameUserSettings.ini");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(
        settings,
        "[/Script/Engine.GameUserSettings]\nbUseHDRDisplayOutput=True\n",
    )
    .unwrap();
    f.log(FULL+1,b"\n[DLSS5 NR] NR-SETTINGS v1 event=change NRFrameGen:0->1\n[DLSS5 NR] comp=fg event=rate x frames=1 x presented=1 x phase=Idle\nNR-EXIT v1 event=terminate\n");
    let got = f.read();
    assert!(partial(&got).contains("terminate"));
    let checks = got["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[1]["title"]["zh"], "游戏开着 HDR 输出");
}
