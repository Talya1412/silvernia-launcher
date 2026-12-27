//! silver:workshop-nexus-key — port of `_secEncWrite` applied to nexus-api-key.txt.
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;

fn key_path_blocked(fp: &Path) -> bool {
    if let Some(dir) = fp.parent() {
        if crate::mods::is_reparse_point(dir) {
            return true;
        }
    }
    std::fs::symlink_metadata(fp)
        .map(|m| m.file_type().is_symlink() || crate::mods::is_reparse_point(fp))
        .unwrap_or(false)
}

/// `_secEncWrite(fp, raw)`: trim; empty -> delete file, saved:false.
/// dpapi available -> "enc:"+base64; else plaintext, encrypted:false.
pub fn sec_enc_write(fp: &Path, raw: &str) -> Value {
    if key_path_blocked(fp) {
        return json!({"saved": false, "encrypted": false});
    }
    let val = raw.trim();
    if val.is_empty() {
        let _ = std::fs::remove_file(fp);
        return json!({"saved": false, "encrypted": false});
    }
    if let Some(dir) = fp.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Some(enc) = crate::dpapi::encrypt_bytes(val.as_bytes()) {
        let b64 = base64::engine::general_purpose::STANDARD.encode(&enc);
        if std::fs::write(fp, format!("enc:{}", b64)).is_ok() {
            return json!({"saved": true, "encrypted": true});
        }
    }
    if std::fs::write(fp, val).is_ok() {
        return json!({"saved": true, "encrypted": false});
    }
    json!({"saved": false, "encrypted": false})
}

/// silver:workshop-nexus-key handler: zod string max 256, trim.
pub fn workshop_nexus_key(ctx: &crate::readers::Ctx, args: &Value) -> Value {
    let raw = match args {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => return super::err_vi("invalid key"),
    };
    if raw.chars().count() > 256 {
        return super::err_vi("invalid key");
    }
    let fp = ctx.user_data.join("nexus-api-key.txt");
    sec_enc_write(&fp, raw.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_deletes_file() {
        let dir = std::env::temp_dir().join(format!("sln-keytest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fp = dir.join("nexus-api-key.txt");
        std::fs::write(&fp, b"x").unwrap();
        let res = sec_enc_write(&fp, "  ");
        assert_eq!(res["saved"], false);
        assert!(!fp.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_enc_or_plain() {
        let dir = std::env::temp_dir().join(format!("sln-keytest2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fp = dir.join("nexus-api-key.txt");
        let res = sec_enc_write(&fp, "secret-key");
        assert_eq!(res["saved"], true);
        let content = std::fs::read_to_string(&fp).unwrap();
        if crate::dpapi::available() {
            assert!(content.starts_with("enc:"), "{}", content);
            assert_eq!(res["encrypted"], true);
            // round trip: decrypt matches
            let dec = crate::dpapi::decrypt_base64(content.strip_prefix("enc:").unwrap());
            assert_eq!(dec.as_deref(), Some("secret-key"));
        } else {
            assert_eq!(content, "secret-key");
            assert_eq!(res["encrypted"], false);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
