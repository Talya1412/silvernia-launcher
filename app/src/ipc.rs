mod text_preview;

use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, Runtime};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Read,
    Write,
    System,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Status {
    Ported,
    Pending,
}

pub struct Channel {
    pub name: &'static str,
    #[allow(dead_code)]
    pub kind: Kind,
    pub status: Status,
}

macro_rules! registry {
    ($($name:expr, $kind:ident, $status:ident);* $(;)?) => {
        pub static REGISTRY: &[Channel] = &[$(Channel { name: $name, kind: Kind::$kind, status: Status::$status }),*];
    };
}

registry!(
    "sp:toolbox:status", Read, Ported;
    "sp:toolbox:detect", Read, Ported;
    "sp:toolbox:access", Read, Ported;
    "sp:toolbox:check-modules", Read, Ported;
    "sp:toolbox:diagnostics", Read, Ported;
    "sp:toolbox:freecam-config", Read, Ported;
    "sp:toolbox:vi-config-get", Read, Ported;
    "sp:toolbox:vi-enable", Write, Ported;
    "sp:toolbox:vi-disable", Write, Ported;
    "sp:toolbox:vi-setup", Write, Ported;
    "sp:toolbox:vi-open-app", Write, Ported;
    "sp:toolbox:vi-config-set", Write, Ported;
    "sp:toolbox:vi-manifest", Read, Ported;
    "sp:toolbox:mods", Read, Ported;
    "sp:toolbox:fast-launch", Write, Ported;
    "sp:toolbox:launch", Write, Ported;
    "sp:toolbox:select-game", Write, Ported;
    "sp:toolbox:browse-game", Write, Ported;
    "sp:toolbox:browse-launcher", Write, Ported;
    "sp:toolbox:save-settings", Write, Ported;
    "sp:toolbox:set-frame-source", Write, Ported;
    "sp:toolbox:set-reshade-proxy", Write, Ported;
    "sp:toolbox:set-freecam-dither", Write, Ported;
    "sp:toolbox:set-ray-tracing", Write, Ported;
    "sp:toolbox:set-low-latency", Write, Ported;
    "sp:toolbox:set-fast-boot", Write, Ported;
    "sp:toolbox:consolidate-ingame", Write, Ported;
    "sp:toolbox:save-freecam-config", Write, Ported;
    "sp:toolbox:install", Write, Ported;
    "sp:toolbox:recover", Write, Ported;
    "sp:toolbox:restore", Write, Ported;
    "sp:toolbox:restore-signature", Write, Ported;
    "sp:toolbox:install-mfg6x", Write, Ported;
    "sp:toolbox:uninstall-mfg6x", Write, Ported;
    "sp:toolbox:select-gpu-pack", Write, Ported;
    "sp:toolbox:download-module", Write, Ported;
    "sp:toolbox:import-module", Write, Ported;
    "sp:toolbox:browse-module", Write, Ported;
    "sp:toolbox:remove-module", Write, Ported;
    "sp:toolbox:cancel", Write, Ported;
    "sp:toolbox:open-module-netdisk", Write, Ported;
    "sp:toolbox:export-feedback", Write, Ported;
    "sp:toolbox:relaunch-admin", Write, Ported;
    "sp:filters:status", Read, Ported;
    "sp:filters:check", Read, Ported;
    "sp:filters:previews", Read, Ported;
    "sp:filters:latest-screenshot", Read, Ported;
    "sp:filters:sync", Write, Ported;
    "sp:filters:apply", Write, Ported;
    "sp:filters:import-presets", Write, Ported;
    "sp:filters:browse-presets", Write, Ported;
    "sp:filters:remove-user-preset", Write, Ported;
    "sp:filters:set-cover", Write, Ported;
    "sp:filters:open-folder", Write, Ported;
    "sp:filters:open-netdisk", Write, Ported;
    "sp:filters:download", Write, Ported;
    "sp:filters:import-pack", Write, Ported;
    "sp:filters:browse-pack", Write, Ported;
    "sp:filters:remove-pack", Write, Ported;
    "sp:toolbox:open-download", Write, Ported;
    "sp:presets:status", Read, Ported;
    "sp:presets:save-current", Write, Ported;
    "sp:presets:apply", Write, Ported;
    "sp:presets:export", Write, Ported;
    "sp:presets:import", Write, Ported;
    "sp:presets:remove", Write, Ported;
    "sp:presets:sync-to-shared", Write, Ported;
    "sp:presets:adopt-shared", Write, Ported;
    "sp:presets:open-folder", Write, Ported;
    "silver:workshop", Read, Ported;
    "silver:workshop-detail", Read, Ported;
    "silver:workshop-comments", Read, Ported;
    "silver:workshop-installed", Read, Ported;
    "silver:workshop-auto-download", Read, Ported;
    "silver:workshop-has-nexus-key", Read, Ported;
    "silver:extra-mods-list", Read, Ported;
    "silver:everlight-config", Read, Ported;
    "silver:mod-queue-get", Read, Ported;
    "silver:mod-conflicts", Read, Ported;
    "silver:mod-meta-get", Read, Ported;
    "silver:backup-list", Read, Ported;
    "silver:screenshots-list", Read, Ported;
    "silver:screenshot-thumb", Read, Ported;
    "silver:proxy-dll-status", Read, Ported;
    "silver:launch-args-get", Read, Ported;
    "silver:fps-osd-get", Read, Ported;
    "silver:auto-repair-scan", Read, Ported;
    "silver:auto-repair-log", Read, Ported;
    "silver:auto-repair-run", Write, Ported;
    "silver:auto-repair-export", Write, Ported;
    "silver:security-status", Read, Ported;
    "silver:app-update-check", Read, Ported;
    "silver:app-update-prefs-get", Read, Ported;
    "silver:app-update-prefs-set", Write, Ported;
    "silver:app-update-download", Write, Ported;
    "silver:app-update-apply", Write, Ported;
    "silver:workshop-translate", Write, Ported;
    "silver:gh-star-status", Read, Ported;
    "silver:gh-star-repo", Write, Ported;
    "silver:agent-bridge-status", Read, Ported;
    "silver:agent-bridge-set-enabled", Write, Ported;
    "silver:translate-text", Read, Ported;
    "silver:gemini-key-get", Read, Ported;
    "silver:gemini-key-set", Write, Ported;
    "silver:event-log", Read, Ported;
    "silver:smart-detect-game", Read, Ported;
    "mods:workshop-cached", Read, Ported;
    "mods:workshop-liked", Read, Ported;
    "mods:workshop-updates", Read, Ported;
    "mods:status", Read, Pending;
    "mods:summary", Read, Pending;
    "mods:lua-status", Read, Pending;
    "filters:check", Read, Ported;
    "filters:status", Read, Pending;
    "toolbox:status", Read, Ported;
    "toolbox:detect", Read, Ported;
    "toolbox:check-modules", Read, Ported;
    "toolbox:diagnostics", Read, Ported;
    "workshop:account", Read, Ported;
    "workshop:center", Read, Pending;
    "sp:toolbox:mod-overlay", Read, Ported;
    "sp:toolbox:get-lang", System, Ported;
    "sp:toolbox:set-lang", Write, Ported;
    "toolbox:get-lang", System, Ported;
    "toolbox:set-lang", Write, Ported;
    "sp:toolbox:window", System, Ported;
    "toolbox:window", System, Ported;
    "silver:clipboard-write", System, Ported;
    "sp:toolbox:open-link", System, Ported;
    "toolbox:open-link", System, Ported;
    "sp:toolbox:open-path", System, Ported;
    "toolbox:open-path", System, Ported;
    "sp:toolbox:open-web-url", System, Ported;
    "silver:open-external", System, Ported;
    "silver:launch-args-set", Write, Ported;
    "silver:fps-osd-set", Write, Ported;
    "silver:proxy-dll-set", Write, Ported;
);

fn unsupported() -> Value {
    json!({"ok":false,"error":{"code":"unsupported","message":{"zh":"Rust 版尚未支持此功能。","en":"Bản Rust chưa hỗ trợ chức năng này."}}})
}

pub struct IpcState {
    pub lang: Mutex<String>,
    pub user_data: std::path::PathBuf,
}

pub fn user_data_dir() -> std::path::PathBuf {
    let dir = if let Some(p) = silvernia_core::testenv::var("AZUR_USERDATA") {
        normalize_path(p)
    } else {
        let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
        std::path::PathBuf::from(base).join("SilverPalaceToolbox")
    };
    // user_data is launcher-owned: reparse-chain walks stop here (the oracle
    // imposed nothing on it, and users relocate profile parents by junction).
    silvernia_core::mods::register_trusted_root(&dir);
    dir
}

#[cfg(target_os = "windows")]
#[allow(dead_code)] // only used in debug/testing builds (AZUR_USERDATA override)
fn normalize_path(p: String) -> std::path::PathBuf {
    std::path::PathBuf::from(p.replace('/', "\\"))
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
fn normalize_path(p: String) -> std::path::PathBuf {
    std::path::PathBuf::from(p)
}

impl IpcState {
    pub fn new() -> Self {
        let user_data = user_data_dir();
        let lang = std::fs::read_to_string(user_data.join("config.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("lang").and_then(|l| l.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| "en".into());
        IpcState { lang: Mutex::new(lang), user_data }
    }

    fn set_lang(&self, lang: &str) -> Result<(), String> {
        if !matches!(lang, "en" | "vi" | "zh") {
            return Err(format!("invalid lang: {}", lang));
        }
        let cfg = self.user_data.join("config.json");
        let mut v = match std::fs::read_to_string(&cfg) {
            Ok(s) => match serde_json::from_str::<Value>(&s) {
                Ok(v) => v,
                // corrupt json: recover from the rolling backup instead of
                // writing a stripped config over it (Electron's recovery).
                Err(_) => std::fs::read_to_string(cfg.with_file_name("config.lastgood.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                    .unwrap_or_else(|| json!({"schemaVersion": 1, "gameExe": "", "lang": "", "games": {}})),
            },
            Err(_) => json!({"schemaVersion": 1, "gameExe": "", "lang": "", "games": {}}),
        };
        v["lang"] = json!(lang);
        atomic_write_json(&cfg, &v).map_err(|e| e.to_string())?;
        if v.get("gameExe").and_then(|g| g.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) {
            if let Some(dir) = cfg.parent() {
                let _ = atomic_write_json(&dir.join("config.lastgood.json"), &v);
            }
        }
        if let Ok(mut l) = self.lang.lock() {
            *l = lang.to_string();
        }
        // Electron setLang: with a resolved, not-running game whose DLSS5 is
        // installed, re-render ReShade.ini with the new language (best-effort,
        // failures swallowed exactly like the oracle's .catch(()=>{})).
        if let Some(game) = silvernia_core::game::resolve(&self.user_data) {
            use silvernia_core::writes::gfx::settings as gfx;
            let running = silvernia_core::process::find_process("SilverPalaceClient-Win64-Shipping.exe")
                || silvernia_core::process::find_process("SilverPalaceClient.exe");
            if !running && gfx::dlss5_status(&game.bin_dir) == "installed" {
                let ctx = silvernia_core::readers::Ctx { user_data: self.user_data.clone(), game: Some(game.clone()) };
                let host = silvernia_core::host::select_host();
                let env = silvernia_core::writes::engine::WriteEnv::new(&ctx, &*host);
                let profile = gfx::pt(gfx::active_tier(&env).as_deref());
                let obj = gfx::nt_read(&game.bin_dir);
                let _ = gfx::is_write(&game.bin_dir, &obj, lang, &profile);
            }
        }
        Ok(())
    }
}

pub fn init(app: &AppHandle) {
    app.manage(IpcState::new());
    let user_data = user_data_dir();
    let game = silvernia_core::game::resolve(&user_data);
    {
        let toolbox_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf())).unwrap_or_default();
        let ctx_e = silvernia_core::readers::Ctx { user_data: user_data.clone(), game: game.clone() };
        silvernia_core::readers::write_startup_events(&ctx_e, &toolbox_dir, !cfg!(debug_assertions));
    }
    // Electron startup: `G.installBundled(resourcesDir/filters/<sppack>, false)`
    // — install the bundled filter pack when newer than the installed one.
    {
        let paths = silvernia_core::writes::gfx::orch::GfxPaths::for_user_data(&user_data);
        let bundled = paths.resources_dir.join("filters").join("reshade-filters-1.0.4.sppack");
        silvernia_core::writes::gfx::filters::install_bundled(&bundled, &paths.modules_dir);
    }
    let ctx = silvernia_core::readers::Ctx { user_data, game };
    silvernia_core::agentbridge::start(ctx);
}

fn is_raw_channel(channel: &str) -> bool {
    channel.ends_with(":get-lang") || channel.ends_with(":set-lang") || channel.ends_with(":window")
}

/// Electron qS semantics: a handler return value is wrapped {ok:true,value};
/// a thrown error becomes the outer {ok:false,error}. The writes engine
/// produces error envelopes in final thrown-shape ({ok:false,error}), while
/// every other value is a success payload that needs the wrap. Success
/// payloads never carry a top-level "error" key, so the shape is unambiguous.
fn qs_wrap(v: Value) -> Value {
    let is_err = v.get("ok").and_then(|x| x.as_bool()) == Some(false) && v.get("error").is_some();
    if is_err {
        v
    } else if v.is_null() {
        // qS parity: a handler returning undefined serialises as {ok:true} —
        // JSON drops undefined object values. Rust handlers use null for that.
        json!({"ok": true})
    } else {
        json!({"ok": true, "value": v})
    }
}

/// A cancelled export returns JavaScript null, not undefined.
fn wrap_write_response(channel: &str, v: Value) -> Value {
    if channel == "sp:toolbox:export-feedback" && v.is_null() {
        json!({"ok":true, "value":Value::Null})
    } else {
        qs_wrap(v)
    }
}

pub fn dispatch<R: Runtime>(app: &AppHandle<R>, channel: &str, args: Vec<Value>) -> Value {
    dispatch_with_window(app, channel, args, "main")
}

pub fn dispatch_with_window<R: Runtime>(app: &AppHandle<R>, channel: &str, args: Vec<Value>, window_label: &str) -> Value {
    // the overlay command needs the source window (main vs panel) for its
    // action permission rules — intercepted before the read/write routers.
    if channel == "sp:toolbox:mod-overlay" {
        let a0 = args.first().cloned().unwrap_or_else(|| json!({}));
        return json!({"ok":true,"value":crate::overlay::command(app, window_label == "main", &a0)});
    }

    // Preference requests never need a resolved game, a host, or an update check.
    if let Some(method) = silvernia_core::update_prefs::Method::parse(channel) {
        let state = app.state::<IpcState>();
        return method.reply(&state.user_data, args.first());
    }
    let known = REGISTRY.iter().find(|c| c.name == channel);
    match channel {
        "sp:toolbox:get-lang" | "toolbox:get-lang" => {
            let state = app.state::<IpcState>();
            let lang = state.lang.lock().map(|l| l.clone()).unwrap_or_else(|_| "en".into());
            return json!(lang);
        }
        "sp:toolbox:set-lang" | "toolbox:set-lang" => {
            let lang = args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
            let state = app.state::<IpcState>();
            return match state.set_lang(&lang) {
                Ok(()) => json!({}),
                Err(e) => json!({"ok":false,"error":{"code":"invalid-input","message":{"zh":e.clone(),"en":e}}}),
            };
        }
        "sp:toolbox:window" | "toolbox:window" => {
            let action = args.first().and_then(|v| v.as_str()).unwrap_or("");
            if let Some(w) = app.get_window("main") {
                match action {
                    "minimize" => {
                        let _ = w.minimize();
                    }
                    "maximize" => {
                        let _ = if w.is_maximized().unwrap_or(false) { w.unmaximize() } else { w.maximize() };
                    }
                    "close" => {
                        let _ = w.close();
                    }
                    _ => {}
                }
            }
            return Value::Null;
        }
        "silver:clipboard-write" => {
            #[cfg(windows)]
            let owner = app.get_window("main")
                .and_then(|window| window.hwnd().ok())
                .map_or(0, |hwnd| hwnd.0 as isize);
            #[cfg(not(windows))]
            let owner = 0;
            return silvernia_core::clip::write_clipboard_request(
                args.first(),
                |text| silvernia_core::clip::write_clipboard(owner, text),
            );
        }
        "sp:toolbox:open-path" | "toolbox:open-path" => {
            let target = args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
            let state = app.state::<IpcState>();
            let host = silvernia_core::host::select_host();
            return open_path_target(&state, &target, host.as_ref());
        }
        "sp:toolbox:open-link" | "toolbox:open-link" => {
            let key = args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
            let host = silvernia_core::host::select_host();
            return open_link_key(&key, host.as_ref());
        }
        "sp:toolbox:open-web-url" => {
            let url = args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
            let host = silvernia_core::host::select_host();
            return open_web_url(&url, host.as_ref());
        }
        "silver:open-external" => {
            let raw = args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
            let host = silvernia_core::host::select_host();
            return open_external(&raw, host.as_ref());
        }
        _ => {}
    }
    {
        let state = app.state::<IpcState>();
        if window_label == "main"
            && matches!(
            channel,
            "silver:camera"
                | "silver:voice"
                | "silver:assistant"
                | "silver:mod-review"
                | "silver:ownership"
                | "silver:modulus"
                | "silver:tasks"
                | "silver:separation"
                | "silver:childsession"
                | "silver:transfer"
                | "silver:restore-mod"
                | "silver:pack-import"
                | "silver:loader-health"
                | "silver:loader-repair"
                | "silver:workshop-identity"
        ) {
            let a0 = args.first().cloned().unwrap_or_else(|| json!({}));
            let ctx = silvernia_core::readers::Ctx {
                user_data: state.user_data.clone(),
                game: silvernia_core::game::resolve(&state.user_data),
            };
            let host = silvernia_core::host::select_host();
            let env = silvernia_core::writes::engine::WriteEnv::new(&ctx, host.as_ref());
            use silvernia_core::writes;
            return match channel {
                "silver:camera" => writes::camera::camera(&env, &a0),
                "silver:voice" => writes::voice::voice(
                    &env,
                    a0.get("action").and_then(Value::as_str).unwrap_or(""),
                ),
                "silver:assistant" => writes::assistant::assistant(&env, &a0),
                "silver:mod-review" => writes::review::review(&env, &a0),
                "silver:ownership" => writes::ownership::ownership(&env),
                "silver:modulus" => writes::modulus::modulus(&env, &a0),
                "silver:tasks" => writes::tasks::tasks(&env, &a0),
                "silver:separation" => writes::separation::separation(&env, &a0),
                "silver:childsession" => writes::childsession::childsession(&env, &a0),
                "silver:transfer" => writes::wsinstall::transfer(&a0),
                "silver:restore-mod" => writes::restore_mod::restore_mod(&env, &a0),
                "silver:pack-import" => writes::pack_import::pack_import(&env, &a0),
                "silver:loader-health" => writes::loader::loader_health(&env, false),
                "silver:loader-repair" => writes::loader::loader_health(&env, true),
                "silver:workshop-identity" => writes::engine::workshop_identity_report(&env),
                _ => unreachable!(),
            };
        }
        if let Some(v) = crate::writes_dispatch::try_write(&state, channel, &args) {
            return wrap_write_response(channel, v);
        }
        if let Some(v) = try_core(&state, channel, &args) {
            return v;
        }
    }
    if known.is_none() {
        return unsupported();
    }
    let ch = known.unwrap();
    if ch.status == Status::Pending {
        if is_raw_channel(channel) {
            return Value::Null;
        }
        return unsupported();
    }
    unsupported()
}

fn atomic_write_json(path: &std::path::Path, v: &Value) -> std::io::Result<()> {
    // Electron's ZA: JSON.stringify(v, null, 4) + trailing CRLF (inner newlines LF).
    use serde::Serialize;
    use serde_json::ser::{PrettyFormatter, Serializer};
    let mut buf = Vec::new();
    let fmt = PrettyFormatter::with_indent(b"    ");
    let mut ser = Serializer::with_formatter(&mut buf, fmt);
    v.serialize(&mut ser).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
    buf.extend_from_slice(b"\r\n");
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &buf)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn io_fail(detail: String) -> Value {
    json!({"ok":false,"error":{"code":"io","message":{"zh":format!("无法打开：{}", detail),"en":format!("Không mở được: {}", detail)}}})
}

fn invalid_input(detail: &str) -> Value {
    json!({"ok":false,"error":{"code":"invalid-input","message":{"zh":format!("参数无效：{}", detail),"en":format!("Tham số không hợp lệ: {}", detail)}}})
}

/// silver:open-external — validated http(s) URL through the Host seam.
/// The 2000-char cap matches Electron; the detail preview uses chars (never
/// byte-slices) so multibyte input cannot panic.
fn open_external(raw: &str, host: &dyn silvernia_core::host::Host) -> Value {
    if raw.len() > 2000 {
        return invalid_input(text_preview::bounded(raw, 40));
    }
    // Canonicalize through the oracle's new URL().href semantics: control
    // chars, backslash, quotes, angles and backtick reject; spaces become %20
    // and `'` passes through to the argv launch path where it is harmless.
    let Some(canonical) = silvernia_core::net::canonical_href(raw) else {
        return invalid_input(text_preview::bounded(raw, 40));
    };
    match host.open_url(&canonical) {
        Ok(()) => json!({"ok":true,"value":{"ok":true}}),
        Err(e) => io_fail(e.to_string()),
    }
}

fn open_path_target(state: &IpcState, target: &str, host: &dyn silvernia_core::host::Host) -> Value {
    use silvernia_core::host::{OpenTarget, OpenTargetKind};
    let open_folder = |p: std::path::PathBuf| match host.open_target(&OpenTarget { path: p, kind: OpenTargetKind::OpenFolder }) {
        Ok(()) => json!({"ok":true,"value":true}),
        Err(e) => io_fail(e.to_string()),
    };
    match target {
        "data" => {
            let dir = state.user_data.clone();
            let _ = std::fs::create_dir_all(&dir);
            open_folder(dir)
        }
        "game" => {
            let ctx = core_ctx(state);
            match ctx.game.as_ref() {
                Some(g) => open_folder(g.root.clone()),
                None => io_fail("no game configured".into()),
            }
        }
        "log" => {
            let ctx = core_ctx(state);
            match ctx.game.as_ref() {
                Some(g) => {
                    let bin = g.bin_dir.clone();
                    let log = bin.join("ReShade.log");
                    if log.exists() {
                        match host.open_target(&OpenTarget { path: log, kind: OpenTargetKind::ShowInFolder }) {
                            Ok(()) => json!({"ok":true,"value":true}),
                            Err(e) => io_fail(e.to_string()),
                        }
                    } else {
                        open_folder(bin)
                    }
                }
                None => io_fail("no game configured".into()),
            }
        }
        other => invalid_input(other),
    }
}

fn open_link_key(key: &str, host: &dyn silvernia_core::host::Host) -> Value {
    let url = match key {
        "github" => "https://github.com/Talya1412/silvernia-launcher",
        "site" => "https://modulus.top",
        "workshop" => "https://gamebanana.com/games/24145",
        "mfg6x" => "https://github.com/Talya1412/silvernia-launcher",
        "viethoa" => "https://silverpalacetools.com/vi/viet-hoa",
        "sptools" => "https://silverpalacetools.com/vi",
        "wikivn" => "https://silverpalacewikivietnam.com/",
        "upstream" => "https://github.com/modulus-dot/silverpalace-toolbox",
        other => return invalid_input(other),
    };
    match host.open_url(url) {
        Ok(()) => json!({"ok":true,"value":true}),
        Err(e) => io_fail(e.to_string()),
    }
}

fn open_web_url(url: &str, host: &dyn silvernia_core::host::Host) -> Value {
    let Some(canonical) = silvernia_core::net::canonical_href(url) else {
        return invalid_input(text_preview::bounded(url, 40));
    };
    let parsed = match url::Url::parse(&canonical) {
        Ok(u) => u,
        Err(_) => return invalid_input(url),
    };
    let h = parsed.host_str().unwrap_or("").to_lowercase();
    let allowed = parsed.scheme() == "https"
        && (h == "silverpalacetools.com"
            || h.ends_with(".silverpalacetools.com")
            || h == "silverpalacewikivietnam.com"
            || h.ends_with(".silverpalacewikivietnam.com"));
    if !allowed {
        return invalid_input(url);
    }
    match host.open_url(&canonical) {
        Ok(()) => json!({"ok":true,"value":true}),
        Err(e) => io_fail(e.to_string()),
    }
}




fn core_ctx(state: &IpcState) -> silvernia_core::readers::Ctx {
    silvernia_core::readers::Ctx {
        user_data: state.user_data.clone(),
        game: silvernia_core::game::resolve(&state.user_data),
    }
}

fn envelope(value: Value) -> Value {
    json!({"ok": true, "value": value})
}

/// catalog channels produce their own va() failure envelope on network
/// errors — pass those through instead of double-wrapping in ok:true.
fn envelope_or_passthrough(value: Value) -> Value {
    if value.get("ok").and_then(|v| v.as_bool()) == Some(false) && value.get("error").is_some() {
        return value;
    }
    envelope(value)
}

/// Parse a workshop mod id from IPC args. Negative or non-integer values are
/// rejected to 0 instead of wrapping through `as u64` into a huge id.
fn parse_mod_id(a0: &Value) -> u64 {
    a0.get("modId").and_then(|v| v.as_u64()).unwrap_or(0)
}

fn try_core(state: &IpcState, channel: &str, _args: &[Value]) -> Option<Value> {
    use silvernia_core::readers as r;
    let ctx = core_ctx(state);
    let inner = match channel {
        "silver:screenshots-list" => r::screenshots_list(&ctx),
        "silver:launch-args-get" => r::launch_args_get(&ctx),
        "silver:fps-osd-get" => r::fps_osd_get(&ctx),
        "silver:proxy-dll-status" => r::proxy_dll_status(&ctx),
        "silver:backup-list" => r::backup_list(&ctx),
        "silver:security-status" => return Some(envelope(r::security_status(&ctx))),
        "silver:gemini-key-get" => r::gemini_key_get(&ctx),
        "silver:app-update-prefs-get" => return Some(envelope(r::app_update_prefs_get(&ctx))),
        "silver:event-log" => return Some(envelope(r::event_log(&ctx))),
        "sp:toolbox:access" => return Some(envelope(r::access(&ctx))),
        "silver:mod-queue-get" => return Some(envelope(r::mod_queue_get(&ctx))),
        "silver:workshop-has-nexus-key" => return Some(envelope(r::workshop_has_nexus_key(&ctx))),
        "silver:workshop" => return Some(envelope(silvernia_core::workshop::workshop(&ctx, _args.first().and_then(|v| v.as_str()).unwrap_or("cached")))),
        "silver:workshop-installed" => {
            // electron serves `_wsLiveInstalled()` here: records reconciled with the
            // live library scan, entries for removed mods dropped.
            let host = silvernia_core::host::select_host();
            let env = silvernia_core::writes::engine::WriteEnv::new(&ctx, host.as_ref());
            return Some(envelope(silvernia_core::writes::engine::live_installed(&env)));
        }
        "silver:everlight-config" => return Some(envelope(silvernia_core::workshop::everlight_config(&ctx))),
        "silver:extra-mods-list" => return Some(envelope(silvernia_core::workshop::extra_mods_list(&ctx))),
        "mods:workshop-cached" => return Some(envelope(silvernia_core::workshop::mods_workshop_cached(&ctx))),
        "mods:workshop-liked" => return Some(envelope(silvernia_core::workshop::mods_workshop_liked(&ctx))),
        "mods:workshop-updates" => return Some(envelope(silvernia_core::workshop::mods_workshop_updates(&ctx))),
        "workshop:account" => return Some(envelope(Value::Null)),
        "sp:toolbox:mods" => return Some(envelope(silvernia_core::mods_scan::mods_action_list(&ctx))),
        "silver:mod-meta-get" => {
            // Electron: a pending one-click deep link is consumed here and emitted
            // to the renderer after 300 ms.
            if let Some(oc) = silvernia_core::oneclick::take_pending() {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    crate::events::emit("silver:oneclick", oc);
                });
            }
            return Some(envelope(silvernia_core::mods_scan::mod_meta_get(&ctx)));
        }
        "silver:mod-conflicts" => return Some(envelope(silvernia_core::mods_scan::mod_conflicts(&ctx))),
        "sp:toolbox:freecam-config" => return Some(envelope(r::freecam_config(&ctx))),
        "silver:agent-bridge-status" => return Some(envelope(silvernia_core::agentbridge::status(&ctx))),
        "sp:toolbox:mod-overlay" => return Some(envelope(r::mod_overlay(_args))),
        "sp:toolbox:status" => return Some(envelope(silvernia_core::status::toolbox_status(&ctx, true))),
        "sp:toolbox:diagnostics" | "toolbox:diagnostics" => return Some(envelope(silvernia_core::diagnostics::toolbox_diagnostics(&ctx))),
        "silver:translate-text" => return Some(envelope(silvernia_core::translate::translate_text(&ctx, _args))),
        "sp:presets:status" => return Some(envelope(silvernia_core::presets::presets_status(&ctx))),
        "sp:toolbox:check-modules" => return Some(envelope_or_passthrough(silvernia_core::catalog::check_modules_sp(&ctx, silvernia_core::status::APP_VERSION))),
        "toolbox:check-modules" => return Some(envelope_or_passthrough(silvernia_core::catalog::check_modules_azur(&ctx, silvernia_core::status::APP_VERSION))),
        "sp:filters:check" => return Some(envelope_or_passthrough(silvernia_core::catalog::filters_check(&ctx, silvernia_core::status::APP_VERSION, true))),
        "sp:filters:status" => return Some(envelope(silvernia_core::filters::filters_status(&ctx))),
        "silver:auto-repair-scan" => return Some(envelope(silvernia_core::repair::auto_repair_scan(&ctx))),
        "silver:auto-repair-log" => return Some(envelope(silvernia_core::repair::auto_repair_log(&ctx))),
        "sp:filters:previews" => return Some(envelope(silvernia_core::filters::filters_previews(&ctx))),
        "filters:check" => return Some(envelope_or_passthrough(silvernia_core::catalog::filters_check(&ctx, silvernia_core::status::APP_VERSION, false))),
        "silver:workshop-auto-download" => {
            let a0 = _args.first().cloned().unwrap_or_else(|| serde_json::json!({}));
            let v = silvernia_core::workshop::workshop_auto_download(&ctx, &a0);
            if v.get("error").is_some() {
                return Some(v);
            }
            return Some(envelope(v));
        }

        "silver:workshop-detail" => {
            let a0 = _args.first().cloned().unwrap_or_else(|| serde_json::json!({}));
            let mod_id = parse_mod_id(&a0);
            let force = a0.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
            return Some(match silvernia_core::detail::workshop_detail(&ctx, mod_id, force) {
                Ok(v) => envelope(v),
                Err(e) => serde_json::json!({"ok": false, "error": {"code": "workshop-detail", "message": {"zh": e.clone(), "en": e}}}),
            });
        }
        "silver:workshop-comments" => {
            let a0 = _args.first().cloned().unwrap_or_else(|| serde_json::json!({}));
            let mod_id = parse_mod_id(&a0);
            let page = a0.get("page").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 500);
            let origin = a0.get("origin").and_then(|v| v.as_bool()).unwrap_or(false);
            return Some(match silvernia_core::detail::workshop_comments(&ctx, mod_id, page, origin) {
                Ok(v) => envelope(v),
                Err(e) => serde_json::json!({"ok": false, "error": {"code": "workshop-comments", "message": {"zh": e.clone(), "en": e}}}),
            });
        }
        "silver:gh-star-status" => return Some(envelope(silvernia_core::misc::gh_star_status(&ctx, silvernia_core::host::select_host().as_ref()))),
        "silver:app-update-check" => return Some(match silvernia_core::update::app_update_check(&ctx) {
            Ok(v) => envelope(v),
            Err(e) => serde_json::json!({"ok": false, "error": {"code": "update-check", "message": {"zh": e.clone(), "en": e}}}),
        }),

        "sp:toolbox:vi-config-get" => {
            let game = ctx.game.as_ref().map(|g| g.root.clone());
            return Some(envelope(silvernia_core::vietnam::read_vi_config(game.as_deref())));
        }
        "silver:smart-detect-game" => return Some(envelope(silvernia_core::smartdetect::smart_detect(&ctx.user_data))),
        "sp:toolbox:detect" | "toolbox:detect" => {
            let mut rem: Vec<String> = vec![];
            let cfg = silvernia_core::config::Config::load(&ctx.user_data);
            if let Some(exe) = cfg.game_exe() {
                rem.push(exe);
            }
            if let Some(g) = ctx.game.as_ref() {
                rem.push(g.exe.to_string_lossy().to_string());
            }
            return Some(envelope(silvernia_core::smartdetect::toolbox_detect(&ctx.user_data, &rem)));
        }
        "sp:filters:latest-screenshot" => return Some(envelope(silvernia_core::shots::latest_screenshot(&ctx))),
        "silver:screenshot-thumb" => {
            let name = _args.first().and_then(|v| v.as_str()).unwrap_or("").to_string();
            return Some(envelope(silvernia_core::shots::screenshot_thumb(&ctx, &name)));
        }
        "sp:toolbox:vi-manifest" | "toolbox:vi-manifest" => {
            return Some(match silvernia_core::status::resources_dir() {
                Some(res) => match silvernia_core::shots::vi_manifest(&res) {
                    Ok(v) => envelope(v),
                    Err(e) => serde_json::json!({"ok": false, "error": e}),
                },
                None => serde_json::json!({"ok": false, "error": {"code": "missing-payload", "message": {"zh": "未找到内置 Rust 核心助手（sp-helper.exe）。", "en": "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm."}}}),
            });
        }
        "toolbox:status" => return Some(envelope(silvernia_core::status::classic_status(&ctx))),
        _ => return None,
    };
    Some(envelope(inner))
}

#[tauri::command]
pub async fn ipc(app: AppHandle, webview: tauri::Webview, channel: String, args: Vec<Value>) -> Value {
    // multi-webview window: once webtabs add_child()s the Wiki/SP-Tools webviews
    // into the main window, extracting tauri::WebviewWindow fails for every call
    // ("current webview is not a WebviewWindow"). Webview extraction works for
    // any caller; the label check keeps the remote child webviews out — only the
    // local main UI and the mod-overlay panel may drive ipc.
    let label = webview.label().to_string();
    if label != "main" && label != "mod-overlay" {
        return json!({"ok":false,"error":{"code":"unsupported","message":{"zh":"无权访问。","en":"Không có quyền truy cập."}}});
    }
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || dispatch_with_window(&app2, &channel, args, &label))
        .await
        .unwrap_or_else(|_| json!({"ok":false,"error":{"code":"internal","message":{"zh":"内部错误。","en":"Lỗi nội bộ."}}}))
}

// ---------- unit tests: registry integrity, qs semantics, config recovery, host routing ----------

#[cfg(test)]
mod tests {
    use super::*;
    use silvernia_core::host::RecordingHost;

    fn unique_temp(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let d = std::env::temp_dir().join(format!("sln-ipctest-{}-{}-{}", tag, std::process::id(), nanos));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn registry_has_no_duplicates_and_expected_counts() {
        let mut seen = std::collections::HashSet::new();
        for c in REGISTRY {
            assert!(seen.insert(c.name), "duplicate channel: {}", c.name);
        }
        let pending: Vec<&str> = REGISTRY.iter().filter(|c| c.status == Status::Pending).map(|c| c.name).collect();
        let mut pending_sorted = pending.clone();
        pending_sorted.sort_unstable();
        assert_eq!(
            pending_sorted,
            vec!["filters:status", "mods:lua-status", "mods:status", "mods:summary", "workshop:center"],
            "pending set is exactly the 5 Azur-only read channels"
        );
        let ported = REGISTRY.iter().filter(|c| c.status == Status::Ported).count();
        assert_eq!(ported, 132, "ported channel count");
    }

    #[test]
    fn qs_wrap_preserves_errors_and_wraps_values() {
        let v = qs_wrap(json!({"a": 1}));
        assert_eq!(v, json!({"ok": true, "value": {"a": 1}}));

        let n = qs_wrap(Value::Null);
        assert_eq!(n["ok"], true);
        assert!(n.get("value").is_none(), "null payload drops the value key like undefined in JS");

        let err = json!({"ok": false, "error": {"code": "io", "message": {"zh": "x", "en": "y"}}});
        assert_eq!(qs_wrap(err.clone()), err, "error envelope passes through unwrapped");

        let bare = qs_wrap(json!({"ok": false}));
        assert_eq!(bare, json!({"ok": true, "value": {"ok": false}}), "non-envelope ok:false is still a success payload");
    }

    #[test]
    fn feedback_cancel_preserves_explicit_null_without_changing_other_channels() {
        let reply = wrap_write_response("sp:toolbox:export-feedback", Value::Null);
        assert_eq!(reply, json!({"ok":true,"value":null}));
        assert_eq!(wrap_write_response("other", Value::Null), json!({"ok":true}));
        let err = json!({"ok":false,"error":{"code":"io"}});
        assert_eq!(wrap_write_response("sp:toolbox:export-feedback", err.clone()), err);
    }

    #[test]
    fn set_lang_persists_recovers_and_rejects_invalid() {
        let dir = unique_temp("lang");
        let user_data = dir.join("ud");
        std::fs::create_dir_all(&user_data).unwrap();
        let state = IpcState { lang: Mutex::new("en".into()), user_data: user_data.clone() };

        assert!(state.set_lang("fr").is_err());
        assert_eq!(state.lang.lock().unwrap().as_str(), "en");
        assert!(!user_data.join("config.json").exists(), "no config written for invalid lang");

        state.set_lang("vi").unwrap();
        assert_eq!(state.lang.lock().unwrap().as_str(), "vi");
        let cfg: Value = serde_json::from_str(&std::fs::read_to_string(user_data.join("config.json")).unwrap()).unwrap();
        assert_eq!(cfg["lang"], "vi");
        assert!(!user_data.join("config.lastgood.json").exists());

        let mut with_game = cfg.clone();
        with_game["gameExe"] = json!("C:\\fake\\game.exe");
        std::fs::write(user_data.join("config.json"), serde_json::to_string_pretty(&with_game).unwrap()).unwrap();
        state.set_lang("zh").unwrap();
        let cfg2: Value = serde_json::from_str(&std::fs::read_to_string(user_data.join("config.json")).unwrap()).unwrap();
        assert_eq!(cfg2["lang"], "zh");
        assert_eq!(cfg2["gameExe"], "C:\\fake\\game.exe");
        let good: Value = serde_json::from_str(&std::fs::read_to_string(user_data.join("config.lastgood.json")).unwrap()).unwrap();
        assert_eq!(good["lang"], "zh");
        assert_eq!(good["gameExe"], "C:\\fake\\game.exe");

        std::fs::write(user_data.join("config.json"), "{not-json").unwrap();
        state.set_lang("en").unwrap();
        let cfg3: Value = serde_json::from_str(&std::fs::read_to_string(user_data.join("config.json")).unwrap()).unwrap();
        assert_eq!(cfg3["lang"], "en");
        assert_eq!(cfg3["gameExe"], "C:\\fake\\game.exe", "recovered from lastgood");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_helpers_route_through_host_and_enforce_allowlists() {
        let host = RecordingHost::new();
        let dir = unique_temp("open");
        let user_data = dir.join("ud");
        let state = IpcState { lang: Mutex::new("en".into()), user_data: user_data.clone() };

        let r = open_link_key("github", &host);
        assert_eq!(r["ok"], true);
        assert_eq!(host.recorded().len(), 1);
        assert_eq!(host.recorded()[0].op, "open_url");
        assert_eq!(host.recorded()[0].args["url"], "https://github.com/Talya1412/silvernia-launcher");
        let r = open_link_key("unknown-key", &host);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["code"], "invalid-input");
        assert_eq!(host.recorded().len(), 1, "no host call for unknown key");

        assert_eq!(open_web_url("https://silverpalacetools.com/vi", &host)["ok"], true);
        assert_eq!(open_web_url("https://sub.silverpalacewikivietnam.com/x", &host)["ok"], true);
        assert_eq!(host.recorded().len(), 3);
        for bad in [
            "http://silverpalacetools.com/vi",
            "https://evil.example.com",
            "https://evilsilverpalacetools.com",
        ] {
            let r = open_web_url(bad, &host);
            assert_eq!(r["ok"], false, "{} rejected", bad);
            assert_eq!(r["error"]["code"], "invalid-input");
        }
        assert_eq!(host.recorded().len(), 3, "rejections never reach the host");

        let r = open_external("https://example.com/a", &host);
        assert_eq!(r["ok"], true);
        assert_eq!(r["value"]["ok"], true);
        assert_eq!(host.recorded()[3].op, "open_url");
        assert_eq!(host.recorded()[3].args["url"], "https://example.com/a");
        let calls_before = host.recorded().len();
        assert_eq!(open_external("file:///C:/Windows/calc.exe", &host)["ok"], false);
        let long_url = format!("https://example.com/{}", "x".repeat(2000));
        assert_eq!(open_external(&long_url, &host)["ok"], false);
        assert_eq!(host.recorded().len(), calls_before, "rejections never reach the host");

        let r = open_path_target(&state, "data", &host);
        assert_eq!(r["ok"], true);
        assert!(user_data.exists(), "data dir created");
        let recorded = host.recorded();
        let last = recorded.last().unwrap();
        assert_eq!(last.op, "open_target");
        assert_eq!(last.args["kind"], "OpenFolder");
        let r = open_path_target(&state, "nope", &host);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["code"], "invalid-input");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_path_target_game_and_log_variants() {
        let host = RecordingHost::new();
        let dir = unique_temp("path-targets");
        let user_data = dir.join("ud");
        std::fs::create_dir_all(&user_data).unwrap();
        let state = IpcState { lang: Mutex::new("en".into()), user_data: user_data.clone() };

        assert_eq!(open_path_target(&state, "game", &host)["ok"], false);
        assert_eq!(open_path_target(&state, "game", &host)["error"]["code"], "io");
        assert_eq!(open_path_target(&state, "log", &host)["ok"], false);
        assert_eq!(open_path_target(&state, "log", &host)["error"]["code"], "io");
        assert!(host.recorded().is_empty(), "no host calls without a game");

        let game_root = dir.join("game");
        let bin_dir = game_root.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let exe = game_root.join("SilverPalaceClient.exe");
        std::fs::write(&exe, b"fake").unwrap();
        std::fs::write(
            user_data.join("config.json"),
            serde_json::to_string_pretty(&json!({"gameExe": exe.to_string_lossy()})).unwrap(),
        )
        .unwrap();

        let r = open_path_target(&state, "game", &host);
        assert_eq!(r["ok"], true);
        let rec = host.recorded();
        let last = rec.last().unwrap();
        assert_eq!(last.op, "open_target");
        assert_eq!(last.args["kind"], "OpenFolder");

        let before = host.recorded().len();
        let r = open_path_target(&state, "log", &host);
        assert_eq!(r["ok"], true);
        let rec = host.recorded();
        let last = rec.last().unwrap();
        assert_eq!(last.op, "open_target");
        assert_eq!(last.args["kind"], "OpenFolder");
        let p = last.args["path"].as_str().unwrap().replace('\\', "/");
        assert!(p.ends_with("Win64"), "log fallback opens the bin dir: {}", p);
        assert_eq!(host.recorded().len(), before + 1);

        std::fs::write(bin_dir.join("ReShade.log"), b"log").unwrap();
        let r = open_path_target(&state, "log", &host);
        assert_eq!(r["ok"], true);
        let rec = host.recorded();
        let last = rec.last().unwrap();
        assert_eq!(last.args["kind"], "ShowInFolder");
        let p = last.args["path"].as_str().unwrap().replace('\\', "/");
        assert!(p.ends_with("ReShade.log"), "show-item targets the log file: {}", p);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_external_handles_multibyte_overlong_without_panic() {
        let host = RecordingHost::new();
        let multibyte = format!("https://example.com/{}", "あ".repeat(700));
        assert!(multibyte.len() > 2000);
        let r = open_external(&multibyte, &host);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["code"], "invalid-input");
        assert!(host.recorded().is_empty(), "rejected url never reaches the host");
    }

    #[test]
    fn try_core_local_channels_return_ok_envelopes_on_empty_profile() {
        let dir = unique_temp("try-core");
        let user_data = dir.join("ud");
        std::fs::create_dir_all(&user_data).unwrap();
        let state = IpcState { lang: Mutex::new("en".into()), user_data };
        let local_channels = [
            "silver:screenshots-list",
            "silver:launch-args-get",
            "silver:fps-osd-get",
            "silver:proxy-dll-status",
            "silver:backup-list",
            "silver:security-status",
            "silver:gemini-key-get",
            "silver:app-update-prefs-get",
            "silver:event-log",
            "sp:toolbox:access",
            "silver:mod-queue-get",
            "silver:workshop-has-nexus-key",
            "silver:workshop-installed",
            "silver:everlight-config",
            "silver:extra-mods-list",
            "mods:workshop-cached",
            "mods:workshop-liked",
            "mods:workshop-updates",
            "workshop:account",
            "sp:toolbox:mods",
            "silver:mod-meta-get",
            "silver:mod-conflicts",
            "sp:toolbox:freecam-config",
            "silver:agent-bridge-status",
            "sp:toolbox:mod-overlay",
            "sp:toolbox:status",
            "sp:toolbox:diagnostics",
            "toolbox:diagnostics",
            "sp:presets:status",
            "sp:filters:status",
            "sp:filters:previews",
            "silver:auto-repair-log",
            "sp:toolbox:vi-config-get",
            "sp:filters:latest-screenshot",
            "toolbox:status",
        ];
        for ch in local_channels {
            let res = try_core(&state, ch, &[]);
            let v = res.unwrap_or_else(|| panic!("{} should be handled by try_core", ch));
            assert_eq!(v["ok"], true, "{} envelope ok: {}", ch, v);
            assert!(v.get("value").is_some(), "{} carries a value payload", ch);
        }
        assert!(try_core(&state, "silver:does-not-exist", &[]).is_none(), "unknown channels pass through");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_dispatch_routes_validation_and_passes_through_read_actions() {
        let dir = unique_temp("writes-disp");
        let user_data = dir.join("ud");
        std::fs::create_dir_all(&user_data).unwrap();
        let state = IpcState { lang: Mutex::new("en".into()), user_data };

        let v = crate::writes_dispatch::try_write(&state, "silver:extra-mods-delete", &[json!({"id": ""})])
            .expect("extra-mods-delete is a write channel");
        let wrapped = qs_wrap(v);
        assert_eq!(wrapped["ok"], false);
        assert_eq!(wrapped["error"]["code"], "invalid-input");

        assert!(crate::writes_dispatch::try_write(&state, "sp:toolbox:mods", &[json!({"action": "list"})]).is_none());
        assert!(crate::writes_dispatch::try_write(&state, "sp:toolbox:mods", &[]).is_none());
        assert!(crate::writes_dispatch::try_write(&state, "silver:unknown-write-channel", &[]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_mod_id_rejects_negative_wraparound_and_non_integers() {
        assert_eq!(parse_mod_id(&json!({"modId": 42})), 42);
        assert_eq!(parse_mod_id(&json!({"modId": 0})), 0);
        assert_eq!(parse_mod_id(&json!({"modId": -1})), 0, "negative must not wrap to huge u64");
        assert_eq!(parse_mod_id(&json!({"modId": "42"})), 0, "string is not an integer");
        assert_eq!(parse_mod_id(&json!({})), 0, "missing modId defaults to 0");
    }
}
