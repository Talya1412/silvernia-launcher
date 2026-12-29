use serde_json::Value;
use std::path::{Path, PathBuf};

pub const VIMOD_PAK_NAME: &str = "pakchunk99999-ViMod-WindowsClient_99_P.pak";
pub const VIMOD_DLL_NAME: &str = "xinput1_4.dll";

fn data_local_dir() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA").ok().map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

fn vitools_config_path() -> Option<PathBuf> {
    Some(data_local_dir()?.join("SilverPalaceViTools").join("config.json"))
}

pub fn find_vitools_exe() -> Option<PathBuf> {
    let p = data_local_dir()?.join("Programs").join("SilverPalaceTools Viet Hoa").join("silverpalace-vi-tools.exe");
    if p.is_file() { Some(p) } else { None }
}

pub fn read_vi_config(game_dir: Option<&Path>) -> Value {
    let installed_in_game = game_dir
        .map(|g| {
            let w64 = g.join("SilverPalace").join("Binaries").join("Win64");
            w64.join(VIMOD_PAK_NAME).is_file() && w64.join(VIMOD_DLL_NAME).is_file()
        })
        .unwrap_or(false);
    let mut uid_hide = true;
    let mut uid_replace = false;
    let mut uid_text = String::new();
    let mut vi_version = String::new();
    let mut font_kind = "stock".to_string();
    let mut font_id = "be-vietnam-pro".to_string();
    let mut font_path = String::new();
    let mut font_size_pct: u64 = 100;
    if let Some(cfg_p) = vitools_config_path() {
        if !crate::mods::has_reparse_ancestor_or_target(&cfg_p) {
        if let Ok(raw) = std::fs::read_to_string(&cfg_p) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                if let Some(b) = v.get("uid_in_game").and_then(|x| x.as_bool()) {
                    uid_hide = b;
                }
                if let Some(b) = v.get("uid_replace").and_then(|x| x.as_bool()) {
                    uid_replace = b;
                }
                if let Some(s) = v.get("uid_text").and_then(|x| x.as_str()) {
                    uid_text = s.to_string();
                }
                if let Some(ver) = v.get("update").and_then(|u| u.get("translation_version")).and_then(|x| x.as_str()) {
                    vi_version = ver.to_string();
                }
                if let Some(gf) = v.get("game_font") {
                    if let Some(def) = gf.get("default") {
                        if let Some(k) = def.get("kind").and_then(|x| x.as_str()) {
                            font_kind = k.to_string();
                        }
                        if let Some(id) = def.get("id").and_then(|x| x.as_str()) {
                            if !id.is_empty() {
                                font_id = id.to_string();
                            }
                        }
                        if let Some(p) = def.get("path").and_then(|x| x.as_str()) {
                            font_path = p.to_string();
                        }
                    }
                    if let Some(sz) = gf.get("size_pct").and_then(|x| x.as_u64()) {
                        font_size_pct = sz.clamp(80, 130);
                    }
                }
            }
        }
        }
    }
    serde_json::json!({
        "hasViTools": find_vitools_exe().is_some(),
        "installedInGame": installed_in_game,
        "viVersion": vi_version,
        "uidHide": uid_hide,
        "uidReplace": uid_replace,
        "uidText": uid_text,
        "fontKind": font_kind,
        "fontId": font_id,
        "fontPath": font_path,
        "fontSizePct": font_size_pct,
    })
}

// ---------- ViTools preferences projection (silver:vi-preferences) ----------
// Only these five boolean fields are ever projected or written — the raw
// config (paths, secrets, update state) never crosses the channel.
// fallback_enabled is deliberately excluded: it sends data externally.
pub const KEYS: [(&str, &str, &str); 5] = [
    ("autoCheck", "update", "auto_check_on_start"),
    ("clickThrough", "overlay", "click_through"),
    ("showSource", "overlay", "show_source_en"),
    ("history", "overlay", "show_history"),
    ("bold", "font", "overlay_bold"),
];

fn project(cfg: &Value) -> Value {
    let mut out = serde_json::Map::new();
    for (js, section, key) in KEYS {
        let v = cfg.get(section).and_then(|s| s.get(key)).and_then(|x| x.as_bool());
        if let Some(b) = v {
            out.insert(js.to_string(), Value::Bool(b));
        }
    }
    Value::Object(out)
}

fn read_config_at(path: &Path) -> Result<Value, String> {
    // reject reparse points before any read — never follow a junction elsewhere,
    // including any ancestor directory in the chain
    if crate::mods::has_reparse_ancestor_or_target(path) {
        return Err("config path must not contain reparse points".into());
    }
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("config unreadable: {e}"))?;
    if meta.file_type().is_symlink() || crate::mods::is_reparse_point(path) {
        return Err("config path must be a regular file".into());
    }
    if !meta.is_file() {
        return Err("config path is not a regular file".into());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| format!("config unreadable: {e}"))?;
    let v = serde_json::from_str::<Value>(&raw).map_err(|e| format!("config invalid JSON: {e}"))?;
    if !v.is_object() {
        return Err("config root is not an object".into());
    }
    Ok(v)
}

/// Core read/write against an explicit config path. `patch` is the strict save
/// payload {"expected": {...}, "changes": {...}} or None for a read.
pub fn preferences_at(path: &Path, patch: Option<&Value>) -> Result<Value, String> {
    let cfg = read_config_at(path)?;
    let current = project(&cfg);
    let Some(patch) = patch else {
        return Ok(serde_json::json!({ "ok": true, "preferences": current }));
    };
    let expected = patch.get("expected").and_then(|x| x.as_object()).ok_or("missing expected object")?;
    let changes = patch.get("changes").and_then(|x| x.as_object()).ok_or("missing changes object")?;
    if changes.is_empty() {
        return Err("no changes".into());
    }
    let known: std::collections::HashSet<&str> = KEYS.iter().map(|(js, _, _)| *js).collect();
    for (k, v) in changes {
        if !known.contains(k.as_str()) {
            return Err(format!("unknown preference key: {k}"));
        }
        if !v.is_boolean() {
            return Err(format!("preference {k} must be boolean"));
        }
    }
    for (k, v) in expected {
        if !known.contains(k.as_str()) {
            return Err(format!("unknown expected key: {k}"));
        }
        if !v.is_boolean() {
            return Err(format!("expected {k} must be boolean"));
        }
    }
    // optimistic concurrency: every changed key must still match the
    // caller's expected value in the fresh read.
    for (k, _v) in changes {
        let exp = expected.get(k).ok_or_else(|| format!("missing expected value for changed key {k}"))?;
        let cur = current.get(k);
        if cur != Some(exp) {
            return Err(format!("preference {k} changed externally - reload and retry"));
        }
    }
    // merge into the full config, preserving every sibling and secret key.
    let mut cfg = cfg;
    for (k, v) in changes {
        let (_, section, key) = KEYS.iter().find(|(js, _, _)| js == k).unwrap();
        let obj = cfg.as_object_mut().unwrap();
        let sec = obj.entry(section.to_string()).or_insert_with(|| Value::Object(serde_json::Map::new()));
        if !sec.is_object() {
            return Err(format!("config section {section} is not an object"));
        }
        sec.as_object_mut().unwrap().insert(key.to_string(), v.clone());
    }
    let bytes = serde_json::to_vec_pretty(&cfg).map_err(|e| e.to_string())?;
    crate::writes::engine::atomic_write(path, &bytes).map_err(|e| format!("config write failed: {e}"))?;
    Ok(serde_json::json!({ "ok": true, "preferences": project(&cfg) }))
}

/// Channel entry point: read or save against the fixed ViTools config path.
pub fn preferences(patch: Option<&Value>) -> Result<Value, String> {
    let path = vitools_config_path().ok_or("no local appdata directory")?;
    if !path.is_file() && patch.is_none() {
        return Ok(serde_json::json!({ "ok": true, "preferences": {}, "missing": true }));
    }
    preferences_at(&path, patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> PathBuf {
        crate::testutil::unique_dir(&format!("vitest-{tag}"))
    }

    fn base_config() -> Value {
        serde_json::json!({
            "update": { "auto_check_on_start": true, "token": "SECRET-TOKEN" },
            "overlay": { "click_through": false, "show_source_en": true, "show_history": false, "fallback_enabled": true },
            "font": { "overlay_bold": false },
            "custom": { "anything": [1, 2, 3], "nested": { "keep": "me" } }
        })
    }

    #[test]
    fn projection_only_five_known_booleans() {
        let d = tmpdir("proj");
        let p = d.join("config.json");
        std::fs::write(&p, serde_json::to_string(&base_config()).unwrap()).unwrap();
        let r = preferences_at(&p, None).unwrap();
        let prefs = r.get("preferences").unwrap().as_object().unwrap();
        assert_eq!(prefs.len(), 5);
        assert_eq!(prefs.get("autoCheck").unwrap(), &Value::Bool(true));
        assert_eq!(prefs.get("clickThrough").unwrap(), &Value::Bool(false));
        assert_eq!(prefs.get("bold").unwrap(), &Value::Bool(false));
        assert!(!prefs.contains_key("fallback"));
        // raw config must never appear in the result
        let s = r.to_string();
        assert!(!s.contains("SECRET-TOKEN"));
        assert!(!s.contains("fallback_enabled"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_preserves_siblings_and_secrets() {
        let d = tmpdir("save");
        let p = d.join("config.json");
        std::fs::write(&p, serde_json::to_string(&base_config()).unwrap()).unwrap();
        let patch = serde_json::json!({
            "expected": { "bold": false },
            "changes": { "bold": true }
        });
        let r = preferences_at(&p, Some(&patch)).unwrap();
        assert_eq!(r.get("preferences").unwrap().get("bold").unwrap(), &Value::Bool(true));
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(after.pointer("/update/token").unwrap(), "SECRET-TOKEN");
        assert_eq!(after.pointer("/overlay/fallback_enabled").unwrap(), &Value::Bool(true));
        assert_eq!(after.pointer("/custom/nested/keep").unwrap(), "me");
        assert_eq!(after.pointer("/font/overlay_bold").unwrap(), &Value::Bool(true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_rejects_unknown_nonbool_missing() {
        let d = tmpdir("rej");
        let p = d.join("config.json");
        let orig = serde_json::to_string(&base_config()).unwrap();
        std::fs::write(&p, &orig).unwrap();
        for patch in [
            serde_json::json!({"expected": {}, "changes": {"fallback": true}}),
            serde_json::json!({"expected": {}, "changes": {"bold": "yes"}}),
            serde_json::json!({"expected": {}, "changes": {}}),
            serde_json::json!({"changes": {"bold": true}}),
            serde_json::json!({"expected": {"bold": false}, "changes": {"bold": true, "nope": true}}),
        ] {
            assert!(preferences_at(&p, Some(&patch)).is_err(), "patch accepted: {patch}");
        }
        let missing_exp = serde_json::json!({"expected": {}, "changes": {"bold": true}});
        assert!(preferences_at(&p, Some(&missing_exp)).is_err());
        // file must be byte-identical after all rejections
        assert_eq!(std::fs::read_to_string(&p).unwrap(), orig);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_stale_expected_rejected() {
        let d = tmpdir("stale");
        let p = d.join("config.json");
        std::fs::write(&p, serde_json::to_string(&base_config()).unwrap()).unwrap();
        let patch = serde_json::json!({"expected": {"bold": true}, "changes": {"bold": true}});
        assert!(preferences_at(&p, Some(&patch)).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn invalid_or_missing_config_rejected() {
        let d = tmpdir("inv");
        let p = d.join("config.json");
        std::fs::write(&p, "{not json").unwrap();
        assert!(preferences_at(&p, None).is_err());
        std::fs::write(&p, "[1,2]").unwrap();
        assert!(preferences_at(&p, None).is_err());
        let missing = d.join("nope.json");
        assert!(preferences_at(&missing, None).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
