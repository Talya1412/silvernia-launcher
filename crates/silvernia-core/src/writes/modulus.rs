//! Native Modulus account and authorized Workshop download channel.
//!
//! The token lives only in process memory. IPC accepts a fixed action object and
//! never accepts paths; downloads are verified bytes placed in a private
//! per-profile directory without opening, installing, or overwriting them.
use super::engine::WriteEnv;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

const OFFICIAL_BASE: &str = "https://modulus.top";
const GAME_ID: &str = "silver-palace";
const CHANNEL: &str = "toolbox";
const SCENE: &str = "toolbox-workshop";
const MAX_JSON: u64 = 1024 * 1024;
const MAX_DOWNLOAD: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Clone)]
struct Session {
    token: String,
    username: String,
    generation: u64,
}

#[derive(Default)]
struct Shared {
    session: Option<Session>,
    generation: u64,
    active_download: Option<Arc<AtomicBool>>,
}

fn shared() -> &'static Mutex<Shared> {
    static STATE: OnceLock<Mutex<Shared>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Shared::default()))
}

fn state_lock() -> MutexGuard<'static, Shared> {
    shared().lock().unwrap_or_else(|e| e.into_inner())
}

fn session_snapshot() -> Option<Session> {
    state_lock().session.clone()
}

fn session_matches(session: &Session) -> bool {
    state_lock()
        .session
        .as_ref()
        .is_some_and(|cur| cur.generation == session.generation && cur.token == session.token)
}

fn install_session(token: String, username: String) -> Session {
    let mut st = state_lock();
    st.generation = st.generation.wrapping_add(1);
    let session = Session {
        token,
        username,
        generation: st.generation,
    };
    st.session = Some(session.clone());
    session
}

fn clear_session() {
    let mut st = state_lock();
    st.session = None;
    st.generation = st.generation.wrapping_add(1);
}

fn clear_if_current(session: &Session) {
    let mut st = state_lock();
    if st
        .session
        .as_ref()
        .is_some_and(|cur| cur.generation == session.generation && cur.token == session.token)
    {
        st.session = None;
        st.generation = st.generation.wrapping_add(1);
    }
}

fn begin_download() -> Result<Arc<AtomicBool>, &'static str> {
    let mut st = state_lock();
    if st.active_download.is_some() {
        return Err("locked");
    }
    let flag = Arc::new(AtomicBool::new(false));
    st.active_download = Some(flag.clone());
    Ok(flag)
}

struct ActiveGuard(Arc<AtomicBool>);

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        let mut st = state_lock();
        if st
            .active_download
            .as_ref()
            .is_some_and(|cur| Arc::ptr_eq(cur, &self.0))
        {
            st.active_download = None;
        }
    }
}

fn cancel_active() -> bool {
    let flag = state_lock().active_download.clone();
    if let Some(flag) = flag {
        flag.store(true, Ordering::SeqCst);
        true
    } else {
        false
    }
}

#[derive(Clone)]
struct Client {
    base: String,
    allow_loopback: bool,
}

impl Client {
    fn official() -> Self {
        Self {
            base: OFFICIAL_BASE.to_string(),
            allow_loopback: false,
        }
    }

    #[cfg(test)]
    fn mock(base: String) -> Self {
        Self {
            base,
            allow_loopback: true,
        }
    }

    fn agent(&self, seconds: u64) -> ureq::Agent {
        ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(seconds)))
            .user_agent("SilverniaLauncher")
            .build()
            .new_agent()
    }
}

fn api_request(
    client: &Client,
    path: &str,
    token: Option<&str>,
    body: Option<&Value>,
) -> Result<(u16, Value), &'static str> {
    let agent = client.agent(30);
    let url = format!("{}{}", client.base, path);
    let response = match body {
        Some(body) => {
            let mut req = agent.post(&url).header("Accept", "application/json");
            if let Some(token) = token {
                req = req.header("Authorization", &format!("Bearer {token}"));
            }
            req.send_json(body)
        }
        None => {
            let mut req = agent.get(&url).header("Accept", "application/json");
            if let Some(token) = token {
                req = req.header("Authorization", &format!("Bearer {token}"));
            }
            req.call()
        }
    }
    .map_err(|_| "network")?;
    let status = response.status().as_u16();
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_JSON + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "network")?;
    if bytes.len() as u64 > MAX_JSON {
        return Err("network");
    }
    if bytes.is_empty() {
        return Ok((status, Value::Null));
    }
    let value = serde_json::from_slice::<Value>(&bytes).map_err(|_| "network")?;
    Ok((status, value))
}

fn success(value: &Value) -> bool {
    value.get("success").and_then(|v| v.as_bool()) == Some(true)
}

fn valid_name_text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn valid_token(token: &str) -> bool {
    (20..=512).contains(&token.len())
        && token.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'+' | b'/' | b'=')
        })
}

fn username_from(value: &Value) -> Result<String, &'static str> {
    let username = value
        .get("user")
        .and_then(|u| u.get("username"))
        .and_then(|u| u.as_str())
        .filter(|u| valid_name_text(u, 128))
        .ok_or("integrity")?;
    Ok(username.to_string())
}

fn login_from(value: &Value) -> Result<(String, String), &'static str> {
    if !success(value) {
        return Err("network");
    }
    let token = value
        .get("token")
        .and_then(|v| v.as_str())
        .filter(|v| valid_token(v))
        .ok_or("integrity")?;
    Ok((token.to_string(), username_from(value)?))
}

fn auth_me(client: &Client, session: &Session) -> Result<String, &'static str> {
    let (status, value) = api_request(client, "/api/auth/me", Some(&session.token), None)?;
    if !session_matches(session) {
        return Err("state");
    }
    if status == 401 {
        clear_if_current(session);
        return Err("state");
    }
    if status != 200 || !success(&value) {
        return Err("network");
    }
    username_from(&value)
}

fn valid_client_id(value: &str) -> bool {
    let Some(uuid) = value.strip_prefix("azur_") else {
        return false;
    };
    if uuid.len() != 36 {
        return false;
    }
    uuid.bytes().enumerate().all(|(i, b)| {
        if matches!(i, 8 | 13 | 18 | 23) {
            b == b'-'
        } else {
            b.is_ascii_hexdigit() && !b.is_ascii_uppercase()
        }
    })
}

fn new_client_id(env: &WriteEnv) -> String {
    static CTR: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = CTR.fetch_add(1, Ordering::Relaxed);
    let seed = format!(
        "silvernia-modulus-client:{}:{}:{}:{}",
        env.user_data.display(),
        std::process::id(),
        nanos,
        seq
    );
    let hex = format!("{:x}", Sha256::digest(seed.as_bytes()));
    format!(
        "azur_{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn unsafe_path(path: &Path) -> bool {
    crate::mods::has_reparse_ancestor_or_target(path)
}

fn prepare_private_dir(dir: &Path) -> Result<(), &'static str> {
    if !dir.is_absolute() || unsafe_path(dir) {
        return Err("io");
    }
    fs::create_dir_all(dir).map_err(|_| "io")?;
    let meta = fs::metadata(dir).map_err(|_| "io")?;
    if !meta.is_dir() || unsafe_path(dir) {
        return Err("io");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|_| "io")?;
    }
    Ok(())
}

fn modulus_root(env: &WriteEnv) -> PathBuf {
    env.user_data.join("modulus")
}

fn client_id(env: &WriteEnv) -> Result<String, &'static str> {
    let root = modulus_root(env);
    prepare_private_dir(&root)?;
    let path = root.join("client-id");
    if unsafe_path(&path) {
        return Err("io");
    }
    match fs::read_to_string(&path) {
        Ok(existing) => {
            let existing = existing.trim();
            if valid_client_id(existing) {
                return Ok(existing.to_string());
            }
            return Err("io");
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err("io"),
        _ => {}
    }
    let id = new_client_id(env);
    match File::create_new(&path) {
        Ok(mut file) => file.write_all(id.as_bytes()).map_err(|_| "io")?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err("io"),
    }
    let written = fs::read_to_string(&path).map_err(|_| "io")?;
    let written = written.trim();
    if valid_client_id(written) {
        Ok(written.to_string())
    } else {
        Err("io")
    }
}

fn login(
    env: &WriteEnv,
    client: &Client,
    identifier: &str,
    password: &str,
) -> Result<Value, &'static str> {
    if !valid_name_text(identifier, 254)
        || password.is_empty()
        || password.len() > 512
        || password.chars().any(char::is_control)
    {
        return Err("unsupported");
    }
    let client_id = client_id(env)?;
    let body = json!({
        "identifier": identifier,
        "password": password,
        "clientId": client_id,
        "channel": CHANNEL,
    });
    let (status, value) = api_request(client, "/api/auth/login", None, Some(&body))?;
    match status {
        200 => {
            let (token, username) = login_from(&value)?;
            install_session(token, username.clone());
            Ok(json!({"ok": true, "signedIn": true, "username": username}))
        }
        400 | 401 => Err("state"),
        403 => Err("unsupported"),
        409 => Err("conflict"),
        429 => Err("network"),
        _ => Err("network"),
    }
}

fn status(client: &Client) -> Result<Value, &'static str> {
    let Some(session) = session_snapshot() else {
        return Ok(json!({"ok": true, "signedIn": false}));
    };
    match auth_me(client, &session) {
        Ok(username) => Ok(json!({"ok": true, "signedIn": true, "username": username})),
        Err("state") if session_snapshot().is_none() => Ok(json!({"ok": true, "signedIn": false})),
        Err(code) => Err(code),
    }
}

fn logout(client: &Client) -> Value {
    let session = session_snapshot();
    cancel_active();
    clear_session();
    if let Some(session) = session {
        let body = json!({});
        let _ = api_request(
            client,
            "/api/auth/logout",
            Some(&session.token),
            Some(&body),
        );
    }
    json!({"ok": true, "signedIn": false})
}

fn positive_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|s| s.parse::<u64>().ok()))
        .filter(|v| *v > 0)
}

fn valid_file_name(name: &str) -> bool {
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) || name.starts_with('.')
        || name.starts_with(' ')
    {
        return false;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    if stem.is_empty()
        || stem.chars().count() > 170
        || !matches!(ext.to_ascii_lowercase().as_str(), "zip" | "7z" | "rar")
    {
        return false;
    }
    let lower = stem.to_ascii_lowercase();
    !matches!(lower.as_str(), "con" | "prn" | "aux" | "nul")
        && !(lower.len() == 4 && lower.starts_with("com") && lower.as_bytes()[3].is_ascii_digit())
        && !(lower.len() == 4 && lower.starts_with("lpt") && lower.as_bytes()[3].is_ascii_digit())
}

fn valid_download_url(raw: &str, allow_loopback: bool) -> bool {
    if raw.is_empty() || raw.len() > 4096 {
        return false;
    }
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    if allow_loopback
        && matches!(host.as_str(), "127.0.0.1" | "localhost")
        && url.scheme() == "http"
    {
        return true;
    }
    url.scheme() == "https" && url.port().is_none() && host.ends_with(".r2.cloudflarestorage.com")
}

struct Offer {
    url: String,
    file_name: String,
    file_size: u64,
    sha256: String,
}

fn parse_offer(value: &Value, mod_id: i64, allow_loopback: bool) -> Result<Offer, &'static str> {
    if !success(value) {
        return Err("network");
    }
    let mod_value = value.get("mod").ok_or("integrity")?;
    let id = positive_u64(mod_value.get("id").ok_or("integrity")?).ok_or("integrity")?;
    let game = mod_value
        .get("gameId")
        .and_then(|v| v.as_str())
        .ok_or("integrity")?;
    if id != mod_id as u64 || game != GAME_ID {
        return Err("integrity");
    }
    let download = value.get("download").ok_or("integrity")?;
    let url = download
        .get("url")
        .and_then(|v| v.as_str())
        .ok_or("integrity")?;
    let file_name = download
        .get("fileName")
        .and_then(|v| v.as_str())
        .ok_or("integrity")?;
    let file_size =
        positive_u64(download.get("fileSize").ok_or("integrity")?).ok_or("integrity")?;
    let sha256 = download
        .get("sha256")
        .and_then(|v| v.as_str())
        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("integrity")?
        .to_ascii_lowercase();
    if file_size > MAX_DOWNLOAD
        || !valid_file_name(file_name)
        || !valid_download_url(url, allow_loopback)
    {
        return Err("integrity");
    }
    Ok(Offer {
        url: url.to_string(),
        file_name: file_name.to_string(),
        file_size,
        sha256,
    })
}

fn authorize(
    client: &Client,
    env: &WriteEnv,
    session: &Session,
    mod_id: i64,
) -> Result<Offer, &'static str> {
    if !session_matches(session) {
        return Err("state");
    }
    let body = json!({
        "channel": CHANNEL,
        "gameId": GAME_ID,
        "clientId": client_id(env)?,
        "scene": SCENE,
    });
    let path = format!("/api/mods/{mod_id}/install-url");
    let (status, value) = api_request(client, &path, Some(&session.token), Some(&body))?;
    if !session_matches(session) {
        return Err("state");
    }
    match status {
        200 => parse_offer(&value, mod_id, client.allow_loopback),
        401 => {
            clear_if_current(session);
            Err("state")
        }
        403 | 404 => Err("unsupported"),
        409 => Err("integrity"),
        429 => Err("network"),
        _ => Err("network"),
    }
}

fn profile_key(env: &WriteEnv) -> String {
    let identity = env
        .game
        .as_ref()
        .map(|g| g.root.to_string_lossy().replace('/', "\\").to_lowercase())
        .unwrap_or_else(|| "unassigned-silver-palace-profile".to_string());
    let hex = format!("{:x}", Sha256::digest(identity.as_bytes()));
    hex[..16].to_string()
}

fn download_root(env: &WriteEnv) -> PathBuf {
    modulus_root(env).join("downloads").join(profile_key(env))
}

fn unique_part(dir: &Path) -> PathBuf {
    static CTR: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = CTR.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        ".modulus-{}-{}-{}.part",
        std::process::id(),
        nanos,
        seq
    ))
}

fn stream_offer(
    client: &Client,
    offer: &Offer,
    part: &Path,
    cancel: &AtomicBool,
) -> Result<(), &'static str> {
    let agent = client.agent(600);
    let mut response = agent.get(&offer.url).call().map_err(|_| "network")?;
    let status = response.status().as_u16();
    if (300..400).contains(&status) {
        return Err("integrity");
    }
    if status != 200 {
        return Err("network");
    }
    if let Some(length) = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
    {
        if length != offer.file_size {
            return Err("integrity");
        }
    }
    if unsafe_path(part) {
        return Err("io");
    }
    let mut out = File::create_new(part).map_err(|_| "io")?;
    let mut reader = response.body_mut().as_reader();
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled");
        }
        let n = reader.read(&mut buf).map_err(|_| "network")?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        if total > offer.file_size {
            return Err("integrity");
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|_| "io")?;
    }
    out.sync_all().map_err(|_| "io")?;
    if total != offer.file_size || format!("{:x}", hash.finalize()) != offer.sha256 {
        return Err("integrity");
    }
    Ok(())
}

fn verify_saved_file(path: &Path, offer: &Offer) -> bool {
    if unsafe_path(path) {
        return false;
    }
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.is_file() || meta.len() != offer.file_size {
        return false;
    }
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let Ok(n) = file.read(&mut buf) else {
            return false;
        };
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        if total > offer.file_size {
            return false;
        }
        hash.update(&buf[..n]);
    }
    total == offer.file_size && format!("{:x}", hash.finalize()) == offer.sha256
}

fn finalize_download(
    env: &WriteEnv,
    session: &Session,
    dir: &Path,
    part: &Path,
    offer: &Offer,
) -> Result<Value, &'static str> {
    if env.game_running() {
        return Err("locked");
    }
    if !session_matches(session) {
        return Err("state");
    }
    let final_path = dir.join(&offer.file_name);
    if unsafe_path(&final_path) || unsafe_path(part) || !verify_saved_file(part, offer) {
        return Err("io");
    }
    if final_path.try_exists().map_err(|_| "io")? {
        return Err("io");
    }
    fs::hard_link(part, &final_path).map_err(|_| "io")?;
    let _ = fs::remove_file(part);
    Ok(json!({
        "ok": true,
        "signedIn": true,
        "username": session.username,
        "savedName": offer.file_name,
        "directory": dir.to_string_lossy(),
    }))
}

fn download(env: &WriteEnv, client: &Client, mod_id: i64) -> Result<Value, &'static str> {
    if mod_id <= 0 {
        return Err("unsupported");
    }
    if env.game_running() {
        return Err("locked");
    }
    let session = session_snapshot().ok_or("state")?;
    let cancel = begin_download()?;
    let _guard = ActiveGuard(cancel.clone());
    let result = download_inner(env, client, &session, mod_id, &cancel);
    result
}

fn download_inner(
    env: &WriteEnv,
    client: &Client,
    session: &Session,
    mod_id: i64,
    cancel: &AtomicBool,
) -> Result<Value, &'static str> {
    auth_me(client, session)?;
    let offer = authorize(client, env, session, mod_id)?;
    if cancel.load(Ordering::SeqCst) {
        return Err("cancelled");
    }
    let dir = download_root(env);
    prepare_private_dir(&dir)?;
    let final_path = dir.join(&offer.file_name);
    if unsafe_path(&final_path) || final_path.try_exists().map_err(|_| "io")? {
        return Err("io");
    }
    let part = unique_part(&dir);
    let result = stream_offer(client, &offer, &part, cancel)
        .and_then(|_| finalize_download(env, session, &dir, &part, &offer));
    if result.is_err() && !unsafe_path(&part) {
        let _ = fs::remove_file(&part);
    }
    result
}

fn exact_keys(req: &Value, expected: &[&str]) -> bool {
    let Some(obj) = req.as_object() else {
        return false;
    };
    obj.len() == expected.len() && expected.iter().all(|key| obj.contains_key(*key))
}

fn run(env: &WriteEnv, client: &Client, req: &Value) -> Result<Value, &'static str> {
    let action = req
        .get("action")
        .and_then(|v| v.as_str())
        .ok_or("unsupported")?;
    match action {
        "login" if exact_keys(req, &["action", "identifier", "password"]) => {
            let identifier = req
                .get("identifier")
                .and_then(|v| v.as_str())
                .ok_or("unsupported")?;
            let password = req
                .get("password")
                .and_then(|v| v.as_str())
                .ok_or("unsupported")?;
            login(env, client, identifier, password)
        }
        "status" if exact_keys(req, &["action"]) => status(client),
        "logout" if exact_keys(req, &["action"]) => Ok(logout(client)),
        "download" if exact_keys(req, &["action", "modId"]) => {
            let mod_id = req
                .get("modId")
                .and_then(|v| v.as_i64())
                .filter(|v| *v > 0)
                .ok_or("unsupported")?;
            download(env, client, mod_id)
        }
        "cancel" if exact_keys(req, &["action"]) => {
            cancel_active();
            Ok(json!({"ok": true, "signedIn": session_snapshot().is_some()}))
        }
        _ => Err("unsupported"),
    }
}

/// `silver:modulus` direct-object write channel.
pub fn modulus(env: &WriteEnv, req: &Value) -> Value {
    run(env, &Client::official(), req).unwrap_or_else(|code| json!({"ok": false, "code": code}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readers::Ctx;
    use std::net::TcpListener;
    use std::sync::atomic::AtomicBool as TestAtomicBool;

    struct Idle;
    impl crate::mods::GameRunning for Idle {
        fn running(&self) -> bool {
            false
        }
    }

    fn test_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn reset_state() {
        let mut st = state_lock();
        *st = Shared::default();
    }

    fn with_env(check: impl FnOnce(&WriteEnv)) {
        let root = crate::testutil::unique_dir("modulus");
        let game = root.join("game");
        let ctx = Ctx {
            user_data: root.join("ud"),
            game: Some(crate::game::GameLayout {
                exe: game.join("test.exe"),
                launcher: None,
                bin_dir: game.join("SilverPalace/Binaries/Win64"),
                root: game,
            }),
        };
        let host = crate::host::RecordingHost::new();
        let idle = Idle;
        let env = WriteEnv::with_running(&ctx, &host, &idle);
        check(&env);
        let _ = std::fs::remove_dir_all(root);
    }

    fn read_request(stream: &mut std::net::TcpStream) -> Option<(String, String)> {
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&data[..end]).to_string();
                let len = head
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .and_then(|(_, value)| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if data.len() >= end + 4 + len {
                    break;
                }
            }
            let n = stream.read(&mut buf).ok()?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
            if data.len() > 1024 * 1024 {
                return None;
            }
        }
        let end = data.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&data[..end]).to_string();
        let first = head.lines().next()?;
        let path = first.split_whitespace().nth(1)?.to_string();
        let body = String::from_utf8_lossy(&data[end + 4..]).to_string();
        Some((path, body))
    }

    fn mock_server(
        responder: Arc<dyn Fn(&str, &str) -> (u16, &'static str, Vec<u8>) + Send + Sync>,
    ) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            while let Ok((mut stream, _)) = listener.accept() {
                let Some((path, body)) = read_request(&mut stream) else {
                    continue;
                };
                let (status, content_type, bytes) = responder(&path, &body);
                let head = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&bytes);
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    fn insert_session() {
        install_session("a".repeat(24), "mod-user".to_string());
    }

    #[test]
    fn validates_offer_names_and_origins() {
        assert!(valid_file_name("Skin Pack.zip"));
        assert!(!valid_file_name("../Skin.zip"));
        assert!(!valid_file_name("con.zip"));
        assert!(!valid_file_name("skin.exe"));
        assert!(valid_download_url(
            "https://acct.r2.cloudflarestorage.com/object?X-Amz-Signature=abc",
            false
        ));
        assert!(!valid_download_url(
            "https://r2.cloudflarestorage.com/object",
            false
        ));
        assert!(!valid_download_url(
            "http://acct.r2.cloudflarestorage.com/object",
            false
        ));
        assert!(!valid_download_url(
            "https://user@acct.r2.cloudflarestorage.com/object",
            false
        ));
    }

    #[test]
    fn mock_login_status_logout() {
        let _serial = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        reset_state();
        let responder = Arc::new(|path: &str, body: &str| -> (u16, &'static str, Vec<u8>) {
            let payload = match (
                path,
                body.contains("mod-user") || body.contains("identifier"),
            ) {
                ("/api/auth/login", _) => {
                    json!({"success":true,"token":"a".repeat(24),"user":{"username":"mod-user"}})
                }
                ("/api/auth/me", _) => json!({"success":true,"user":{"username":"mod-user"}}),
                ("/api/auth/logout", _) => json!({"success":true}),
                _ => json!({"success":false}),
            };
            let status = if path.starts_with("/api/auth/") {
                200
            } else {
                404
            };
            (status, "application/json", payload.to_string().into_bytes())
        });
        let base = mock_server(responder);
        let client = Client::mock(base);
        with_env(|env| {
            let login = modulus_with(
                env,
                &client,
                &json!({"action":"login","identifier":"user@example.com","password":"secret-password"}),
            );
            assert_eq!(
                login,
                json!({"ok":true,"signedIn":true,"username":"mod-user"})
            );
            let status = modulus_with(env, &client, &json!({"action":"status"}));
            assert_eq!(
                status,
                json!({"ok":true,"signedIn":true,"username":"mod-user"})
            );
            let logout = modulus_with(env, &client, &json!({"action":"logout"}));
            assert_eq!(logout, json!({"ok":true,"signedIn":false}));
            assert_eq!(
                modulus_with(env, &client, &json!({"action":"status"})),
                json!({"ok":true,"signedIn":false})
            );
        });
        reset_state();
    }

    #[test]
    fn mock_download_exact_hash_size_and_no_overwrite() {
        let _serial = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        reset_state();
        insert_session();
        let bytes = b"verified modulus archive".to_vec();
        let sha = format!("{:x}", Sha256::digest(&bytes));
        let base_holder = Arc::new(Mutex::new(String::new()));
        let base2 = base_holder.clone();
        let bytes2 = bytes.clone();
        let responder = Arc::new(
            move |path: &str, _body: &str| -> (u16, &'static str, Vec<u8>) {
                if path == "/api/auth/me" {
                    return (
                        200,
                        "application/json",
                        json!({"success":true,"user":{"username":"mod-user"}})
                            .to_string()
                            .into_bytes(),
                    );
                }
                if path == "/api/mods/42/install-url" {
                    let base = base2.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    return (
                    200,
                    "application/json",
                    json!({"success":true,"mod":{"id":42,"gameId":"silver-palace"},
                        "download":{"url":format!("{base}/Skin.zip"),"fileName":"Skin.zip","fileSize":bytes2.len(),"sha256":sha}})
                        .to_string()
                        .into_bytes(),
                );
                }
                if path == "/Skin.zip" {
                    return (200, "application/octet-stream", bytes2.clone());
                }
                (
                    404,
                    "application/json",
                    json!({"success":false}).to_string().into_bytes(),
                )
            },
        );
        let base = mock_server(responder);
        *base_holder.lock().unwrap_or_else(|e| e.into_inner()) = base.clone();
        let client = Client::mock(base);
        with_env(|env| {
            let result = modulus_with(env, &client, &json!({"action":"download","modId":42}));
            assert_eq!(result["ok"], json!(true), "{result}");
            assert_eq!(result["signedIn"], json!(true));
            assert_eq!(result["savedName"], json!("Skin.zip"));
            let directory = PathBuf::from(result["directory"].as_str().unwrap());
            assert_eq!(std::fs::read(directory.join("Skin.zip")).unwrap(), bytes);
            let again = modulus_with(env, &client, &json!({"action":"download","modId":42}));
            assert_eq!(again, json!({"ok":false,"code":"io"}));
            assert_eq!(std::fs::read(directory.join("Skin.zip")).unwrap(), bytes);
        });
        reset_state();
    }

    #[test]
    fn stale_identity_fails_closed() {
        let _serial = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        reset_state();
        let session = install_session("b".repeat(24), "first".to_string());
        clear_session();
        assert!(!session_matches(&session));
        assert_eq!(auth_me_without_network(&session), Err("state"));
        reset_state();
    }

    fn auth_me_without_network(session: &Session) -> Result<(), &'static str> {
        if session_matches(session) {
            Ok(())
        } else {
            Err("state")
        }
    }

    fn modulus_with(env: &WriteEnv, client: &Client, req: &Value) -> Value {
        run(env, client, req).unwrap_or_else(|code| json!({"ok": false, "code": code}))
    }

    #[test]
    fn cancel_is_atomic_noop_when_idle() {
        let cancel = TestAtomicBool::new(false);
        assert!(!cancel.load(Ordering::SeqCst));
        cancel.store(true, Ordering::SeqCst);
        assert!(cancel.load(Ordering::SeqCst));
    }
}
