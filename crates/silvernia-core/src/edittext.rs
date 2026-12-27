//! Safe read-modify-write for user/game text files. A file that exists but
//! cannot be read or decoded is never silently replaced by an empty/default
//! document: IO errors and undecodable bytes are hard errors; encoding
//! (UTF-8 with/without BOM, UTF-16 LE/BE with BOM) round-trips.
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditEncoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

#[derive(Debug, Clone)]
pub struct EditText {
    pub encoding: EditEncoding,
    pub text: String,
    /// original trailing newline style + bytes were decoded losslessly;
    /// encode() reproduces the original encoding exactly.
    pub crlf: bool,
}

impl EditText {
    pub fn encode(&self, new_text: &str) -> Vec<u8> {
        match self.encoding {
            EditEncoding::Utf8 => new_text.as_bytes().to_vec(),
            EditEncoding::Utf8Bom => {
                let mut v = vec![0xEF, 0xBB, 0xBF];
                v.extend_from_slice(new_text.as_bytes());
                v
            }
            EditEncoding::Utf16Le => {
                let mut v = vec![0xFF, 0xFE];
                for u in new_text.encode_utf16() {
                    v.extend_from_slice(&u.to_le_bytes());
                }
                v
            }
            EditEncoding::Utf16Be => {
                let mut v = vec![0xFE, 0xFF];
                for u in new_text.encode_utf16() {
                    v.extend_from_slice(&u.to_be_bytes());
                }
                v
            }
        }
    }

    /// re-encode the unchanged content — must be byte-identical to the source
    pub fn roundtrip_bytes(&self) -> Vec<u8> {
        self.encode(&self.text)
    }
}

#[derive(Debug)]
pub enum EditReadError {
    Io(std::io::Error),
    /// bytes are neither valid UTF-8 nor BOM-tagged UTF-16 — refusing rather
    /// than destroying the file with a replacement write.
    Undecodable,
}

impl std::fmt::Display for EditReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditReadError::Io(e) => write!(f, "{}", e),
            EditReadError::Undecodable => write!(f, "file is not valid UTF-8/UTF-16 text"),
        }
    }
}

fn decode_utf16(units: Vec<u16>) -> Result<String, EditReadError> {
    String::from_utf16(&units).map_err(|_| EditReadError::Undecodable)
}

/// Read a text file for editing.
/// - missing → Ok(None)
/// - unreadable (locked, permissions, …) → Err(Io) — caller must abort the write
/// - valid UTF-8 (with or without BOM) or UTF-16 LE/BE **with BOM** → decoded,
///   same encoding on write-back
/// - anything else → Err(Undecodable)
pub fn read_text_for_edit(path: &Path) -> Result<Option<EditText>, EditReadError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(EditReadError::Io(e)),
    };
    // decode first, then detect the newline style on the *text* — scanning raw
    // bytes both misses UTF-16BE CRLF and false-positives on code units whose
    // bytes happen to contain 0x0D 0x0A.
    let (encoding, text) = if bytes.starts_with(&[0xFF, 0xFE]) {
        if bytes[2..].len() % 2 != 0 {
            return Err(EditReadError::Undecodable);
        }
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        (EditEncoding::Utf16Le, decode_utf16(units)?)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        if bytes[2..].len() % 2 != 0 {
            return Err(EditReadError::Undecodable);
        }
        let units: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        (EditEncoding::Utf16Be, decode_utf16(units)?)
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        let text = String::from_utf8(bytes[3..].to_vec()).map_err(|_| EditReadError::Undecodable)?;
        (EditEncoding::Utf8Bom, text)
    } else {
        let text = String::from_utf8(bytes).map_err(|_| EditReadError::Undecodable)?;
        (EditEncoding::Utf8, text)
    };
    let crlf = text.contains("\r\n");
    Ok(Some(EditText { encoding, text, crlf }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        crate::testutil::unique_dir(tag)
    }

    #[test]
    fn missing_is_none() {
        let d = tmpdir("et-missing");
        assert!(read_text_for_edit(&d.join("nope.ini")).unwrap().is_none());
    }

    #[test]
    fn utf8_plain_and_bom_roundtrip() {
        let d = tmpdir("et-utf8");
        let p = d.join("a.ini");
        std::fs::write(&p, "x=1\r\ny=2\r\n").unwrap();
        let et = read_text_for_edit(&p).unwrap().unwrap();
        assert_eq!(et.encoding, EditEncoding::Utf8);
        assert_eq!(et.roundtrip_bytes(), b"x=1\r\ny=2\r\n");
        let p2 = d.join("b.ini");
        std::fs::write(&p2, b"\xEF\xBB\xBFBOM=1\n").unwrap();
        let et2 = read_text_for_edit(&p2).unwrap().unwrap();
        assert_eq!(et2.encoding, EditEncoding::Utf8Bom);
        assert_eq!(et2.text, "BOM=1\n");
        assert_eq!(et2.roundtrip_bytes(), b"\xEF\xBB\xBFBOM=1\n");
    }

    #[test]
    fn utf16le_roundtrip() {
        let d = tmpdir("et-u16");
        let p = d.join("u.ini");
        let mut bytes = vec![0xFF, 0xFE];
        for u in "[Section]\r\nKey=值\r\n".encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&p, &bytes).unwrap();
        let et = read_text_for_edit(&p).unwrap().unwrap();
        assert_eq!(et.encoding, EditEncoding::Utf16Le);
        assert_eq!(et.text, "[Section]\r\nKey=值\r\n");
        assert_eq!(et.roundtrip_bytes(), bytes);
        // edit and re-encode stays utf16
        let out = et.encode("[Section]\r\nKey=2\r\n");
        assert_eq!(&out[..2], &[0xFF, 0xFE]);
    }

    #[test]
    fn invalid_bytes_refuse() {
        let d = tmpdir("et-bad");
        let p = d.join("bad.ini");
        std::fs::write(&p, [0xFF, 0x30, 0x80, 0x81, 0xFE, 0x11]).unwrap();
        // no BOM pair at start (FF 30 is not FF FE) and invalid utf8 → refuse
        match read_text_for_edit(&p) {
            Err(EditReadError::Undecodable) => {}
            other => panic!("expected undecodable, got {:?}", other.map(|o| o.map(|e| e.encoding))),
        }
    }

    #[test]
    fn io_error_propagates() {
        let d = tmpdir("et-io");
        // a directory in the file's place: read fails with a non-NotFound error
        let p = d.join("asdir.ini");
        std::fs::create_dir(&p).unwrap();
        match read_text_for_edit(&p) {
            Err(EditReadError::Io(_)) => {}
            other => panic!("expected io error, got {:?}", other.map(|o| o.map(|e| e.encoding))),
        }
    }

    #[test]
    fn utf16be_roundtrip_and_crlf_detection() {
        let d = tmpdir("et-u16be");
        let p = d.join("be.ini");
        let mut bytes = vec![0xFE, 0xFF];
        for u in "[S]\r\nK=\u{503C}\r\n".encode_utf16() {
            bytes.extend_from_slice(&u.to_be_bytes());
        }
        std::fs::write(&p, &bytes).unwrap();
        let et = read_text_for_edit(&p).unwrap().unwrap();
        assert_eq!(et.encoding, EditEncoding::Utf16Be);
        assert!(et.crlf, "UTF-16BE CRLF must be detected from decoded text");
        assert_eq!(et.text, "[S]\r\nK=\u{503C}\r\n");
        assert_eq!(et.roundtrip_bytes(), bytes);
        let out = et.encode("[S]\r\nK=2\r\n");
        assert_eq!(&out[..2], &[0xFE, 0xFF]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn utf16_rejects_odd_length_and_lone_surrogate() {
        let d = tmpdir("et-u16bad");
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("odd_le.ini", vec![0xFF, 0xFE, b'A']),
            ("odd_be.ini", vec![0xFE, 0xFF, 0x00]),
            ("surrogate.ini", vec![0xFF, 0xFE, 0x00, 0xD8]),
        ];
        for (name, raw) in cases {
            let p = d.join(name);
            std::fs::write(&p, &raw).unwrap();
            assert!(
                matches!(read_text_for_edit(&p), Err(EditReadError::Undecodable)),
                "{name} must be rejected as undecodable"
            );
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
