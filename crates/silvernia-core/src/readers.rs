use crate::game::GameLayout;
use crate::ini::read_ini;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Ctx {
    pub user_data: PathBuf,
    pub game: Option<GameLayout>,
}

impl Ctx {
    pub fn silver_dir(&self) -> PathBuf {
        let s = self.user_data.join("silver");
        if s.exists() {
            s
        } else {
            self.user_data.clone()
        }
    }

    pub fn bin_dir(&self) -> Option<PathBuf> {
        self.game.as_ref().map(|g| g.bin_dir.clone())
    }
}

pub fn read_json_file(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn mtime_ms(path: &Path) -> f64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

pub fn screenshots_list(ctx: &Ctx) -> Value {
    let Some(dir) = ctx.bin_dir() else {
        return json!({"ok": false, "items": []});
    };
    let mut items: Vec<(String, u64, f64)> = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".png") {
                items.push((name, file_size(&e.path()), mtime_ms(&e.path())));
            }
        }
    }
    items.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let items: Vec<Value> = items
        .into_iter()
        .take(60)
        .map(|(name, size, mt)| json!({"name": name, "size": size, "mtimeMs": mt}))
        .collect();
    json!({"ok": true, "dir": dir.to_string_lossy(), "items": items})
}

pub fn launch_args_get(_ctx: &Ctx) -> Value {
    let path = std::env::var("LOCALAPPDATA")
        .map(|l| std::path::PathBuf::from(l).join("SilverPalaceManager").join("settings.json"))
        .unwrap_or_else(|_| std::env::temp_dir().join("SilverPalaceManager").join("settings.json"));
    let args = read_json_file(&path)
        .and_then(|v| v.get("launch_args").and_then(|x| x.as_str()).map(|s| s.to_string()))
        .unwrap_or_default();
    json!({"ok": true, "args": args})
}

fn fps_rgba_to_hex(val: &str) -> (String, f64) {
    let parts: Vec<Option<f64>> = val.split(',').map(|x| x.trim().parse::<f64>().ok()).collect();
    if parts.len() < 3 || parts[..3].iter().any(|x| x.is_none()) {
        return ("#ffe29c".to_string(), 1.0);
    }
    let to_h = |v: f64| format!("{:02x}", (v * 255.0).round().clamp(0.0, 255.0) as i64);
    let alpha = if parts.len() >= 4 {
        parts[3].map(|a| a.clamp(0.3, 1.0)).unwrap_or(1.0)
    } else {
        1.0
    };
    (format!("#{}{}{}", to_h(parts[0].unwrap()), to_h(parts[1].unwrap()), to_h(parts[2].unwrap())), alpha)
}

fn fps_norm_key(spec: &str) -> String {
    let t = spec.trim();
    if t.is_empty() {
        return "0,0,0,0".to_string();
    }
    let re = regex::Regex::new(r"^\d{1,3},[01],[01],[01]$").unwrap();
    if re.is_match(t) {
        t.to_string()
    } else {
        "0,0,0,0".to_string()
    }
}

fn ini_get<'a>(ini: &'a crate::ini::Ini, sec: &str, key: &str) -> Option<&'a str> {
    ini.get(sec, key)
}

pub fn fps_osd_get(ctx: &Ctx) -> Value {
    let running = crate::process::find_process("SilverPalaceClient-Win64-Shipping.exe");
    let Some(bin) = ctx.bin_dir() else {
        return json!({"ok": true, "available": false, "running": running});
    };
    let ini_path = bin.join("ReShade.ini");
    if !ini_path.is_file() {
        return json!({"ok": true, "available": false, "running": running});
    }
    let ini = match read_ini(&ini_path) {
        Some(i) => i,
        None => return json!({"ok": true, "available": false, "running": running}),
    };
    let g = |sec: &str, key: &str| ini_get(&ini, sec, key).unwrap_or("");
    let (hex, alpha) = fps_rgba_to_hex(g("STYLE", "ColFPSText"));
    let pos_raw: i64 = g("OVERLAY", "FPSPosition").parse().unwrap_or(0);
    let scale_raw: f64 = g("OVERLAY", "FPSScale").parse::<f64>().unwrap_or(1.0);
    let scale = if scale_raw.is_finite() { (scale_raw.clamp(0.6, 2.5) * 100.0).round() / 100.0 } else { 1.0 };
    let preset_path = g("GENERAL", "PresetPath").split([char::from(92), '/']).next_back().unwrap_or("").to_string();
    json!({
        "ok": true,
        "available": true,
        "running": running,
        "showFps": g("OVERLAY", "ShowFPS") == "1",
        "showFrameTime": g("OVERLAY", "ShowFrameTime") == "1",
        "showClock": g("OVERLAY", "ShowClock") == "1",
        "clockFormat": if g("OVERLAY", "ClockFormat") == "1" { 1 } else { 0 },
        "position": pos_raw.clamp(0, 3),
        "noFontScaling": g("OVERLAY", "NoFontScaling") == "1",
        "showPresetName": g("OVERLAY", "ShowPresetName") == "1",
        "showPresetTransition": g("OVERLAY", "ShowPresetTransitionMessage") == "1",
        "showScreenshotMsg": g("OVERLAY", "ShowScreenshotMessage") != "0",
        "fpsScale": scale,
        "textColor": hex,
        "textAlpha": alpha,
        "keyFps": fps_norm_key(g("INPUT", "KeyFPS")),
        "keyFrametime": fps_norm_key(g("INPUT", "KeyFrametime")),
        "presetPath": preset_path,
    })
}

fn identify_proxy(p: &Path) -> Value {
    let st = match std::fs::metadata(p) {
        Ok(m) if m.is_file() => m,
        _ => return json!({"present": false, "size": 0, "owner": "empty"}),
    };
    let size = st.len();
    let data: Vec<u8> = if size <= 16777216 {
        match std::fs::read(p) {
            Ok(d) => d,
            Err(_) => return json!({"present": true, "size": size, "owner": "unknown"}),
        }
    } else {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = match std::fs::File::open(p) {
            Ok(f) => f,
            Err(_) => return json!({"present": true, "size": size, "owner": "unknown"}),
        };
        let mut head = vec![0u8; 1048576];
        let mut tail = vec![0u8; 4194304];
        let hn = f.read(&mut head).unwrap_or(0);
        let _ = f.seek(SeekFrom::Start(size.saturating_sub(4194304)));
        let tn = f.read(&mut tail).unwrap_or(0);
        let mut d = head[..hn].to_vec();
        d.extend_from_slice(&tail[..tn]);
        d
    };
    let txt: String = data.iter().map(|&b| b as char).collect();
    let owner = if regex::Regex::new(r"(?i)Everlight|AuroraTeam|Aurora's Engine").unwrap().is_match(&txt) {
        "everlight"
    } else if regex::Regex::new(r"(?i)UE4SS").unwrap().is_match(&txt) {
        "ue4ss"
    } else if regex::Regex::new(r"(?i)ViModLoader").unwrap().is_match(&txt) {
        "vimod"
    } else if regex::Regex::new(r"(?i)ReShade").unwrap().is_match(&txt) {
        "reshade"
    } else {
        "unknown"
    };
    json!({"present": true, "size": size, "owner": owner})
}

pub fn proxy_dll_status(ctx: &Ctx) -> Value {
    let slots = ["dbghelp.dll", "winmm.dll", "version.dll", "dwmapi.dll", "xinput1_4.dll", "d3d12.dll"];
    let running = crate::process::find_process("SilverPalaceClient-Win64-Shipping.exe");
    let Some(bin) = ctx.bin_dir() else {
        return json!({"ok": true, "proxies": [], "activeEverlight": "", "running": running});
    };
    let mut proxies = vec![];
    let mut active = String::new();
    for name in slots {
        let p = bin.join(name);
        let info = identify_proxy(&p);
        if info.get("owner").and_then(|x| x.as_str()) == Some("everlight") && active.is_empty() {
            active = name.trim_end_matches(".dll").to_string();
        }
        let protected = matches!(name, "dwmapi.dll" | "xinput1_4.dll" | "d3d12.dll");
        let mut entry = json!({"name": name});
        if let Some(obj) = info.as_object() {
            for (k, v) in obj {
                entry[k] = v.clone();
            }
        }
        entry["protected"] = json!(protected);
        proxies.push(entry);
    }
    json!({"ok": true, "proxies": proxies, "activeEverlight": active, "running": running})
}

pub fn backup_list(ctx: &Ctx) -> Value {
    let dir = ctx.user_data.join("snapshots");
    let mut items = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            items.push(json!({"name": name, "size": file_size(&e.path()), "mtimeMs": mtime_ms(&e.path())}));
        }
    }
    json!({"ok": true, "dir": dir.to_string_lossy(), "items": items})
}

fn key_file_state(path: &Path) -> Value {
    match std::fs::read_to_string(path) {
        Ok(raw) => {
            let raw = raw.trim();
            json!({"exists": !raw.is_empty(), "encrypted": raw.starts_with("enc:")})
        }
        Err(_) => json!({"exists": false, "encrypted": false}),
    }
}

pub fn security_status(ctx: &Ctx) -> Value {
    let nexus = ctx.user_data.join("nexus-api-key.txt");
    let gemini = ctx.user_data.join("gemini-api-key.txt");
    json!({
        "cspStrict": true,
        "sandboxEnabled": true,
        "httpsOnly": true,
        "sha256Updater": true,
        "dpapiAvailable": crate::dpapi::available(),
        "nexusKey": key_file_state(&nexus),
        "geminiKey": key_file_state(&gemini),
    })
}

pub fn gemini_key_get(ctx: &Ctx) -> Value {
    let env_key = std::env::var("GEMINI_API_KEY").map(|k| !k.trim().is_empty()).unwrap_or(false);
    let file_key = ctx.user_data.join("gemini-api-key.txt").exists();
    json!({"ok": true, "hasKey": env_key || file_key})
}

pub fn workshop_has_nexus_key(ctx: &Ctx) -> Value {
    let fp = ctx.user_data.join("nexus-api-key.txt");
    let raw = std::fs::read_to_string(&fp).unwrap_or_default();
    let raw = raw.trim();
    let key = if let Some(enc) = raw.strip_prefix("enc:") {
        crate::dpapi::decrypt_base64(enc).map(|s| s.trim().to_string()).unwrap_or_default()
    } else {
        raw.to_string()
    };
    let has = !key.is_empty();
    json!(has)
}

pub fn app_update_prefs_get(ctx: &Ctx) -> Value {
    let cfg = crate::config::Config::load(&ctx.silver_dir());
    let auto_check = cfg.get("updateAutoCheck").and_then(|v| v.as_bool()).unwrap_or(true);
    let auto_download = cfg.get("updateAutoDownload").and_then(|v| v.as_bool()).unwrap_or(false);
    json!({"autoCheck": auto_check, "autoDownload": auto_download})
}

pub fn write_startup_events(ctx: &Ctx, toolbox_dir: &Path, packaged: bool) {
    let log = ctx.silver_dir().join("logs").join("toolbox.log");
    if let Some(parent) = log.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ts = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut lines = vec![];
    // electron emits the game-location line twice per session (initial resolve +
    // re-resolution), with the launcher line in between; verified against goldens
    // in all three fixture states.
    let mut game_line: Option<String> = None;
    if let Some(game) = &ctx.game {
        let exe = game.exe.to_string_lossy().replace('/', "\\");
        game_line = Some(format!(
            "Thư mục game (Không rõ khu vực · Dùng gần nhất): {} | 游戏位置（未知区服 · 上次使用）：{}",
            exe, exe
        ));
        if let Some(l) = game_line.clone() {
            lines.push(l);
        }
    }
    let has_launcher = ctx.game.as_ref().and_then(|g| g.launcher.as_ref()).is_some();
    if ctx.game.is_some() {
        if has_launcher {
            let lp = ctx.game.as_ref().and_then(|g| g.launcher.as_ref()).map(|p| p.to_string_lossy().replace('/', "\\")).unwrap_or_default();
            lines.push(format!("Trình khởi chạy chính thức: {} | 官方启动器：{}", lp, lp));
        } else {
            lines.push("Chọn trình khởi chạy chính thức tương ứng ở trang chính. | 未找到匹配的官方启动器，请在首页选择启动器。".to_string());
        }
        if let Some(l) = game_line {
            lines.push(l);
        }
    }
    lines.push(format!("started {} toolbox={} packaged={}", crate::status::APP_VERSION, toolbox_dir.to_string_lossy(), packaged));
    let mut out = String::new();
    for l in lines {
        out.push_str(&format!("{} {}
", ts, l));
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = f.write_all(out.as_bytes());
    }
}

pub fn event_log(ctx: &Ctx) -> Value {
    let log = ctx.silver_dir().join("logs").join("toolbox.log");
    let text = std::fs::read_to_string(&log).unwrap_or_default();
    let mut entries: Vec<(String, String)> = vec![];
    let mut cur: Option<(String, String)> = None;
    for raw in text.lines() {
        let is_head = {
            let b = raw.as_bytes();
            b.len() >= 21
                && b[4] == b'-' && b[7] == b'-' && b.get(10) == Some(&b'T')
                && b.get(13) == Some(&b':') && b.get(16) == Some(&b':')
                && b[..4].iter().all(|c| c.is_ascii_digit())
                && b.iter().take(26).any(|&c| c == b'Z')
        };
        if is_head {
            let time = raw.split_whitespace().next().unwrap_or("").to_string();
            let body = raw[time.len()..].trim_start().to_string();
            if let Some(c) = cur.take() {
                entries.push(c);
            }
            cur = Some((time, body));
        } else if let Some((_, body)) = cur.as_mut() {
            if !raw.is_empty() {
                body.push('\n');
                body.push_str(raw);
            }
        }
    }
    if let Some(c) = cur.take() {
        entries.push(c);
    }
    let mut out: Vec<Value> = vec![];
    for (time, body) in entries.into_iter().rev().take(100).rev() {
        let (en, zh) = match body.rfind(" | ") {
            Some(i) => (body[..i].to_string(), body[i + 3..].to_string()),
            None => (body.clone(), body.clone()),
        };
        if zh.trim().is_empty() || zh.trim() == "undefined" {
            continue;
        }
        let en = if en.trim().is_empty() || en.trim() == "undefined" { zh.clone() } else { en };
        out.push(json!({"time": time, "text": {"zh": zh, "en": en}}));
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|e| {
        let k = format!("{}|{}", e["time"], e["text"]["zh"]);
        seen.insert(k)
    });
    out.sort_by(|a, b| a["time"].as_str().cmp(&b["time"].as_str()));
    json!(out)
}

fn is_elevated() -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("fltmc")
        .creation_flags(0x08000000)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn write_probe(dir: &Path) -> &'static str {
    let probe = dir.join(format!(".toolbox-access-{}.tmp", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            "ok"
        }
        Err(e) => match e.kind() {
            std::io::ErrorKind::NotFound => "missing",
            std::io::ErrorKind::PermissionDenied => "denied",
            _ => "ok",
        },
    }
}

pub fn access(ctx: &Ctx) -> Value {
    let game = ctx.game.as_ref().map(|g| write_probe(Path::new(&g.root)));
    json!({"elevated": is_elevated(), "game": game})
}

pub fn mod_queue_get(ctx: &Ctx) -> Value {
    let queue = ctx.user_data.join("silver-mod-queue.json");
    let items = read_json_file(&queue).filter(|v| v.is_array()).unwrap_or_else(|| json!([]));
    let running = crate::process::find_process("SilverPalaceClient-Win64-Shipping.exe");
    json!({"items": items, "applying": false, "gameRunning": running})
}

pub fn freecam_config(ctx: &Ctx) -> Value {
    let Some(bin) = ctx.bin_dir() else {
        return json!({"installed": false, "values": {}, "lastAntiDither": false});
    };
    let dir = bin.join("ue4ss").join("Mods").join("FreeCamDither");
    let ini_path = dir.join("freecam.ini");
    let text = match std::fs::read_to_string(&ini_path) {
        Ok(t) => t,
        Err(_) => return json!({"installed": false, "values": {}, "lastAntiDither": false}),
    };
    let mut values = serde_json::Map::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some(eq) = line.find('=') {
            let key = line[..eq].trim().to_string();
            let val = line[eq + 1..].trim();
            let v = if val == "1" && (key == "anti_dither" || key == "keyboard_hook") {
                json!(true)
            } else if val == "0" && (key == "anti_dither" || key == "keyboard_hook") {
                json!(false)
            } else if let Ok(n) = val.parse::<i64>() {
                json!(n)
            } else if let Ok(f) = val.parse::<f64>() {
                json!(f)
            } else {
                json!(val)
            };
            values.insert(key, v);
        }
    }
    let last = std::fs::read_to_string(dir.join("dither_state.txt"))
        .map(|s| s.trim() == "1" || s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or_else(|_| values.get("anti_dither").and_then(|v| v.as_bool()).unwrap_or(false));
    json!({"installed": true, "values": values, "lastAntiDither": last})
}

pub fn agent_bridge_status(ctx: &Ctx) -> Value {
    let state_path = ctx.user_data.join("agent-bridge.json");
    let st = read_json_file(&state_path).unwrap_or_else(|| json!({}));
    let pid = st.get("pid").and_then(|v| v.as_u64()).unwrap_or(0);
    let running = pid != 0 && pid_alive(pid);
    json!({
        "enabled": st.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false),
        "running": running,
        "host": st.get("host").and_then(|v| v.as_str()).unwrap_or("127.0.0.1"),
        "port": st.get("port").and_then(|v| v.as_u64()).unwrap_or(0),
        "startedAt": st.get("startedAt").cloned().unwrap_or(Value::Null),
        "stateFile": state_path.to_string_lossy(),
        "cliPath": std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("silvernia-cli.exe").to_string_lossy().to_string())).map(Value::from).unwrap_or(Value::Null),
    })
}

fn pid_alive(pid: u64) -> bool {
    crate::process::pid_alive(pid)
}

pub fn mod_overlay(args: &[Value]) -> Value {
    let a = args.first().cloned().unwrap_or_else(|| json!({}));
    let get = |k: &str| a.get(k).cloned().unwrap_or(Value::Null);
    let key = a.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let accelerator = decode_accelerator(&key);
    let shortcut_arg = a.get("shortcut").and_then(|v| v.as_bool()).unwrap_or(false);
    let root = get("root");
    let shortcut = if shortcut_arg && !root.is_null() { "ready" } else { "off" };
    let mut out = serde_json::Map::new();
    out.insert("lang".into(), get("lang"));
    out.insert("pinned".into(), json!(false));
    out.insert("shortcut".into(), json!(shortcut));
    out.insert("accelerator".into(), json!(accelerator));
    out.insert("visible".into(), json!(false));
    out.insert("running".into(), get("running"));
    out.insert("game".into(), get("game"));
    if !root.is_null() {
        out.insert("root".into(), root);
    }
    Value::Object(out)
}

fn decode_accelerator(key: &str) -> String {
    let parts: Vec<&str> = key.split(',').collect();
    if parts.len() < 4 {
        return String::new();
    }
    let vk: u32 = parts[0].trim().parse().unwrap_or(0);
    let ctrl = parts.get(1).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) != 0;
    let shift = parts.get(2).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) != 0;
    let alt = parts.get(3).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0) != 0;
    let ch = if (0x30..=0x39).contains(&vk) || (0x41..=0x5a).contains(&vk) {
        char::from_u32(vk).map(|c| c.to_string()).unwrap_or_default()
    } else {
        format!("Key{}", vk)
    };
    let mut mods = vec![];
    if ctrl { mods.push("Ctrl"); }
    if alt { mods.push("Alt"); }
    if shift { mods.push("Shift"); }
    if mods.is_empty() { ch } else { format!("{}+{}", mods.join("+"), ch) }
}
