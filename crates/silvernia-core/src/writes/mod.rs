//! Write-channel implementations, translated from the Electron main process.
//! Every mutation of mod files goes through the transactional engine
//! (crate::mods::tx::run_tx); simple JSON state files use the same atomic
//! temp+rename write as Electron's _wsWriteJson.
pub mod queue;
pub mod engine;
pub mod evwire;
pub mod backup;
pub mod shots;
pub mod likes;
pub mod keys;
pub mod wsopen;
pub mod extra_install;
pub mod toolbox_small;
pub mod vichan;
pub mod launch;
pub mod loader;
pub mod wsinstall;
pub mod spf;
pub mod modfolders;
pub mod gfx;
pub mod voice;
pub mod assistant;
pub mod camera;
pub mod ownership;
pub mod modulus;
pub mod tasks;
pub mod separation;
pub mod restore_mod;
pub mod review;
pub mod pack_import;
pub mod childsession;

use serde_json::{json, Value};
use std::path::Path;

pub fn read_json(path: &Path, default: Value) -> Value {
    match std::fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or(default),
        Err(_) => default,
    }
}

/// Electron `_wsWriteJson`: mkdir -p, write tmp, rename. Atomic on the same volume.
/// Routed through the shared atomic writer: the previous `fp + ".tmp"` sibling
/// name was fixed and pre-plantable as a symlink target, and the write walked no
/// ancestor chain. `atomic_write` uses an unpredictable pid-nanos-seq temp name
/// and refuses reparse-point ancestors/targets.
pub fn write_json(path: &Path, val: &Value) -> std::io::Result<()> {
    crate::writes::engine::atomic_write(path, serde_json::to_string_pretty(val)?.as_bytes())
}

/// Electron error shape: thrown Error with a Vietnamese-only message becomes
/// {code:"io",message:{zh,en}} via qS; coded errors carry their own shape.
/// For write channels the thrown errors in the silver region are plain
/// vietnamese strings -> qS wraps them as io/{zh:n,en:n}.
pub fn err_vi(msg: &str) -> Value {
    json!({"ok":false,"error":{"code":"io","message":{"zh":msg,"en":msg}}})
}

pub fn okv(v: Value) -> Value {
    v
}

/// zod-style int positive parse; returns None when invalid (Electron throws
/// ZodError -> io error in qS; close enough for the negative path).
pub fn parse_positive_int(v: &Value) -> Option<i64> {
    v.as_i64().filter(|x| *x > 0)
}

pub fn game_running_check() -> bool {
    crate::game::game_running()
}

/// zod v4 issue JSON exactly as Electron's `g.z` produces it when a positive-int
/// parse fails (`too_small`); qS catch-all then wraps the ZodError message
/// (the pretty-printed issues array) into {code:"io",message:{zh,en}}.
pub fn zod_too_small_positive(field: &str) -> Value {
    let issues = format!(
        "[
  {{
    \"origin\": \"number\",
    \"code\": \"too_small\",
    \"minimum\": 0,
    \"inclusive\": false,
    \"path\": [
      \"{}\"
    ],
    \"message\": \"Too small: expected number to be >0\"
  }}
]",
        field
    );
    err_vi(&issues)
}

/// Electron zod validation errors reject the invoke promise; the shim turns the
/// sentinel back into a rejection with the exact `Error invoking remote method`
/// framing ipcRenderer produces. bare = the arg itself is the number (path []).
pub fn zod_invoke_error(issues_pretty: &str) -> Value {
    json!({"__spInvokeError": issues_pretty})
}

pub fn zod_bare_int_issue(code: &str, limit_key: &str, limit: i64, inclusive: bool, message: &str) -> String {
    format!(
        "[
  {{
    \"origin\": \"number\",
    \"code\": \"{}\",
    \"{}\": {},
    \"inclusive\": {},
    \"path\": [],
    \"message\": \"{}\"
  }}
]",
        code, limit_key, limit, inclusive, message
    )
}

/// serde_json preserve_order `Map::remove` is swap-remove (reorders keys);
/// Electron object deletion keeps insertion order — use shift_remove semantics.
pub fn shift_remove_key(obj: &mut serde_json::Map<String, Value>, key: &str) -> Option<Value> {
    #[allow(unused_mut)]
    {
        // serde_json exposes shift_remove on the Map when preserve_order is on.
        obj.shift_remove(key)
    }
}

// ---------- tests: json io / zod shapes / ordered removal ----------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_and_write_json_atomic_roundtrip_and_default_fallback() {
        let dir = crate::testutil::unique_dir("writes-mod-json");
        let target = dir.join("nested").join("state.json");

        // missing file -> default
        assert_eq!(read_json(&target, json!({"a": 1})), json!({"a": 1}));

        // write creates parents + atomically renames; roundtrip exact
        let val = json!({"key": "value", "n": 42, "arr": [1, 2]});
        write_json(&target, &val).expect("write succeeds");
        assert!(target.is_file(), "target exists after write");
        assert!(!dir.join("nested").join("state.json.tmp").exists(), "no tmp left behind");
        assert_eq!(read_json(&target, json!({})), val, "roundtrip exact");

        // corrupt json -> default
        std::fs::write(&target, b"{ not json").unwrap();
        assert_eq!(read_json(&target, json!({"fallback": true})), json!({"fallback": true}));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zod_helpers_and_parse_positive_int_shape() {
        // parse_positive_int: positive ints only
        assert_eq!(parse_positive_int(&json!(1)), Some(1));
        assert_eq!(parse_positive_int(&json!(0)), None);
        assert_eq!(parse_positive_int(&json!(-5)), None);
        assert_eq!(parse_positive_int(&json!("1")), None);

        // zod_too_small_positive: io envelope, bilingual-passthrough, parseable zod array
        let v = zod_too_small_positive("modId");
        assert_eq!(v["ok"], false);
        assert_eq!(v["error"]["code"], "io");
        assert_eq!(v["error"]["message"]["zh"], v["error"]["message"]["en"], "vi passthrough both langs");
        let issues: Value = serde_json::from_str(v["error"]["message"]["zh"].as_str().unwrap()).expect("zod issues parse as json");
        let arr = issues.as_array().expect("issues array");
        assert_eq!(arr[0]["code"], "too_small");
        assert_eq!(arr[0]["path"], json!(["modId"]));
        assert_eq!(arr[0]["inclusive"], false);

        // zod_bare_int_issue: bare path [] + exact field placement
        let s = zod_bare_int_issue("too_big", "maximum", 100, true, "Too big");
        let arr2: Value = serde_json::from_str(&s).expect("bare issue parses");
        assert_eq!(arr2[0]["code"], "too_big");
        assert_eq!(arr2[0]["maximum"], 100);
        assert_eq!(arr2[0]["inclusive"], true);
        assert_eq!(arr2[0]["path"], json!([]));
        assert_eq!(arr2[0]["message"], "Too big");

        // zod_invoke_error sentinel shape
        assert_eq!(zod_invoke_error("msg"), json!({"__spInvokeError": "msg"}));
    }

    #[test]
    fn shift_remove_key_preserves_insertion_order() {
        let mut m = serde_json::Map::new();
        m.insert("a".to_string(), json!(1));
        m.insert("b".to_string(), json!(2));
        m.insert("c".to_string(), json!(3));
        m.insert("d".to_string(), json!(4));

        // removal keeps insertion order of survivors (Electron object semantics)
        let removed = shift_remove_key(&mut m, "b");
        assert_eq!(removed, Some(json!(2)));
        let keys: Vec<&String> = m.keys().collect();
        assert_eq!(keys, vec!["a", "c", "d"], "order preserved, not swap-remove");

        // missing key -> None, order untouched
        assert_eq!(shift_remove_key(&mut m, "zzz"), None);
        let keys2: Vec<&String> = m.keys().collect();
        assert_eq!(keys2, vec!["a", "c", "d"]);
    }
}
