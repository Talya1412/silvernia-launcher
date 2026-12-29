//! Local update preferences only. No updater, network, or installer is invoked.
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const NAME: &str = "silvernia-update.json";
static WRITER: Mutex<()> = Mutex::new(());
static TEMP_ID: AtomicU64 = AtomicU64::new(0);
#[derive(Clone, Copy)]
struct Flags {
    check: bool,
    download: bool,
    preview: bool,
}
impl Default for Flags {
    fn default() -> Self {
        Self {
            check: true,
            download: false,
            preview: false,
        }
    }
}
impl Flags {
    fn json(self) -> Value {
        let mut value = json!({"autoCheck":self.check,"autoDownload":self.download});
        if self.preview {
            value["channel"] = json!("preview");
        }
        value
    }
}
fn read_bounded(path: &Path, limit: u64) -> io::Result<Option<Value>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Ok(None);
    }
    Ok(serde_json::from_slice(&bytes).ok())
}
fn flags(v: Option<Value>, check: &str, download: &str) -> Flags {
    let d = Flags::default();
    let Some(v) = v else { return d };
    Flags {
        check: v.get(check).and_then(Value::as_bool).unwrap_or(d.check),
        // Never treat a malformed string such as "false" as an opt-in.
        download: v
            .get(download)
            .and_then(Value::as_bool)
            .unwrap_or(d.download),
        preview: d.preview,
    }
}
fn legacy(root: &Path) -> Flags {
    // Match readers::Ctx::silver_dir, including previously flat profiles.
    let dir = crate::readers::Ctx {
        user_data: root.to_path_buf(),
        game: None,
    }
    .silver_dir();
    flags(
        read_bounded(&dir.join("config.json"), 4 * 1024 * 1024)
            .ok()
            .flatten(),
        "updateAutoCheck",
        "updateAutoDownload",
    )
}
fn load(root: &Path) -> Flags {
    match read_bounded(&root.join(NAME), 64 * 1024) {
        Ok(Some(v)) if v.is_object() => {
            let preview = v.get("channel").and_then(Value::as_str) == Some("preview");
            let mut f = flags(Some(v), "autoCheck", "autoDownload");
            f.preview = preview;
            f
        }
        // Keep the old port's explicit opts when no canonical file exists.
        Err(e) if e.kind() == io::ErrorKind::NotFound => legacy(root),
        // An unreadable/corrupt canonical file cannot establish opt-in to
        // auto-download. Preserve an existing opt-out of checks if available.
        _ => Flags {
            check: legacy(root).check,
            download: false,
            preview: false,
        },
    }
}

pub fn get(root: &Path) -> Value {
    load(root).json()
}
pub fn set(root: &Path, patch: Option<&Value>) -> io::Result<Value> {
    // Parallel partial patches from this single-instance app must not undo one another.
    let _guard = WRITER
        .lock()
        .map_err(|_| io::Error::other("preference writer unavailable"))?;
    let mut f = load(root);
    if let Some(v) = patch {
        if let Some(x) = v.get("autoCheck").and_then(Value::as_bool) {
            f.check = x;
        }
        if let Some(x) = v.get("autoDownload").and_then(Value::as_bool) {
            f.download = x;
        }
        if let Some(x) = v.get("channel") {
            match x.as_str() {
                Some("preview") => f.preview = true,
                Some("stable") => f.preview = false,
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "unsupported update channel",
                    ));
                }
            }
        }
    }
    let next = f.json();
    let bytes = serde_json::to_vec_pretty(&next)?;
    fs::create_dir_all(root)?;
    // Create exclusively, write and flush, then atomically replace in the same directory.
    // Never unlink the destination if replacement fails.
    for _ in 0..16 {
        let n = TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let tmp = root.join(format!(".silvernia-update.{}.{n}.tmp", std::process::id()));
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let write = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        let result = write.and_then(|_| fs::rename(&tmp, root.join(NAME)));
        if let Err(e) = result {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        return Ok(next);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate unique preference temp file",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_is_default_and_omitted() {
        let root = crate::testutil::unique_dir("update-prefs-stable");
        let value = get(&root);
        assert_eq!(
            value,
            json!({"autoCheck":true,"autoDownload":false})
        );
        assert!(value.get("channel").is_none());
    }

    #[test]
    fn unrelated_patch_preserves_preview() {
        let root = crate::testutil::unique_dir("update-prefs-preserve");
        set(&root, Some(&json!({"channel":"preview"}))).unwrap();
        let value = set(&root, Some(&json!({"autoCheck":false}))).unwrap();
        assert_eq!(value["channel"], json!("preview"));
        assert_eq!(value["autoCheck"], json!(false));
    }

    #[test]
    fn explicit_stable_is_omitted() {
        let root = crate::testutil::unique_dir("update-prefs-explicit-stable");
        set(&root, Some(&json!({"channel":"preview"}))).unwrap();
        let value = set(&root, Some(&json!({"channel":"stable"}))).unwrap();
        assert!(value.get("channel").is_none());
    }

    #[test]
    fn malformed_channel_is_rejected_without_overwrite() {
        let root = crate::testutil::unique_dir("update-prefs-malformed");
        set(&root, Some(&json!({"channel":"preview"}))).unwrap();
        let err = set(&root, Some(&json!({"channel":"beta"}))).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(get(&root)["channel"], json!("preview"));
    }

    #[test]
    fn legacy_config_never_opts_in_to_preview() {
        let root = crate::testutil::unique_dir("update-prefs-legacy");
        let dir = crate::readers::Ctx {
            user_data: root.clone(),
            game: None,
        }
        .silver_dir();
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("config.json"),
            serde_json::to_vec(&json!({
                "updateAutoCheck":false,
                "updateAutoDownload":true,
                "channel":"preview"
            }))
            .unwrap(),
        )
        .unwrap();
        let value = get(&root);
        assert_eq!(value["autoCheck"], json!(false));
        assert_eq!(value["autoDownload"], json!(true));
        assert!(value.get("channel").is_none());
    }
}

#[derive(Clone, Copy)]
pub enum Method {
    Get,
    Set,
}
impl Method {
    pub fn parse(channel: &str) -> Option<Self> {
        match channel {
            "silver:app-update-prefs-get" => Some(Self::Get),
            "silver:app-update-prefs-set" => Some(Self::Set),
            _ => None,
        }
    }
    pub fn reply(self, root: &Path, patch: Option<&Value>) -> Value {
        let v = match self {
            Self::Get => Ok(get(root)),
            Self::Set => set(root, patch),
        };
        match v {
            Ok(value) => json!({"ok":true,"value":value}),
            Err(_) => {
                json!({"ok":false,"error":{"code":"io","message":{"zh":"无法保存更新设置。","en":"Không thể lưu tùy chọn cập nhật."}}})
            }
        }
    }
}
