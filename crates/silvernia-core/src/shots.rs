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
    std::fs::symlink_metadata(p)
        .map(|m| m.is_dir() && !m.file_type().is_symlink() && !crate::mods::is_reparse_point(p))
        .unwrap_or(false)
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
                let ep = ent.path();
                if let Ok(st) = std::fs::symlink_metadata(&ep) {
                    if !st.file_type().is_symlink()
                        && !crate::mods::is_reparse_point(&ep)
                        && st.is_file()
                        && st.len() <= 40 * 1048576
                    {
                        if let Ok(mt) = st.modified() {
                            if let Ok(d) = mt.duration_since(std::time::UNIX_EPOCH) {
                                let ms = d.as_millis() as u64;
                                if best.as_ref().map(|(_, t)| ms > *t).unwrap_or(true) {
                                    best = Some((ep, ms));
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

// Match the existing 40 MiB source ceiling for latest_screenshot. Keep ordinary
// thumbnails 320 pixels wide, but do not enlarge a tall crop beyond 2048 high.
const THUMB_SOURCE_BYTES: usize = 40 * 1024 * 1024;
const THUMB_WIDTH: u32 = 320;
const THUMB_MAX_HEIGHT: u32 = 2048;
// A generous per-axis guard also bounds the dimensions entering Lanczos
// resampling. Retain the image crate's existing decoder allocation limits.
const THUMB_MAX_SOURCE_AXIS: u32 = 32_768;
// Bound the decoded pixel area independently of the compressed source size
// and the decoder's best-effort allocation budget. Keep 8K/DCI screenshots.
const THUMB_MAX_SOURCE_PIXELS: u64 = 40 * 1024 * 1024;

fn read_thumbnail_bytes(reader: impl std::io::Read, observed_len: u64, max: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    if observed_len > max as u64 {
        return None;
    }
    let mut data = Vec::with_capacity(observed_len as usize);
    reader.take((max as u64).checked_add(1)?).read_to_end(&mut data).ok()?;
    (data.len() <= max).then_some(data)
}

fn thumbnail_dimensions(width: u32, height: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 || width > THUMB_MAX_SOURCE_AXIS || height > THUMB_MAX_SOURCE_AXIS
        || u64::from(width) * u64::from(height) > THUMB_MAX_SOURCE_PIXELS
    {
        return None;
    }
    let scaled_h = (u64::from(THUMB_WIDTH) * u64::from(height) / u64::from(width)).max(1);
    if scaled_h <= u64::from(THUMB_MAX_HEIGHT) {
        return Some((THUMB_WIDTH, scaled_h as u32));
    }
    let scaled_w = (u64::from(THUMB_MAX_HEIGHT) * u64::from(width) / u64::from(height)).max(1);
    Some((scaled_w as u32, THUMB_MAX_HEIGHT))
}

fn thumbnail_jpeg(data: &[u8], max_source_axis: u32) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(max_source_axis);
    limits.max_image_height = Some(max_source_axis);
    reader.limits(limits.clone());
    let decoder = reader.into_decoder().ok()?;
    thumbnail_decoder_jpeg(decoder, limits)
}

fn thumbnail_decoder_jpeg(mut decoder: impl image::ImageDecoder, mut limits: image::Limits) -> Option<Vec<u8>> {
    let (source_width, source_height) = decoder.dimensions();
    let (width, height) = thumbnail_dimensions(source_width, source_height)?;
    // Keep ImageReader::decode's output-buffer reservation and decoder limits,
    // but reject an excessive pixel area before allocating that output buffer.
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let img = image::DynamicImage::from_decoder(decoder).ok()?;
    let resized = img.resize_exact(width, height, image::imageops::FilterType::Lanczos3);
    let mut buf = std::io::Cursor::new(Vec::new());
    resized.write_to(&mut buf, image::ImageFormat::Jpeg).ok()?;
    Some(buf.into_inner())
}

pub fn screenshot_thumb(ctx: &Ctx, name: &str) -> Value {
    let bad = json!({"ok": false, "dataUrl": ""});
    let game = match &ctx.game {
        Some(g) => g,
        None => return bad,
    };
    let base = Path::new(name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if base.is_empty()
        || base != name
        || crate::mods::sanitize_rel(&base).is_err()
        || !regex::Regex::new(r"(?i)\.(png|jpe?g|webp)$").unwrap().is_match(&base)
    {
        return bad;
    }
    let (bin_dir, _, _) = ua_layout(Path::new(&game.root));
    let fp = bin_dir.join(&base);
    let Ok(st) = std::fs::symlink_metadata(&fp) else {
        return bad;
    };
    if st.file_type().is_symlink() || crate::mods::is_reparse_point(&fp) || !st.is_file() {
        return bad;
    }
    let jpeg = std::fs::File::open(&fp).ok().and_then(|file| {
        let meta = file.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        let data = read_thumbnail_bytes(file, meta.len(), THUMB_SOURCE_BYTES)?;
        thumbnail_jpeg(&data, THUMB_MAX_SOURCE_AXIS)
    });
    match jpeg {
        Some(bytes) => json!({"ok": true, "dataUrl": format!("data:image/jpeg;base64,{}", b64(&bytes))}),
        None => bad,
    }
}

#[cfg(test)]
mod thumbnail_budget_tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn ordinary_landscape_and_portrait_keep_previous_size() {
        for (w, h, expected) in [
            (1920, 1080, (320, 180)), (1080, 1920, (320, 568)),
            (7680, 4320, (320, 180)), (1, 1, (320, 320)), (1280, 8192, (320, 2048)),
        ] {
            assert_eq!(thumbnail_dimensions(w, h), Some(expected));
        }
    }

    #[test]
    fn tall_crop_fits_proportionally_and_width_never_disappears() {
        assert_eq!(thumbnail_dimensions(24, 192), Some((256, 2048)));
        assert_eq!(thumbnail_dimensions(1, THUMB_MAX_SOURCE_AXIS), Some((1, 2048)));
    }

    #[test]
    fn geometry_refuses_empty_or_out_of_policy_source_dimensions() {
        assert_eq!(thumbnail_dimensions(0, 2), None);
        assert_eq!(thumbnail_dimensions(2, 0), None);
        assert_eq!(thumbnail_dimensions(THUMB_MAX_SOURCE_AXIS + 1, 2), None);
        assert_eq!(thumbnail_dimensions(2, THUMB_MAX_SOURCE_AXIS + 1), None);
        assert_eq!(thumbnail_dimensions(THUMB_MAX_SOURCE_AXIS, 1), Some((320, 1)));
    }

    #[test]
    fn encoded_source_at_the_bound_is_kept() {
        assert_eq!(read_thumbnail_bytes(Cursor::new(b"12345678"), 8, 8).as_deref(), Some(&b"12345678"[..]));
    }

    #[test]
    fn oversized_metadata_does_not_read_the_source() {
        let mut reader = Cursor::new([0u8; 16]);
        assert_eq!(read_thumbnail_bytes(&mut reader, 16, 8), None);
        assert_eq!(reader.position(), 0);
    }

    #[test]
    fn source_growth_is_detected_with_one_lookahead_byte() {
        let mut reader = Cursor::new([0u8; 16]);
        assert_eq!(read_thumbnail_bytes(&mut reader, 4, 8), None);
        assert_eq!(reader.position(), 9);
    }

    fn tiny_image(w: u32, h: u32, format: image::ImageFormat) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([x as u8, y as u8, 127]));
        let mut buf = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img).write_to(&mut buf, format).unwrap();
        buf.into_inner()
    }

    #[test]
    fn ordinary_png_jpeg_and_webp_have_byte_identical_thumbnail_jpegs() {
        for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg, image::ImageFormat::WebP] {
            let bytes = tiny_image(32, 18, format);
            let reference = image::load_from_memory(&bytes).unwrap()
                .resize_exact(320, 180, image::imageops::FilterType::Lanczos3);
            let mut expected = Cursor::new(Vec::new());
            reference.write_to(&mut expected, image::ImageFormat::Jpeg).unwrap();
            assert_eq!(thumbnail_jpeg(&bytes, THUMB_MAX_SOURCE_AXIS).unwrap(), expected.into_inner());
        }
    }

    #[test]
    fn decoder_enforces_both_axes_on_valid_small_pngs() {
        for (w, h) in [(24, 12), (12, 24)] {
            let bytes = tiny_image(w, h, image::ImageFormat::Png);
            assert!(thumbnail_jpeg(&bytes, 23).is_none());
            assert!(thumbnail_jpeg(&bytes, 24).is_some());
        }
    }

    #[test]
    fn ordinary_tall_png_produces_a_jpeg_with_bounded_height() {
        let bytes = tiny_image(24, 192, image::ImageFormat::Png);
        let jpeg = thumbnail_jpeg(&bytes, THUMB_MAX_SOURCE_AXIS).unwrap();
        let dims = image::ImageReader::new(Cursor::new(jpeg)).with_guessed_format().unwrap().into_dimensions().unwrap();
        assert_eq!(dims, (256, 2048));
    }

    #[test]
    fn metadata_area_budget_rejects_excess_and_keeps_exact_limit() {
        // Dimensions only. Never construct or decode a large raster.
        assert_eq!(thumbnail_dimensions(8192, 5120), Some((320, 200)));
        assert_eq!(thumbnail_dimensions(5120, 8192), Some((320, 512)));
        assert_eq!(thumbnail_dimensions(8192, 5121), None);
        assert_eq!(thumbnail_dimensions(5121, 8192), None);
        assert_eq!(thumbnail_dimensions(8192, 4320), Some((320, 168)));
        assert_eq!(thumbnail_dimensions(4320, 8192), Some((320, 606)));
    }

    #[test]
    fn oversized_metadata_is_rejected_before_pixel_buffer_or_decode() {
        struct MetadataOnly;
        impl image::ImageDecoder for MetadataOnly {
            fn dimensions(&self) -> (u32, u32) { (8192, 5121) }
            fn color_type(&self) -> image::ColorType {
                panic!("rejected metadata must not request the decoded buffer")
            }
            fn read_image(self, _: &mut [u8]) -> image::ImageResult<()> {
                panic!("rejected metadata must not decode pixels")
            }
            fn read_image_boxed(self: Box<Self>, buf: &mut [u8]) -> image::ImageResult<()> {
                (*self).read_image(buf)
            }
        }
        assert!(thumbnail_decoder_jpeg(MetadataOnly, image::Limits::default()).is_none());
    }

    #[test]
    fn shots_reject_windows_junction_and_reserved_thumb_names() {
        let ud = crate::testutil::unique_dir("shots-hardening");
        let root = ud.join("game");
        std::fs::create_dir_all(&root).unwrap();
        let ctx = Ctx {
            user_data: ud.clone(),
            game: Some(crate::game::GameLayout {
                root: root.clone(),
                exe: root.join("SilverPalaceClient.exe"),
                bin_dir: root.join("SilverPalace").join("Binaries").join("Win64"),
                launcher: None,
            }),
        };

        // reserved device names rejected
        assert_eq!(screenshot_thumb(&ctx, "CON.png")["ok"], false);
        assert_eq!(screenshot_thumb(&ctx, "NUL.jpg")["ok"], false);

        // is_real_dir accepts a genuine directory
        let outside = ud.join("real_target");
        std::fs::create_dir_all(&outside).unwrap();
        assert!(is_real_dir(&outside), "real dir must be accepted");

        // junction test with graceful skip
        let junc = ud.join("junc_link");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", junc.to_str().unwrap(), outside.to_str().unwrap()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match status {
            Ok(s) if s.success() && junc.exists() => {
                assert!(!is_real_dir(&junc), "junction must be rejected");
                let _ = std::fs::remove_dir(&junc);
            }
            _ => {
                eprintln!("skipping junction test: mklink unavailable");
            }
        }
        let _ = std::fs::remove_dir_all(&ud);
    }
}
