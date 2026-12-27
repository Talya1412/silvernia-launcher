#[cfg(target_os = "windows")]
pub fn decrypt_base64(enc_b64: &str) -> Option<String> {
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
    let bytes = b64_decode(enc_b64)?;
    let input = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    unsafe {
        CryptUnprotectData(&input, None, None, None, None, 0, &mut output).ok()?;
        if output.pbData.is_null() || output.cbData == 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let s = String::from_utf8_lossy(slice).to_string();
        windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(output.pbData as *mut _));
        Some(s)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn decrypt_base64(_enc_b64: &str) -> Option<String> {
    None
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits = 0;
    for c in s.chars() {
        let v = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '+' => 62,
            '/' => 63,
            '=' => break,
            _ => continue,
        };
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(target_os = "windows")]
pub fn encrypt_bytes(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    unsafe {
        CryptProtectData(&input, None, None, None, None, 0, &mut output).ok()?;
        if output.pbData.is_null() || output.cbData == 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
        let v = slice.to_vec();
        windows::Win32::Foundation::LocalFree(windows::Win32::Foundation::HLOCAL(output.pbData as *mut _));
        Some(v)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn encrypt_bytes(_data: &[u8]) -> Option<Vec<u8>> {
    None
}

fn b64_encode(data: &[u8]) -> String {
    const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[(n >> 18) as usize & 63] as char);
        out.push(TBL[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TBL[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TBL[n as usize & 63] as char } else { '=' });
    }
    out
}


pub fn encrypt_base64(data: &[u8]) -> Option<String> {
    encrypt_bytes(data).map(|v| b64_encode(&v))
}

pub fn available() -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    let probe = b"silvernia-dpapi-probe";
    let Some(enc) = encrypt_bytes(probe) else { return false };
    let b64 = b64_encode(&enc);
    matches!(decrypt_base64(&b64), Some(s) if s.as_bytes() == probe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b64_encode_decode_roundtrip_and_padding() {
        // rfc4648 test vectors for the padding branches
        assert_eq!(b64_encode(b""), "");
        assert_eq!(b64_encode(b"f"), "Zg==");
        assert_eq!(b64_encode(b"fo"), "Zm8=");
        assert_eq!(b64_encode(b"foo"), "Zm9v");
        assert_eq!(b64_encode(b"Hello"), "SGVsbG8=");
        // decoder handles padded input and skips non-alphabet bytes
        assert_eq!(b64_decode("SGVsbG8="), Some(b"Hello".to_vec()));
        assert_eq!(b64_decode("SGVs\nbG8="), Some(b"Hello".to_vec()));
        // roundtrip arbitrary bytes
        let raw: Vec<u8> = (0u8..=255).collect();
        assert_eq!(b64_decode(&b64_encode(&raw)), Some(raw));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_encrypt_decrypt_roundtrip_and_available() {
        // dpapi probe roundtrip works on windows
        assert!(available());
        let enc = encrypt_base64(b"secret-token-123").expect("encrypts");
        assert_ne!(enc, "secret-token-123");
        assert_eq!(decrypt_base64(&enc).as_deref(), Some("secret-token-123"));
        // a base64 blob that is not dpapi ciphertext fails decryption
        assert!(decrypt_base64(&b64_encode(b"not-dpapi")).is_none());
    }
}
