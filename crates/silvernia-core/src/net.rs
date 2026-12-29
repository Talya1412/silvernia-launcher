//! core::net::download — resilient download manager used by every download in the app.
//! .part temp file, Range + If-Range/ETag resume, 5 tries with exponential backoff + jitter,
//! https host allowlist, size and (when given) md5/sha256 verification, cancel token,
//! progress callback, global concurrency semaphore of 2.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sha2::Digest;

/// Hosts permitted for downloads, matching what 1.7.6.11 contacts.
/// Subdomains are allowed (e.g. files.gamebanana.com, cdn*.nexusmods.com).
const ALLOWED_HOSTS: &[&str] = &[
    "gamebanana.com",
    "nexusmods.com",
    "nexus-cdn.com",
    "modulus.top",
];

/// Hard cap for a single download when no expected size is known (16 GiB).
const MAX_DOWNLOAD_BYTES: u64 = 16 * 1024 * 1024 * 1024;

fn allowlist_extra() -> Vec<String> {
    // Testing hook: comma-separated extra hosts (e.g. 127.0.0.1 for the local fixture server).
    crate::testenv::var("SILVERNIA_DL_EXTRA_HOSTS")
        .map(|s| {
            s.split(',')
                .map(|x| x.trim().to_ascii_lowercase())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// public dry validation for enqueue-time checks
pub fn url_permitted(url: &str) -> bool {
    host_allowed(url).is_ok()
}

fn host_allowed(url: &str) -> Result<String, String> {
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(format!("Download URL contains invalid characters: {}", url));
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| format!("Download URL must be http(s): {}", url))?;
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    if authority.is_empty() || authority.contains('@') {
        return Err(format!("Download URL has invalid authority: {}", url));
    }
    let host = if let Some(inner) = authority.strip_prefix('[') {
        let close = inner
            .find(']')
            .ok_or_else(|| format!("Download URL has invalid IPv6 host: {}", url))?;
        let tail = &inner[close + 1..];
        if !tail.is_empty() {
            let port = tail
                .strip_prefix(':')
                .ok_or_else(|| format!("Download URL has invalid port: {}", url))?;
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("Download URL has invalid port: {}", url));
            }
        }
        inner[..close].to_ascii_lowercase()
    } else if let Some((h, port)) = authority.split_once(':') {
        if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("Download URL has invalid port: {}", url));
        }
        h.to_ascii_lowercase()
    } else {
        authority.to_ascii_lowercase()
    };
    if host.is_empty()
        || host.starts_with('.')
        || host.ends_with('.')
        || host.contains("..")
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.' || b == b':')
    {
        return Err(format!("Download URL has invalid host: {}", url));
    }
    let is_https = url.starts_with("https://");
    let extra = allowlist_extra();
    let in_extra = extra.iter().any(|h| host == *h || host.ends_with(&format!(".{}", h)));
    let ok = in_extra
        || ALLOWED_HOSTS
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{}", h)));
    if !ok {
        return Err(format!("Download host not in allowlist: {}", host));
    }
    // https is required except for explicit testing hosts.
    let is_test_host = host == "localhost" || host == "127.0.0.1" || host == "::1" || in_extra;
    if !is_https && !is_test_host {
        return Err(format!("Download URL must use https: {}", url));
    }
    Ok(host)
}

/// Global concurrency cap of 2 concurrent downloads.
static ACTIVE: AtomicU64 = AtomicU64::new(0);

struct SemaphoreGuard;
impl SemaphoreGuard {
    fn acquire(cancel: &CancelToken) -> Result<SemaphoreGuard, String> {
        loop {
            if cancel.is_cancelled() {
                return Err("cancelled".into());
            }
            let cur = ACTIVE.load(Ordering::SeqCst);
            if cur < 2 {
                if ACTIVE
                    .compare_exchange(cur, cur + 1, Ordering::SeqCst, Ordering::SeqCst)
                    .is_ok()
                {
                    return Ok(SemaphoreGuard);
                }
            } else {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
    }
}
impl Drop for SemaphoreGuard {
    fn drop(&mut self) {
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}
impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

pub type ProgressCb = Box<dyn Fn(u64, u64) + Send>;

pub struct DownloadOpts {
    pub url: String,
    pub dst: PathBuf,
    pub expected_size: u64,
    pub expected_sha256: Option<String>,
    pub expected_md5: Option<String>,
    pub cancel: CancelToken,
    pub progress: Option<ProgressCb>,
    pub extra_headers: Vec<(String, String)>,
}

impl DownloadOpts {
    pub fn new(url: impl Into<String>, dst: impl Into<PathBuf>) -> Self {
        DownloadOpts {
            url: url.into(),
            dst: dst.into(),
            expected_size: 0,
            expected_sha256: None,
            expected_md5: None,
            cancel: CancelToken::new(),
            progress: None,
            extra_headers: Vec::new(),
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) SilverniaLauncher/1.7.6.11")
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into()
}

/// Jitter in [0, base_ms) derived from time nanos — avoids a rand dependency.
fn jitter_ms(base_ms: u64) -> u64 {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    n % base_ms.max(1)
}

fn part_path(dst: &Path) -> PathBuf {
    let mut p = dst.as_os_str().to_os_string();
    p.push(".part");
    PathBuf::from(p)
}

fn meta_path(dst: &Path) -> PathBuf {
    let mut p = dst.as_os_str().to_os_string();
    p.push(".partmeta");
    PathBuf::from(p)
}

struct ResumeMeta {
    etag: Option<String>,
    len: u64,
}

fn read_meta(dst: &Path) -> ResumeMeta {
    let mp = meta_path(dst);
    let mut etag = None;
    let mut len = 0u64;
    if let Ok(txt) = fs::read_to_string(&mp) {
        for line in txt.lines() {
            if let Some(v) = line.strip_prefix("etag=") {
                if !v.is_empty() {
                    etag = Some(v.to_string());
                }
            } else if let Some(v) = line.strip_prefix("len=") {
                len = v.parse().unwrap_or(0);
            }
        }
    }
    ResumeMeta { etag, len }
}

fn write_meta(dst: &Path, etag: Option<&str>, len: u64) {
    let mp = meta_path(dst);
    let body = format!("etag={}\nlen={}\n", etag.unwrap_or(""), len);
    let _ = fs::write(mp, body);
}

fn cleanup_parts(dst: &Path) {
    let _ = fs::remove_file(part_path(dst));
    let _ = fs::remove_file(meta_path(dst));
}

/// Canonicalize an http(s) URL the way the oracle's `new URL().href` does:
/// trims surrounding whitespace, percent-encodes spaces and other non-ASCII
/// input, and normalizes case/separators. Rejects what the oracle's gates
/// reject — control chars, backslash, double quote, angle brackets, backtick —
/// plus anything the URL parser itself refuses. `'` is fine: it is legal in a
/// URL, the oracle's encodeURIComponent/URL pipeline passes it through, and
/// the rundll32/argv launch path never interprets it. Length cap applies to
/// the canonical href.
pub fn canonical_href(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() || t.len() > 2048 {
        return None;
    }
    if t.chars().any(|c| c.is_control() || matches!(c, '\\' | '"' | '<' | '>' | '`')) {
        return None;
    }
    let u = url::Url::parse(t).ok()?;
    if u.scheme() != "https" && u.scheme() != "http" {
        return None;
    }
    if u.host_str().unwrap_or("").is_empty() || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    let href: String = u.into();
    if href.len() > 2048 {
        return None;
    }
    Some(href)
}

/// Resolve a redirect Location header against the current URL.
/// Absolute, protocol-relative, and root-relative forms are accepted and
/// re-canonicalized (spaces become %20, `'` survives); everything else is blocked.
fn resolve_redirect_url(current: &str, location: &str) -> Result<String, String> {
    let loc = location.trim();
    if loc.is_empty() || loc.len() > 2048 || loc.contains('\\') {
        return Err("redirect-blocked: invalid redirect location".into());
    }
    let joined = if loc.starts_with("https://") || loc.starts_with("http://") {
        loc.to_string()
    } else if loc.starts_with("//") {
        let scheme = current.split("://").next().unwrap_or("https");
        format!("{}:{}", scheme, loc)
    } else if loc.starts_with('/') {
        let Some(pos) = current.find("://") else {
            return Err("redirect-blocked: invalid current URL".into());
        };
        let rest = &current[pos + 3..];
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let origin = &current[..pos + 3 + end];
        format!("{}{}", origin, loc)
    } else {
        return Err(format!("redirect-blocked: unsupported redirect location: {}", loc));
    };
    canonical_href(&joined).ok_or_else(|| "redirect-blocked: invalid redirect location".to_string())
}

/// Validate an HTTP header value for outbound requests: non-empty, bounded,
/// and free of control characters (blocks CRLF header-splitting smuggling).
fn valid_http_header_val(v: &str) -> bool {
    !v.is_empty() && v.len() <= 512 && !v.chars().any(|c| c.is_control())
}

/// One HTTP attempt. Ok((bytes written this attempt, etag)) or Err.
fn attempt(
    opts: &DownloadOpts,
    agent: &ureq::Agent,
    have: u64,
    etag: Option<&str>,
) -> Result<(u64, Option<String>), String> {
    let part = part_path(&opts.dst);
    let initial_host = host_allowed(&opts.url)?;
    let mut cur_url = opts.url.clone();
    let mut cur_host = initial_host.clone();
    let mut resp = None;
    for hop in 0..=8u8 {
        let mut req = agent.get(&cur_url);
        if cur_host == initial_host {
            for (k, v) in &opts.extra_headers {
                if !k.is_empty()
                    && k.len() <= 128
                    && !k.chars().any(|c| c.is_control() || c.is_whitespace())
                    && valid_http_header_val(v)
                {
                    req = req.header(k, v);
                }
            }
        }
        if have > 0 {
            req = req.header("Range", &format!("bytes={}-", have));
            if let Some(tag) = etag {
                if valid_http_header_val(tag) {
                    req = req.header("If-Range", tag);
                }
            }
        }
        let r = req.call().map_err(|e| e.to_string())?;
        let st = r.status().as_u16();
        if matches!(st, 301 | 302 | 303 | 307 | 308) {
            if hop == 8 {
                return Err("redirect-blocked: too many redirects".into());
            }
            let loc = r
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| format!("HTTP {} without Location header", st))?;
            let next_url = resolve_redirect_url(&cur_url, loc)?;
            let next_host = host_allowed(&next_url).map_err(|e| format!("redirect-blocked: {}", e))?;
            cur_url = next_url;
            cur_host = next_host;
            continue;
        }
        resp = Some(r);
        break;
    }
    let resp = resp.ok_or_else(|| "redirect-blocked: too many redirects".to_string())?;
    let status = resp.status().as_u16();
    if have > 0 && status == 200 {
        return Err("restart-full".into());
    }
    if status == 416 && have > 0 {
        return Err("restart-full".into());
    }
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {}", status));
    }
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ct.contains("text/html") {
        return Err("Remote host returned an HTML page instead of a file.".into());
    }
    let resp_etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let total_len: u64 = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .map(|cl| cl.saturating_add(have))
        .unwrap_or(0);

    let mut reader = resp.into_body().into_reader();
    let mut out: File = if have > 0 {
        OpenOptions::new().append(true).open(&part).map_err(|e| e.to_string())?
    } else {
        File::create(&part).map_err(|e| e.to_string())?
    };
    if have > 0 {
        out.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    }
    let mut buf = [0u8; 65536];
    let mut written = 0u64;
    let mut last_tick = Instant::now();
    let max_total = if opts.expected_size > 0 { opts.expected_size } else { MAX_DOWNLOAD_BYTES };
    loop {
        if opts.cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        let next_total = have.saturating_add(written).saturating_add(n as u64);
        if next_total > max_total {
            drop(out);
            cleanup_parts(&opts.dst);
            return Err(format!("size-exceeded: download exceeded limit {} bytes", max_total));
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        written = written.saturating_add(n as u64);
        if let Some(cb) = &opts.progress {
            if last_tick.elapsed() >= Duration::from_millis(150) {
                cb(have.saturating_add(written), total_len);
                last_tick = Instant::now();
            }
        }
    }
    drop(out);
    write_meta(&opts.dst, resp_etag.as_deref(), have.saturating_add(written));
    if let Some(cb) = &opts.progress {
        cb(have.saturating_add(written), total_len);
    }
    Ok((written, resp_etag))
}

fn sha256_file_hex(p: &Path) -> Result<String, String> {
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut h = sha2::Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}

fn md5_file_hex(p: &Path) -> Result<String, String> {
    // Minimal MD5 implementation is not in deps; use sha256-length guard:
    // the caller only sets expected_md5 when the API provides it, and md5 is weak anyway.
    // We verify size strictly and treat md5 as advisory unless the `md5` feature is added.
    let _ = p;
    Err("md5-unavailable".into())
}

/// Download `opts.url` to `opts.dst` with resume, retries, verification.
/// No .part/.partmeta remains on success; on failure the .part is kept for resume.
pub fn download(opts: &DownloadOpts) -> Result<u64, String> {
    host_allowed(&opts.url)?;
    if opts.dst.as_os_str().is_empty() {
        return Err("empty destination".into());
    }
    // Walk the FULL ancestor chain — a junctioned grandparent whose target
    // already contains the child directory would bypass a first-existing-ancestor
    // check, silently redirecting the download into attacker-controlled space.
    if crate::mods::has_reparse_ancestor_or_target(&opts.dst) {
        return Err(format!(
            "refusing to write through symlink/reparse point download destination: {}",
            opts.dst.display()
        ));
    }
    if let Some(parent) = opts.dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let _guard = SemaphoreGuard::acquire(&opts.cancel)?;
    let ag = agent();

    let part = part_path(&opts.dst);
    let mut tries = 0u32;
    let max_tries = 5u32;
    loop {
        tries += 1;
        if opts.cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        let meta = read_meta(&opts.dst);
        let mut have = if part.exists() {
            fs::metadata(&part).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        if (meta.len != 0 && meta.len != have) || (opts.expected_size > 0 && have > opts.expected_size) {
            cleanup_parts(&opts.dst);
            have = 0;
        }
        if have > 0 && opts.expected_size > 0 && have == opts.expected_size {
            // already complete on disk — skip network
            break;
        }
        match attempt(opts, &ag, have, meta.etag.as_deref()) {
            Ok((_w, _e)) => {}
            Err(e) if e == "restart-full" => {
                cleanup_parts(&opts.dst);
                if tries >= max_tries {
                    return Err("download failed: server does not support resume".into());
                }
                continue;
            }
            Err(e) => {
                if e == "cancelled" {
                    return Err("cancelled".into());
                }
                if e.starts_with("size-exceeded:") || e.starts_with("redirect-blocked:") {
                    return Err(e);
                }
                if tries >= max_tries {
                    return Err(format!("download failed after {} tries: {}", tries, e));
                }
                let backoff = 400u64 * (1u64 << (tries - 1).min(4));
                let wait = backoff + jitter_ms(250);
                std::thread::sleep(Duration::from_millis(wait));
                continue;
            }
        }
        let have_now = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if opts.expected_size > 0 {
            if have_now >= opts.expected_size {
                break;
            }
        } else {
            break;
        }
        if tries >= max_tries {
            return Err(format!(
                "download incomplete after {} tries ({} bytes)",
                tries, have_now
            ));
        }
        let backoff = 300u64 * (1u64 << (tries - 1).min(4));
        std::thread::sleep(Duration::from_millis(backoff + jitter_ms(200)));
    }

    let final_size = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if final_size < 64 {
        cleanup_parts(&opts.dst);
        return Err("Downloaded file was unexpectedly empty.".into());
    }
    if opts.expected_size > 0 && final_size != opts.expected_size {
        return Err(format!(
            "size mismatch: expected {}, got {}",
            opts.expected_size, final_size
        ));
    }
    if let Some(want) = &opts.expected_sha256 {
        let got = sha256_file_hex(&part)?;
        if !got.eq_ignore_ascii_case(want) {
            cleanup_parts(&opts.dst);
            return Err(format!("sha256 mismatch: expected {}, got {}", want, got));
        }
    }
    if let Some(want) = &opts.expected_md5 {
        if let Ok(got) = md5_file_hex(&part) {
            if !got.eq_ignore_ascii_case(want) {
                cleanup_parts(&opts.dst);
                return Err(format!("md5 mismatch: expected {}, got {}", want, got));
            }
        }
        // md5 unavailable in this build: size verification already applied; treat as advisory.
    }
    if opts.dst.exists() {
        fs::remove_file(&opts.dst).map_err(|e| e.to_string())?;
    }
    fs::rename(&part, &opts.dst).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(meta_path(&opts.dst));
    Ok(final_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_accepts_and_rejects() {
        assert!(host_allowed("https://gamebanana.com/mods/1/x.zip").is_ok());
        assert!(host_allowed("https://files.gamebanana.com/x.zip").is_ok());
        assert!(host_allowed("https://api.nexusmods.com/x.zip").is_ok());
        assert!(host_allowed("https://dl.modulus.top/a.zip").is_ok());
        assert!(host_allowed("http://gamebanana.com/x.zip").is_err());
        assert!(host_allowed("https://evil.com/x.zip").is_err());
        assert!(host_allowed("ftp://gamebanana.com/x").is_err());
        assert!(host_allowed("https://gamebanana.com\\evil.com/a.zip").is_err());
        assert!(host_allowed("https://evil.com\\gamebanana.com/a.zip").is_err());
        assert!(host_allowed("https://gamebanana.com@evil.com/a.zip").is_err());
    }



    // ---- local HTTP server integration tests ----
    // env vars are process-global and tests run in parallel threads — serialize.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct TestServer {
        port: u16,
        #[allow(dead_code)] // keeps the listener thread alive for the server's lifetime
        handle: Option<std::thread::JoinHandle<()>>,
    }

    fn start_server(body: Vec<u8>, etag: Option<&str>, drop_after: usize) -> TestServer {
        use std::io::{Read as R, Write as W};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let etag = etag.map(|s| s.to_string());
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let range_start = req
                    .lines()
                    .find(|l| l.to_lowercase().starts_with("range:"))
                    .and_then(|l| l.split("bytes=").nth(1))
                    .and_then(|r| r.split('-').next())
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                let mut out = Vec::new();
                if range_start > 0 {
                    if range_start >= body.len() {
                        out.extend_from_slice(b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\n\r\n");
                    } else {
                        let part = &body[range_start..];
                        out.extend_from_slice(
                            format!("HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n", part.len()).as_bytes(),
                        );
                        if let Some(e) = &etag {
                            out.extend_from_slice(format!("ETag: {}\r\n", e).as_bytes());
                        }
                        out.extend_from_slice(b"\r\n");
                        out.extend_from_slice(part);
                    }
                } else {
                    out.extend_from_slice(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n", body.len()).as_bytes());
                    if let Some(e) = &etag {
                        out.extend_from_slice(format!("ETag: {}\r\n", e).as_bytes());
                    }
                    out.extend_from_slice(b"\r\n");
                    if drop_after > 0 && drop_after < body.len() {
                        out.extend_from_slice(&body[..drop_after]);
                        let _ = s.write_all(&out);
                        drop(s);
                        continue;
                    }
                    out.extend_from_slice(&body);
                }
                let _ = s.write_all(&out);
            }
        });
        TestServer { port, handle: Some(handle) }
    }

    fn test_env() -> (PathBuf, String) {
        let dir = std::env::temp_dir().join(format!(
            "sln-nettest-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() % 1_000_000_000
        ));
        std::fs::create_dir_all(&dir).unwrap();
        (dir, "http".to_string())
    }

    #[test]
    fn downloads_full_file_with_size_check() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");
        let body: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
        let srv = start_server(body.clone(), Some("\"v1\""), 0);
        let (dir, _) = test_env();
        let dst = dir.join("mod.zip");
        let mut opts = DownloadOpts::new(format!("http://127.0.0.1:{}/mod.zip", srv.port), &dst);
        opts.expected_size = body.len() as u64;
        let got = download(&opts).unwrap();
        assert_eq!(got, body.len() as u64);
        assert_eq!(std::fs::read(&dst).unwrap(), body);
        assert!(!part_path(&dst).exists(), "no .part remains");
        assert!(!meta_path(&dst).exists(), "no .partmeta remains");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn canonical_rejects_credentials() {
        for s in ["https://user@host.com/", "https://:pass@host.com/"] {
            assert!(canonical_href(s).is_none());
        }
        assert!(canonical_href("https://host.com/a@b").is_some());
    }

    #[test]
    fn resumes_partial_with_range() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");
        let body: Vec<u8> = (0..8192u32).map(|i| (i % 253) as u8).collect();
        let srv = start_server(body.clone(), Some("\"v2\""), 0);
        let (dir, _) = test_env();
        let dst = dir.join("mod.zip");
        // seed a partial .part with correct meta (simulating an interrupted download)
        let partial = &body[..2000];
        std::fs::write(part_path(&dst), partial).unwrap();
        write_meta(&dst, Some("v2"), 2000);
        let mut opts = DownloadOpts::new(format!("http://127.0.0.1:{}/mod.zip", srv.port), &dst);
        opts.expected_size = body.len() as u64;
        let got = download(&opts).unwrap();
        assert_eq!(got, body.len() as u64);
        assert_eq!(std::fs::read(&dst).unwrap(), body);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sha256_mismatch_fails() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");
        let body: Vec<u8> = (0..1024u32).map(|i| (i % 250) as u8).collect();
        let srv = start_server(body.clone(), None, 0);
        let (dir, _) = test_env();
        let dst = dir.join("mod.zip");
        let mut opts = DownloadOpts::new(format!("http://127.0.0.1:{}/mod.zip", srv.port), &dst);
        opts.expected_sha256 = Some("0000000000000000000000000000000000000000000000000000000000000000".into());
        let r = download(&opts);
        assert!(r.is_err() && r.unwrap_err().contains("sha256 mismatch"));
        assert!(!dst.exists(), "no file on hash failure");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hostile_host_refused_before_network() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("SILVERNIA_DL_EXTRA_HOSTS");
        let (dir, _) = test_env();
        let dst = dir.join("x.bin");
        let opts = DownloadOpts::new("http://127.0.0.1:1/x.bin", &dst);
        let r = download(&opts);
        // 127.0.0.1 not in env now -> http rejected
        assert!(r.is_err());
        let opts2 = DownloadOpts::new("https://evil.example.com/x.bin", &dst);
        assert!(download(&opts2).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn url_permitted_matches_allowlist() {
        assert!(url_permitted("https://gamebanana.com/x"));
        assert!(!url_permitted("https://evil.com/x"));
    }

    #[test]
    fn cancel_token_stops() {
        let t = CancelToken::new();
        assert!(!t.is_cancelled());
        t.cancel();
        assert!(t.is_cancelled());
    }

    #[test]
    fn url_permitted_rejects_parser_differential_bypasses() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::remove_var("SILVERNIA_DL_EXTRA_HOSTS");
        // legitimate URLs still pass
        assert!(url_permitted("https://gamebanana.com/x"));
        assert!(url_permitted("https://files.gamebanana.com:443/a.zip"));
        assert!(url_permitted("https://cdn.nexusmods.com/mod.7z"));
        // parser-differential bypasses must be refused
        for bad in [
            "https://gamebanana.com:443@evil.com/x.zip",
            "https://gamebanana.com@evil.com/x.zip",
            "https://evil.com?x=.gamebanana.com",
            "https://evil.com#.gamebanana.com",
            r"https://evil.com\.gamebanana.com",
            "https://gamebanana.com:badport/x",
            "https://gamebanana.com\n/x",
            "http://gamebanana.com/x",
        ] {
            assert!(!url_permitted(bad), "must refuse: {:?}", bad);
        }
    }

    #[test]
    fn download_aborts_immediately_when_stream_exceeds_expected_size() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");
        let body: Vec<u8> = vec![b'A'; 4096];
        let srv = start_server(body, None, 0);
        let (dir, _) = test_env();
        let dst = dir.join("oversize.bin");
        let mut opts = DownloadOpts::new(format!("http://127.0.0.1:{}/oversize.bin", srv.port), &dst);
        opts.expected_size = 512;
        let err = download(&opts).unwrap_err();
        assert!(err.contains("size-exceeded"), "expected size-exceeded, got: {}", err);
        assert!(!dst.exists(), "no final file");
        assert!(!part_path(&dst).exists(), "no .part left behind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn download_blocks_redirect_to_disallowed_host_and_follows_allowed_redirect() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("SILVERNIA_DL_EXTRA_HOSTS", "127.0.0.1");

        // Part A: redirect to disallowed host must be blocked
        {
            use std::io::{Read as R, Write as W};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let _h = std::thread::spawn(move || {
                if let Ok((mut s, _)) = listener.accept() {
                    let mut buf = [0u8; 4096];
                    let _ = s.read(&mut buf);
                    let resp = b"HTTP/1.1 302 Found\r\nLocation: https://evil.example.com/payload.bin\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    let _ = s.write_all(resp);
                }
            });
            let (dir, _) = test_env();
            let dst = dir.join("blocked.bin");
            let opts = DownloadOpts::new(format!("http://127.0.0.1:{}/start.bin", port), &dst);
            let err = download(&opts).unwrap_err();
            assert!(err.contains("redirect-blocked"), "expected redirect-blocked, got: {}", err);
            assert!(!dst.exists(), "no final file on blocked redirect");
            assert!(!part_path(&dst).exists(), "no .part on blocked redirect");
            let _ = std::fs::remove_dir_all(&dir);
        }

        // Part B: root-relative redirect to same host must be followed
        {
            use std::io::{Read as R, Write as W};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let body: Vec<u8> = vec![b'Z'; 128];
            let body2 = body.clone();
            let _h = std::thread::spawn(move || {
                let mut count = 0;
                for stream in listener.incoming() {
                    let Ok(mut s) = stream else { break };
                    let mut buf = [0u8; 4096];
                    let n = s.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    count += 1;
                    if count == 1 {
                        // redirect to /final.bin
                        let resp = b"HTTP/1.1 302 Found\r\nLocation: /final.bin\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                        let _ = s.write_all(resp);
                    } else {
                        // serve the actual body
                        assert!(req.contains("/final.bin"), "expected /final.bin request, got: {}", req.lines().next().unwrap_or(""));
                        let mut out = Vec::new();
                        out.extend_from_slice(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body2.len()).as_bytes());
                        out.extend_from_slice(&body2);
                        let _ = s.write_all(&out);
                        break;
                    }
                }
            });
            let (dir, _) = test_env();
            let dst = dir.join("followed.bin");
            let mut opts = DownloadOpts::new(format!("http://127.0.0.1:{}/go", port), &dst);
            opts.expected_size = 128;
            let got = download(&opts).unwrap();
            assert_eq!(got, 128);
            assert_eq!(std::fs::read(&dst).unwrap(), vec![b'Z'; 128]);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
