//! Host seam: every side effect outside the fixture filesystem (dialogs,
//! process spawn / ShellExecute, registry, shortcuts, elevation, recycle bin,
//! app quit, network) goes through this one injectable trait, so differential
//! tests can record and compare side effects instead of executing them.
//!
//! The production implementation lives in the app crate (needs tauri for
//! dialogs). `RecordingHost` is the fake used in `testing` builds: it records
//! every call to a JSON-lines file and returns scripted answers.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HostCall {
    pub op: String,
    pub args: serde_json::Value,
}

#[derive(Debug, Clone)]
pub enum HostError {
    Failed(String),
    Cancelled,
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Failed(m) => write!(f, "{}", m),
            HostError::Cancelled => write!(f, "cancelled"),
        }
    }
}

pub type HostResult<T> = Result<T, HostError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnRequest {
    pub exe: String,
    pub args: Vec<String>,
    pub elevated: bool,
    pub wait: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OpenTargetKind {
    /// open a file or folder in the file manager, selecting the item
    ShowInFolder,
    /// open a folder as a folder window
    OpenFolder,
    /// open a file with its default application
    OpenFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpawnCaptureRequest {
    pub exe: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub timeout_ms: u64,
}

/// stdout + real exit code (Electron execFile/spawn close semantics: the
/// powershell shims signal UAC-cancelled as exit 3, other failures exit 2).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpawnCaptureOut {
    pub stdout: String,
    pub code: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenTarget {
    pub path: PathBuf,
    pub kind: OpenTargetKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PickOptions {
    pub title: String,
    pub filters: Vec<(String, Vec<String>)>,
    pub default_path: Option<PathBuf>,
    pub multi: bool,
    pub directory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SaveOptions {
    pub title: String,
    pub default_name: String,
    pub filters: Vec<(String, Vec<String>)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmOptions {
    pub title: String,
    pub message: String,
    pub detail: String,
    pub buttons: Vec<String>,
    pub default_index: usize,
    pub cancel_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutSpec {
    /// full path of the .lnk to create
    pub link_path: PathBuf,
    pub target: PathBuf,
    pub args: String,
    pub working_dir: PathBuf,
    pub icon: Option<PathBuf>,
    pub description: String,
}

mod feedback_dialog;

pub trait Host: Send + Sync {
    /// show item in file manager / open folder / open file.
    fn open_target(&self, target: &OpenTarget) -> HostResult<()>;
    /// open an https URL in the default browser (allowlist enforced by caller).
    fn open_url(&self, url: &str) -> HostResult<()>;
    /// file/folder picker dialog; None = cancelled.
    fn pick(&self, opts: &PickOptions) -> HostResult<Option<Vec<PathBuf>>>;
    /// Show an explicit Save As dialog and return None on cancellation. Kept
    /// distinct from open/multi-select pickers. No fallback directory.
    fn save_feedback_zip(&self, _default_name: &str) -> HostResult<Option<PathBuf>> {
        Err(HostError::Failed("feedback Save As is not supported by this host".into()))
    }
    /// save-file dialog; None = cancelled. RealHost uses the default
    /// (no interactive dialog available outside the tauri shell).
    fn save_file(&self, opts: &SaveOptions) -> HostResult<Option<PathBuf>> {
        let _ = opts;
        Ok(None)
    }
    /// modal confirm/message box; returns the pressed button index.
    fn confirm(&self, opts: &ConfirmOptions) -> HostResult<usize>;
    /// spawn a process. In tests this is never real.
    fn spawn(&self, req: &SpawnRequest) -> HostResult<Option<i32>>;
    /// spawn capturing stdout, with extra environment variables (Electron
    /// `execFile(..., {env})`). Default: unsupported — implementors that can
    /// spawn override it; the recording fake records and scripts it.
    fn spawn_capture(&self, req: &SpawnCaptureRequest) -> HostResult<SpawnCaptureOut> {
        let _ = req;
        Err(HostError::Failed("spawn-capture-unsupported".into()))
    }
    /// read an HKCU registry value (registry writes are never silent: they go
    /// through spawn of reg.exe in Electron and are recorded here the same way).
    fn registry_read(&self, key: &str, value: &str) -> HostResult<Option<String>>;
    /// create a .lnk shortcut.
    fn create_shortcut(&self, spec: &ShortcutSpec) -> HostResult<()>;
    /// quit the application.
    fn quit(&self, exit_code: i32) -> HostResult<()>;
    /// move a path to the recycle bin.
    fn trash(&self, path: &Path) -> HostResult<()>;
    /// whether the process runs elevated (Electron `ya()`: fltmc succeeds).
    fn is_elevated(&self) -> bool;
}

/// Recording fake for testing builds. Records every call as a JSON line into
/// the file named by `SLN_HOST_LOG` (or memory only when unset). Answers are
/// scripted per-op through `script`.
pub struct RecordingHost {
    pub calls: Mutex<Vec<HostCall>>,
    /// op name -> scripted JSON answer
    pub script: Mutex<std::collections::HashMap<String, serde_json::Value>>,
}

impl RecordingHost {
    pub fn new() -> Self {
        let h = RecordingHost {
            calls: Mutex::new(Vec::new()),
            script: Mutex::new(std::collections::HashMap::new()),
        };
        // SLN_HOST_SCRIPT: json object mapping op -> scripted answer, used by the
        // differential harness to pin outcomes (e.g. spawn failures for probes).
        if let Some(fp) = crate::testenv::var("SLN_HOST_SCRIPT") {
            if let Ok(text) = std::fs::read_to_string(&fp) {
                if let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&text) {
                    let mut guard = h.script.lock().unwrap();
                    for (k, v) in map {
                        guard.insert(k, v);
                    }
                }
            }
        }
        h
    }

    pub fn with_script(op: &str, answer: serde_json::Value) -> Self {
        let h = Self::new();
        h.script.lock().unwrap().insert(op.to_string(), answer);
        h
    }

    fn record(&self, op: &str, args: serde_json::Value) {
        let call = HostCall { op: op.to_string(), args };
        if let Ok(line) = serde_json::to_string(&call) {
            if let Some(log) = crate::testenv::var("SLN_HOST_LOG") {
                if !log.is_empty() {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
                        let _ = writeln!(f, "{}", line);
                    }
                }
            }
        }
        self.calls.lock().unwrap().push(call);
    }

    fn answer(&self, op: &str) -> Option<serde_json::Value> {
        self.script.lock().unwrap().get(op).cloned()
    }

    pub fn recorded(&self) -> Vec<HostCall> {
        self.calls.lock().unwrap().clone()
    }
}

impl Default for RecordingHost {
    fn default() -> Self {
        Self::new()
    }
}

impl Host for RecordingHost {
    fn save_feedback_zip(&self, default_name: &str) -> HostResult<Option<PathBuf>> {
        self.record("save_feedback_zip", serde_json::json!({"defaultName": default_name}));
        match self.answer("save_feedback_zip") {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(serde_json::Value::String(s)) if !s.is_empty() => Ok(Some(PathBuf::from(s))),
            _ => Err(HostError::Failed("invalid feedback picker response".into())),
        }
    }
    fn open_target(&self, target: &OpenTarget) -> HostResult<()> {
        self.record("open_target", serde_json::to_value(target).unwrap());
        Ok(())
    }
    fn open_url(&self, url: &str) -> HostResult<()> {
        self.record("open_url", serde_json::json!({ "url": url }));
        Ok(())
    }
    fn pick(&self, opts: &PickOptions) -> HostResult<Option<Vec<PathBuf>>> {
        self.record("pick", serde_json::to_value(opts).unwrap());
        match self.answer("pick") {
            Some(serde_json::Value::Null) => Ok(None),
            Some(v) => {
                let paths: Vec<PathBuf> = v
                    .as_array()
                    .map(|a| a.iter().filter_map(|p| p.as_str().map(PathBuf::from)).collect())
                    .unwrap_or_default();
                if paths.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(paths))
                }
            }
            None => Ok(None),
        }
    }
    fn confirm(&self, opts: &ConfirmOptions) -> HostResult<usize> {
        self.record("confirm", serde_json::to_value(opts).unwrap());
        match self.answer("confirm").and_then(|v| v.as_u64()) {
            Some(i) => Ok(i as usize),
            None => Ok(opts.default_index),
        }
    }
    fn save_file(&self, opts: &SaveOptions) -> HostResult<Option<PathBuf>> {
        self.record("save_file", serde_json::to_value(opts).unwrap());
        match self.answer("save_file") {
            Some(serde_json::Value::String(s)) if !s.is_empty() => Ok(Some(PathBuf::from(s))),
            _ => Ok(None),
        }
    }
    fn spawn(&self, req: &SpawnRequest) -> HostResult<Option<i32>> {
        self.record("spawn", serde_json::to_value(req).unwrap());
        match self.answer("spawn") {
            Some(serde_json::Value::Object(map)) => {
                let exe = req.exe.rsplit(['\\', '/']).next().unwrap_or(&req.exe).to_lowercase();
                if let Some(v) = map.get(&exe).or_else(|| map.get("*")) {
                    if v.is_null() {
                        return Err(HostError::Failed("spawn-failed".into()));
                    }
                    return Ok(v.as_i64().map(|c| c as i32).or(Some(0)));
                }
                Ok(Some(0))
            }
            Some(v) => match v.as_i64() {
                Some(c) => Ok(Some(c as i32)),
                None => Ok(Some(0)),
            },
            None => Ok(Some(0)),
        }
    }
    fn spawn_capture(&self, req: &SpawnCaptureRequest) -> HostResult<SpawnCaptureOut> {
        self.record("spawn_capture", serde_json::to_value(req).unwrap());
        match self.answer("spawn_capture") {
            Some(v) => Ok(SpawnCaptureOut {
                stdout: v.get("stdout").and_then(|s| s.as_str()).unwrap_or("").to_string(),
                code: v.get("code").and_then(|c| c.as_i64()).unwrap_or(0) as i32,
            }),
            None => Ok(SpawnCaptureOut { stdout: String::new(), code: 0 }),
        }
    }
    fn registry_read(&self, key: &str, value: &str) -> HostResult<Option<String>> {
        self.record("registry_read", serde_json::json!({ "key": key, "value": value }));
        match self.answer("registry_read").and_then(|v| v.as_str().map(|s| s.to_string())) {
            Some(s) => Ok(Some(s)),
            None => Ok(None),
        }
    }
    fn create_shortcut(&self, spec: &ShortcutSpec) -> HostResult<()> {
        self.record("create_shortcut", serde_json::to_value(spec).unwrap());
        Ok(())
    }
    fn quit(&self, exit_code: i32) -> HostResult<()> {
        self.record("quit", serde_json::json!({ "exit_code": exit_code }));
        Ok(())
    }
    fn trash(&self, path: &Path) -> HostResult<()> {
        self.record("trash", serde_json::json!({ "path": path.to_string_lossy() }));
        // the fake physically moves the file into a per-test bin so tree-diff
        // scenarios observe the same disappearance as the real recycle bin
        if path.exists() {
            let bin = std::env::temp_dir().join("sln-host-trash");
            let _ = std::fs::create_dir_all(&bin);
            let name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
            let mut target = bin.join(&name);
            let mut i = 0;
            while target.exists() {
                i += 1;
                target = bin.join(format!("{}-{}", i, name.to_string_lossy()));
            }
            std::fs::rename(path, &target).map_err(|e| HostError::Failed(e.to_string()))?;
        }
        Ok(())
    }
    fn is_elevated(&self) -> bool {
        self.record("is_elevated", serde_json::json!({}));
        self.answer("is_elevated").and_then(|v| v.as_bool()).unwrap_or(false)
    }
}


/// Real host: performs actual shell operations. Used in production builds.
pub struct RealHost;

/// Canonicalize a browser-bound URL (oracle `new URL().href` semantics) or
/// fail: control chars, backslash, `"`, `<`, `>`, backtick and non-http(s)
/// schemes are rejected; spaces canonicalize to %20 and `'` passes through.
fn validate_open_url(url: &str) -> HostResult<String> {
    if url.trim().is_empty() {
        return Err(HostError::Failed("invalid url".into()));
    }
    crate::net::canonical_href(url).ok_or_else(|| HostError::Failed("invalid url".into()))
}

/// Validate a path destined for explorer.exe: reject empty/control chars, UNC
/// paths (\\server\share triggers outbound SMB/NTLM authentication or launches
/// remote shares), flag injection on non-select paths, and comma/quote injection
/// that can split the `/select,<path>` argument.
fn validate_open_target_path(kind: &OpenTargetKind, path: &str) -> HostResult<()> {
    if path.is_empty() || path.chars().any(|c| c.is_control()) {
        return Err(HostError::Failed("invalid path".into()));
    }
    // Reject UNC paths (\\server\share, //server/share) so explorer.exe never
    // triggers outbound SMB/NTLM authentication or launches remote shares.
    if path.starts_with("\\\\") || path.starts_with("//") {
        return Err(HostError::Failed("invalid path".into()));
    }
    // non-select paths are passed bare to explorer.exe: a leading '/' would be
    // parsed as an explorer flag (flag injection), so reject it there.
    if *kind != OpenTargetKind::ShowInFolder && path.starts_with('/') {
        return Err(HostError::Failed("invalid path".into()));
    }
    // ShowInFolder uses `/select,"<path>"`: the quotes protect commas and
    // spaces from explorer's argument splitting; `"` itself cannot occur in a
    // Windows path, so a quote means the caller is injecting — keep rejecting it.
    if *kind == OpenTargetKind::ShowInFolder && path.contains('"') {
        return Err(HostError::Failed("invalid path".into()));
    }
    Ok(())
}

/// PowerShell 5.1 single-quoted literal. Besides ASCII `'`, PowerShell also treats
/// the Unicode curly single quotes U+2018/U+2019/U+201A/U+201B as string delimiters,
/// so those are emitted as `'+[char]0xXXXX+'` concatenations to prevent breakout.
fn ps_single_quoted(s: &str) -> HostResult<String> {
    if s.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return Err(HostError::Failed("invalid control character in shortcut spec".into()));
    }
    use std::fmt::Write as _;
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => {
                let _ = write!(out, "'+[char]0x{:04x}+'", c as u32);
            }
            _ => out.push(c),
        }
    }
    out.push('\'');
    Ok(out)
}

impl Host for RealHost {
    fn save_feedback_zip(&self, default_name: &str) -> HostResult<Option<PathBuf>> {
        feedback_dialog::choose(default_name)
    }
    fn open_target(&self, target: &OpenTarget) -> HostResult<()> {
        let path = target.path.to_string_lossy().to_string();
        validate_open_target_path(&target.kind, &path)?;
        let mut cmd = std::process::Command::new("explorer.exe");
        match target.kind {
            OpenTargetKind::ShowInFolder => {
                // raw_arg: `.args()` would strip the quotes explorer.exe needs
                // around a comma/space-bearing path (Windows paths cannot
                // contain `"`, which validation rejects, so this can't inject).
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.raw_arg(format!("/select,\"{}\"", path));
                }
                #[cfg(not(target_os = "windows"))]
                {
                    cmd.arg(format!("/select,{}", path));
                }
            }
            _ => {
                cmd.arg(path);
            }
        }
        cmd.spawn().map_err(|e| HostError::Failed(e.to_string()))?;
        Ok(())
    }
    fn open_url(&self, url: &str) -> HostResult<()> {
        // rundll32 url.dll,FileProtocolHandler receives the URL as a plain
        // argv entry (no shell interpolation), so `'` is harmless; the
        // canonical href carries %20 for spaces.
        let canonical = validate_open_url(url)?;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &canonical])
            .spawn()
            .map_err(|e| HostError::Failed(e.to_string()))?;
        Ok(())
    }
    fn pick(&self, _opts: &PickOptions) -> HostResult<Option<Vec<PathBuf>>> {
        Ok(None)
    }
    fn confirm(&self, opts: &ConfirmOptions) -> HostResult<usize> {
        Ok(opts.default_index)
    }
    fn spawn(&self, req: &SpawnRequest) -> HostResult<Option<i32>> {
        let mut cmd = std::process::Command::new(&req.exe);
        cmd.args(&req.args);
        if req.wait {
            let st = cmd.status().map_err(|e| HostError::Failed(e.to_string()))?;
            Ok(st.code())
        } else {
            cmd.spawn().map_err(|e| HostError::Failed(e.to_string()))?;
            Ok(Some(0))
        }
    }
    fn spawn_capture(&self, req: &SpawnCaptureRequest) -> HostResult<SpawnCaptureOut> {
        use std::io::Read;
        use std::process::Stdio;
        let mut cmd = std::process::Command::new(&req.exe);
        cmd.args(&req.args).envs(req.env.iter().cloned()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| HostError::Failed(e.to_string()))?;
        let mut stdout = child.stdout.take().ok_or_else(|| HostError::Failed("no stdout".into()))?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(req.timeout_ms.max(1));
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
        loop {
            match stdout.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&tmp[..n]),
                Err(_) => break,
            }
            if std::time::Instant::now() > deadline {
                let _ = child.kill();
                break;
            }
        }
        let st = child.wait().ok();
        Ok(SpawnCaptureOut {
            stdout: String::from_utf8_lossy(&buf).to_string(),
            code: st.and_then(|c| c.code()).unwrap_or(-1),
        })
    }
    fn registry_read(&self, key: &str, value: &str) -> HostResult<Option<String>> {
        // an empty value name means "dump the whole key" (Electron semantics:
        // execFileSync("reg.exe", ["query", key]) and inspect the full output).
        let out = if value.is_empty() {
            std::process::Command::new("reg.exe")
                .args(["query", key])
                .output()
                .map_err(|e| HostError::Failed(e.to_string()))?
        } else {
            std::process::Command::new("reg.exe")
                .args(["query", key, "/v", value])
                .output()
                .map_err(|e| HostError::Failed(e.to_string()))?
        };
        if !out.status.success() {
            return Ok(None);
        }
        let text = String::from_utf8_lossy(&out.stdout);
        if value.is_empty() {
            return Ok(Some(text.to_string()));
        }
        for line in text.lines() {
            let t = line.trim();
            if t.to_lowercase().starts_with(&value.to_lowercase()) {
                if let Some(pos) = t.rfind("  ") {
                    let v = t[pos..].trim();
                    if !v.is_empty() {
                        return Ok(Some(v.to_string()));
                    }
                }
            }
        }
        Ok(None)
    }
    fn create_shortcut(&self, spec: &ShortcutSpec) -> HostResult<()> {
        let icon = spec.icon.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let ps = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({});$s.TargetPath={};$s.Arguments={};$s.WorkingDirectory={};$s.IconLocation={};$s.Save()",
            ps_single_quoted(&spec.link_path.to_string_lossy())?,
            ps_single_quoted(&spec.target.to_string_lossy())?,
            ps_single_quoted(&spec.args)?,
            ps_single_quoted(&spec.working_dir.to_string_lossy())?,
            ps_single_quoted(&icon)?,
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps])
            .status()
            .map_err(|e| HostError::Failed(e.to_string()))?;
        Ok(())
    }
    fn quit(&self, exit_code: i32) -> HostResult<()> {
        std::process::exit(exit_code);
    }
    fn trash(&self, path: &Path) -> HostResult<()> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows::Win32::UI::Shell::{SHFileOperationW, SHFILEOPSTRUCTW};
            let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
            wide.push(0);
            wide.push(0);
            let mut op: SHFILEOPSTRUCTW = unsafe { std::mem::zeroed() };
            op.wFunc = 0x3; // FO_DELETE
            op.pFrom = windows::core::PCWSTR(wide.as_ptr());
            op.fFlags = 0x40 | 0x10 | 0x4; // ALLOWUNDO|NOCONFIRMATION|SILENT
            let rc = unsafe { SHFileOperationW(&mut op) };
            if rc != 0 {
                return Err(HostError::Failed(format!("recycle bin failed ({})", rc)));
            }
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = path;
            Err(HostError::Failed("trash unsupported".into()))
        }
    }
    fn is_elevated(&self) -> bool {
        // Electron ya(): `fltmc` requires admin; a clean exit means elevated.
        std::process::Command::new("fltmc")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|st| st.success())
            .unwrap_or(false)
    }
}

/// Pick the host for this process: recording fake when SLN_HOST_LOG is set,
/// real host otherwise.
pub fn select_host() -> Box<dyn Host> {
    if crate::testenv::var("SLN_HOST_LOG").is_some() {
        Box::new(RecordingHost::new())
    } else {
        Box::new(RealHost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recording_host_records_and_scripts() {
        let h = RecordingHost::with_script("confirm", serde_json::json!(1));
        let opts = ConfirmOptions {
            title: "t".into(),
            message: "m".into(),
            detail: String::new(),
            buttons: vec!["a".into(), "b".into()],
            default_index: 0,
            cancel_index: 1,
        };
        assert_eq!(h.confirm(&opts).unwrap(), 1);
        let rec = h.recorded();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].op, "confirm");
        assert_eq!(rec[0].args["title"], "t");
    }

    #[test]
    fn recording_host_trash_moves_file() {
        let dir = std::env::temp_dir().join(format!("sln-hosttest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.txt");
        std::fs::write(&f, b"x").unwrap();
        let h = RecordingHost::new();
        h.trash(&f).unwrap();
        assert!(!f.exists());
        let rec = h.recorded();
        assert_eq!(rec[0].op, "trash");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_host_open_url_rejects_non_http_and_control_chars() {
        assert!(validate_open_url("https://example.com/a?b=1").is_ok());
        assert!(validate_open_url("HTTP://example.com").is_ok());
        for bad in [
            "",
            "file:///C:/Windows/System32/calc.exe",
            r"\\evil\share\payload.exe",
            "cmd.exe",
            "javascript:alert(1)",
            "https://example.com/\ncalc.exe",
        ] {
            assert!(matches!(RealHost.open_url(bad), Err(HostError::Failed(_))), "rejected: {:?}", bad);
        }
    }

    #[test]
    fn open_target_path_accepts_comma_space_vietnamese_rejects_quote_unc() {
        // commas and spaces are legal, common in mod names, and must pass
        for good in [
            r"C:\Games\Silver Palace\Của tôi, test mod",
            r"D:\mods\pack, v2 final\x.pak",
        ] {
            assert!(validate_open_target_path(&OpenTargetKind::ShowInFolder, good).is_ok(), "accepted: {:?}", good);
        }
        // quotes cannot occur in real Windows paths -> injection
        assert!(validate_open_target_path(&OpenTargetKind::ShowInFolder, "C:\\a\\\",calc.exe").is_err());
        // UNC still rejected for every kind
        assert!(validate_open_target_path(&OpenTargetKind::ShowInFolder, r"\\evil\share\x").is_err());
        // control chars rejected
        assert!(validate_open_target_path(&OpenTargetKind::ShowInFolder, "C:\\a\nb").is_err());
    }
    #[test]
    fn ps_single_quoted_escapes_ascii_and_unicode_quotes_and_rejects_controls() {
        assert_eq!(ps_single_quoted("C:\\Games\\Silver").unwrap(), "'C:\\Games\\Silver'");
        assert_eq!(ps_single_quoted("O'Brien").unwrap(), "'O''Brien'");
        assert_eq!(ps_single_quoted("a\u{2019};calc").unwrap(), "'a'+[char]0x2019+';calc'");
        assert!(ps_single_quoted("a\nb").is_err());
        assert!(ps_single_quoted("a\rb").is_err());
        assert!(ps_single_quoted("a\0b").is_err());
    }
}
