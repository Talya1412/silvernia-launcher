//! Legacy localStorage migration (P5): import the Electron v1 localStorage
//! keys once, read-only, from the legacy LevelDB store.
//!
//! Chromium localStorage LevelDB record layout (verified against an electron-
//! written fixture store):
//!   key   = "_" + origin + "\x00\x01" + storage-key      e.g. "_file://\x00\x01silvernia.ui.language"
//!   value = "\x01" + utf8  |  "\x00" + utf16le
//! Parsing goes through rusty-leveldb (pure rust, snappy-aware — compressed
//! .ldb blocks decode properly) against a temporary COPY of the directory:
//! opening a LevelDB writes LOCK/LOG bookkeeping, which must never touch the
//! legacy data. Iterating the opened db yields the latest sequence's value
//! for each key by construction.

use rusty_leveldb::LdbIterator;
use std::fs;
use std::path::{Path, PathBuf};

/// Keys we know the v1 UI used; the migration imports every key of the app
/// origin, this list is kept for the unit tests and documentation.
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

const MAX_VALUE_BYTES: usize = 256 * 1024;

fn decode_value(raw: &[u8]) -> Option<String> {
    if raw.is_empty() || raw.len() > MAX_VALUE_BYTES {
        return None;
    }
    match raw[0] {
        1 => std::str::from_utf8(&raw[1..]).ok().map(|s| s.to_string()),
        0 => {
            let mut units = Vec::with_capacity((raw.len() - 1) / 2);
            for pair in raw[1..].chunks_exact(2) {
                units.push(u16::from_le_bytes([pair[0], pair[1]]));
            }
            String::from_utf16(&units).ok()
        }
        _ => None,
    }
}

/// Parse one localStorage leveldb key into (origin, storage-key).
/// Layout: `_` origin `\x00` `\x01` key — the key bytes are utf8.
fn parse_ls_key(raw: &[u8]) -> Option<(String, String)> {
    if raw.first().copied() != Some(b'_') {
        return None;
    }
    let sep = raw.iter().position(|b| *b == 0)?;
    // the tag byte must immediately follow the zero separator
    if raw.get(sep + 1).copied() != Some(1) {
        return None;
    }
    let origin = std::str::from_utf8(&raw[1..sep]).ok()?.to_string();
    let key = std::str::from_utf8(&raw[sep + 2..]).ok()?.to_string();
    if key.is_empty() {
        return None;
    }
    Some((origin, key))
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    let rd = fs::read_dir(src).map_err(|e| e.to_string())?;
    for ent in rd.flatten() {
        let name = ent.file_name();
        let ft = ent.file_type().map_err(|e| e.to_string())?;
        if ft.is_file() {
            fs::copy(ent.path(), dst.join(&name)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Extract every localStorage entry of the given app origin from an electron
/// leveldb dir. Never writes to the source: the db is opened on a temp copy.
pub fn extract_origin_keys(leveldb_dir: &Path, origin: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("sln-ldb-{}-{}", std::process::id(), nanos));
    copy_dir(leveldb_dir, &tmp)?;
    // lock/files cleanup best-effort both ways out
    struct Guard(PathBuf);
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _g = Guard(tmp.clone());

    let mut opt = rusty_leveldb::Options::default();
    opt.create_if_missing = false;
    opt.error_if_exists = false;
    let mut db = rusty_leveldb::DB::open(&tmp, opt).map_err(|e| format!("leveldb open: {e}"))?;

    let mut out = serde_json::Map::new();
    let mut it = db.new_iter().map_err(|e| format!("leveldb iter: {e}"))?;
    while it.advance() {
        if let Some((k, v)) = it.current() {
            if let Some((o, key)) = parse_ls_key(k.as_ref()) {
                if o == origin {
                    if let Some(val) = decode_value(v.as_ref()) {
                        out.insert(key, serde_json::Value::String(val));
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Run the once-only migration. Returns the key/value map to inject when the
/// legacy store existed and parsed. The sentinel is written only after a
/// successful extraction (or when there is nothing to migrate); a corrupt or
/// unreadable store leaves it absent so the next launch retries.
pub fn migrate_once(user_data: &Path) -> Option<serde_json::Map<String, serde_json::Value>> {
    let sentinel = user_data.join(".ls-migration-done");
    if sentinel.exists() {
        return None;
    }
    let ldb = user_data.join("Local Storage").join("leveldb");
    if !ldb.is_dir() {
        let _ = fs::write(&sentinel, b"1");
        return None;
    }
    match extract_origin_keys(&ldb, "file://") {
        Ok(map) => {
            let _ = fs::write(&sentinel, b"1");
            if map.is_empty() {
                None
            } else {
                Some(map)
            }
        }
        Err(_) => None,
    }
}

/// The initialization-script body for the migrated keys: fill only keys the
/// new store does not have yet, so user's v2 choices always win.
pub fn injection_script(map: &serde_json::Map<String, serde_json::Value>) -> String {
    let body = serde_json::to_string(&serde_json::Value::Object(map.clone())).unwrap_or_else(|_| "{}".into());
    format!(
        "(function(){{try{{var kv={body};for(var k in kv){{if(localStorage.getItem(k)===null)localStorage.setItem(k,kv[k]);}}}}catch(_){{}}}})();"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_ls_record(dbdir: &Path, key: &str, value: &str) {
        let mut opt = rusty_leveldb::Options::default();
        opt.create_if_missing = true;
        let mut db = rusty_leveldb::DB::open(dbdir, opt).unwrap();
        let mut k = b"_file://\x00\x01".to_vec();
        k.extend_from_slice(key.as_bytes());
        let mut v = vec![1u8];
        v.extend_from_slice(value.as_bytes());
        db.put(&k, &v).unwrap();
        db.flush().unwrap();
        drop(db);
    }

    fn tmpdir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let d = std::env::temp_dir().join(format!("sln-lsmig-{}-{}-{}", tag, std::process::id(), nanos));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn roundtrip_extracts_utf8_values() {
        let dir = tmpdir("utf8");
        let dbdir = dir.join("leveldb");
        fs::create_dir_all(&dbdir).unwrap();
        write_ls_record(&dbdir, "silvernia.ui.language", "vi");
        write_ls_record(&dbdir, "sp_mods_view", "grid");
        let map = extract_origin_keys(&dbdir, "file://").unwrap();
        assert_eq!(map.get("silvernia.ui.language").and_then(|v| v.as_str()), Some("vi"));
        assert_eq!(map.get("sp_mods_view").and_then(|v| v.as_str()), Some("grid"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignores_other_origins_and_meta_keys() {
        let dir = tmpdir("origins");
        let dbdir = dir.join("leveldb");
        fs::create_dir_all(&dbdir).unwrap();
        write_ls_record(&dbdir, "silvernia.ui.language", "en");
        // a different origin's same key must not leak in
        let mut opt = rusty_leveldb::Options::default();
        opt.create_if_missing = true;
        let mut db = rusty_leveldb::DB::open(&dbdir, opt).unwrap();
        let mut k = b"_https://evil.example\x00\x01".to_vec();
        k.extend_from_slice(b"silvernia.ui.language");
        db.put(&k, b"\x01zz").unwrap();
        db.flush().unwrap();
        drop(db);
        let map = extract_origin_keys(&dbdir, "file://").unwrap();
        assert_eq!(map.get("silvernia.ui.language").and_then(|v| v.as_str()), Some("en"));
        assert_eq!(map.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_fixture_shaped_log_layout() {
        // key bytes exactly as observed in an electron-written fixture store
        let raw = b"_file://\x00\x01silvernia.ui.language";
        let (origin, key) = parse_ls_key(raw).unwrap();
        assert_eq!(origin, "file://");
        assert_eq!(key, "silvernia.ui.language");
        assert_eq!(decode_value(b"\x01en"), Some("en".into()));
        // utf16le tagged value: 'v' 'i' as utf16le units
        assert_eq!(decode_value(b"\x00v\x00i\x00"), Some("vi".into()));
    }

    #[test]
    fn injection_script_escapes_and_fills_missing_only() {
        let mut map = serde_json::Map::new();
        map.insert("k".into(), serde_json::Value::String("v\"\\".into()));
        let s = injection_script(&map);
        assert!(s.contains("localStorage.getItem(k)===null"));
        assert!(s.contains("\\\"\\\\"));
    }
}
