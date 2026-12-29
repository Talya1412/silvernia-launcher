//! silver:mod-folders — read-only companion-folder report.
//! Reports presence booleans + entry counts for the exact folder names
//! AuroraMods / SilverPalaceMods / SilverPalaceToolbox inside the game's
//! Paks directory. Never follows reparse points; an unreadable directory is
//! reported as an error state, never as empty.

use super::engine::WriteEnv;
use serde_json::{json, Value};

pub const COMPANION_NAMES: [&str; 3] = ["AuroraMods", "SilverPalaceMods", "SilverPalaceToolbox"];

fn probe_dir(dir: &std::path::Path) -> Result<Value, String> {
    if crate::mods::has_reparse_ancestor_or_target(dir) {
        return Err("path contains a reparse point".into());
    }
    let meta = std::fs::symlink_metadata(dir).map_err(|e| format!("unreadable: {e}"))?;
    if meta.file_type().is_symlink() || crate::mods::is_reparse_point(dir) {
        return Err("reparse point refused".into());
    }
    if !meta.is_dir() {
        return Err("not a directory".into());
    }
    let mut count = 0u64;
    let rd = std::fs::read_dir(dir).map_err(|e| format!("unreadable: {e}"))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("unreadable: {e}"))?;
        // count only; names never cross the channel
        let _ = entry;
        count += 1;
    }
    Ok(json!({ "present": true, "count": count }))
}

pub fn mod_folders(env: &WriteEnv) -> Value {
    let Some(layout) = env.layout() else {
        return json!({ "ok": false, "error": "no game selected" });
    };
    let paks = layout.paks_dir();
    // refuse to inspect through a reparse chain at or above the paks root
    if crate::mods::has_reparse_ancestor_or_target(&paks) {
        return json!({ "ok": false, "error": "paks dir contains a reparse point" });
    }
    let mut out = serde_json::Map::new();
    for name in COMPANION_NAMES {
        let dir = paks.join(name);
        match std::fs::symlink_metadata(&dir) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                out.insert(name.into(), json!({ "present": false, "count": 0 }));
            }
            _ => match probe_dir(&dir) {
                Ok(v) => {
                    out.insert(name.into(), v);
                }
                Err(e) => {
                    // cannot-read must not look empty — report the error state
                    out.insert(name.into(), json!({ "present": true, "error": e }));
                }
            },
        }
    }
    json!({ "ok": true, "folders": Value::Object(out) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_counts_and_refuses_non_dirs() {
        let d = crate::testutil::unique_dir("mf");
        let sub = d.join("AuroraMods");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("a.pak"), b"x").unwrap();
        std::fs::write(sub.join("b.pak"), b"x").unwrap();
        let v = probe_dir(&sub).unwrap();
        assert_eq!(v.get("present").unwrap(), &serde_json::json!(true));
        assert_eq!(v.get("count").unwrap(), &serde_json::json!(2));
        // a file is not a directory
        let f = d.join("file.txt");
        std::fs::write(&f, b"x").unwrap();
        assert!(probe_dir(&f).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
