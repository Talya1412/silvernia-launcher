//! Read-only update preferences. No setter, updater or network is invoked.
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const NAME: &str = "silvernia-update.json";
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
