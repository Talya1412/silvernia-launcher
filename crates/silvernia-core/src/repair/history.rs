//! Read-only projection of the latest nonempty JSON log records.
use serde_json::Value;
use std::io::{self, Read, Seek, SeekFrom};

const SLOTS: usize = 20;
const BLOCK: usize = 8192;
// A damaged or unusually large physical record must not require an unbounded
// allocation or populate the renderer with enormous JSON. This is an inclusive
// payload-byte budget; CRLF's optional CR is not counted.
const MAX_RECORD_BYTES: usize = 1024 * 1024;

// Lines are accumulated backwards. CR is part of the delimiter only at LF.
// Whitespace and invalid JSON use a nonempty slot before parsing.
fn consume(line: &mut Vec<u8>, ended_in_lf: bool, oversized: bool, entries: &mut Vec<Value>) -> usize {
    if oversized {
        line.clear();
        return 1; // Omit the whole record, but preserve its nonempty slot.
    }
    line.reverse();
    if ended_in_lf && line.last() == Some(&b'\r') {
        line.pop();
    }
    if line.is_empty() {
        return 0;
    }
    if line.len() > MAX_RECORD_BYTES {
        line.clear();
        return 1;
    }
    // Node fs.readFile(..., "utf8") replaces malformed byte sequences rather
    // than discarding every record when any one line has damaged UTF-8.
    if let Ok(value) = serde_json::from_str::<Value>(&String::from_utf8_lossy(line)) {
        let truthy = match &value {
            Value::Null | Value::Bool(false) => false,
            Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
            Value::String(s) => !s.is_empty(),
            _ => true,
        };
        if truthy {
            entries.push(value);
        }
    }
    line.clear();
    1
}

pub(super) fn latest(reader: &mut (impl Read + Seek)) -> io::Result<Vec<Value>> {
    let mut end = reader.seek(SeekFrom::End(0))?;
    let mut buf = [0u8; BLOCK];
    let mut line = Vec::new();
    let mut entries = Vec::new();
    let mut slots = 0;
    let mut ended_in_lf = false;
    let mut oversized = false;
    while end > 0 {
        let size = end.min(BLOCK as u64) as usize;
        end -= size as u64;
        reader.seek(SeekFrom::Start(end))?;
        reader.read_exact(&mut buf[..size])?;
        for &byte in buf[..size].iter().rev() {
            if byte == b'\n' {
                slots += consume(&mut line, ended_in_lf, oversized, &mut entries);
                if slots == SLOTS {
                    return Ok(entries);
                }
                ended_in_lf = true;
                oversized = false;
            } else if !oversized {
                // Keep at most one extra raw byte for a possible CRLF CR.
                // After crossing that boundary, scan only for the delimiter:
                // preserving the older selected slots still requires finding
                // the previous newline, but never buffering the oversized row.
                if line.len() <= MAX_RECORD_BYTES {
                    line.push(byte);
                } else {
                    line.clear();
                    oversized = true;
                }
            }
        }
    }
    consume(&mut line, ended_in_lf, oversized, &mut entries);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct Meter {
        inner: Cursor<Vec<u8>>,
        count: u64,
    }
    impl Read for Meter {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.count += n as u64;
            Ok(n)
        }
    }
    impl Seek for Meter {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            self.inner.seek(pos)
        }
    }

    #[test]
    fn twenty_recent_lines_do_not_read_old_prefix() {
        let mut raw = vec![b'x'; 512 * 1024];
        raw.push(b'\n');
        for n in 1..=20 {
            raw.extend_from_slice(format!("{n}\n").as_bytes());
        }
        let mut meter = Meter {
            inner: Cursor::new(raw),
            count: 0,
        };
        assert_eq!(
            latest(&mut meter).unwrap(),
            (1..=20).rev().map(Value::from).collect::<Vec<_>>()
        );
        assert_eq!(meter.count, BLOCK as u64);
    }
}
