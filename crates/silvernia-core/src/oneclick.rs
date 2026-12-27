//! `_auParseOneClick` — silvernia:// deep-link parsing, verbatim port of the
//! Electron main-process semantics (main_full ~1660054):
//!   silvernia://install?source=gb|nexus|modulus&id=<positive int>  -> {kind:"install",source,id}
//!   silvernia://open?tab=mods|filters|restore|keys|frame|home      -> {kind:"open",tab}
//! The first matching argv entry wins; anything malformed falls through to null.

use serde_json::{json, Value};
use std::sync::Mutex;

pub static PENDING: Mutex<Option<Value>> = Mutex::new(None);

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some(key) {
            return Some(it.next().unwrap_or("").to_string());
        }
    }
    None
}

pub fn parse_one(raw: &str) -> Option<Value> {
    let s = raw.trim();
    if !s.to_lowercase().starts_with("silvernia://") {
        return None;
    }
    let rest = &s[12..];
    // split host from query; the host may be followed by '/', '?', or end.
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let host = rest[..end].to_lowercase();
    let qpos = rest.find('?').map(|p| p + 1).unwrap_or(rest.len());
    let query = if qpos <= rest.len() { &rest[qpos.min(rest.len())..] } else { "" };
    if host == "install" {
        let source = query_param(query, "source").unwrap_or_else(|| "gb".into()).to_lowercase();
        let id: i64 = query_param(query, "id").unwrap_or_else(|| "0".into()).parse().unwrap_or(0);
        if id > 0 && ["gb", "nexus", "modulus"].contains(&source.as_str()) {
            return Some(json!({"kind": "install", "source": source, "id": id}));
        }
    } else if host == "open" {
        let tab = query_param(query, "tab").unwrap_or_else(|| "mods".into()).to_lowercase();
        if ["mods", "filters", "restore", "keys", "frame", "home"].contains(&tab.as_str()) {
            return Some(json!({"kind": "open", "tab": tab}));
        }
    }
    None
}

pub fn parse(argv: &[String]) -> Option<Value> {
    for raw in argv {
        if let Some(oc) = parse_one(raw) {
            return Some(oc);
        }
    }
    None
}

pub fn set_pending(oc: Value) {
    if let Ok(mut slot) = PENDING.lock() {
        *slot = Some(oc);
    }
}

pub fn take_pending() -> Option<Value> {
    PENDING.lock().ok().and_then(|mut slot| slot.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_link() {
        let v = parse(&["x".into(), "silvernia://install?source=nexus&id=42".into()]).unwrap();
        assert_eq!(v, json!({"kind": "install", "source": "nexus", "id": 42}));
    }

    #[test]
    fn install_defaults_gb() {
        let v = parse_one("silvernia://install?id=7").unwrap();
        assert_eq!(v, json!({"kind": "install", "source": "gb", "id": 7}));
    }

    #[test]
    fn open_tab() {
        assert_eq!(parse_one("silvernia://open?tab=filters").unwrap(), json!({"kind": "open", "tab": "filters"}));
        assert_eq!(parse_one("silvernia://open").unwrap(), json!({"kind": "open", "tab": "mods"}));
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_one("silvernia://install?id=0").is_none());
        assert!(parse_one("silvernia://install?id=-3").is_none());
        assert!(parse_one("silvernia://install?source=evil&id=3").is_none());
        assert!(parse_one("silvernia://open?tab=evil").is_none());
        assert!(parse_one("https://install?id=3").is_none());
        assert!(parse_one("").is_none());
    }
}
