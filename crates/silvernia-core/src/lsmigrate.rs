//! Legacy localStorage migration (P5): import known UI keys once from the
//! Electron v1 LevelDB localStorage store, read-only. Electron stores
//! localStorage in `<userData>/Local Storage/leveldb` as log/sstable files;
//! records for `file://` origins carry the raw key bytes followed by a
//! one-byte encoding tag (\x01 = utf8, \x00 = utf16le) and the value. We scan
//! leniently for the known key strings — for small UI-pref values this is
//! reliable in practice, and failure is non-fatal: worst case the user
//! re-picks a view preference.

use std::fs;
use std::path::{Path, PathBuf};

pub const KNOWN_KEYS: [&str; 8] = [
    "silvernia.ui.language",
    "sp_fast_launch",
    "sp_mods_view",
    "sp_vfx",
    "sp_ws_auto_download",
    "sp_ws_auto_enable",
    "sp_ws_auto_translate",
    "sp_ws_auto_update",
];

fn scan_blob(blob: &[u8], out: &mut serde_json::Map<String, serde_json::Value>) {
    for key in KNOWN_KEYS {
        if out.contains_key(key) {
            continue;
        }
        let kb = key.as_bytes();
        let mut pos = 0usize;
        while pos + kb.len() + 2 <= blob.len() {
            let Some(off) = blob[pos..].windows(kb.len()).position(|w| w == kb).map(|p| p + pos) else {
                break;
            };
            // value follows the key after the leveldb record framing: skip ahead
            // looking for the utf8 tag \x01 or utf16 tag \x00 within a small window.
            let after = off + kb.len();
            let mut found: Option<String> = None;
            for skip in 0..=8usize {
                let tagp = after + skip;
                if tagp + 2 > blob.len() {
                    break;
                }
                let tag = blob[tagp];
                if tag == 1 {
                    // utf8: read printable run up to 512 bytes
                    let mut end = tagp + 1;
                    let max = (tagp + 1 + 512).min(blob.len());
                    while end < max && blob[end] >= 0x09 && blob[end] != 0x00 {
                        end += 1;
                    }
                    if let Ok(s) = std::str::from_utf8(&blob[tagp + 1..end]) {
                        let t = s.trim_end_matches(['\0', '\u{1}']).trim();
                        if !t.is_empty() && t.len() < 400 {
                            found = Some(t.to_string());
                            break;
                        }
                    }
                } else if tag == 0 && tagp + 3 < blob.len() {
                    // utf16le: ascii-ish chars interleaved with zero bytes
                    let mut chars = Vec::new();
                    let mut p = tagp + 1;
                    while p + 1 < blob.len() && chars.len() < 256 {
                        if blob[p + 1] == 0 && blob[p] >= 0x20 && blob[p] < 0x7f {
                            chars.push(blob[p]);
                            p += 2;
                        } else {
                            break;
                        }
                    }
                    if chars.len() >= 1 {
                        if let Ok(s) = String::from_utf8(chars) {
                            let t = s.trim();
                            if !t.is_empty() {
                                found = Some(t.to_string());
                                break;
                            }
                        }
                    }
                }
            }
            if let Some(v) = found {
                out.insert(key.to_string(), serde_json::Value::String(v));
                break;
            }
            pos = after;
        }
    }
}

/// Extract known keys from an electron leveldb dir. Never writes to the source.
pub fn extract_known_keys(leveldb_dir: &Path) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    let Ok(rd) = fs::read_dir(leveldb_dir) else {
        return out;
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if !(name.ends_with(".log") || name.ends_with(".ldb") || name.ends_with(".sst")) {
            continue;
        }
        if let Ok(blob) = fs::read(ent.path()) {
            scan_blob(&blob, &mut out);
        }
    }
    out
}

/// Run the once-only migration. Returns the path of the import file when one
/// was written. Idempotent via the sentinel file `.ls-migration-done`.
pub fn migrate_once(user_data: &Path) -> Option<PathBuf> {
    let sentinel = user_data.join(".ls-migration-done");
    if sentinel.exists() {
        return None;
    }
    let _ = fs::write(&sentinel, b"1");
    let ldb = user_data.join("Local Storage").join("leveldb");
    if !ldb.is_dir() {
        return None;
    }
    let extracted = extract_known_keys(&ldb);
    if extracted.is_empty() {
        return None;
    }
    let target = user_data.join("migrated-localstorage.json");
    let body = serde_json::to_string_pretty(&serde_json::Value::Object(extracted)).ok()?;
    fs::write(&target, body).ok()?;
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_utf8_record() {
        let mut blob = Vec::new();
        blob.extend_from_slice(b"\x00\x01_junk\x00\x01");
        blob.extend_from_slice(b"silvernia.ui.language");
        blob.extend_from_slice(b"\x01vi\x00\x01other");
        let mut out = serde_json::Map::new();
        scan_blob(&blob, &mut out);
        let v = out.get("silvernia.ui.language").and_then(|v| v.as_str()).unwrap_or("");
        assert!(v.starts_with("vi"), "got {v:?}");
    }
}
