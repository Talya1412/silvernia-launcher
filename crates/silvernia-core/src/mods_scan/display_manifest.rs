//! Display-only mod.json reader for the metadata pane (never used for mod actions).
use serde_json::{json, Value};
use std::{fs, io::Read, path::Path};

const MAX: usize = 65_536;

fn eligible(file: bool, link: bool, len: u64) -> bool {
    file && !link && len <= MAX as u64
}

fn regular(meta: &fs::Metadata) -> bool {
    let mut link = meta.file_type().is_symlink();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        link |= meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
    }
    eligible(meta.is_file(), link, meta.len())
}

fn text(v: &Value, cap: usize) -> String {
    // Only scalar display values: never forward an arbitrary JSON object into React.
    let raw = match v {
        Value::String(s) => std::borrow::Cow::Borrowed(s.as_str()),
        Value::Number(n) if n.as_f64().is_some_and(|x| x != 0.0) => {
            std::borrow::Cow::Owned(n.to_string())
        }
        Value::Bool(true) => std::borrow::Cow::Borrowed("true"),
        _ => return String::new(),
    };
    let mut units = 0;
    raw.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= cap
        })
        .collect()
}

fn support_url(v: &Value) -> &str {
    // Match the original alias order, but only accept an absolute web URL
    // without credentials, backslashes or control characters. Never open it.
    let mut raw = "";
    for key in ["supportUrl", "url", "link"] {
        match &v[key] {
            Value::String(s) if !s.is_empty() => {
                raw = s;
                break;
            }
            Value::String(_) | Value::Null | Value::Bool(false) => {}
            Value::Number(n) if n.as_f64() == Some(0.0) => {}
            _ => return "",
        }
    }
    let raw = raw.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if raw.contains('\\') || raw.chars().any(char::is_control) {
        return "";
    }
    let Ok(uri) = raw.parse::<ureq::http::Uri>() else {
        return "";
    };
    let Some(scheme) = uri.scheme_str() else {
        return "";
    };
    let Some(authority) = uri.authority() else {
        return "";
    };
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || authority.as_str().contains('@')
        || authority.host().is_empty()
    {
        return "";
    }
    raw
}

/// Only the six values used by the metadata UI are projected. File edits,
/// restart actions, and all non-display consumers remain separate.
pub(super) fn read(path: &Path) -> Option<Value> {
    if !regular(&fs::symlink_metadata(path).ok()?) {
        return None;
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let file = options.open(path).ok()?;
    if !regular(&file.metadata().ok()?) {
        return None;
    }
    // The file may grow between metadata and read: enforce the limit again.
    let mut bytes = Vec::new();
    file.take(MAX as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX {
        return None;
    }
    let v: Value = serde_json::from_str(&String::from_utf8_lossy(&bytes)).ok()?;
    if !(v.is_object() || v.is_array()) {
        return None;
    }
    Some(json!({
        "name":text(&v["name"],120), "author":text(&v["author"],80),
        "version":text(&v["version"],40), "description":text(&v["description"],300),
        "supportUrl":support_url(&v), "requiresRestart":v["requiresRestart"].as_bool().unwrap_or(false),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_link_nonregular_or_oversize_before_reading_file_data() {
        assert!(eligible(true, false, MAX as u64));
        assert!(!eligible(true, true, 0));
        assert!(!eligible(false, false, 0));
        assert!(!eligible(true, false, MAX as u64 + 1));
    }
}
