//! Getter-only projection for saved user notes and visibility in the mod metadata pane.
use serde_json::{Map, Value};
use std::path::Path;

const NOTE_UTF16_LIMIT: usize = 400;

const USER_META_MAX: u64 = 16 * 1024 * 1024;

fn eligible(meta: &std::fs::Metadata) -> bool {
    meta.is_file() && meta.len() <= USER_META_MAX
}

fn read_bounded(reader: impl std::io::Read, expected_len: u64) -> Option<Value> {
    use std::io::Read;
    let mut bytes = Vec::with_capacity((expected_len.min(USER_META_MAX) + 1) as usize);
    // Check the actual bytes too: the file can grow after either metadata read.
    // Never parse a prefix of an oversized map as the complete metadata state.
    reader
        .take(USER_META_MAX + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > USER_META_MAX {
        return None;
    }
    serde_json::from_str(std::str::from_utf8(&bytes).ok()?).ok()
}

fn read_value(path: &Path) -> Option<Value> {
    // A generous display-only cap protects against corrupt or accidentally
    // oversized metadata. An exceptional larger map is omitted as a whole; do
    // not rewrite, truncate, or repair the saved file here.
    if !eligible(&std::fs::metadata(path).ok()?) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !eligible(&meta) {
        return None;
    }
    read_bounded(file, meta.len())
}

fn note_text(note: &str) -> &str {
    // Match the original 400-unit note contract while keeping complete Unicode
    // scalars in the renderer projection. The on-disk value is never rewritten.
    let mut end = note.len();
    let mut units = 0;
    for (start, ch) in note.char_indices() {
        units += ch.len_utf16();
        if units > NOTE_UTF16_LIMIT {
            end = start;
            break;
        }
    }
    &note[..end]
}

pub(super) fn read(path: &Path) -> Value {
    let raw = read_value(path);
    let mut result = Map::new();
    if let Some(Value::Object(entries)) = raw {
        for (key, entry) in entries {
            let Value::Object(mut fields) = entry else {
                continue;
            };
            let mut meta = Map::new();
            // A malformed note object can throw in a template literal; a
            // truthy string "false" can hide a card. Keep only typed values.
            if let Some(Value::String(note)) = fields.remove("note") {
                meta.insert(
                    "note".to_string(),
                    Value::String(note_text(&note).to_owned()),
                );
            }
            if let Some(Value::Bool(hidden)) = fields.remove("hidden") {
                meta.insert("hidden".to_string(), Value::Bool(hidden));
            }
            result.insert(key, Value::Object(meta));
        }
    }
    Value::Object(result)
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use std::io::{self, Cursor, Read};

    struct Meter<R> {
        source: R,
        consumed: u64,
    }

    impl<R: Read> Read for Meter<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.source.read(buf)?;
            self.consumed += n as u64;
            Ok(n)
        }
    }

    #[test]
    fn growth_after_metadata_cannot_read_past_cap_or_parse_partial_map() {
        // The reported metadata length was small, but the underlying stream
        // grew. Its entire contents would be valid JSON if read unbounded.
        let source = Cursor::new(b"{}").chain(io::repeat(b' ').take(USER_META_MAX));
        let mut meter = Meter {
            source,
            consumed: 0,
        };
        assert!(read_bounded(&mut meter, 2).is_none());
        assert_eq!(meter.consumed, USER_META_MAX + 1);
    }
}
