//! Explicit task execution for a verified official ok-sp runtime.
//!
//! Window tasks use only the pinned upstream Python bootstrap and the signed
//! script set verified by `assistant`. Foreground tasks keep the upstream Full
//! client task switches. Runs are never adopted after a launcher restart: only
//! children spawned by this process are managed, in memory.

use super::engine::WriteEnv;
use crate::mods::{has_reparse_ancestor_or_target as unsafe_path, Clock};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const BOOTSTRAP: &str = include_str!("task_bootstrap.py");
const APP: &str = "data/apps/ok-sp";
const EXE: &str = "ok-sp.exe";
const RUNS_DIR: &str = "silver/task-runs";
const SCRIPT_NAMES: [&str; 6] = [
    "activities",
    "child_session",
    "window_combat",
    "window_mode",
    "window_touch",
    "window_vine",
];

static RUN_SEQ: AtomicU64 = AtomicU64::new(0);
static ACTIVE: Mutex<Option<ActiveRun>> = Mutex::new(None);
static HISTORY: Mutex<Vec<Value>> = Mutex::new(Vec::new());

#[derive(Clone, Copy)]
struct TaskReq<'a> {
    task: &'a str,
    mode: &'a str,
    count: u64,
}

struct ActiveRun {
    child: Child,
    task: String,
    mode: String,
    count: u64,
    started_at: u64,
    run_dir: Option<PathBuf>,
    stop_requested: bool,
    poll_error: bool,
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

fn client_task(task: &str) -> Option<&'static str> {
    match task {
        "daily" => Some("DailyUnifiedTask"),
        "coffee" => Some("CoffeeTask"),
        "vine" => Some("VineTask"),
        _ => None,
    }
}

fn parse_task(obj: &Map<String, Value>) -> Result<TaskReq<'_>, &'static str> {
    static ALLOWED: &[&str] = &["action", "task", "mode", "count", "confirmed"];
    if obj.keys().any(|k| !ALLOWED.contains(&k.as_str()))
        || obj.get("confirmed") != Some(&Value::Bool(true))
    {
        return Err("request");
    }
    let task = obj.get("task").and_then(Value::as_str).ok_or("request")?;
    if client_task(task).is_none() {
        return Err("request");
    }
    let mode = obj.get("mode").and_then(Value::as_str).ok_or("request")?;
    if !matches!(mode, "window" | "foreground") {
        return Err("request");
    }
    let count = match obj.get("count") {
        None => 1,
        Some(v) => v
            .as_u64()
            .filter(|n| (1..=99).contains(n))
            .ok_or("request")?,
    };
    Ok(TaskReq { task, mode, count })
}

fn supported_shape(req: TaskReq<'_>) -> bool {
    if req.mode == "foreground" || req.task == "daily" {
        req.count == 1
    } else {
        true
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_scripts(files: &Value) -> bool {
    let Some(obj) = files.as_object() else {
        return false;
    };
    obj.len() == SCRIPT_NAMES.len()
        && SCRIPT_NAMES.iter().all(|name| {
            obj.get(*name)
                .and_then(|v| v.as_str())
                .is_some_and(|source| !source.is_empty() && source.len() <= 2 * 1024 * 1024)
        })
}

fn scripts_bytes(files: &Value) -> Result<Vec<u8>, &'static str> {
    if !valid_scripts(files) {
        return Err("changed");
    }
    serde_json::to_vec(files).map_err(|_| "changed")
}

fn window_args(
    hash: &str,
    req: TaskReq<'_>,
    shipping_exe: &Path,
    scripts: &Path,
    stop: &Path,
) -> Option<Vec<OsString>> {
    if !valid_hash(hash) || req.mode != "window" || !scripts.is_absolute() || !stop.is_absolute() {
        return None;
    }
    let mut args = vec![
        OsString::from("-I"),
        OsString::from("-B"),
        OsString::from("-S"),
        OsString::from("-X"),
        OsString::from("utf8"),
        OsString::from("-c"),
        OsString::from(BOOTSTRAP),
        scripts.as_os_str().to_os_string(),
        OsString::from(hash),
        OsString::from(req.task),
        shipping_exe.as_os_str().to_os_string(),
        stop.as_os_str().to_os_string(),
        OsString::from("auto"),
        OsString::from("attach"),
        OsString::from("window"),
    ];
    if matches!(req.task, "coffee" | "vine") {
        args.push(OsString::from(req.count.to_string()));
        args.push(OsString::from("manual"));
    }
    Some(args)
}

fn foreground_args(task: &str) -> Option<Vec<OsString>> {
    Some(vec![
        OsString::from("-t"),
        OsString::from(client_task(task)?),
    ])
}

fn regular_file(path: &Path) -> Result<bool, &'static str> {
    if !path.is_absolute() || unsafe_path(path) {
        return Err("changed");
    }
    Ok(matches!(fs::symlink_metadata(path), Ok(md) if md.is_file()))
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

fn shipping_exe(env: &WriteEnv) -> Result<PathBuf, &'static str> {
    let game = env.game.as_ref().ok_or("game-not-running")?;
    let exe = game.shipping_exe();
    if regular_file(&exe)? {
        Ok(exe)
    } else {
        Err("changed")
    }
}

fn create_private_dir(path: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

fn create_run_dir(env: &WriteEnv) -> Result<PathBuf, &'static str> {
    if !env.user_data.is_absolute() || unsafe_path(&env.user_data) {
        return Err("changed");
    }
    let base = env.user_data.join(RUNS_DIR);
    fs::create_dir_all(&base).map_err(|_| "io")?;
    if unsafe_path(&base) {
        return Err("changed");
    }
    for _ in 0..64 {
        let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!(
            "run-{}-{}-{}",
            env.clock.now_ms(),
            std::process::id(),
            seq
        ));
        match create_private_dir(&dir) {
            Ok(()) => {
                if unsafe_path(&dir) {
                    return Err("changed");
                }
                return Ok(dir);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("io"),
        }
    }
    Err("io")
}

fn write_scripts(dir: &Path, bytes: &[u8]) -> Result<(), &'static str> {
    let path = dir.join("scripts.json");
    if unsafe_path(&path) {
        return Err("changed");
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|_| "io")?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|_| "io")
}

fn cleanup_run_dir(path: &Path) {
    if !unsafe_path(path) {
        let _ = fs::remove_dir_all(path);
    }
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

fn history_snapshot() -> Vec<Value> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

fn finish_run(run: ActiveRun, finished_at: u64, success: bool, code: Option<i32>) {
    if let Some(dir) = &run.run_dir {
        cleanup_run_dir(dir);
    }
    let reason = if run.stop_requested {
        "stopped"
    } else if success {
        "completed"
    } else {
        "failed"
    };
    let mut record = json!({
        "task": run.task,
        "mode": run.mode,
        "count": run.count,
        "startedAt": run.started_at,
        "finishedAt": finished_at,
        "reason": reason,
    });
    if let Some(code) = code {
        record["exitCode"] = json!(code);
    }
    if let Ok(mut history) = HISTORY.lock() {
        history.insert(0, record);
        history.truncate(15);
    }
}

fn poll_slot(slot: &mut Option<ActiveRun>, now: u64) {
    enum Wait {
        Running,
        Exited { success: bool, code: Option<i32> },
        Error,
    }
    let wait = match slot.as_mut() {
        Some(run) => match run.child.try_wait() {
            Ok(Some(status)) => Wait::Exited {
                success: status.success(),
                code: status.code(),
            },
            Ok(None) => Wait::Running,
            Err(_) => Wait::Error,
        },
        None => Wait::Running,
    };
    match wait {
        Wait::Exited { success, code } => {
            if let Some(run) = slot.take() {
                finish_run(run, now, success, code);
            }
        }
        Wait::Error => {
            if let Some(run) = slot.as_mut() {
                run.poll_error = true;
            }
        }
        Wait::Running => {}
    }
}

fn add_active_fields(out: &mut Value, run: &ActiveRun) {
    out["task"] = json!(run.task.as_str());
    out["mode"] = json!(run.mode.as_str());
    out["count"] = json!(run.count);
    out["startedAt"] = json!(run.started_at);
    if run.stop_requested {
        out["stopping"] = json!(true);
    }
    if run.poll_error {
        out["pollError"] = json!(true);
    }
}

fn availability(env: &WriteEnv) -> Value {
    let state = super::assistant::assistant(env, &json!({"action":"status"}));
    let present = state.get("install").and_then(Value::as_str) == Some("present");
    let api_one = state
        .get("scripts")
        .and_then(|scripts| scripts.get("api"))
        .and_then(Value::as_u64)
        == Some(1);
    let full = state.get("edition").and_then(Value::as_str) == Some("full");
    let non_admin = state.get("restricted").and_then(Value::as_bool) == Some(false);
    let window = present && api_one && non_admin;
    let foreground = window && full;
    json!({
        "daily": {"window": window, "foreground": foreground},
        "coffee": {"window": window, "foreground": foreground},
        "vine": {"window": window, "foreground": foreground},
    })
}

fn status(env: &WriteEnv) -> Value {
    let mut slot = match ACTIVE.lock() {
        Ok(slot) => slot,
        Err(_) => return fail("busy"),
    };
    poll_slot(&mut slot, env.clock.now_ms());
    let admin = env.host.is_elevated();
    let mut out = json!({
        "ok": true,
        "running": slot.is_some(),
        "managed": slot.is_some(),
        "runtime": if slot.is_some() { "verified" } else { "unverified" },
        "restricted": admin,
        "modes": {"foreground": !admin, "window": !admin},
        "history": history_snapshot(),
    });
    if let Some(run) = slot.as_ref() {
        add_active_fields(&mut out, run);
    }
    out
}

fn start_with_runtime(
    env: &WriteEnv,
    root: &Path,
    req: TaskReq<'_>,
) -> Result<Value, &'static str> {
    if cfg!(any(test, feature = "testing")) {
        return Err("unsupported");
    }
    if !env.game_running() {
        return Err("game-not-running");
    }
    if env.host.is_elevated() {
        return Err("admin");
    }
    if !supported_shape(req) {
        return Err("unsupported");
    }
    validate_root(root)?;
    let shipping = shipping_exe(env)?;

    let mut slot = ACTIVE.lock().map_err(|_| "busy")?;
    poll_slot(&mut slot, env.clock.now_ms());
    if slot.is_some() {
        return Err("busy");
    }

    let started_at = env.clock.now_ms();
    let (child, run_dir) = if req.mode == "window" {
        let python = root.join(APP).join("python").join("pythonw.exe");
        if !regular_file(&python)? {
            return Err("changed");
        }
        let python_dir = python.parent().ok_or("changed")?;
        let files = super::assistant::verified_files(root)?;
        let bytes = scripts_bytes(&files)?;
        let hash = sha256_hex(&bytes);
        let dir = create_run_dir(env)?;
        if let Err(code) = write_scripts(&dir, &bytes) {
            cleanup_run_dir(&dir);
            return Err(code);
        }
        let scripts = dir.join("scripts.json");
        let stop = dir.join("stop.request");
        if unsafe_path(&scripts) || unsafe_path(&stop) {
            cleanup_run_dir(&dir);
            return Err("changed");
        }
        let args = match window_args(&hash, req, &shipping, &scripts, &stop) {
            Some(args) => args,
            None => {
                cleanup_run_dir(&dir);
                return Err("changed");
            }
        };
        let child = match spawn_executable(&python, &args, python_dir) {
            Ok(child) => child,
            Err(_) => {
                cleanup_run_dir(&dir);
                return Err("launch");
            }
        };
        (child, Some(dir))
    } else {
        let exe = root.join(EXE);
        if unsafe_path(&exe) {
            return Err("changed");
        }
        if !regular_file(&exe)? {
            return Err("unsupported");
        }
        let args = foreground_args(req.task).ok_or("request")?;
        let child = spawn_executable(&exe, &args, root)?;
        (child, None)
    };

    *slot = Some(ActiveRun {
        child,
        task: req.task.to_string(),
        mode: req.mode.to_string(),
        count: req.count,
        started_at,
        run_dir,
        stop_requested: false,
        poll_error: false,
    });
    let mut out = json!({
        "ok": true,
        "running": true,
        "task": req.task,
        "mode": req.mode,
        "count": req.count,
        "startedAt": started_at,
        "history": history_snapshot(),
    });
    if req.mode == "window" {
        out["stop"] = json!("request-file");
    }
    Ok(out)
}

fn stop_active(env: &WriteEnv, req: Option<TaskReq<'_>>) -> Result<Value, &'static str> {
    let mut slot = ACTIVE.lock().map_err(|_| "busy")?;
    poll_slot(&mut slot, env.clock.now_ms());
    let Some(run) = slot.as_mut() else {
        return Ok(json!({"ok": true, "running": false, "history": history_snapshot()}));
    };
    if let Some(req) = req {
        if run.task != req.task || run.mode != req.mode {
            return Err("busy");
        }
    }
    if run.mode == "foreground" {
        return Err("unsupported");
    }
    let dir = run.run_dir.clone().ok_or("unsupported")?;
    let stop = dir.join("stop.request");
    if unsafe_path(&stop) {
        return Err("changed");
    }
    match OpenOptions::new().write(true).create_new(true).open(&stop) {
        Ok(_) => run.stop_requested = true,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => run.stop_requested = true,
        Err(_) => return Err("io"),
    }
    let mut out = json!({
        "ok": true,
        "running": true,
        "stopping": true,
        "history": history_snapshot(),
    });
    add_active_fields(&mut out, run);
    Ok(out)
}

pub fn tasks(env: &super::engine::WriteEnv, req: &Value) -> Value {
    let obj = match request_object(req) {
        Ok(obj) => obj,
        Err(code) => return fail(code),
    };
    let action = obj.get("action").and_then(Value::as_str).unwrap_or("");
    let result = match action {
        "status" if obj.len() == 1 => Ok(status(env)),
        "start" => {
            if cfg!(any(test, feature = "testing")) {
                Err("unsupported")
            } else {
                match parse_task(obj) {
                    Err(code) => Err(code),
                    Ok(req) => {
                        if !env.game_running() {
                            Err("game-not-running")
                        } else {
                            static START_LOCK: Mutex<()> = Mutex::new(());
                            match START_LOCK.try_lock() {
                                Ok(guard) => {
                                    let result = super::assistant::verified_runtime(env)
                                        .and_then(|root| start_with_runtime(env, &root, req));
                                    drop(guard);
                                    result
                                }
                                Err(_) => Err("busy"),
                            }
                        }
                    }
                }
            }
        }
        "stop" => {
            static ALLOWED: &[&str] = &["action", "task", "mode"];
            if obj.keys().any(|k| !ALLOWED.contains(&k.as_str())) {
                Err("request")
            } else {
                let parsed = if obj.contains_key("task") || obj.contains_key("mode") {
                    match (
                        obj.get("task").and_then(Value::as_str),
                        obj.get("mode").and_then(Value::as_str),
                    ) {
                        (Some(task), Some(mode))
                            if client_task(task).is_some()
                                && matches!(mode, "window" | "foreground") =>
                        {
                            Ok(Some(TaskReq {
                                task,
                                mode,
                                count: 1,
                            }))
                        }
                        _ => Err("request"),
                    }
                } else {
                    Ok(None)
                };
                parsed.and_then(|req| stop_active(env, req))
            }
        }
        _ => Err("request"),
    };
    let mut response = result.unwrap_or_else(fail);
    if matches!(action, "status" | "start" | "stop") {
        response["availability"] = availability(env);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args_text(args: &[OsString]) -> Vec<String> {
        args.iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    fn scripts_fixture() -> Value {
        json!({
            "activities":"print('activities')",
            "child_session":"print('child_session')",
            "window_combat":"print('window_combat')",
            "window_mode":"print('window_mode')",
            "window_touch":"print('window_touch')",
            "window_vine":"print('window_vine')",
        })
    }

    #[test]
    fn parses_only_confirmed_bounded_requests() {
        let good =
            json!({"action":"start","task":"coffee","mode":"window","count":3,"confirmed":true});
        let req = parse_task(good.as_object().unwrap()).unwrap();
        assert_eq!((req.task, req.mode, req.count), ("coffee", "window", 3));
        assert!(supported_shape(req));
        for bad in [
            json!({"action":"start","task":"coffee","mode":"window"}),
            json!({"action":"start","task":"coffee","mode":"window","confirmed":false}),
            json!({"action":"start","task":"bad","mode":"window","confirmed":true}),
            json!({"action":"start","task":"coffee","mode":"window","confirmed":true,"count":100}),
            json!({"action":"start","task":"coffee","mode":"window","confirmed":true,"path":"x"}),
        ] {
            assert!(parse_task(bad.as_object().unwrap()).is_err());
        }
        assert!(!supported_shape(TaskReq {
            task: "daily",
            mode: "window",
            count: 2
        }));
        assert!(!supported_shape(TaskReq {
            task: "coffee",
            mode: "foreground",
            count: 2
        }));
    }

    #[test]
    fn window_args_match_upstream_bootstrap_contract() {
        let hash = "a".repeat(64);
        let shipping = Path::new(
            r"C:\Games\SilverPalace\SilverPalace\Binaries\Win64\SilverPalaceClient-Win64-Shipping.exe",
        );
        let base = if cfg!(windows) {
            r"C:\silver-task-test"
        } else {
            "/silver-task-test"
        };
        let scripts = Path::new(base).join("scripts.json");
        let stop = Path::new(base).join("stop.request");
        let daily = window_args(
            &hash,
            TaskReq {
                task: "daily",
                mode: "window",
                count: 1,
            },
            shipping,
            &scripts,
            &stop,
        )
        .unwrap();
        let text = args_text(&daily);
        assert_eq!(text[..7], ["-I", "-B", "-S", "-X", "utf8", "-c", BOOTSTRAP]);
        assert_eq!(text[7].as_str(), scripts.to_string_lossy().as_ref());
        assert_eq!(text[8], hash);
        assert_eq!(text[9].as_str(), "daily");
        assert_eq!(text[10].as_str(), shipping.to_string_lossy().as_ref());
        assert_eq!(text[11].as_str(), stop.to_string_lossy().as_ref());
        assert_eq!(text[12].as_str(), "auto");
        assert_eq!(text[13].as_str(), "attach");
        assert_eq!(text[14].as_str(), "window");

        let coffee = window_args(
            &hash,
            TaskReq {
                task: "coffee",
                mode: "window",
                count: 4,
            },
            shipping,
            &scripts,
            &stop,
        )
        .unwrap();
        let text = args_text(&coffee);
        assert_eq!(text[15].as_str(), "4");
        assert_eq!(text[16].as_str(), "manual");
        assert!(window_args(
            "bad",
            TaskReq {
                task: "daily",
                mode: "window",
                count: 1
            },
            shipping,
            &scripts,
            &stop,
        )
        .is_none());
    }

    #[test]
    fn foreground_args_and_script_validation_are_fixed() {
        assert_eq!(
            args_text(&foreground_args("vine").unwrap()),
            ["-t", "VineTask"]
        );
        let files = scripts_fixture();
        let bytes = scripts_bytes(&files).unwrap();
        assert_eq!(bytes, serde_json::to_vec(&files).unwrap());
        assert_eq!(sha256_hex(&bytes), format!("{:x}", Sha256::digest(&bytes)));
        let mut missing = files.as_object().unwrap().clone();
        missing.remove("window_mode");
        assert!(!valid_scripts(&Value::Object(missing)));
        assert!(scripts_bytes(&json!({"window_mode":"print(1)"})).is_err());
    }

    #[test]
    fn status_no_install_and_malformed_action_fail_closed() {
        let root = std::env::temp_dir().join(format!(
            "tasks-status-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir(&root).unwrap();
        let host = crate::host::RecordingHost::new();
        let ctx = crate::readers::Ctx {
            user_data: root.clone(),
            game: None,
        };
        let env = WriteEnv::new(&ctx, &host);
        let out = tasks(&env, &json!({"action":"status"}));
        assert_eq!(out.get("ok").and_then(Value::as_bool), Some(true));
        let availability = out.get("availability").and_then(|v| v.as_object()).unwrap();
        for task in ["daily", "coffee", "vine"] {
            let modes = availability.get(task).and_then(|v| v.as_object()).unwrap();
            assert_eq!(modes.get("window").and_then(Value::as_bool), Some(false));
            assert_eq!(
                modes.get("foreground").and_then(Value::as_bool),
                Some(false)
            );
        }
        for bad in [
            json!({}),
            json!({"action":1}),
            json!({"action":"status","extra":true}),
            json!({"action":"start"}),
        ] {
            let out = tasks(&env, &bad);
            assert_eq!(out.get("ok").and_then(Value::as_bool), Some(false));
        }
        let _ = fs::remove_dir(&root);
    }
}
