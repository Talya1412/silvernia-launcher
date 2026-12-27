//! Frame-source / ReShade-proxy switching + relaunch-as-admin — 1:1 port of
//! the Electron 1.7.6.11 methods `setFrameSource`, `setReShadeProxy` and the
//! admin relaunch flow.
//!
//! Memo keys are byte-compatible with Electron (`frameSource` / `reshadeProxy`
//! on the per-game config entry keyed by `game_root`). Schema validation is
//! mirrored at the core boundary with the same `"validation" / "invalid enum value"`
//! rejection the IPC schema layer produced in Electron.

use serde_json::{json, Map};
use std::path::Path;

use super::dlss5::{P, PR};
use super::{install, orch};

/// `setFrameSource` — switch the frame generation/enhancement source.
/// `install_dlss5` runs the locked install flow when DLSS5 is requested but
/// not installed; `set_reshade_aside` uninstalls ReShade for vanilla mode.
/// Memo is patched before the install so a crash mid-install still records
/// the intended state, and rolled back when the install fails.
pub fn set_frame_source(
    game_root: &str,
    bin_dir: &Path,
    data_dir: &Path,
    mode: &str,
    game_running: bool,
    install_dlss5: impl FnOnce() -> PR<()>,
    set_reshade_aside: impl FnOnce() -> PR<()>,
) -> PR<()> {
    if mode != "dlss5" && mode != "none" {
        return Err(P::new("validation", "invalid enum value", "invalid enum value"));
    }
    if game_running {
        return Err(orch::game_running_err());
    }
    let lock = orch::GameLock::acquire(bin_dir)?;
    let r = (|| -> PR<()> {
        let mut cfg = orch::MsConfig::load(data_dir);
        let prev = cfg.memo_frame_source(game_root);
        if mode == "dlss5" && install::status_of(bin_dir) != "installed" {
            cfg.set_memo(game_root, &Map::from_iter([(String::from("frameSource"), json!(mode))]))?;
            if let Err(e) = install_dlss5() {
                let _ = cfg.set_memo(game_root, &Map::from_iter([(String::from("frameSource"), json!(prev))]));
                return Err(e);
            }
        }
        cfg.set_memo(game_root, &Map::from_iter([(String::from("frameSource"), json!(mode))]))?;
        if mode == "none" {
            set_reshade_aside()?;
        }
        Ok(())
    })();
    lock.release();
    r
}

/// `setReShadeProxy` — switch between `dxgi.dll` and `d3d12.dll` loading.
/// `installed_proxy` is the proxy currently detected in the game directory
/// (Electron `dlss5.installedProxy`), used when the memo has no record yet.
/// Returns `true` when the proxy actually changed.
pub fn set_reshade_proxy(
    game_root: &str,
    bin_dir: &Path,
    data_dir: &Path,
    proxy: &str,
    installed_proxy: Option<&str>,
    game_running: bool,
    reinstall_dlss5: impl FnOnce() -> PR<()>,
) -> PR<bool> {
    if proxy != "dxgi.dll" && proxy != "d3d12.dll" {
        return Err(P::new("validation", "invalid enum value", "invalid enum value"));
    }
    if game_running {
        return Err(P::new(
            "game-running",
            "游戏正在运行，请退出后再切换 ReShade 加载方式。",
            "Hãy thoát game trước khi đổi cách nạp ReShade.",
        ));
    }
    let lock = orch::GameLock::acquire(bin_dir)?;
    let r = (|| -> PR<bool> {
        let mut cfg = orch::MsConfig::load(data_dir);
        let prev = cfg
            .memo_reshade_proxy(game_root)
            .or_else(|| installed_proxy.map(String::from))
            .unwrap_or_else(|| "d3d12.dll".to_string());
        if prev == proxy {
            return Ok(false);
        }
        cfg.set_memo(game_root, &Map::from_iter([(String::from("reshadeProxy"), json!(proxy))]))?;
        if install::status_of(bin_dir) == "installed" {
            if let Err(e) = reinstall_dlss5() {
                let _ = cfg.set_memo(game_root, &Map::from_iter([(String::from("reshadeProxy"), json!(prev))]));
                return Err(e);
            }
        }
        Ok(true)
    })();
    lock.release();
    r
}

fn ps_quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// `XS` — build the PowerShell elevation command. Existing `--game=` args are
/// replaced with the current game tag so the elevated instance relaunches
/// into the same section.
pub fn build_elevate_ps_script(exe: &str, args: &[String], game_tag: &str) -> String {
    let mut filtered: Vec<String> = args.iter().filter(|a| !a.starts_with("--game=")).cloned().collect();
    filtered.push(format!("--game={}", game_tag));
    let arg_list = filtered
        .iter()
        .map(|a| format!("'{}'", ps_quote(a)))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "Start-Process -FilePath '{}' -ArgumentList @({}) -Verb RunAs",
        ps_quote(exe),
        arg_list
    )
}

/// `relaunchAsAdmin` — spawn an elevated copy of the launcher through
/// powershell `-EncodedCommand` (UTF-16LE base64, like Electron), then quit
/// this instance. Returns `false` when already elevated or the spawn failed
/// (user cancelled the UAC prompt), `true` when the elevated process was
/// launched and this instance is quitting.
pub fn relaunch_admin(
    host: &dyn crate::host::Host,
    already_elevated: bool,
    exe: &str,
    args: &[String],
    game_tag: &str,
) -> PR<bool> {
    if already_elevated {
        return Ok(false);
    }
    let script = build_elevate_ps_script(exe, args, game_tag);
    use base64::Engine;
    let wide: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&wide);
    let req = crate::host::SpawnRequest {
        exe: "powershell.exe".into(),
        args: vec!["-NoProfile".into(), "-NonInteractive".into(), "-EncodedCommand".into(), encoded],
        elevated: true,
        wait: false,
    };
    match host.spawn(&req) {
        Ok(Some(0)) | Ok(None) => {
            let _ = host.quit(0);
            Ok(true)
        }
        Ok(Some(_)) | Err(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::RecordingHost;
    use base64::Engine as _;

    #[test]
    fn build_elevate_ps_script_replaces_existing_game_arg_and_escapes_single_quotes() {
        let script = build_elevate_ps_script(
            "C:\\O'Brien\\Silvernia.exe",
            &["--foo".into(), "--game=old".into(), "--bar='x'".into()],
            "silver",
        );
        assert_eq!(
            script,
            "Start-Process -FilePath 'C:\\O''Brien\\Silvernia.exe' -ArgumentList @('--foo','--bar=''x''','--game=silver') -Verb RunAs"
        );
    }

    #[test]
    fn set_frame_source_and_set_reshade_proxy_reject_invalid_enum_and_game_running() {
        let bin = Path::new("C:\\nonexistent\\bin");
        let data = Path::new("C:\\nonexistent\\data");

        let e1 = set_frame_source("C:\\nonexistent", bin, data, "bad", false, || Ok(()), || Ok(())).unwrap_err();
        assert_eq!(e1.code, "validation");

        let e2 = set_frame_source("C:\\nonexistent", bin, data, "dlss5", true, || Ok(()), || Ok(())).unwrap_err();
        assert_eq!(e2.code, "game-running");

        let e3 = set_reshade_proxy("C:\\nonexistent", bin, data, "opengl32.dll", None, false, || Ok(())).unwrap_err();
        assert_eq!(e3.code, "validation");

        let e4 = set_reshade_proxy("C:\\nonexistent", bin, data, "dxgi.dll", None, true, || Ok(())).unwrap_err();
        assert_eq!(e4.code, "game-running");
    }

    #[test]
    fn relaunch_admin_noop_when_elevated_and_spawns_encoded_command_then_quits() {
        // already elevated: no spawn, no quit
        let h0 = RecordingHost::new();
        assert!(!relaunch_admin(&h0, true, "C:\\App.exe", &[], "sp").unwrap());
        assert!(h0.recorded().is_empty(), "no side effects when elevated");

        // non-elevated success: spawn then quit
        let h1 = RecordingHost::new();
        assert!(relaunch_admin(&h1, false, "C:\\App.exe", &["--flag".into()], "sp").unwrap());
        let calls = h1.recorded();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].op, "spawn");
        assert_eq!(calls[0].args["exe"], "powershell.exe");
        assert_eq!(calls[0].args["elevated"], serde_json::json!(true));
        assert_eq!(calls[0].args["args"][2], "-EncodedCommand");

        let encoded = calls[0].args["args"][3].as_str().expect("encoded command string");
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).expect("base64 decodes");
        assert!(bytes.len().is_multiple_of(2), "utf16le byte length even");
        let (pairs, rem) = bytes.as_chunks::<2>();
        assert!(rem.is_empty(), "no remainder bytes");
        let u16s: Vec<u16> = pairs.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let decoded = String::from_utf16(&u16s).expect("utf16 decodes");
        let expected = build_elevate_ps_script("C:\\App.exe", &["--flag".into()], "sp");
        assert_eq!(decoded, expected, "encoded command matches builder output");

        assert_eq!(calls[1].op, "quit");
        assert_eq!(calls[1].args["exit_code"], serde_json::json!(0));

        // UAC cancelled (non-zero exit): false, and no quit recorded
        let h2 = RecordingHost::with_script("spawn", serde_json::json!(1));
        assert!(!relaunch_admin(&h2, false, "C:\\App.exe", &[], "sp").unwrap());
        assert_eq!(h2.recorded().len(), 1, "only spawn recorded");
    }
}
