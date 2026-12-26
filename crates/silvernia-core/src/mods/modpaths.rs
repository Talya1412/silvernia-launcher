//! The `YE` per-game mod-path storage written by every tI action
//! (`I.remember` / `saveOrder` / `enabled` in Electron 1.7.6.11).
//! Files under `<userData>/silver-mod-paths`:
//!   sha256(gameDir-resolved-lowercase).json            -> json string: library redirect
//!   sha256(...).json.enabled                           -> {library: sha256(lib), items: [itemKey]}
//!   sha256(...).json.auto-reload                       -> json bool
//!   sha256(...).json.live-keys                         -> {toggle, reload}
//!   sha256(json([game, lib]).lowercase).order          -> {itemKey: {addedAt, updatedAt}}
//! itemKey = sha256(json([name, stem]).lowercase)

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub fn de_hash(text: &str) -> String {
    crate::status::sha256_bytes(text.as_bytes())
}

pub fn resolve_str(p: &Path) -> String {
    // Electron B.resolve: absolute, backslash-normalized on win32
    let s = p.to_string_lossy().replace('/', "\\");
    s.trim_end_matches('\\').to_string()
}

pub fn game_file(user_data: &Path, game_root: &Path) -> PathBuf {
    let g = resolve_str(game_root).to_lowercase();
    user_data.join("silver-mod-paths").join(format!("{}.json", de_hash(&g)))
}

pub fn item_key(name: &str, stem: &str) -> String {
    let js = serde_json::to_string(&json!([name, stem])).unwrap_or_default();
    de_hash(&js.to_lowercase())
}

fn order_file(user_data: &Path, game_root: &Path, library: &Path) -> PathBuf {
    let pair = serde_json::to_string(&json!([resolve_str(game_root), resolve_str(library)])).unwrap_or_default();
    user_data.join("silver-mod-paths").join(format!("{}.order", de_hash(&pair.to_lowercase())))
}

pub(crate) fn write_json_atomic(path: &Path, v: &Value) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // ZA in Electron writes compact JSON via tmp+rename
    let tmp = {
        let mut s = path.as_os_str().to_os_string();
        s.push(".tmp");
        PathBuf::from(s)
    };
    // Electron writes these files with JSON.stringify(x, null, 4) — 4-space indent.
    let ser = {
        let fmt = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut buf = Vec::new();
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
        use serde::Serialize;
        v.serialize(&mut ser).map(|_| String::from_utf8_lossy(&buf).to_string()).unwrap_or_default()
    };
    // ZA evidence: the written files end with a trailing CRLF after the closing brace.
    let mut out = ser.into_bytes();
    out.extend_from_slice(b"\r\n");
    if std::fs::write(&tmp, out).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn read_json(path: &Path) -> Option<Value> {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok())
}

pub struct OrderEntry {
    pub added_at: u64,
    pub updated_at: u64,
}

/// `remember(game, scanResult, action)` — recompute the `.enabled` item set and
/// persist the order file. `items` are the post-action scan rows (name, stem,
/// enabled, addedAt, updatedAt) exactly as the Electron `x()` scan produces them.
pub struct RememberAction<'a> {
    pub action: &'a str,
    pub toggle_name: &'a str,
    pub toggle_enabled: bool,
    pub exclusive: &'a [String],
}

pub fn remember(
    user_data: &Path,
    game_root: &Path,
    library: &Path,
    items: &[(String, String, bool, u64, u64)], // (name, stem, enabled, addedAt, updatedAt)
    act: &RememberAction,
) {
    // --- .enabled file -------------------------------------------------
    let f = game_file(user_data, game_root);
    let enabled_path = PathBuf::from(format!("{}.enabled", f.to_string_lossy()));
    let lib_key = de_hash(&resolve_str(library).to_lowercase());
    let mut prior: Vec<String> = vec![];
    if let Some(v) = read_json(&enabled_path) {
        let lib_ok = v.get("library").and_then(|x| x.as_str()) == Some(lib_key.as_str());
        if lib_ok {
            if let Some(arr) = v.get("items").and_then(|x| x.as_array()) {
                prior = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
            }
        }
    }
    let prior_set: std::collections::HashSet<String> = prior.iter().cloned().collect();
    let exclusive: std::collections::HashSet<&str> = act.exclusive.iter().map(|s| s.as_str()).collect();
    let mut out: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (name, stem, enabled, _, _) in items {
        let key = item_key(name, stem);
        let r = act.action == "preset"
            || exclusive.contains(name.as_str())
            || (act.action == "toggle" && !act.toggle_enabled && act.toggle_name == *name);
        if *enabled || (!r && prior_set.contains(&key)) {
            out.insert(key);
        }
    }
    let mut sorted: Vec<String> = out.iter().cloned().collect();
    sorted.sort();
    if sorted != prior {
        write_json_atomic(&enabled_path, &json!({"library": lib_key, "items": sorted}));
    }

    // --- .order file ----------------------------------------------------
    if matches!(act.action, "toggle" | "preset" | "archive" | "folder" | "files" | "delete" | "recover" | "relocate" | "install") {
        let mut obj = serde_json::Map::new();
        for (name, stem, _, added, updated) in items {
            obj.insert(item_key(name, stem), json!({"addedAt": added, "updatedAt": updated}));
        }
        write_json_atomic(&order_file(user_data, game_root, library), &Value::Object(obj));
    }
}
