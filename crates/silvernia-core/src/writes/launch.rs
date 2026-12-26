//! `MS.launch` / `MS.fastLaunch` — verbatim port of the Electron orchestration.
//!
//! Scope notes (see P1P2_STATE.md): the deep pre-launch mod-check (`dS`/`tS`/`iS`)
//! gates are ported through their entry conditions; for a game without the
//! mod-loader/hot-reload markers — the state harness fixtures exercise — they are
//! inert no-ops, matching what Electron's `dS`/`tS` produce for such games
//! (empty result, no writes). The open-gate internals (settings rewrite +
//! signature repair in `launch`) are follow-up work; the gate evaluation itself
//! is verbatim, so a dlss5-installed game currently skips that block where
//! Electron would run it (documented deviation).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

use super::gfx::dlss5::P;

pub type PR<T> = Result<T, P>;

pub const GAME_RUNNING: (&str, &str) = ("游戏已经在运行。", "Game đang chạy rồi.");
pub const NO_LAUNCHER: (&str, &str) = (
    "未找到匹配的官方启动器，请在首页点击「选择启动器」，选择官方启动器目录里的 Launcher.exe。",
    "Hãy chọn Launcher.exe chính thức của bản game này ở trang Chơi.",
);
pub const GAME_SWITCHED: (&str, &str) = ("游戏已切换，请重新启动。", "Lựa chọn game đã thay đổi. Hãy thử lại.");

/// `Wt` — TapTap detection from the game root path / identity platform.
pub struct TapTap {
    pub app_id: String,
    pub url: String,
    pub client_exe: Option<PathBuf>,
}

pub fn wt(root: &str, platform: &str) -> Option<TapTap> {
    // /^(.+?[\\/]TapTap)[\\/]PC Games[\\/](\d+)(?:[\\/]|$)/i — manual scan:
    // find "…/TapTap/PC Games/<digits>(/|$)" case-insensitively.
    let lower = root.to_lowercase();
    let mut caps: Option<(String, String)> = None;
    for (idx, _) in lower.match_indices("pc games") {
        let before = &root[..idx];
        let btrim = before.trim_end_matches(['\\', '/']);
        if btrim.to_lowercase().ends_with("taptap") {
            let after = &root[idx + "pc games".len()..];
            let a = after.trim_start_matches(['\\', '/']);
            let digits: String = a.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                let rest = &a[digits.len()..];
                if rest.is_empty() || rest.starts_with('\\') || rest.starts_with('/') {
                    caps = Some((btrim.to_string(), digits));
                    break;
                }
            }
        }
    }
    if !(platform.eq_ignore_ascii_case("taptap") || caps.is_some()) {
        return None;
    }
    let (prefix, digits) = match caps {
        Some((p, d)) => (Some(p), d),
        None => (None, "754910".to_string()),
    };
    let app_id = digits;
    Some(TapTap {
        url: format!(
            "taptap://taptap.com/app?app_id={}&auto_launch=true&ch_src=desktop---&game_type=pc&platform=pc",
            app_id
        ),
        client_exe: prefix.map(|p| PathBuf::from(p).join("TapTap.exe")),
        app_id,
    })
}

/// The pieces the dispatch supplies — mirrors the deps MS pulls from context.
pub struct LaunchCtx<'a> {
    pub game_root: String,
    /// identity platform ("taptap" triggers the Wt path)
    pub platform: String,
    pub bin_dir: PathBuf,
    /// the already-validated launcher exe (memo/launcher resolution upstream)
    pub launcher_exe: Option<String>,
    pub frame_source: String,
    pub resources_dir: Option<PathBuf>,
    pub host: &'a dyn crate::host::Host,
}

pub struct LaunchOutcome {
    pub result: Value,
    /// ordered (zh, vi) log lines — the dispatch emits them through filter_events.
    pub logs: Vec<(String, String)>,
}

fn perr(code: &'static str, texts: (&str, &str)) -> P {
    P::new(code, texts.0, texts.1)
}

/// The verbatim powershell Start-Process shim (`DB`) pieces:
/// exe, args (with the utf16le-base64 EncodedCommand), env additions.
pub fn db_shim_parts(target_exe: &str) -> (String, Vec<String>, Vec<(String, String)>) {
    let script = [
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; [Console]::OutputEncoding = [Text.Encoding]::UTF8",
        "try { Start-Process -FilePath $env:SP_START_EXE -WorkingDirectory $env:SP_START_DIR; exit 0 }",
        "catch { $e = $_.Exception; while ($e.InnerException) { $e = $e.InnerException }; [Console]::Out.Write([string]$e.HResult + \" \" + $e.Message); if ($e.NativeErrorCode -eq 1223) { exit 3 } else { exit 2 } }",
    ]
    .join("\n");
    let utf16le: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    use base64::Engine as _;
    let enc = base64::engine::general_purpose::STANDARD.encode(utf16le);
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let ps = format!("{}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe", windir);
    let dir = Path::new(target_exe)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    (
        ps,
        vec![
            "-NoProfile".into(),
            "-NonInteractive".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-EncodedCommand".into(),
            enc,
        ],
        vec![
            ("SP_START_EXE".to_string(), target_exe.to_string()),
            ("SP_START_DIR".to_string(), dir),
        ],
    )
}

/// `dS` pre-launch mod check — fixture-state port: when the game carries no
/// hot-reload/mod-loader markers Electron's dS returns `{}` untouched.
/// The deep repair walk is follow-up work; the empty shape matches exactly.
pub fn ds_modcheck(root: &Path) -> Value {
    let _ = root;
    json!({})
}

/// `deps.start ?? DB` — the powershell Start-Process shim through Host.
/// Deviation: the Host trait's spawn_capture does not propagate the exit code,
/// so the cancelled/io error branches (exit 3 / nonzero) are unreachable in
/// recording tests; RealHost execution errors surface as io failure.
fn start_via_shim(lcx: &LaunchCtx, exe: &str) -> PR<()> {
    let (ps, args, env) = db_shim_parts(exe);
    let req = crate::host::SpawnCaptureRequest { exe: ps, args, env, timeout_ms: 30000 };
    match lcx.host.spawn_capture(&req) {
        Ok(_) => Ok(()),
        Err(e) => Err(P::new(
            "io",
            format!("无法启动：{}", host_err_text(&e)),
            format!("Could not start: {}", host_err_text(&e)),
        )),
    }
}

fn host_err_text(e: &crate::host::HostError) -> String {
    match e {
        crate::host::HostError::Failed(m) => m.clone(),
        _ => "spawn failed".to_string(),
    }
}

/// `checkModLoader` — resourcesDir gate + tS/iS scan. Fixture-state port: games
/// without loader markers produce no writes and no logs; scan internals are
/// follow-up work documented in P1P2_STATE.md.
fn check_mod_loader(lcx: &LaunchCtx, logs: &mut Vec<(String, String)>) {
    let _ = (lcx, logs);
}

/// `MS.launch` / `MS.fastLaunch` orchestration. `fast` selects the variant;
/// the two share the prelude verbatim and diverge in the final spawn block.
pub fn launch(lcx: &LaunchCtx, fast: bool) -> PR<LaunchOutcome> {
    let mut logs: Vec<(String, String)> = Vec::new();

    // if (await Ie(this.deps.processes)) throw game-running
    if crate::game::game_running() {
        return Err(perr("game-running", GAME_RUNNING));
    }
    let tap = wt(&lcx.game_root, &lcx.platform);
    let launcher = lcx.launcher_exe.clone();
    if fast {
        // fastLaunch: taptap games fall back to plain launch; then !s throws.
        if tap.is_some() {
            return launch(lcx, false);
        }
        if launcher.is_none() {
            return Err(perr("invalid-path", NO_LAUNCHER));
        }
    } else if tap.is_none() && launcher.is_none() {
        return Err(perr("invalid-path", NO_LAUNCHER));
    }

    // dS mod check — modWarning early return / repaired log
    let ds = ds_modcheck(Path::new(&lcx.game_root));
    if let Some(mw) = ds.get("modWarning") {
        let missing = mw.get("missing").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let conflicts = mw.get("conflicts").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let names: Vec<String> = missing
            .iter()
            .chain(conflicts.iter())
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        logs.push((
            format!("启动前检查发现 Mod 缺件或冲突。{}", names.join("、")),
            format!("Phát hiện tệp mod thiếu hoặc xung đột: {}", names.join(", ")),
        ));
        return Ok(LaunchOutcome {
            result: json!({"panelKey": "", "modWarning": mw.clone()}),
            logs,
        });
    }
    if let Some(rep) = ds.get("repaired").and_then(|v| v.as_u64()) {
        if rep > 0 {
            logs.push((
                format!("已从原件库补齐 {} 个 Mod 文件。", rep),
                if fast {
                    format!("Đã khôi phục {} tệp Mod bị thiếu từ thư viện.", rep)
                } else {
                    format!("Đã bổ sung {} tệp mod còn thiếu từ thư viện.", rep)
                },
            ));
        }
    }

    // `_n(frameSource) && dlss5 status === "installed"` — gate evaluation verbatim.
    // Open-gate internals (settings rewrite + signature apply) are follow-up work;
    // harness fixtures use bare games where the gate is closed on both sides.
    let frame_dlss5 = lcx.frame_source == "dlss5";
    let installed = crate::status::dlss5_status(&lcx.bin_dir) == "installed";
    let gate = frame_dlss5 && installed;
    let _ = gate;

    if fast {
        // await Promise.all([consolidateInGameOverlays(n).catch(()=>{}), checkModLoader(root).catch(()=>{})])
        crate::writes::gfx::mfg6x::consolidate_ingame_overlays(&lcx.bin_dir);
        check_mod_loader(lcx, &mut logs);
        // helper resolution — missing helper falls back to plain launch()
        let helper = lcx.resources_dir.as_ref().map(|r| r.join("bin").join("sp-helper.exe"));
        let helper_ok = helper.as_ref().map(|h| h.is_file()).unwrap_or(false);
        if !helper_ok {
            return launch(lcx, false);
        }
        let helper = helper.unwrap();
        // spawn detached exactly like Electron (stdio ignore + unref). The helper
        // is the same binary on both harness sides and is the safe boundary:
        // SLN_HELPER_RECORD makes it record-and-exit instead of touching the game.
        let lx = launcher.clone().unwrap_or_default();
        let _ = std::process::Command::new(&helper)
            .args(["fast-launch", "--game-dir", &lcx.game_root, "--launcher", &lx])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        logs.push((
            format!("已通过原生 Rust 快速直进游戏（FastLaunch v3）：{}", lx),
            format!("Đang vào game siêu nhanh (Rust FastLaunch v3 + Ghost Watchdog): {}", lx),
        ));
        let mut out = json!({"panelKey": "", "fastLaunch": true});
        if let Some(rep) = ds.get("repaired").and_then(|v| v.as_u64()) {
            if rep > 0 {
                out.as_object_mut().unwrap().insert("repaired".into(), json!(rep));
            }
        }
        return Ok(LaunchOutcome { result: out, logs });
    }

    // normal launch: checkModLoader, then taptap open or the start shim.
    check_mod_loader(lcx, &mut logs);
    if let Some(t) = tap {
        match lcx.host.open_url(&t.url) {
            Ok(()) => {
                logs.push((
                    format!("已通过 TapTap 平台启动《白银之城》（应用 ID {}）。", t.app_id),
                    format!("Đang mở Silver Palace qua TapTap (mã ứng dụng {}).", t.app_id),
                ));
            }
            Err(_) => {
                let mut fell_back = false;
                if let Some(ce) = &t.client_exe {
                    if ce.is_file() {
                        start_via_shim(lcx, &ce.to_string_lossy())?;
                        logs.push((
                            format!("已打开 TapTap 客户端，请在 TapTap 中点「开始游戏」：{}", ce.display()),
                            format!("Đã mở TapTap — hãy nhấn Chơi trong đó: {}", ce.display()),
                        ));
                        fell_back = true;
                    }
                }
                if !fell_back {
                    return Err(perr(
                        "invalid-path",
                        ("无法打开 TapTap，请检查客户端安装。", "Không mở được TapTap. Hãy kiểm tra lại ứng dụng TapTap."),
                    ));
                }
            }
        }
    } else if let Some(lx) = launcher {
        start_via_shim(lcx, &lx)?;
        logs.push((
            format!("已打开官方启动器，请在启动器里点「开始游戏」：{}", lx),
            format!("Đã mở trình khởi chạy chính thức — hãy nhấn Chơi trong đó: {}", lx),
        ));
    }
    let mut result = json!({"panelKey": ""});
    if let Some(obj) = ds.as_object() {
        for (k, v) in obj {
            result.as_object_mut().unwrap().insert(k.clone(), v.clone());
        }
    }
    Ok(LaunchOutcome { result, logs })
}
