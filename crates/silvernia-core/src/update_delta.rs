//! Optional compact launcher deltas (`SilverniaLauncher-{from}-to-{to}.sldelta`).
//!
//! Binary format: magic `SLDLTA1\0`, u32 little-endian JSON header length,
//! the UTF-8 JSON header, then instructions. Instruction `0` is a literal
//! (u32 LE length + bytes); instruction `1` copies a base range (u64 LE
//! offset + u64 LE length). The stream ends exactly at EOF.

use serde_json::Value;
use sha2::Digest;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: &[u8; 8] = b"SLDLTA1\0";
const MAX_HEADER: usize = 16 * 1024;
const MAX_DELTA_SIZE: u64 = 256 * 1024 * 1024;
const MAX_TARGET_SIZE: u64 = 500 * 1024 * 1024;

pub fn asset_name(from_version: &str, to_version: &str) -> String {
    format!("SilverniaLauncher-{from_version}-to-{to_version}.sldelta")
}

fn valid_sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

struct DeltaHeader {
    from_version: String,
    to_version: String,
    base_size: u64,
    base_sha256: String,
    target_size: u64,
    target_sha256: String,
}

fn header_str<'a>(h: &'a Value, key: &str) -> Result<&'a str, String> {
    h.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Invalid delta header.".to_string())
}

fn header_u64(h: &Value, key: &str) -> Result<u64, String> {
    h.get(key)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| "Invalid delta header.".to_string())
}

fn parse_header(data: &[u8]) -> Result<(DeltaHeader, usize), String> {
    if data.len() < 12 || &data[..8] != MAGIC {
        return Err("Invalid delta header.".into());
    }
    let hlen = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    if hlen == 0 || hlen > MAX_HEADER || data.len() < 12 + hlen {
        return Err("Invalid delta header.".into());
    }
    let h: Value = serde_json::from_slice(&data[12..12 + hlen])
        .map_err(|_| "Invalid delta header.".to_string())?;
    if h.get("format").and_then(|v| v.as_str()) != Some("silvernia-launcher-delta")
        || h.get("version").and_then(|v| v.as_u64()) != Some(1)
    {
        return Err("Unsupported delta format.".into());
    }
    let base_sha256 = header_str(&h, "baseSha256")?.to_lowercase();
    let target_sha256 = header_str(&h, "targetSha256")?.to_lowercase();
    let base_size = header_u64(&h, "baseSize")?;
    let target_size = header_u64(&h, "targetSize")?;
    if !valid_sha(&base_sha256)
        || !valid_sha(&target_sha256)
        || base_size == 0
        || base_size > MAX_TARGET_SIZE
        || target_size == 0
        || target_size > MAX_TARGET_SIZE
    {
        return Err("Invalid delta sizes or hashes.".into());
    }
    Ok((
        DeltaHeader {
            from_version: header_str(&h, "fromVersion")?.to_string(),
            to_version: header_str(&h, "toVersion")?.to_string(),
            base_size,
            base_sha256,
            target_size,
            target_sha256,
        },
        12 + hlen,
    ))
}

fn take<'a>(data: &'a [u8], pos: &mut usize, n: usize) -> Result<&'a [u8], String> {
    let end = pos
        .checked_add(n)
        .ok_or_else(|| "Truncated delta instructions.".to_string())?;
    if end > data.len() {
        return Err("Truncated delta instructions.".into());
    }
    let out = &data[*pos..end];
    *pos = end;
    Ok(out)
}

fn room_left(written: u64, target_size: u64) -> u64 {
    target_size.saturating_sub(written)
}

fn write_output(
    chunk: &[u8],
    out: &mut impl Write,
    hasher: &mut sha2::Sha256,
    first: &mut Vec<u8>,
) -> Result<(), String> {
    if first.len() < 2 {
        let n = (2 - first.len()).min(chunk.len());
        first.extend_from_slice(&chunk[..n]);
    }
    hasher.update(chunk);
    out.write_all(chunk).map_err(|e| e.to_string())
}

/// Apply a validated-format delta stream. The target size, target SHA-256,
/// instruction bounds, stream termination, and MZ signature are all enforced.
pub fn apply_delta_streams(
    base: &mut (impl Read + Seek),
    delta: &[u8],
    out: &mut impl Write,
) -> Result<(u64, String), String> {
    let (h, mut pos) = parse_header(delta)?;
    let mut written = 0u64;
    let mut hasher = sha2::Sha256::new();
    let mut first = Vec::with_capacity(2);
    while pos < delta.len() {
        let op = *take(delta, &mut pos, 1)?.first().unwrap();
        match op {
            0 => {
                let raw = take(delta, &mut pos, 4)?;
                let len = u32::from_le_bytes(raw.try_into().unwrap()) as u64;
                if len == 0 || len > 1024 * 1024 || len > room_left(written, h.target_size) {
                    return Err("Invalid delta literal range.".into());
                }
                let bytes = take(delta, &mut pos, len as usize)?;
                write_output(bytes, out, &mut hasher, &mut first)?;
                written += len;
            }
            1 => {
                let raw = take(delta, &mut pos, 16)?;
                let offset = u64::from_le_bytes(raw[..8].try_into().unwrap());
                let len = u64::from_le_bytes(raw[8..].try_into().unwrap());
                let end = offset
                    .checked_add(len)
                    .ok_or_else(|| "Invalid delta copy range.".to_string())?;
                if len == 0 || end > h.base_size || len > room_left(written, h.target_size) {
                    return Err("Invalid delta copy range.".into());
                }
                base.seek(SeekFrom::Start(offset))
                    .map_err(|e| e.to_string())?;
                let mut left = len;
                let mut buf = [0u8; 65536];
                while left > 0 {
                    let n = (left as usize).min(buf.len());
                    base.read_exact(&mut buf[..n]).map_err(|e| e.to_string())?;
                    write_output(&buf[..n], out, &mut hasher, &mut first)?;
                    written += n as u64;
                    left -= n as u64;
                }
            }
            _ => return Err("Unknown delta instruction.".into()),
        }
    }
    if written != h.target_size {
        return Err("Delta did not produce the exact target size.".into());
    }
    if first.as_slice() != b"MZ" {
        return Err("Delta output is not a valid Windows executable (MZ).".into());
    }
    let sha = hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>();
    if sha != h.target_sha256 {
        return Err("Delta output failed SHA-256 verification.".into());
    }
    Ok((written, sha))
}

struct DeltaMeta {
    url: String,
    size: u64,
    sha256: String,
    from_version: String,
    to_version: String,
}

fn meta_from_info(info: &Value) -> Result<Option<DeltaMeta>, String> {
    let keys = ["deltaUrl", "deltaName", "deltaSha256", "deltaFromVersion"];
    let empty_delta = keys.iter().all(|k| {
        info.get(*k)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .is_empty()
    }) && info.get("deltaSize").and_then(|v| v.as_u64()).unwrap_or(0) == 0;
    if empty_delta {
        return Ok(None);
    }
    let text = |k: &str| info.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let url = text("deltaUrl").to_string();
    let name = text("deltaName").to_string();
    let sha256 = text("deltaSha256").to_lowercase();
    let from_version = text("deltaFromVersion").to_string();
    let to_version = text("latestVersion").to_string();
    let size = info.get("deltaSize").and_then(|v| v.as_u64()).unwrap_or(0);
    if from_version != crate::status::APP_VERSION {
        return Err("Delta update identity is stale. Check again.".into());
    }
    if url.is_empty()
        || size == 0
        || size > MAX_DELTA_SIZE
        || !valid_sha(&sha256)
        || to_version.is_empty()
        || !name.eq_ignore_ascii_case(&asset_name(&from_version, &to_version))
    {
        return Ok(None);
    }
    Ok(Some(DeltaMeta {
        url,
        size,
        sha256,
        from_version,
        to_version,
    }))
}

fn sha256_reader(r: &mut impl Read) -> Result<String, String> {
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect())
}

fn download_delta(
    meta: &DeltaMeta,
    allow_loopback: bool,
    on_progress: &mut dyn FnMut(Value),
) -> Result<Option<Vec<u8>>, String> {
    let url = super::assert_https_host_with(&meta.url, allow_loopback)
        .map_err(|_| "Blocked untrusted delta update origin.".to_string())?;
    let mut resp = match super::get_with_validated_redirects(&url, 300_000, None, allow_loopback) {
        Ok(r) => r,
        Err(_) => return Ok(None),
    };
    if resp.status().as_u16() != 200 {
        return Ok(None);
    }
    if resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok())
        .is_some_and(|n| n != meta.size)
    {
        return Ok(None);
    }
    let mut data = Vec::with_capacity(meta.size.min(1024 * 1024) as usize);
    let mut buf = [0u8; 65536];
    let mut hasher = sha2::Sha256::new();
    let mut reader = resp.body_mut().as_reader();
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        if data.len() as u64 + n as u64 > meta.size {
            return Ok(None);
        }
        data.extend_from_slice(&buf[..n]);
        hasher.update(&buf[..n]);
        let pct = (((data.len() as f64 / meta.size as f64) * 90.0).round() as u64).min(90);
        on_progress(
            serde_json::json!({"pct": pct, "bytes": data.len(), "total": meta.size, "delta": true}),
        );
    }
    if data.len() as u64 != meta.size {
        return Ok(None);
    }
    let sha = hasher
        .finalize()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect::<String>();
    if sha != meta.sha256 {
        return Ok(None);
    }
    Ok(Some(data))
}

fn open_base() -> Result<Option<(std::path::PathBuf, std::fs::File, u64)>, String> {
    let Some(raw) = std::env::var_os("SILVERNIA_SFX_PATH") else {
        return Ok(None);
    };
    if raw.is_empty() {
        return Ok(None);
    }
    let path = std::path::PathBuf::from(raw);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Ok(None);
    }
    if crate::mods::has_reparse_ancestor_or_target(&path) {
        return Err("Refusing unsafe launcher delta base path.".into());
    }
    let Ok(md) = std::fs::symlink_metadata(&path) else {
        return Ok(None);
    };
    if md.file_type().is_symlink() || !md.is_file() {
        return Ok(None);
    }
    match std::fs::File::open(&path) {
        Ok(f) => Ok(Some((path, f, md.len()))),
        Err(_) => Ok(None),
    }
}

fn unique_part(target: &Path, tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut s = target.as_os_str().to_os_string();
    s.push(format!(".{tag}-{}-{}", std::process::id(), nanos));
    std::path::PathBuf::from(s)
}

/// Try the optional compact update. `Ok(None)` means absent/incompatible and
/// the caller must use the full installer; unsafe identity or path states are
/// hard errors and never fall through.
pub fn try_download_and_apply(
    info: &Value,
    stage: &Path,
    target: &Path,
    expected_target_sha: &str,
    min_bytes: u64,
    allow_loopback: bool,
    on_progress: &mut dyn FnMut(Value),
) -> Result<Option<Value>, String> {
    let Some(meta) = meta_from_info(info)? else {
        return Ok(None);
    };
    if crate::mods::has_reparse_ancestor_or_target(stage)
        || crate::mods::has_reparse_ancestor_or_target(target)
    {
        return Err("Refusing to use symlink or junction update stage directory.".into());
    }
    let Some(delta) = download_delta(&meta, allow_loopback, on_progress)? else {
        return Ok(None);
    };
    let Ok((header, _)) = parse_header(&delta) else {
        return Ok(None);
    };
    if header.from_version != meta.from_version
        || header.to_version != meta.to_version
        || header.target_sha256 != expected_target_sha.to_lowercase()
        || header.target_size < min_bytes
    {
        return Ok(None);
    }
    if info
        .get("assetSize")
        .and_then(|v| v.as_u64())
        .is_some_and(|n| n > 0 && n != header.target_size)
    {
        return Ok(None);
    }
    let Some((base_path, mut base, base_len)) = open_base()? else {
        return Ok(None);
    };
    if base_len != header.base_size {
        return Ok(None);
    }
    let base_sha = sha256_reader(&mut base)?;
    if base_sha != header.base_sha256 {
        return Ok(None);
    }
    base.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if crate::mods::has_reparse_ancestor_or_target(&base_path) {
        return Err("Refusing unsafe launcher delta base path.".into());
    }
    if super::is_symlink_or_reparse(target) || target.exists() {
        return Err("Staged update file already exists; refusing to overwrite.".into());
    }
    let part = unique_part(target, "delta-part");
    if super::is_symlink_or_reparse(&part) {
        return Err("Refusing to write update binary through symlink.".into());
    }
    let mut out = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)
    {
        Ok(f) => f,
        Err(e) => return Err(e.to_string()),
    };
    let applied = apply_delta_streams(&mut base, &delta, &mut out).and_then(|v| {
        out.flush().map_err(|e| e.to_string())?;
        Ok(v)
    });
    drop(out);
    let Ok((_size, sha)) = applied else {
        let _ = std::fs::remove_file(&part);
        return Ok(None);
    };
    if sha != expected_target_sha.to_lowercase() {
        let _ = std::fs::remove_file(&part);
        return Ok(None);
    }
    if super::is_symlink_or_reparse(target)
        || super::is_symlink_or_reparse(&part)
        || target.exists()
    {
        let _ = std::fs::remove_file(&part);
        return Err("Staged update file already exists; refusing to overwrite.".into());
    }
    if let Err(e) = std::fs::hard_link(&part, target) {
        let _ = std::fs::remove_file(&part);
        return Err(format!(
            "Could not stage delta update without overwriting: {}",
            e
        ));
    }
    let _ = std::fs::remove_file(&part);
    on_progress(
        serde_json::json!({"pct": 100, "bytes": header.target_size, "total": header.target_size, "version": meta.to_version, "delta": true}),
    );
    Ok(Some(serde_json::json!({
        "ready": true,
        "path": target.to_string_lossy(),
        "version": meta.to_version,
        "sha256": sha,
        "verified": true,
        "delta": true,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(data: &[u8]) -> String {
        sha2::Sha256::digest(data)
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect()
    }

    fn synthetic_delta(base: &[u8], target: &[u8], ops: &[u8]) -> Vec<u8> {
        let header = serde_json::json!({
            "format": "silvernia-launcher-delta",
            "version": 1,
            "fromVersion": "1.0.0",
            "toVersion": "2.0.0",
            "baseSize": base.len(),
            "baseSha256": hex(base),
            "targetSize": target.len(),
            "targetSha256": hex(target),
        });
        let hb = serde_json::to_vec(&header).unwrap();
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(hb.len() as u32).to_le_bytes());
        out.extend_from_slice(&hb);
        out.extend_from_slice(ops);
        out
    }

    #[test]
    fn synthetic_copy_literal_roundtrip() {
        let mut base = b"MZ".to_vec();
        base.extend((0..198u32).map(|i| (i % 251) as u8));
        let insert = b"PATCHED!";
        let mut target = base[..100].to_vec();
        target.extend_from_slice(insert);
        target.extend_from_slice(&base[100..]);

        let mut ops = Vec::new();
        ops.push(1);
        ops.extend_from_slice(&0u64.to_le_bytes());
        ops.extend_from_slice(&100u64.to_le_bytes());
        ops.push(0);
        ops.extend_from_slice(&(insert.len() as u32).to_le_bytes());
        ops.extend_from_slice(insert);
        ops.push(1);
        ops.extend_from_slice(&100u64.to_le_bytes());
        ops.extend_from_slice(&(base.len() as u64 - 100).to_le_bytes());
        let delta = synthetic_delta(&base, &target, &ops);

        let mut cur = std::io::Cursor::new(&base);
        let mut out = Vec::new();
        let (size, sha) = apply_delta_streams(&mut cur, &delta, &mut out).unwrap();
        assert_eq!(size as usize, target.len());
        assert_eq!(sha, hex(&target));
        assert_eq!(out, target);
    }

    #[test]
    fn tampered_literal_or_out_of_range_copy_fails_closed() {
        let mut base = b"MZ".to_vec();
        base.extend([7u8; 128]);
        let mut target = base.clone();
        target[20] = 9;
        let mut ops = Vec::new();
        ops.push(0);
        ops.extend_from_slice(&(target.len() as u32).to_le_bytes());
        ops.extend_from_slice(&target);
        let delta = synthetic_delta(&base, &target, &ops);
        let mut tampered = delta.clone();
        let last_literal = tampered.len() - 20;
        tampered[last_literal] ^= 1;
        let mut cur = std::io::Cursor::new(&base);
        let mut out = Vec::new();
        assert!(apply_delta_streams(&mut cur, &tampered, &mut out).is_err());

        let mut bad_ops = vec![1];
        bad_ops.extend_from_slice(&(base.len() as u64 - 1).to_le_bytes());
        bad_ops.extend_from_slice(&(target.len() as u64).to_le_bytes());
        let bad = synthetic_delta(&base, &target, &bad_ops);
        let mut cur = std::io::Cursor::new(&base);
        let mut out = Vec::new();
        assert!(apply_delta_streams(&mut cur, &bad, &mut out).is_err());
    }
}
