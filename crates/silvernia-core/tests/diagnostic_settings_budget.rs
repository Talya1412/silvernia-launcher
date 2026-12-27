//! Only generated files under this test's temporary directory are read.
use serde_json::Value;
use silvernia_core::{deploy::ua_layout, diagnostics::vh};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const SETTINGS_BUDGET: usize = 1024 * 1024;
const SMALL: [&[u8]; 3] = [
    b"[RenoDX.DLSS5]\nNRFrameGen=0\n",
    br#"{"FGMode":1}"#,
    b"[/Script/Engine.GameUserSettings]\nbUseHDRDisplayOutput=True\n",
];

struct Fixture {
    root: PathBuf,
    files: [PathBuf; 3],
}
impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let root = std::env::temp_dir().join(format!(
            "sl-diagnostic-cfg-{}-{}-{}",
            std::process::id(),
            now.as_nanos(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let (bin, _, saved) = ua_layout(&root);
        let files = [
            bin.join("ReShade.ini"),
            saved.join("LocalCache/GraphicsQuality.json"),
            saved.join("Config/WindowsClient/GameUserSettings.ini"),
        ];
        let f = Self { root, files };
        for (p, data) in f.files.iter().zip(SMALL) {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, data).unwrap();
        }
        f
    }

    fn checks(&self) -> Value {
        vh(&self.root)["checks"].clone()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn padded(i: usize, len: usize) -> Vec<u8> {
    let mut data = SMALL[i].to_vec();
    // JSON allows trailing whitespace; INI ignores the comment line.
    if i != 1 {
        data.push(b';');
    }
    data.resize(len, b' ');
    data
}

fn assert_oversize_is_unknown(i: usize) {
    let f = Fixture::new();
    let normal = f.checks();
    fs::remove_file(&f.files[i]).unwrap();
    let absent = f.checks();
    assert_ne!(normal, absent, "the fixture setting must affect the panel");
    fs::write(&f.files[i], padded(i, SETTINGS_BUDGET + 1)).unwrap();
    assert_eq!(
        f.checks(),
        absent,
        "an oversized file must not supply partial evidence"
    );
}

#[test]
fn oversized_plugin_ini_does_not_supply_a_setting() {
    assert_oversize_is_unknown(0);
}
#[test]
fn oversized_graphics_json_does_not_supply_a_setting() {
    assert_oversize_is_unknown(1);
}
#[test]
fn oversized_user_ini_does_not_supply_a_setting() {
    assert_oversize_is_unknown(2);
}

#[test]
fn all_three_settings_at_exact_limit_still_work() {
    let f = Fixture::new();
    let normal = f.checks();
    assert!(normal.as_array().unwrap().len() >= 3);
    for (i, p) in f.files.iter().enumerate() {
        fs::write(p, padded(i, SETTINGS_BUDGET)).unwrap();
    }
    assert_eq!(f.checks(), normal);
}

#[test]
fn invalid_utf8_is_still_unknown_not_a_lossy_setting() {
    let f = Fixture::new();
    fs::remove_file(&f.files[2]).unwrap();
    let absent = f.checks();
    let mut bytes = SMALL[2].to_vec();
    bytes.push(0xff);
    fs::write(&f.files[2], bytes).unwrap();
    assert_eq!(f.checks(), absent);
}
