//! Windows child-session orchestration for a verified Full ok-sp runtime.
//!
//! Silvernia does not reimplement the upstream child-session machinery. It only
//! checks the Windows feature switch, performs the one-time explicit elevation
//! for that switch, and starts the pinned interpreter with the signed
//! `child_session` source. All launch state is memory-only: children are never
//! adopted after restart, and stop can only affect a child spawned here.

use super::engine::WriteEnv;
use crate::mods::Clock;
use crate::host::{SpawnCaptureRequest, SpawnRequest};
use crate::mods::has_reparse_ancestor_or_target as unsafe_path;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, OnceLock,
    },
    time::UNIX_EPOCH,
};

const APP_PYTHON: &str = "data/apps/ok-sp/python/pythonw.exe";
const TICKET_TTL_MS: u64 = 120_000;
const MAX_SCRIPT_CHARS: usize = 16 * 1024;

// Derived from upstream ok.child_session.win_api: WTSIsChildSessionsEnabled and
// WTSEnableChildSessions are the only two WTS operations Silvernia needs.
const QUERY_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
try {
Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public static class SilverniaWtsChild{[DllImport("wtsapi32.dll")][return:MarshalAs(UnmanagedType.Bool)]public static extern bool WTSIsChildSessionsEnabled([MarshalAs(UnmanagedType.Bool)] out bool enabled);}'
$enabled = $false
$ok = [SilverniaWtsChild]::WTSIsChildSessionsEnabled([ref]$enabled)
if ($ok -and $enabled) { Write-Output '1' } else { Write-Output '0' }
} catch { exit 2 }
"#;

const ENABLE_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
try {
Add-Type -TypeDefinition 'using System;using System.Runtime.InteropServices;public static class SilverniaWtsChild{[DllImport("wtsapi32.dll")][return:MarshalAs(UnmanagedType.Bool)]public static extern bool WTSEnableChildSessions([MarshalAs(UnmanagedType.Bool)]bool enabled);}'
if ([SilverniaWtsChild]::WTSEnableChildSessions($true)) { exit 0 } else { exit 2 }
} catch { exit 2 }
"#;

static ACTIVE: Mutex<Option<ActiveRun>> = Mutex::new(None);
static LAST: Mutex<Option<Value>> = Mutex::new(None);
static TICKET_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, PartialEq)]
struct FileFingerprint {
    path: String,
    len: u64,
    modified_ms: u64,
}

struct TrustedLaunch {
    launcher: PathBuf,
    game: PathBuf,
    launcher_fp: FileFingerprint,
    game_fp: FileFingerprint,
}

struct ActiveRun {
    child: Child,
    launcher: PathBuf,
    game: PathBuf,
    python: PathBuf,
    launcher_fp: FileFingerprint,
    game_fp: FileFingerprint,
    python_fp: FileFingerprint,
    started_at: u64,
    stop_requested: bool,
}

fn fail(code: &'static str) -> Value {
    json!({"ok": false, "code": code})
}

fn request_object(req: &Value) -> Result<&Map<String, Value>, &'static str> {
    match req {
        Value::Object(o) => Ok(o),
        Value::Array(a) if a.len() == 1 => a[0].as_object().ok_or("request"),
        _ => Err("request"),
    }
}

fn norm_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn inside(path: &Path, root: &Path) -> bool {
    let p = norm_path(path);
    let r = norm_path(root);
    p == r || p.starts_with(&(r + "\\"))
}

fn file_fingerprint(path: &Path) -> Result<FileFingerprint, &'static str> {
    let text = path.to_string_lossy();
    if !path.is_absolute()
        || text.starts_with("\\\\")
        || text.starts_with("//")
        || text.chars().any(char::is_control)
        || unsafe_path(path)
    {
        return Err("changed");
    }
    let md = fs::symlink_metadata(path).map_err(|_| "changed")?;
    if !md.is_file() {
        return Err("changed");
    }
    let modified_ms = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0);
    Ok(FileFingerprint {
        path: norm_path(path),
        len: md.len(),
        modified_ms,
    })
}

fn fingerprint_json(fp: &FileFingerprint) -> Value {
    json!({"path": fp.path, "len": fp.len, "modifiedMs": fp.modified_ms})
}

fn validate_root(root: &Path) -> Result<(), &'static str> {
    if !root.is_absolute()
        || unsafe_path(root)
        || !matches!(fs::symlink_metadata(root), Ok(md) if md.is_dir())
    {
        return Err("changed");
    }
    Ok(())
}

fn configured_paths(env: &WriteEnv) -> Result<TrustedLaunch, &'static str> {
    let layout = env.game.as_ref().ok_or("game-not-configured")?;
    validate_root(&layout.root)?;
    let launcher = layout.launcher.clone().ok_or("launcher-missing")?;
    let game = layout.exe.clone();

    // The IPC path is never trusted as a free-form executable. It must be the
    // launcher already resolved by Silvernia's official-launcher validation, in
    // the same installation tree as the configured game; the game executable is
    // the configured root client executable only.
    if game.file_name().and_then(|n| n.to_str()) != Some("SilverPalaceClient.exe")
        || !inside(&game, &layout.root)
        || !crate::game::launcher_valid(&launcher)
    {
        return Err("changed");
    }
    let launcher_parent = launcher.parent().ok_or("changed")?;
    if !inside(&launcher, &layout.root) && !inside(&game, launcher_parent) {
        return Err("changed");
    }
    let launcher_fp = file_fingerprint(&launcher)?;
    let game_fp = file_fingerprint(&game)?;
    Ok(TrustedLaunch {
        launcher,
        game,
        launcher_fp,
        game_fp,
    })
}

fn supplied_file(value: Option<&Value>) -> Result<(PathBuf, FileFingerprint), &'static str> {
    let text = value.and_then(Value::as_str).ok_or("request")?;
    if text.is_empty() || text.len() > 1024 || text.chars().any(char::is_control) {
        return Err("request");
    }
    let path = PathBuf::from(text);
    let fp = file_fingerprint(&path)?;
    Ok((path, fp))
}

fn validate_supplied(env: &WriteEnv, obj: &Map<String, Value>) -> Result<TrustedLaunch, &'static str> {
    let trusted = configured_paths(env)?;
    let (launcher, _) = supplied_file(obj.get("launcher"))?;
    let (game, _) = supplied_file(obj.get("game"))?;
    if norm_path(&launcher) != norm_path(&trusted.launcher)
        || norm_path(&game) != norm_path(&trusted.game)
    {
        return Err("changed");
    }
    Ok(trusted)
}

fn verified_full_runtime(env: &WriteEnv) -> Result<PathBuf, &'static str> {
    let root = super::assistant::verified_runtime(env)?;
    let state = super::assistant::assistant(env, &json!({"action":"status"}));
    if state.get("install").and_then(Value::as_str) == Some("present")
        && state.get("edition").and_then(Value::as_str) == Some("full")
    {
        Ok(root)
    } else {
        Err("changed")
    }
}

fn ps_encoded(script: &str) -> String {
    let bytes: Vec<u8> = script
        .encode_utf16()
        .flat_map(|unit| unit.to_le_bytes())
        .collect();
    STANDARD.encode(bytes)
}

fn wts_enabled(env: &WriteEnv) -> Result<bool, &'static str> {
    if !cfg!(windows) {
        return Err("unsupported");
    }
    let out = env
        .host
        .spawn_capture(&SpawnCaptureRequest {
            exe: "powershell.exe".into(),
            args: vec![
                "-NoProfile".into(),
                "-NonInteractive".into(),
                "-ExecutionPolicy".into(),
                "Bypass".into(),
                "-Command".into(),
                QUERY_SCRIPT.into(),
            ],
            env: vec![],
            timeout_ms: 5_000,
        })
        .map_err(|_| "io")?;
    if out.code != 0 {
        return Err("changed");
    }
    match out.stdout.lines().map(str::trim).find(|line| !line.is_empty()) {
        Some("1") => Ok(true),
        Some("0") => Ok(false),
        _ => Err("changed"),
    }
}

fn enable_outer_command() -> String {
    let encoded = ps_encoded(ENABLE_SCRIPT);
    format!(
        "$ErrorActionPreference = 'Stop';try{{$p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-EncodedCommand','{}') -Verb RunAs -Wait -PassThru -WindowStyle Hidden;if ($null -eq $p) {{exit 2}};$code = $p.ExitCode;if ($null -eq $code) {{exit 2}};exit $code}} catch {{exit 3}}",
        encoded
    )
}

fn ticket_store() -> &'static Mutex<HashMap<String, u64>> {
    static STORE: OnceLock<Mutex<HashMap<String, u64>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn digest_value(value: &Value) -> String {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    format!("{:x}", Sha256::digest(bytes))
}

fn issue_ticket(action: &str, now: u64, fields: Vec<(&str, Value)>) -> Value {
    let seq = TICKET_SEQ.fetch_add(1, Ordering::Relaxed);
    let nonce = format!(
        "{:x}",
        Sha256::digest(format!("silvernia-child-session:{}:{}:{}", now, std::process::id(), seq).as_bytes())
    );
    let mut obj = Map::new();
    obj.insert("v".into(), json!(1));
    obj.insert("action".into(), json!(action));
    obj.insert("nonce".into(), json!(nonce));
    obj.insert("expiresAt".into(), json!(now.saturating_add(TICKET_TTL_MS)));
    for (key, value) in fields {
        obj.insert(key.into(), value);
    }
    let ticket = Value::Object(obj);
    if let Ok(mut store) = ticket_store().lock() {
        store.retain(|_, expires| *expires > now);
        if store.len() >= 128 {
            store.clear();
        }
        store.insert(digest_value(&ticket), now.saturating_add(TICKET_TTL_MS));
    }
    ticket
}

fn ticket_shape<'a>(ticket: &'a Value, action: &str, now: u64) -> Result<&'a Map<String, Value>, &'static str> {
    let obj = ticket.as_object().ok_or("consent")?;
    if obj.get("v").and_then(Value::as_u64) != Some(1)
        || obj.get("action").and_then(Value::as_str) != Some(action)
        || obj.get("nonce").and_then(Value::as_str).is_none_or(|s| s.len() != 64)
    {
        return Err("consent");
    }
    if obj.get("expiresAt").and_then(Value::as_u64).unwrap_or(0) <= now {
        return Err("stale-consent");
    }
    Ok(obj)
}

fn consume_ticket(ticket: &Value, action: &str, now: u64) -> Result<(), &'static str> {
    ticket_shape(ticket, action, now)?;
    let key = digest_value(ticket);
    let mut store = ticket_store().lock().map_err(|_| "busy")?;
    store.retain(|_, expires| *expires > now);
    if store.remove(&key).is_some() {
        Ok(())
    } else {
        Err("stale-consent")
    }
}

fn finish_run(run: ActiveRun, finished_at: u64, reason: &str, code: Option<i32>) {
    let mut record = json!({
        "startedAt": run.started_at,
        "finishedAt": finished_at,
        "reason": reason,
    });
    if let Some(code) = code {
        record["exitCode"] = json!(code);
    }
    if run.stop_requested {
        record["stopRequested"] = json!(true);
    }
    if let Ok(mut last) = LAST.lock() {
        *last = Some(record);
    }
}

fn identities_current(run: &ActiveRun) -> bool {
    file_fingerprint(&run.launcher) == Ok(run.launcher_fp.clone())
        && file_fingerprint(&run.game) == Ok(run.game_fp.clone())
        && file_fingerprint(&run.python) == Ok(run.python_fp.clone())
}

fn poll_slot(slot: &mut Option<ActiveRun>, now: u64) {
    enum End {
        Running,
        Exited { success: bool, code: Option<i32> },
        Stale,
        Error,
    }
    let mut end = End::Running;
    if let Some(run) = slot.as_mut() {
        match run.child.try_wait() {
            Ok(Some(status)) => {
                end = End::Exited {
                    success: status.success(),
                    code: status.code(),
                };
            }
            Ok(None) => {
                if !identities_current(run) {
                    let _ = run.child.kill();
                    let _ = run.child.wait();
                    end = End::Stale;
                }
            }
            Err(_) => end = End::Error,
        }
    }
    match end {
        End::Running => {}
        End::Exited { success, code } => {
            if let Some(run) = slot.take() {
                finish_run(run, now, if success { "completed" } else { "failed" }, code);
            }
        }
        End::Stale => {
            if let Some(run) = slot.take() {
                finish_run(run, now, "stale", None);
            }
        }
        End::Error => {
            if let Some(run) = slot.take() {
                finish_run(run, now, "poll-error", None);
            }
        }
    }
}

fn last_snapshot() -> Value {
    LAST.lock().ok().and_then(|last| last.clone()).unwrap_or(Value::Null)
}

fn regular_file(path: &Path) -> Result<bool, &'static str> {
    if !path.is_absolute() || unsafe_path(path) {
        return Err("changed");
    }
    Ok(matches!(fs::symlink_metadata(path), Ok(md) if md.is_file()))
}

fn direct_command(exe: &Path, args: &[OsString], cwd: &Path) -> Command {
    let mut command = Command::new(exe);
    command
        .args(args)
        .current_dir(cwd)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    if let Ok(system_root) = std::env::var("SystemRoot") {
        command.env("SystemRoot", system_root);
    }
    command
}

fn open_executable(path: &Path) -> Result<File, &'static str> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(1);
    }
    opts.open(path).map_err(|_| "changed")
}

fn spawn_executable(exe: &Path, args: &[OsString], cwd: &Path) -> Result<Child, &'static str> {
    let executable = open_executable(exe)?;
    let spawned = direct_command(exe, args, cwd).spawn();
    drop(executable);
    spawned.map_err(|_| "launch")
}

fn launch_args(script: &str, launcher: &Path, game: &Path) -> Option<Vec<OsString>> {
    if script.is_empty()
        || script.chars().count() > MAX_SCRIPT_CHARS
        || script.contains('\0')
        || !launcher.is_absolute()
        || !game.is_absolute()
    {
        return None;
    }
    Some(vec![
        OsString::from("-I"),
        OsString::from("-B"),
        OsString::from("-S"),
        OsString::from("-X"),
        OsString::from("utf8"),
        OsString::from("-c"),
        OsString::from(script),
        OsString::from("--child-session"),
        launcher.as_os_str().to_os_string(),
        game.as_os_str().to_os_string(),
    ])
}

fn add_active_fields(out: &mut Value, run: &ActiveRun) {
    out["startedAt"] = json!(run.started_at);
    if run.stop_requested {
        out["stopping"] = json!(true);
    }
}

fn enable_action(env: &WriteEnv, obj: &Map<String, Value>) -> Result<Value, &'static str> {
    if cfg!(any(test, feature = "testing")) {
        return Err("unsupported");
    }
    if !cfg!(windows) {
        return Err("unsupported");
    }
    if env.host.is_elevated() {
        return Err("admin");
    }
    let now = env.clock.now_ms();
    let ticket = obj.get("consent").ok_or("consent")?;
    let ticket_obj = ticket_shape(ticket, "enable", now)?;
    let enabled = wts_enabled(env)?;
    if ticket_obj.get("enabled").and_then(Value::as_bool) != Some(enabled) {
        return Err("stale-consent");
    }
    if enabled {
        return Ok(json!({"ok": true, "enabled": true, "alreadyEnabled": true}));
    }
    consume_ticket(ticket, "enable", now)?;
    static ENABLE_LOCK: Mutex<()> = Mutex::new(());
    let _guard = ENABLE_LOCK.try_lock().map_err(|_| "busy")?;
    let code = env
        .host
        .spawn(&SpawnRequest {
            exe: "powershell.exe".into(),
            args: vec![
                "-NoProfile".into(),
                "-NonInteractive".into(),
                "-ExecutionPolicy".into(),
                "Bypass".into(),
                "-Command".into(),
                enable_outer_command(),
            ],
            elevated: false,
            wait: true,
        })
        .map_err(|e| match e {
            crate::host::HostError::Cancelled => "cancelled",
            crate::host::HostError::Failed(_) => "enable",
        })?;
    match code {
        Some(0) => {
            if wts_enabled(env)? {
                Ok(json!({"ok": true, "enabled": true, "persistent": true}))
            } else {
                Err("enable")
            }
        }
        Some(3) => Err("cancelled"),
        _ => Err("enable"),
    }
}

fn start_with_runtime(
    env: &WriteEnv,
    root: &Path,
    trusted: TrustedLaunch,
    ticket: &Value,
) -> Result<Value, &'static str> {
    if cfg!(any(test, feature = "testing")) {
        return Err("unsupported");
    }
    if env.game_running() {
        return Err("game-running");
    }
    if env.host.is_elevated() {
        return Err("admin");
    }
    if !wts_enabled(env)? {
        return Err("disabled");
    }
    validate_root(root)?;
    let python = root.join(APP_PYTHON);
    if !regular_file(&python)? {
        return Err("changed");
    }
    let python_fp = file_fingerprint(&python)?;
    let files = super::assistant::verified_files(root)?;
    let script = files
        .get("child_session")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.chars().count() <= MAX_SCRIPT_CHARS && !s.contains('\0'))
        .ok_or("changed")?;
    let now = env.clock.now_ms();
    let ticket_obj = ticket_shape(ticket, "start", now)?;
    if ticket_obj.get("enabled").and_then(Value::as_bool) != Some(true)
        || ticket_obj.get("runtime").and_then(Value::as_str) != Some(norm_path(root).as_str())
        || ticket_obj.get("launcher") != Some(&fingerprint_json(&trusted.launcher_fp))
        || ticket_obj.get("game") != Some(&fingerprint_json(&trusted.game_fp))
    {
        return Err("stale-consent");
    }
    consume_ticket(ticket, "start", now)?;

    let mut slot = ACTIVE.lock().map_err(|_| "busy")?;
    poll_slot(&mut slot, now);
    if slot.is_some() {
        return Err("busy");
    }
    let args = launch_args(script, &trusted.launcher, &trusted.game).ok_or("changed")?;
    let cwd = python.parent().ok_or("changed")?;
    let child = spawn_executable(&python, &args, cwd)?;
    let started_at = env.clock.now_ms();
    *slot = Some(ActiveRun {
        child,
        launcher: trusted.launcher,
        game: trusted.game,
        python,
        launcher_fp: trusted.launcher_fp,
        game_fp: trusted.game_fp,
        python_fp,
        started_at,
        stop_requested: false,
    });
    Ok(json!({
        "ok": true,
        "active": true,
        "running": true,
        "startedAt": started_at,
    }))
}

fn start_action(env: &WriteEnv, obj: &Map<String, Value>) -> Result<Value, &'static str> {
    static START_LOCK: Mutex<()> = Mutex::new(());
    let _guard = START_LOCK.try_lock().map_err(|_| "busy")?;
    let trusted = validate_supplied(env, obj)?;
    let ticket = obj.get("consent").ok_or("consent")?.clone();
    let root = verified_full_runtime(env)?;
    start_with_runtime(env, &root, trusted, &ticket)
}

fn stop_action(env: &WriteEnv) -> Result<Value, &'static str> {
    let now = env.clock.now_ms();
    let mut slot = ACTIVE.lock().map_err(|_| "busy")?;
    poll_slot(&mut slot, now);
    let Some(run) = slot.as_mut() else {
        return Ok(json!({"ok": true, "active": false, "running": false, "last": last_snapshot()}));
    };
    run.stop_requested = true;
    if run.child.kill().is_err() {
        return Err("io");
    }
    let _ = run.child.wait();
    if let Some(run) = slot.take() {
        finish_run(run, now, "stopped", None);
    }
    Ok(json!({"ok": true, "active": false, "running": false, "stopped": true, "last": last_snapshot()}))
}

fn status(env: &WriteEnv) -> Value {
    let now = env.clock.now_ms();
    let supported = cfg!(windows);
    let admin = env.host.is_elevated();
    let enabled_result = if supported { wts_enabled(env) } else { Err("unsupported") };
    let enabled = matches!(enabled_result, Ok(true));
    let wts = match enabled_result {
        Ok(true) => "enabled",
        Ok(false) => "disabled",
        Err(_) => "unavailable",
    };
    let runtime_root = verified_full_runtime(env).ok();
    let runtime_verified = runtime_root.is_some();
    let paths = configured_paths(env).ok();
    let game_running = env.game_running();

    let mut slot = match ACTIVE.lock() {
        Ok(slot) => slot,
        Err(_) => return fail("busy"),
    };
    poll_slot(&mut slot, now);
    let active = slot.is_some();

    let mut enable_consent = Value::Null;
    let mut start_consent = Value::Null;
    if supported && !admin {
        if !enabled {
            enable_consent = issue_ticket("enable", now, vec![("enabled", json!(false))]);
        } else if runtime_verified && !active && !game_running {
            if let (Some(root), Some(trusted)) = (runtime_root.as_ref(), paths.as_ref()) {
                start_consent = issue_ticket(
                    "start",
                    now,
                    vec![
                        ("enabled", json!(true)),
                        ("runtime", json!(norm_path(root))),
                        ("launcher", fingerprint_json(&trusted.launcher_fp)),
                        ("game", fingerprint_json(&trusted.game_fp)),
                    ],
                );
            }
        }
    }

    let mut out = json!({
        "ok": true,
        "supported": supported,
        "restricted": admin,
        "wts": wts,
        "enabled": enabled,
        "runtimeVerified": runtime_verified,
        "runtime": if runtime_verified { "full" } else { "unverified" },
        "active": active,
        "running": active,
        "gameRunning": game_running,
        "last": last_snapshot(),
        "consent": {"enable": enable_consent, "start": start_consent},
    });
    if let Some(trusted) = paths.as_ref() {
        out["paths"] = json!({
            "launcher": trusted.launcher,
            "game": trusted.game,
        });
    }
    if let Some(run) = slot.as_ref() {
        add_active_fields(&mut out, run);
    }
    out
}

pub fn childsession(env: &super::engine::WriteEnv, req: &serde_json::Value) -> serde_json::Value {
    let obj = match request_object(req) {
        Ok(obj) => obj,
        Err(code) => return fail(code),
    };
    let action = obj.get("action").and_then(Value::as_str).unwrap_or("");
    let result = match action {
        "status" if obj.len() == 1 => Ok(status(env)),
        "enable" if obj.len() == 2 && obj.contains_key("consent") => enable_action(env, obj),
        "start"
            if obj.len() == 4
                && obj.contains_key("launcher")
                && obj.contains_key("game")
                && obj.contains_key("consent") =>
        {
            start_action(env, obj)
        }
        "stop" if obj.len() == 1 => stop_action(env),
        _ => Err("request"),
    };
    result.unwrap_or_else(fail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "childsession-{}-{}-{}",
            name,
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ))
    }

    fn env_for<'a>(root: &Path, game: Option<crate::game::GameLayout>, host: &'a crate::host::RecordingHost) -> WriteEnv<'a> {
        let ctx = crate::readers::Ctx {
            user_data: root.to_path_buf(),
            game,
        };
        WriteEnv::new(&ctx, host)
    }

    #[test]
    fn strict_actions_and_enable_never_spawn_without_ticket() {
        let root = temp_root("strict");
        fs::create_dir(&root).unwrap();
        let host = crate::host::RecordingHost::new();
        let env = env_for(&root, None, &host);
        let status = childsession(&env, &json!({"action":"status"}));
        assert_eq!(status["ok"], true);
        for bad in [
            json!({}),
            json!({"action":"status","extra":true}),
            json!({"action":"enable"}),
            json!({"action":"enable","consent":{}}),
            json!({"action":"start","launcher":"x","game":"y","consent":{},"extra":1}),
        ] {
            assert_eq!(childsession(&env, &bad)["ok"], false, "{bad}");
        }
        assert!(!host.recorded().iter().any(|call| call.op == "spawn"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn configured_paths_are_exact_files_in_configured_tree() {
        let root = temp_root("paths");
        let game_root = root.join("game");
        fs::create_dir_all(game_root.join("SilverPalace/Binaries/Win64")).unwrap();
        fs::write(game_root.join("SilverPalaceClient.exe"), b"client").unwrap();
        fs::write(game_root.join("Launcher.exe"), b"launcher").unwrap();
        fs::write(game_root.join("SilverPalaceLauncher.exe"), b"program").unwrap();
        let layout = crate::game::GameLayout {
            root: game_root.clone(),
            exe: game_root.join("SilverPalaceClient.exe"),
            bin_dir: game_root.join("SilverPalace/Binaries/Win64"),
            launcher: Some(game_root.join("Launcher.exe")),
        };
        let host = crate::host::RecordingHost::new();
        let env = env_for(&root, Some(layout), &host);
        let trusted = configured_paths(&env).unwrap();
        assert_eq!(trusted.launcher, game_root.join("Launcher.exe"));
        assert_eq!(trusted.game, game_root.join("SilverPalaceClient.exe"));
        let outside = root.join("outside.exe");
        fs::write(&outside, b"outside").unwrap();
        let req = json!({
            "launcher": outside.to_string_lossy(),
            "game": game_root.join("SilverPalaceClient.exe").to_string_lossy(),
        });
        assert!(validate_supplied(&env, req.as_object().unwrap()).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn consent_ticket_is_single_use_expiring_and_action_bound() {
        let now = 1_700_000_000_000;
        let ticket = issue_ticket("enable", now, vec![("enabled", json!(false))]);
        assert!(ticket_shape(&ticket, "enable", now + 1).is_ok());
        assert!(ticket_shape(&ticket, "start", now + 1).is_err());
        assert!(consume_ticket(&ticket, "enable", now + 1).is_ok());
        assert!(consume_ticket(&ticket, "enable", now + 1).is_err());
        let expired = issue_ticket("enable", now, vec![("enabled", json!(false))]);
        assert!(consume_ticket(&expired, "enable", now + TICKET_TTL_MS + 1).is_err());
    }

    #[test]
    fn powershell_is_fixed_add_type_and_elevation_is_explicit() {
        assert!(QUERY_SCRIPT.contains("Add-Type"));
        assert!(QUERY_SCRIPT.contains("WTSIsChildSessionsEnabled"));
        assert!(ENABLE_SCRIPT.contains("WTSEnableChildSessions($true)"));
        let outer = enable_outer_command();
        assert!(outer.contains("Start-Process"));
        assert!(outer.contains("-Verb RunAs"));
        assert!(outer.contains("-EncodedCommand"));
        assert!(!ps_encoded("abc").contains(['\'', '"', '`']));
    }
}
