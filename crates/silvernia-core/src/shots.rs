use crate::deploy::ua_layout;
use crate::readers::Ctx;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run_helper(resources: &Path, args: &[&str]) -> Result<String, Value> {
    let exe = resources.join("silver").join("bin").join("sp-helper.exe");
    if !exe.is_file() {
        return Err(json!({"code": "missing-payload", "message": {"zh": "未找到内置 Rust 核心助手（sp-helper.exe）。", "en": "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm."}}));
    }
    use std::os::windows::process::CommandExt;
    let out = Command::new(&exe)
        .args(args)
        .creation_flags(0x08000000)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .output();
    match out {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Ok(o) => {
            let msg = String::from_utf8_lossy(&o.stderr).trim().to_string();
            let msg = if msg.is_empty() { "Rust 助手执行失败。".to_string() } else { msg };
            Err(json!({"code": "helper-error", "message": {"zh": msg, "en": msg}}))
        }
        Err(e) => {
            let msg = format!("{}", e);
            Err(json!({"code": "helper-error", "message": {"zh": msg, "en": msg}}))
        }
    }
}

pub fn vi_manifest(resources: &Path) -> Result<Value, Value> {
    let out = run_helper(resources, &["vi-manifest"])?;
    serde_json::from_str(&out).map_err(|e| json!({"code": "helper-error", "message": {"zh": format!("{}", e), "en": format!("{}", e)}}))
}

fn mime_for(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        ".png" => "image/png",
        ".jpg" | ".jpeg" => "image/jpeg",
        ".bmp" => "image/bmp",
        ".webp" => "image/webp",
        _ => "image/png",
    }
}

fn is_real_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.is_dir() && !m.file_type().is_symlink()).unwrap_or(false)
}

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2).div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(T[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(T[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let re_sec = regex::Regex::new(r"^\s*\[([^\]]+)\]\s*$").unwrap();
    let re_kv = regex::Regex::new(r"^\s*([^=;#]+?)\s*=(.*)$").unwrap();
    let mut inside = false;
    let mut found = None;
    for line in text.split("\r\n").flat_map(|l| l.split('\n')) {
        if let Some(x) = re_sec.captures(line) {
            inside = x[1].trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(x) = re_kv.captures(line) {
            if x[1].trim().eq_ignore_ascii_case(key) {
                found = Some(x[2].trim().to_string());
            }
        }
    }
    found
}

pub fn latest_screenshot(ctx: &Ctx) -> Value {
    let game = match &ctx.game {
        Some(g) => g,
        None => return Value::Null,
    };
    let root = Path::new(&game.root);
    let mut dirs: Vec<PathBuf> = vec![root.to_path_buf(), root.join("DLSS5 Screenshots")];
    let ini = root.join("ReShade.ini");
    if ini.is_file() {
        if let Ok(text) = std::fs::read_to_string(&ini) {
            if let Some(save) = ini_value(&text, "SCREENSHOT", "SavePath") {
                let save = save.trim().to_string();
                if !save.is_empty() {
                    let re_abs = regex::Regex::new(r"(?i)^[a-z]:[\\/]").unwrap();
                    let p = if re_abs.is_match(&save) { PathBuf::from(&save) } else { root.join(&save) };
                    if !dirs.contains(&p) {
                        dirs.push(p);
                    }
                }
            }
        }
    }
    let re_img = regex::Regex::new(r"(?i)\.(png|jpe?g|bmp|webp)$").unwrap();
    let mut best: Option<(PathBuf, u64)> = None;
    for dir in dirs {
        if !is_real_dir(&dir) {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if !re_img.is_match(&name) {
                    continue;
                }
                if let Ok(st) = ent.metadata() {
                    if st.is_file() && st.len() <= 40 * 1048576 {
                        if let Ok(mt) = st.modified() {
                            if let Ok(d) = mt.duration_since(std::time::UNIX_EPOCH) {
                                let ms = d.as_millis() as u64;
                                if best.as_ref().map(|(_, t)| ms > *t).unwrap_or(true) {
                                    best = Some((ent.path(), ms));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    match best {
        None => Value::Null,
        Some((path, _)) => {
            let data = match std::fs::read(&path) {
                Ok(d) => d,
                Err(_) => return Value::Null,
            };
            let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_else(|| ".png".into());
            Value::String(format!("data:{};base64,{}", mime_for(&ext), b64(&data)))
        }
    }
}

pub fn screenshot_thumb(ctx: &Ctx, name: &str) -> Value {
    let bad = json!({"ok": false, "dataUrl": ""});
    let game = match &ctx.game {
        Some(g) => g,
        None => return bad,
    };
    let base = Path::new(name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if base.is_empty() || base != name || !regex::Regex::new(r"(?i)\.(png|jpe?g|webp)$").unwrap().is_match(&base) {
        return bad;
    }
    let (bin_dir, _, _) = ua_layout(Path::new(&game.root));
    let fp = bin_dir.join(&base);
    let data = match std::fs::read(&fp) {
        Ok(d) => d,
        Err(_) => return bad,
    };
    let img = match image::load_from_memory(&data) {
        Ok(i) => i,
        Err(_) => return bad,
    };
    let width = img.width();
    let height = img.height();
    if width == 0 || height == 0 {
        return bad;
    }
    let new_h = (320u64 * height as u64 / width as u64).max(1) as u32;
    let resized = img.resize_exact(320, new_h, image::imageops::FilterType::Lanczos3);
    let mut buf = std::io::Cursor::new(Vec::new());
    if resized.write_to(&mut buf, image::ImageFormat::Jpeg).is_err() {
        return bad;
    }
    json!({"ok": true, "dataUrl": format!("data:image/jpeg;base64,{}", b64(&buf.into_inner()))})
}
