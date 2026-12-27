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
}
impl Default for Flags {
    fn default() -> Self {
        Self {
            check: true,
            download: false,
        }
    }
}
impl Flags {
    fn json(self) -> Value {
        json!({"autoCheck":self.check,"autoDownload":self.download})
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
        Ok(Some(v)) if v.is_object() => flags(Some(v), "autoCheck", "autoDownload"),
        // Keep the old port's explicit opts when no canonical file exists.
        Err(e) if e.kind() == io::ErrorKind::NotFound => legacy(root),
        // An unreadable/corrupt canonical file cannot establish opt-in to
        // auto-download. Preserve an existing opt-out of checks if available.
        _ => Flags {
            check: legacy(root).check,
            download: false,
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
