use crate::readers::{read_json_file, Ctx};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;

pub struct BridgeInfo {
    pub enabled: bool,
    pub running: bool,
    pub host: String,
    pub port: u16,
    pub token: String,
    pub started_at: String,
}

fn slot() -> &'static Mutex<BridgeInfo> {
    static SLOT: Mutex<BridgeInfo> = Mutex::new(BridgeInfo {
        enabled: false,
        running: false,
        host: String::new(),
        port: 0,
        token: String::new(),
        started_at: String::new(),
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
        _ => (404, json!({"ok": false, "error": "Unknown route"}).to_string()),
    }
}

fn key_encrypted(fp: &std::path::Path) -> bool {
    std::fs::read_to_string(fp)
        .map(|s| s.trim().starts_with("enc:"))
        .unwrap_or(false)
}

pub fn start(ctx: Ctx) {
    if !prefs_enabled(&ctx) {
        if let Ok(mut g) = slot().lock() {
            *g = NEW_INFO();
            g.enabled = false;
        }
        return;
    }
    let listener = match TcpListener::bind("127.0.0.1:0") {
        Ok(l) => l,
        Err(_) => return,
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let token = random_token();
    let started_at = iso_now();
    {
        if let Ok(mut g) = slot().lock() {
            *g = BridgeInfo {
                enabled: true,
                running: true,
                host: "127.0.0.1".to_string(),
                port,
                token: token.clone(),
                started_at: started_at.clone(),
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
    let _ = std::fs::write(ctx.user_data.join("agent-bridge.json"), serde_json::to_string_pretty(&state).unwrap_or_default());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let ctx2 = clone_ctx(&ctx);
            std::thread::spawn(move || {
                let mut buf = [0u8; 65536];
                let mut data = vec![];
                loop {
                    match s.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            data.extend_from_slice(&buf[..n]);
                            if data.windows(4).any(|w| w == b"\r\n\r\n") || data.len() > 60000 {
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
