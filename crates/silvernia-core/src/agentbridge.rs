use crate::readers::{read_json_file, Ctx};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct BridgeInfo {
    pub enabled: bool,
    pub running: bool,
    pub host: String,
    pub port: u16,
    pub token: String,
    pub started_at: String,
    /// per-start shutdown latch: stop() flips the flag of the generation it is
    /// stopping, so a rapid stop/start cycle never kills the fresh listener.
    pub stop_flag: Option<Arc<AtomicBool>>,
}

static AGENT_EMIT: std::sync::OnceLock<Box<dyn Fn(&str, Value) + Send + Sync>> = std::sync::OnceLock::new();

pub fn set_agent_emit(f: Box<dyn Fn(&str, Value) + Send + Sync>) {
    let _ = AGENT_EMIT.set(f);
}

fn agent_emit(channel: &str, payload: Value) {
    if let Some(f) = AGENT_EMIT.get() {
        f(channel, payload);
    }
}

fn slot() -> &'static Mutex<BridgeInfo> {
    static SLOT: Mutex<BridgeInfo> = Mutex::new(BridgeInfo {
        enabled: false,
        running: false,
        host: String::new(),
        port: 0,
        token: String::new(),
        started_at: String::new(),
        stop_flag: None,
    });
    &SLOT
}

const NEW_INFO: fn() -> BridgeInfo = || BridgeInfo {
    enabled: false,
    running: false,
    host: "127.0.0.1".to_string(),
    port: 0,
    token: String::new(),
    started_at: String::new(),
    stop_flag: None,
};

pub fn prefs_enabled(ctx: &Ctx) -> bool {
    read_json_file(&ctx.user_data.join("silvernia-agent.json"))
        .and_then(|j| j.get("enabled").and_then(|v| v.as_bool()))
        .unwrap_or(true)
}

fn iso_now() -> String {
    crate::repair::auto_repair_scan_iso()
}

fn random_token() -> String {
    let mut bytes = [0u8; 32];
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        unsafe {
            let _ = BCryptGenRandom(None, &mut bytes[..], BCRYPT_USE_SYSTEM_PREFERRED_RNG);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            ^ (std::process::id() as u64) << 32;
        let mut x = seed.max(1);
        for b in bytes.iter_mut() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
    }
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn json_response(out: &mut Vec<u8>, code: u16, body: &str) {
    let head = format!(
        "HTTP/1.1 {} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        code,
        body.len()
    );
    out.extend_from_slice(head.as_bytes());
    out.extend_from_slice(body.as_bytes());
}

fn handle_request(req: &str, port: u16, token: &str, ctx: &Ctx) -> (u16, String) {
    let mut lines = req.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");
    let mut host_ok = false;
    let mut auth_ok = false;
    for line in lines.by_ref() {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim().to_lowercase();
            let v = v.trim();
            if k == "host" {
                let h = v.to_lowercase();
                host_ok = h == format!("127.0.0.1:{}", port) || h == format!("localhost:{}", port);
            }
            if k == "authorization" {
                if let Some(bearer) = v.strip_prefix("Bearer ") {
                    auth_ok = bearer.trim() == token;
                }
            }
        }
    }
    if !host_ok {
        return (403, json!({"ok": false, "error": "Forbidden host header"}).to_string());
    }
    if !auth_ok {
        return (401, json!({"ok": false, "error": "Unauthorized"}).to_string());
    }
    let route = format!("{} {}", method, path.split('?').next().unwrap_or("/"));
    let body_text = req.split("\r\n\r\n").nth(1).unwrap_or("").trim().to_string();
    let body_json: Value = if body_text.is_empty() {
        json!({})
    } else {
        serde_json::from_str(&body_text).unwrap_or_else(|_| json!({}))
    };
    match route.as_str() {
        "GET /v1/health" => (
            200,
            json!({"ok": true, "version": crate::status::APP_VERSION, "pid": std::process::id(), "host": "127.0.0.1", "port": port}).to_string(),
        ),
        "GET /v1/status" => {
            let cfg = read_json_file(&ctx.user_data.join("silver").join("config.json"));
            let game_dir = cfg
                .as_ref()
                .and_then(|c| c.get("gameExe"))
                .and_then(|v| v.as_str())
                .and_then(|e| std::path::Path::new(e).parent().map(|p| p.to_string_lossy().to_string()))
                .unwrap_or_default();
            let nx = key_encrypted(&ctx.user_data.join("nexus-api-key.txt"));
            let gm = key_encrypted(&ctx.user_data.join("gemini-api-key.txt"));
            (
                200,
                json!({
                    "ok": true,
                    "version": crate::status::APP_VERSION,
                    "lang": cfg.as_ref().and_then(|c| c.get("lang")).and_then(|v| v.as_str()).unwrap_or("en"),
                    "gpuPack": cfg.as_ref().and_then(|c| c.get("gpuPack")).cloned().unwrap_or(Value::Null),
                    "gameDir": game_dir,
                    "running": crate::game::game_running(),
                    "security": {"cspStrict": true, "sandboxEnabled": true, "httpsOnly": true, "sha256Updater": true, "dpapiAvailable": crate::dpapi::available(), "nexusKey": nx, "geminiKey": gm},
                    "bridge": {"host": "127.0.0.1", "port": port, "pid": std::process::id()}
                })
                .to_string(),
            )
        }
        "GET /v1/doctor" => {
            let rep = crate::repair::auto_repair_scan(ctx);
            (200, json!({"ok": true, "report": rep}).to_string())
        }
        "GET /v1/mods" => {
            let inst = read_json_file(&ctx.user_data.join("silver-workshop-installed.json")).unwrap_or_else(|| json!({}));
            let cfg = read_json_file(&ctx.user_data.join("silver").join("config.json"));
            let game_dir = cfg
                .as_ref()
                .and_then(|c| c.get("gameExe"))
                .and_then(|v| v.as_str())
                .and_then(|e| std::path::Path::new(e).parent().and_then(|p| p.parent()).map(|p| p.to_string_lossy().to_string()))
                .unwrap_or_default();
            let count_paks = |dir: &std::path::Path, depth: u32| -> u64 {
                fn walk(dir: &std::path::Path, depth: u32) -> u64 {
                    if depth > 3 {
                        return 0;
                    }
                    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
                    let mut c = 0;
                    for e in rd.flatten() {
                        let ft = match e.file_type() { Ok(f) => f, Err(_) => continue };
                        if ft.is_dir() {
                            c += walk(&e.path(), depth + 1);
                        } else if e.file_name().to_string_lossy().to_lowercase().ends_with(".pak") {
                            c += 1;
                        }
                    }
                    c
                }
                let _ = depth;
                walk(dir, 0)
            };
            let mut aurora = 0u64;
            let mut splocal = 0u64;
            let mut tilde = 0u64;
            if !game_dir.is_empty() {
                let root = std::path::Path::new(&game_dir);
                aurora = count_paks(&root.join("SilverPalace").join("Content").join("Paks").join("AuroraMods"), 0);
                splocal = count_paks(&root.join("SilverPalace").join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient"), 0);
                tilde = count_paks(&root.join("SilverPalace").join("Content").join("Paks").join("~mods"), 0);
            }
            let ws_count = inst.as_object().map(|o| o.len()).unwrap_or(0);
            let workshop: Vec<Value> = inst
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(id, v)| {
                            json!({"id": id, "modName": v.get("modName").and_then(|x| x.as_str()).unwrap_or(""), "version": v.get("version").and_then(|x| x.as_str()).unwrap_or("")})
                        })
                        .collect()
                })
                .unwrap_or_default();
            (
                200,
                json!({"ok": true, "counts": {"workshopInstalled": ws_count, "auroraPaks": aurora, "spLocalPaks": splocal, "tildePaks": tilde}, "workshop": workshop}).to_string(),
            )
        }
        "GET /v1/graphics" => {
            let cfg = read_json_file(&ctx.user_data.join("silver").join("config.json"));
            let bin_dir = cfg
                .as_ref()
                .and_then(|c| c.get("gameExe"))
                .and_then(|v| v.as_str())
                .and_then(|e| std::path::Path::new(e).parent().map(|p| p.to_path_buf()));
            let raw = bin_dir
                .as_ref()
                .and_then(|b| std::fs::read_to_string(b.join("ReShade.ini")).ok())
                .unwrap_or_default();
            let pa = |sec: &str, key: &str| -> String {
                crate::ini::Ini::parse(&raw).get(sec, key).unwrap_or("").to_string()
            };
            let empty = raw.is_empty();
            let _ = empty;
            (
                200,
                json!({
                    "ok": true,
                    "hasReshadeIni": !raw.is_empty(),
                    "overlay": {
                        "showFps": pa("OVERLAY", "ShowFPS") == "1",
                        "showFrameTime": pa("OVERLAY", "ShowFrameTime") == "1",
                        "fpsPosition": pa("OVERLAY", "FPSPosition").parse::<f64>().unwrap_or(0.0),
                        "fpsScale": pa("STYLE", "FPSScale").parse::<f64>().unwrap_or(1.0),
                    },
                    "dlss5": {
                        "neuralUplift": pa("RenoDX.DLSS5", "NeuralUplift") == "1",
                        "nrPasses": pa("RenoDX.DLSS5", "NRPasses").parse::<f64>().unwrap_or(2.0),
                        "nrToggleKey": if pa("RenoDX.DLSS5", "NRToggleKey").is_empty() { json!("35") } else { json!(pa("RenoDX.DLSS5", "NRToggleKey")) },
                    },
                    "mfg": {
                        "enabled": pa("RenoDX.MFGUnlock", "Enabled") == "1",
                        "forceMultiplier": pa("RenoDX.MFGUnlock", "ForceMultiplier").parse::<f64>().unwrap_or(0.0),
                        "dynamicMfg": pa("RenoDX.MFGUnlock", "DynamicMFG") == "1",
                    }
                })
                .to_string(),
            )
        }
        "POST /v1/repair" => {
            let only: Option<Vec<String>> = body_json.get("only").and_then(|v| v.as_array()).map(|a| {
                a.iter().filter_map(|x| x.as_str().map(|s| s.chars().take(40).collect::<String>())).take(20).collect()
            });
            let mut opts = json!({"dryRun": body_json.get("dryRun").and_then(|v| v.as_bool()).unwrap_or(false)});
            if let Some(o) = only {
                opts.as_object_mut().unwrap().insert("only".into(), json!(o));
            }
            let host = crate::host::select_host();
            let rep = crate::repair::auto_repair_run(ctx, &opts, host.as_ref());
            (200, json!({"ok": true, "report": rep}).to_string())
        }
        "POST /v1/config/backup" => {
            let cfg = read_json_file(&ctx.user_data.join("silver").join("config.json"));
            let saved = cfg.as_ref().map(|c| crate::repair::save_rolling_config_backup(&ctx.user_data, c)).unwrap_or(false);
            (200, json!({"ok": saved, "path": ctx.user_data.join("silver").join("config.lastgood.json").to_string_lossy().to_string()}).to_string())
        }
        "POST /v1/ui/navigate" => {
            const ALLOWED: [&str; 11] = ["home", "frame", "filters", "mods", "presets", "sptools", "wikivn", "keys", "diag", "restore", "update"];
            let page = body_json.get("page").and_then(|v| v.as_str()).unwrap_or("").to_string();
            // electron's set has 12 entries incl "about"; keep both lists aligned
            const ALLOWED_FULL: [&str; 12] = ["home", "frame", "filters", "mods", "presets", "sptools", "wikivn", "keys", "diag", "restore", "update", "about"];
            let _ = ALLOWED;
            if !ALLOWED_FULL.contains(&page.as_str()) {
                (400, json!({"ok": false, "error": "Invalid page"}).to_string())
            } else {
                agent_emit("silver:agent-command", json!({"type": "navigate", "page": page}));
                (200, json!({"ok": true, "page": page}).to_string())
            }
        }
        "POST /v1/ui/toast" => {
            let tone_raw = body_json.get("tone").and_then(|v| v.as_str()).unwrap_or("info");
            let tone = if ["ok", "warn", "info"].contains(&tone_raw) { tone_raw } else { "info" };
            let message: String = body_json.get("message").and_then(|v| v.as_str()).unwrap_or("").chars().take(200).collect();
            if message.is_empty() {
                (400, json!({"ok": false, "error": "Empty message"}).to_string())
            } else {
                agent_emit("silver:agent-command", json!({"type": "toast", "tone": tone, "message": message}));
                (200, json!({"ok": true, "tone": tone, "message": message}).to_string())
            }
        }
        _ => (404, json!({"ok": false, "error": "Unknown route"}).to_string()),
    }
}

fn key_encrypted(fp: &std::path::Path) -> bool {
    std::fs::read_to_string(fp)
        .map(|s| s.trim().starts_with("enc:"))
        .unwrap_or(false)
}

fn write_user_json_safe(user_data: &std::path::Path, filename: &str, state: &Value) -> std::io::Result<()> {
    let fp = user_data.join(filename);
    if crate::mods::has_reparse_ancestor_or_target(&fp) {
        return Err(std::io::Error::other("refusing to write json through symlink or reparse point"));
    }
    crate::writes::engine::atomic_write(&fp, serde_json::to_string_pretty(state).unwrap_or_default().as_bytes())
}

pub fn start(ctx: Ctx) {
    if !prefs_enabled(&ctx) {
        if let Ok(mut g) = slot().lock() {
            *g = NEW_INFO();
            g.enabled = false;
        }
        return;
    }
    if slot().lock().map(|g| g.running).unwrap_or(false) {
        return;
    }
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => return,
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let token = random_token();
    let started_at = iso_now();
    let stop = Arc::new(AtomicBool::new(false));
    {
        if let Ok(mut g) = slot().lock() {
            *g = BridgeInfo {
                enabled: true,
                running: true,
                host: "127.0.0.1".to_string(),
                port,
                token: token.clone(),
                started_at: started_at.clone(),
                stop_flag: Some(stop.clone()),
            };
        }
    }
    let state = json!({
        "enabled": true,
        "host": "127.0.0.1",
        "port": port,
        "token": token,
        "pid": std::process::id(),
        "version": crate::status::APP_VERSION,
        "startedAt": started_at,
    });
    let _ = std::fs::create_dir_all(ctx.user_data.as_path());
    let _ = write_user_json_safe(ctx.user_data.as_path(), "agent-bridge.json", &state);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(mut s) = stream else { continue };
            let ctx2 = clone_ctx(&ctx);
            std::thread::spawn(move || {
                let mut buf = [0u8; 65536];
                let mut data = vec![];
                // content-length aware: stop only when the POST body is complete
                // (Electron `_abReadBody` caps at 16384 bytes).
                loop {
                    match s.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            data.extend_from_slice(&buf[..n]);
                            if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                                let head = String::from_utf8_lossy(&data[..pos]).to_lowercase();
                                let mut want = 0usize;
                                for line in head.lines() {
                                    if let Some(cl) = line.strip_prefix("content-length:") {
                                        want = cl.trim().parse().unwrap_or(0);
                                    }
                                }
                                if data.len() >= pos + 4 + want || data.len() > 60000 {
                                    break;
                                }
                            }
                            if data.len() > 60000 {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let text = String::from_utf8_lossy(&data).to_string();
                let info = slot().lock().map(|g| (g.port, g.token.clone())).unwrap_or((0, String::new()));
                let mut out = vec![];
                let (code, body) = handle_request(&text, info.0, &info.1, &ctx2);
                json_response(&mut out, code, &body);
                let _ = s.write_all(&out);
            });
        }
    });
}

/// Electron `_abStop` (main_full.cjs @1734129): close the server, reset the
/// info block and remove the state file. The accept thread is woken with a
/// best-effort loopback connect so it can observe the stop flag.
pub fn stop(ctx: &Ctx) {
    let (flag, port) = match slot().lock() {
        Ok(mut g) => {
            let f = g.stop_flag.clone();
            let p = g.port;
            *g = NEW_INFO();
            (f, p)
        }
        Err(_) => (None, 0),
    };
    if let Some(f) = flag {
        f.store(true, Ordering::SeqCst);
    }
    if port > 0 {
        let _ = TcpStream::connect(("127.0.0.1", port));
    }
    let fp = ctx.user_data.join("agent-bridge.json");
    if !crate::mods::has_reparse_ancestor_or_target(&fp) {
        let _ = std::fs::remove_file(&fp);
    }
}

/// silver:agent-bridge-set-enabled — writes `{enabled}` into silvernia-agent.json,
/// then starts or stops the bridge. Disable returns the exact fixed shape
/// Electron produces; enable returns the live status snapshot.
pub fn set_enabled(ctx: &Ctx, flag: bool) -> Value {
    let fp = ctx.user_data.join("silvernia-agent.json");
    if let Some(dir) = fp.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&fp, serde_json::to_string_pretty(&json!({"enabled": flag})).unwrap_or_default());
    if flag {
        start(clone_ctx(ctx));
        status(ctx)
    } else {
        stop(ctx);
        json!({"enabled": false, "running": false, "host": "127.0.0.1", "port": 0, "startedAt": ""})
    }
}

fn clone_ctx(ctx: &Ctx) -> Ctx {
    Ctx {
        user_data: ctx.user_data.clone(),
        game: None,
    }
}

pub fn status(ctx: &Ctx) -> Value {
    let enabled = prefs_enabled(ctx);
    let info = slot().lock().map(|g| BridgeInfo {
        enabled: g.enabled,
        running: g.running,
        host: g.host.clone(),
        port: g.port,
        token: String::new(),
        started_at: g.started_at.clone(),
        stop_flag: None,
    });
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let cli = exe_dir.map(|d| d.join("silvernia-cli.exe"));
    let cli_path = cli.filter(|p| p.exists()).map(|p| p.to_string_lossy().replace('/', "\\")).unwrap_or_default();
    if let Ok(g) = info {
        let _ = g.enabled;
        json!({
            "enabled": enabled,
            "running": g.running,
            "host": if g.host.is_empty() { "127.0.0.1".to_string() } else { g.host },
            "port": g.port,
            "startedAt": g.started_at,
            "stateFile": ctx.user_data.join("agent-bridge.json").to_string_lossy().replace('/', "\\"),
            "cliPath": cli_path,
        })
    } else {
        json!({
            "enabled": enabled,
            "running": false,
            "host": "127.0.0.1",
            "port": 0,
            "startedAt": "",
            "stateFile": ctx.user_data.join("agent-bridge.json").to_string_lossy().replace('/', "\\"),
            "cliPath": cli_path,
        })
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_at(ud: &std::path::Path) -> Ctx {
        Ctx { user_data: ud.to_path_buf(), game: None }
    }

    #[test]
    fn prefs_enabled_key_encrypted_and_random_token() {
        let ud = crate::testutil::unique_dir("agentbridge-prefs");
        std::fs::create_dir_all(&ud).unwrap();
        let ctx = ctx_at(&ud);

        // prefs_enabled: absent file defaults to true
        assert!(prefs_enabled(&ctx), "absent -> true");
        std::fs::write(ud.join("silvernia-agent.json"), serde_json::to_string(&json!({"enabled": false})).unwrap()).unwrap();
        assert!(!prefs_enabled(&ctx), "enabled:false -> false");
        std::fs::write(ud.join("silvernia-agent.json"), serde_json::to_string(&json!({"enabled": true})).unwrap()).unwrap();
        assert!(prefs_enabled(&ctx), "enabled:true -> true");

        // key_encrypted: missing / plaintext / enc:-prefixed
        let kf = ud.join("key.txt");
        assert!(!key_encrypted(&kf), "missing -> false");
        std::fs::write(&kf, "secret").unwrap();
        assert!(!key_encrypted(&kf), "plaintext -> false");
        std::fs::write(&kf, "  enc:deadbeef \n").unwrap();
        assert!(key_encrypted(&kf), "enc: prefix after trim -> true");

        // random_token: 64 lowercase hex chars, unique across calls
        let t1 = random_token();
        assert_eq!(t1.len(), 64, "64 hex chars");
        assert!(t1.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "lowercase hex: {}", t1);
        let t2 = random_token();
        assert_ne!(t1, t2, "two tokens differ");

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn handle_request_enforces_host_header_and_bearer_auth() {
        let ud = crate::testutil::unique_dir("agentbridge-auth");
        std::fs::create_dir_all(&ud).unwrap();
        let ctx = ctx_at(&ud);
        let port = 4567u16;
        let token = "tok";

        // wrong host header -> 403
        let (code, body) = handle_request("GET /v1/health HTTP/1.1\r\nHost: evil.com:1234\r\n\r\n", port, token, &ctx);
        assert_eq!(code, 403);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"], json!("Forbidden host header"));

        // valid 127.0.0.1 host but missing auth -> 401
        let (code, body) = handle_request("GET /v1/health HTTP/1.1\r\nHost: 127.0.0.1:4567\r\n\r\n", port, token, &ctx);
        assert_eq!(code, 401);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"], json!("Unauthorized"));

        // valid localhost host but wrong bearer -> 401
        let (code, _) = handle_request("GET /v1/health HTTP/1.1\r\nHost: localhost:4567\r\nAuthorization: Bearer wrong\r\n\r\n", port, token, &ctx);
        assert_eq!(code, 401);

        // valid host + bearer, unknown route -> 404
        let (code, body) = handle_request("GET /v1/nope HTTP/1.1\r\nHost: 127.0.0.1:4567\r\nAuthorization: Bearer tok\r\n\r\n", port, token, &ctx);
        assert_eq!(code, 404);
        assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"], json!("Unknown route"));

        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn handle_request_serves_health_status_and_json_response_framing() {
        let ud = crate::testutil::unique_dir("agentbridge-routes");
        std::fs::create_dir_all(ud.join("silver")).unwrap();
        std::fs::write(
            ud.join("silver").join("config.json"),
            serde_json::to_string(&json!({"lang": "vi", "gameExe": "C:\\Games\\SP\\SilverPalace.exe"})).unwrap(),
        )
        .unwrap();
        std::fs::write(ud.join("nexus-api-key.txt"), "enc:abc").unwrap();
        let ctx = ctx_at(&ud);
        let port = 4567u16;
        let token = "tok";
        let auth = "Authorization: Bearer tok\r\n";

        // GET /v1/health?ping=1 -> 200 with version/host/port (query string stripped)
        let req = format!("GET /v1/health?ping=1 HTTP/1.1\r\nHost: 127.0.0.1:4567\r\n{}\r\n", auth);
        let (code, body) = handle_request(&req, port, token, &ctx);
        assert_eq!(code, 200);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["ok"], json!(true));
        assert_eq!(v["version"], json!(crate::status::APP_VERSION));
        assert_eq!(v["host"], json!("127.0.0.1"));
        assert_eq!(v["port"], json!(4567));

        // GET /v1/status -> lang vi, nexusKey true, geminiKey false, bridge.port
        let req = format!("GET /v1/status HTTP/1.1\r\nHost: 127.0.0.1:4567\r\n{}\r\n", auth);
        let (code, body) = handle_request(&req, port, token, &ctx);
        assert_eq!(code, 200);
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["ok"], json!(true));
        assert_eq!(v["lang"], json!("vi"));
        assert_eq!(v["security"]["nexusKey"], json!(true));
        assert_eq!(v["security"]["geminiKey"], json!(false));
        assert_eq!(v["bridge"]["port"], json!(4567));

        // json_response framing: exact HTTP/1.1 header + content-length + body
        let mut buf = vec![];
        json_response(&mut buf, 200, "{\"ok\":true}");
        let s = String::from_utf8(buf).unwrap();
        assert!(s.starts_with("HTTP/1.1 200 OK\r\n"), "status line: {:?}", s);
        assert!(s.contains("Content-Type: application/json\r\n"), "content type");
        assert!(s.contains("Content-Length: 11\r\n"), "content length 11");
        assert!(s.ends_with("\r\n\r\n{\"ok\":true}"), "header/body split + body: {:?}", s);

        let _ = std::fs::remove_dir_all(&ud);
    }
}
