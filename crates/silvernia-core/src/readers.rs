use crate::game::GameLayout;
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

const SCREENSHOT_LIMIT: usize = 200;

struct RankedScreenshot {
    metadata: (String, u64, f64),
    order: usize,
}

impl Ord for RankedScreenshot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Better (newer, then lexically earlier) rows sort first. The heap
        // maximum is consequently the worst row to replace. Ordinal resolves
        // exact ties as in the previous stable full sort.
        other.metadata.2.total_cmp(&self.metadata.2)
            .then_with(|| self.metadata.0.cmp(&other.metadata.0))
            .then_with(|| self.order.cmp(&other.order))
    }
}
impl PartialOrd for RankedScreenshot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for RankedScreenshot {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == std::cmp::Ordering::Equal
    }
}
impl Eq for RankedScreenshot {}

/// Pure newest-first image metadata ranking. At most the displayed 200
/// records are retained, independent of how many directory entries exist.
pub fn rank_screenshot_metadata(
    rows: impl IntoIterator<Item = (String, u64, f64)>,
) -> Vec<(String, u64, f64)> {
    let mut best = std::collections::BinaryHeap::with_capacity(SCREENSHOT_LIMIT);
    for (order, metadata) in rows.into_iter().enumerate() {
        let row = RankedScreenshot { metadata, order };
        if best.len() < SCREENSHOT_LIMIT {
            best.push(row);
        } else if let Some(mut worst) = best.peek_mut() {
            if row < *worst {
                *worst = row;
            }
        }
    }
    best.into_sorted_vec().into_iter().map(|row| row.metadata).collect()
}

pub fn screenshots_list(ctx: &Ctx) -> Value {
    let Some(dir) = ctx.bin_dir() else {
        return json!({"ok": true, "dir": "", "items": []});
    };
    let rows = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if ![".png", ".jpg", ".jpeg", ".webp"].iter().any(|ext| lower.ends_with(ext)) {
            return None;
        }
        // Match the regular files-only gallery; never list directories
        // or symlinks by their apparent extension.
        if !e.file_type().map(|ty| ty.is_file()).unwrap_or(false) {
            return None;
        }
        let meta = e.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        let modified = meta.modified().ok()?;
        let ms = match modified.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_secs_f64() * 1000.0,
            Err(e) => -(e.duration().as_secs_f64() * 1000.0),
        };
        // One metadata read supplies both fields; don't invent zero
        // values for a path removed during scanning.
        Some((name, meta.len(), ms))
    });
    let items: Vec<Value> = rank_screenshot_metadata(rows)
        .into_iter()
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

// The Electron display reads decimal prefixes (parseFloat / parseInt)
// and defaults invalid or infinite values. Keep the fields positional.
fn fps_number_prefix(text: &str, integer: bool) -> Option<f64> {
    let grammar = if integer {
        r"^[+-]?[0-9]+"
    } else {
        r"^[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?"
    };
    let re = regex::Regex::new(grammar).ok()?;
    let value = re.find(text.trim_start())?.as_str().parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}

fn fps_rgba_to_hex(val: &str) -> (String, f64) {
    let parts: Vec<Option<f64>> = val.split(',').take(4).map(|x| fps_number_prefix(x, false)).collect();
    if parts.len() < 3 || parts[..3].iter().any(|x| x.is_none()) {
        return ("#ffe29c".to_string(), 1.0);
    }
    let to_h = |v: f64| format!("{:02x}", (v.clamp(0.0, 1.0) * 255.0).round() as i64);
    let alpha = parts.get(3).copied().flatten().unwrap_or(1.0).clamp(0.3, 1.0);
    (format!("#{}{}{}", to_h(parts[0].unwrap()), to_h(parts[1].unwrap()), to_h(parts[2].unwrap())),
        (alpha * 100.0).round() / 100.0)
}

fn fps_norm_key(spec: &str) -> String {
    let t = spec.trim();
    if t.is_empty() {
        return "0,0,0,0".to_string();
    }
    let re = regex::Regex::new(r"^[0-9]{1,3},[01],[01],[01]$").unwrap();
    if re.is_match(t) {
        t.to_string()
    } else {
        "0,0,0,0".to_string()
    }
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
    let text = match crate::status::read_text(&ini_path) {
        Some(text) => text,
        None => return json!({"ok": true, "available": false, "running": running}),
    };
    fps_display_state(&text, running)
}

fn fps_display_state(text: &str, running: bool) -> Value {
    let text = text.trim_start_matches('\u{FEFF}');
    let g = |sec: &str, key: &str| crate::status::ha(text, sec, key).unwrap_or_default();
    let (hex, alpha) = fps_rgba_to_hex(&g("STYLE", "ColFPSText"));
    let pos_raw = fps_number_prefix(&g("OVERLAY", "FPSPosition"), true).unwrap_or(0.0).clamp(0.0, 3.0) as i64;
    let scale_raw = fps_number_prefix(&g("STYLE", "FPSScale"), false).unwrap_or(1.0);
    let scale = (scale_raw.clamp(0.6, 2.5) * 100.0).round() / 100.0;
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
        "keyFps": fps_norm_key(&g("INPUT", "KeyFPS")),
        "keyFrametime": fps_norm_key(&g("INPUT", "KeyFrametime")),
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

// The manifest contains metadata, not the actual backed-up files. Keep the
// existing complete JSON projection for normal snapshots, but never load a
// giant, possibly damaged manifest into the renderer's response.
const MAX_BACKUP_MANIFEST_BYTES: u64 = 4 * 1024 * 1024;

fn read_backup_inventory_manifest(path: &Path) -> Option<Value> {
    use std::io::Read;
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BACKUP_MANIFEST_BYTES {
        return None;
    }
    // Bound the actual read too, since a file can grow after metadata lookup.
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_BACKUP_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > MAX_BACKUP_MANIFEST_BYTES {
        return None;
    }
    // Match read_json_file's strict UTF-8 handling.
    let text = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str(text).ok()
}

pub fn backup_list(ctx: &Ctx) -> Value {
    let dir = crate::writes::backup::backup_root(ctx);
    let mut items = Vec::new();
    // Keep this UI projection exclusively read-only. The writer's list
    // helper feeds create/apply/delete IPC results and remains unchanged.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for ent in entries.flatten() {
            let name = ent.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(id_suffix) = name.strip_prefix("backup-") else { continue };
            if !(6..=48).contains(&id_suffix.len()) || !id_suffix.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
                continue;
            }
            if !ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let manifest = ent.path().join("manifest.json");
            if let Some(mf) = read_backup_inventory_manifest(&manifest) {
                if mf.get("id").and_then(Value::as_str) == Some(name) {
                    items.push(mf);
                }
            }
        }
    }
    items.sort_by(|a, b| {
        let ka = a.get("createdAt").and_then(Value::as_str).unwrap_or("");
        let kb = b.get("createdAt").and_then(Value::as_str).unwrap_or("");
        kb.cmp(ka)
    });
    json!({"ok":true, "dir":dir.to_string_lossy(), "items":items})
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

/// Electron `_suReadPrefs` (main_full.cjs @1670257): silvernia-update.json in
/// userData; autoCheck defaults true (only an explicit `false` disables),
/// autoDownload defaults false; missing or corrupt file yields the defaults.
mod update_prefs_readonly;

pub fn app_update_prefs_get(ctx: &Ctx) -> Value {
    update_prefs_readonly::get(&ctx.user_data)
}


/// Strictly-increasing log timestamps: the in-app panel sorts on them, so lines
/// emitted in the same millisecond must still keep their emission order (electron
/// writes each line when the work happens, so real gaps usually order them).
fn log_ts() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut ms = LAST.load(Ordering::SeqCst);
    loop {
        let want = if now > ms { now } else { ms + 1 };
        match LAST.compare_exchange(ms, want, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => {
                ms = want;
                break;
            }
            Err(cur) => ms = cur,
        }
    }
    let secs = ms / 1000;
    let millis = ms % 1000;
    let dt = chrono::DateTime::from_timestamp(secs as i64, (millis * 1_000_000) as u32).unwrap_or_default();
    dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn write_startup_events(ctx: &Ctx, toolbox_dir: &Path, packaged: bool) {
    let silver = ctx.silver_dir();
    let logs_dir = silver.join("logs");
    let log = logs_dir.join("toolbox.log");
    if crate::mods::has_reparse_ancestor_or_target(&log) {
        return;
    }
    let _ = std::fs::create_dir_all(&logs_dir);
    if crate::mods::has_reparse_ancestor_or_target(&log) {
        return;
    }
    let mut lines = vec![];
    // electron's useGame emits the game-location line once per startup (shadow-
    // verified against raw toolbox.log tails); a second emission only happens on
    // runtime re-resolution, not boot.
    if let Some(game) = &ctx.game {
        let exe = game.exe.to_string_lossy().replace('/', "\\");
        // label composition ported from electron qr(): LI(identity) + source —
        // region/platform come from game.conf.dat + channel hints, so a global
        // official install reads 国际服 · 官方 · 上次使用 exactly.
        let (region, platform, _) = crate::deploy::pa_identity(&game.root);
        let base = crate::deploy::li_region(platform.as_deref(), &region);
        let bzh = base.get("zh").and_then(|v| v.as_str()).unwrap_or("未知区服");
        let bvi = base.get("en").and_then(|v| v.as_str()).unwrap_or("Không rõ khu vực");
        lines.push(format!(
            "Thư mục game ({} · Dùng gần nhất): {} | 游戏位置（{} · 上次使用）：{}",
            bvi, exe, bzh, exe
        ));
    }
    let has_launcher = ctx.game.as_ref().and_then(|g| g.launcher.as_ref()).is_some();
    if ctx.game.is_some() {
        if has_launcher {
            let lp = ctx.game.as_ref().and_then(|g| g.launcher.as_ref()).map(|p| p.to_string_lossy().replace('/', "\\")).unwrap_or_default();
            lines.push(format!("Trình khởi chạy chính thức: {} | 官方启动器：{}", lp, lp));
        } else {
            lines.push("Chọn trình khởi chạy chính thức tương ứng ở trang chính. | 未找到匹配的官方启动器，请在首页选择启动器。".to_string());
        }
    }
    lines.push(format!("started {} toolbox={} packaged={}", crate::status::APP_VERSION, toolbox_dir.to_string_lossy(), packaged));
    let mut out = String::new();
    for l in lines {
        // each line gets its own emission timestamp, matching electron's
        // per-call log writes (the in-app panel sorts on them).
        let ts = log_ts();
        out.push_str(&format!("{} {}
", ts, l));
    }
    use std::io::Write;
    if crate::mods::has_reparse_ancestor_or_target(&log) {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
        let _ = f.write_all(out.as_bytes());
    }
}

// Event history is a display summary, not a full-log export. Bound both
// physical lines and logical multiline records independently of file size.
const EVENT_LINE_LIMIT: usize = 64 * 1024;
const EVENT_BODY_LIMIT: usize = 64 * 1024;

pub fn event_log(ctx: &Ctx) -> Value {
    let log = ctx.silver_dir().join("logs").join("toolbox.log");
    let Ok(file) = std::fs::File::open(&log) else { return json!([]) };
    parse_event_rows(std::io::BufReader::new(file)).unwrap_or_else(|_| json!([]))
}

// Return None at EOF, Some(true) for a discarded oversized physical line.
// Keep at most a prefix of the line and consume the rest without allocating it.
fn read_event_line(
    reader: &mut impl std::io::BufRead,
    line: &mut Vec<u8>,
) -> std::io::Result<Option<bool>> {
    line.clear();
    let mut seen = false;
    let mut oversized = false;
    // At the cap, one additional CR may be the first byte of CRLF. Track
    // only that possibility, never an extra payload byte in the buffer.
    let mut extra_cr = false;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(seen.then_some(oversized || extra_cr));
        }
        seen = true;
        let delim = buf.iter().position(|&b| b == b'\n');
        let len = delim.unwrap_or(buf.len());
        let keep = len.min(EVENT_LINE_LIMIT - line.len());
        line.extend_from_slice(&buf[..keep]);
        if keep != len {
            if !extra_cr && &buf[keep..len] == b"\r" {
                extra_cr = true;
            } else {
                oversized = true;
            }
        }
        reader.consume(len + usize::from(delim.is_some()));
        if delim.is_some() {
            // Equivalent to the ordinary LF/CRLF splitting used before.
            if !oversized && !extra_cr && line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Some(oversized));
        }
    }
}

fn parse_event_rows(mut reader: impl std::io::BufRead) -> std::io::Result<Value> {
    // The timestamp ends at Z; a single whitespace separator is optional.
    // Don't split at arbitrary spaces inside the event body.
    let header = regex::Regex::new(r"^([0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+Z)\s?(.*)$").unwrap();
    let mut last = std::collections::VecDeque::<(String, String, String)>::with_capacity(100);
    let mut finish = |time: String, body: String| {
        let (en, zh) = match body.rfind(" | ") {
            Some(i) => (&body[..i], &body[i + 3..]),
            None => (body.as_str(), body.as_str()),
        };
        if zh.trim().is_empty() || zh.trim() == "undefined" {
            return;
        }
        let en = if en.trim() == "undefined" { zh } else { en };
        // Filter empty/undefined parsed events before choosing the last
        // 100 valid rows. Deduplication is deliberately after this cap.
        if last.len() == 100 {
            last.pop_front();
        }
        last.push_back((time, zh.to_string(), en.to_string()));
    };
    let mut cur = None::<(String, String)>;
    let mut line = Vec::with_capacity(EVENT_LINE_LIMIT);
    while let Some(oversized) = read_event_line(&mut reader, &mut line)? {
        // Decode each complete physical line like the former UTF-8 decoder;
        // invalid bytes in one line don't erase subsequent valid records.
        let raw = String::from_utf8_lossy(&line);
        if oversized {
            // A new oversized header ends the preceding valid event. An
            // oversized continuation invalidates its entire pending event.
            // Never return a fragment as if it were a complete log record.
            if header.is_match(&raw) {
                if let Some((time, body)) = cur.take() {
                    finish(time, body);
                }
            } else {
                cur = None;
            }
            continue;
        }
        if let Some(captures) = header.captures(&raw) {
            if let Some((time, body)) = cur.take() {
                finish(time, body);
            }
            if captures[2].len() <= EVENT_BODY_LIMIT {
                cur = Some((captures[1].to_string(), captures[2].to_string()));
            }
        } else if let Some((_, body)) = cur.as_mut() {
            if !raw.is_empty() {
                let len = body.len().saturating_add(1).saturating_add(raw.len());
                if len > EVENT_BODY_LIMIT {
                    cur = None;
                } else {
                    body.push('\n');
                    body.push_str(&raw);
                }
            }
        }
    }
    if let Some((time, body)) = cur {
        finish(time, body);
    }
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<_> = last.into_iter().filter_map(|(time, zh, en)| {
        if !seen.insert((time.clone(), zh.clone())) {
            return None;
        }
        Some(json!({"time": time, "text": {"zh": zh, "en": en}}))
    }).collect();
    // Stable timestamp ordering retains the file order for ties.
    out.sort_by(|a, b| a["time"].as_str().cmp(&b["time"].as_str()));
    Ok(json!(out))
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
    // Oracle HS has no reparse pre-check: probe for real. A junctioned game
    // dir is refused with the invalid-path symlink message at operation time
    // (lock_acquire), never as a misleading "run as admin" here.
    static PROBE_CTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = PROBE_CTR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let probe = dir.join(format!(".toolbox-access-{}-{}-{}.tmp", std::process::id(), nanos, seq));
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
    // The writer owns the queue's busy flags. Use the same projection instead
    // of hardcoding an idle state when a job is applying or restarting.
    crate::writes::queue::queue_get(ctx)
}

pub fn freecam_config(ctx: &Ctx) -> Value {
    let Some(game) = ctx.game.as_ref() else {
        return json!({"installed": false, "values": {}, "lastAntiDither": false});
    };
    let paths = crate::writes::gfx::orch::GfxPaths::for_user_data(&ctx.user_data);
    let cfg = crate::writes::gfx::orch::MsConfig::load(&paths.data_dir);
    let memo = cfg.memo(&game.root.to_string_lossy());
    let saved_ini = memo.get("freeCamIni").and_then(Value::as_str);
    crate::writes::gfx::freecam::freecam_config_values(
        &game.root,
        Some(&paths.resources_dir),
        saved_ini,
    )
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
    // Display only. The packed renderer falls back to its default label when the
    // supplied key has no overlay label. This does not bind or validate input.
    const DEFAULT: &str = "Alt+O";
    let mut fields = key.split(',').map(|field| {
        field.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
    });
    let raw = fields.next().unwrap_or_default();
    if raw.len() > 3 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return DEFAULT.into();
    }
    let Ok(vk) = raw.parse::<u8>() else { return DEFAULT.into() };
    let mut flags = [false; 3];
    for (i, value) in fields.enumerate() {
        let Some(flag) = flags.get_mut(i) else { return DEFAULT.into() };
        match value {
            "0" => (),
            "1" => *flag = true,
            _ => return DEFAULT.into(),
        }
    }
    let [ctrl, shift, alt] = flags;
    let label = match vk {
        115 if alt => return DEFAULT.into(),
        112..=135 => format!("F{}", vk - 111),
        33 => "PageUp".into(),
        34 => "PageDown".into(),
        35 => "End".into(),
        36 => "Home".into(),
        45 => "Insert".into(),
        32 if ctrl || alt => "Space".into(),
        b'0'..=b'9' | b'A'..=b'Z' if ctrl || alt => char::from(vk).to_string(),
        _ => return DEFAULT.into(),
    };
    format!("{}{}{}{}", if ctrl { "Ctrl+" } else { "" },
        if shift { "Shift+" } else { "" }, if alt { "Alt+" } else { "" }, label)
}

#[cfg(test)]
mod fps_display_tests {
    use super::*;

    fn display(text: &str) -> Value {
        fps_display_state(text, false)
    }

    #[test]
    fn style_scale_is_selected_not_an_unrelated_overlay_key() {
        let d = display("[STYLE]\nFPSScale=1.75\n[OVERLAY]\nFPSScale=2.25");
        assert_eq!(d["fpsScale"], 1.75);
        assert_eq!(display("[STYLE]\nFPSScale=99")["fpsScale"], 2.5);
        assert_eq!(display("[STYLE]\nFPSScale=NaN")["fpsScale"], 1.0);
    }

    #[test]
    fn finite_colors_and_rounded_opacity_only() {
        let d = display("[STYLE]\nColFPSText=NaN,0.5,0.25,0.8");
        assert_eq!(d["textColor"], "#ffe29c");
        assert_eq!(d["textAlpha"], 1.0);
        let d = display("[STYLE]\nColFPSText=1,0.5,0.25,NaN");
        assert_eq!(d["textColor"], "#ff8040");
        assert_eq!(d["textAlpha"], 1.0);
        let d = display("[STYLE]\nColFPSText=1,0.5,0.25,0.555");
        assert_eq!(d["textAlpha"], 0.56);
        assert_eq!(
            display("[STYLE]\nColFPSText=-0.5,1.2,0.5,0.1")["textColor"],
            "#00ff80"
        );
        assert_eq!(
            display("[STYLE]\nColFPSText=-0.5,1.2,0.5,0.1")["textAlpha"],
            0.3
        );
    }

    #[test]
    fn mixed_case_bom_and_equal_keys_take_latest_value() {
        let d=display("\u{feff}[sTyLe]\nfpsSCALE=1.3\nFPSScale=2.0\nColFPSText=1,1,1,1\n[ overlay ]\nshowfps=1\nShowFPS=0\nSHOWCLOCK=1");
        assert_eq!(d["fpsScale"], 2.0);
        assert_eq!(d["textColor"], "#ffffff");
        assert_eq!(d["showFps"], false);
        assert_eq!(d["showClock"], true);
    }

    #[test]
    fn numeric_prefixes_match_electron_and_hotkeys_are_ascii() {
        let d=display("[STYLE]\nFPSScale=1.65 ; comment\nColFPSText=1,.5,2.5e-1,0.6 # alpha\n[OVERLAY]\nFPSPosition=2 ; comment\n[INPUT]\nKeyFPS=١,0,0,0\nKeyFrametime=70,1,0,0");
        assert_eq!(d["fpsScale"], 1.65);
        assert_eq!(d["textColor"], "#ff8040");
        assert_eq!(d["textAlpha"], 0.6);
        assert_eq!(d["position"], 2);
        assert_eq!(d["keyFps"], "0,0,0,0");
        assert_eq!(d["keyFrametime"], "70,1,0,0");
    }

    #[test]
    fn missing_fields_keep_safe_defaults() {
        let d = display("");
        assert_eq!(d["fpsScale"], 1.0);
        assert_eq!(d["textColor"], "#ffe29c");
        assert_eq!(d["textAlpha"], 1.0);
        assert_eq!(d["showFps"], false);
        assert_eq!(d["showScreenshotMsg"], true);
    }
}
