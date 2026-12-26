//! silver:screenshots-delete/open-dir/set-cover — translated from Electron.
//! `_auShotSafe`: basename-only, must equal input, png/jpg/jpeg/webp.
use crate::host::{Host, OpenTarget, OpenTargetKind};
use crate::readers::Ctx;
use serde_json::json;
use serde_json::Value;
use std::path::PathBuf;

fn shot_safe(ctx: &Ctx, name: &str) -> Result<(PathBuf, PathBuf, String), String> {
    let g = ctx.game.as_ref().ok_or("Hãy chọn thư mục game trước.")?;
    let base = PathBuf::from(name)
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    if base.is_empty() || base != name || !is_image_name(&base) {
        return Err("Tên ảnh không hợp lệ.".into());
    }
    let w64 = g.bin_dir.clone();
    let fp = w64.join(&base);
    Ok((w64, fp, base))
}

fn is_image_name(n: &str) -> bool {
    let low = n.to_lowercase();
    low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp")
}

/// silver:screenshots-delete — Electron uses shell.trashItem (recycle bin).
pub fn screenshots_delete(ctx: &Ctx, name: &str, host: &dyn Host) -> Value {
    match shot_safe(ctx, name) {
        Err(e) => super::err_vi(&e),
        Ok((_, fp, _)) => match host.trash(&fp) {
            Ok(()) => json!({"ok": true}),
            Err(e) => super::err_vi(&e.to_string()),
        },
    }
}

/// silver:screenshots-open-dir — show item in folder when it exists, else open dir.
pub fn screenshots_open_dir(ctx: &Ctx, name: Option<&str>, host: &dyn Host) -> Value {
    let g = match &ctx.game {
        Some(g) => g,
        None => return json!({"ok": false}),
    };
    let w64 = g.bin_dir.clone();
    if let Some(nm) = name {
        if let Ok((_, fp, _)) = shot_safe(ctx, nm) {
            if fp.exists() {
                let _ = host.open_target(&OpenTarget { path: fp, kind: OpenTargetKind::ShowInFolder });
                return json!({"ok": true});
            }
        }
    }
    let _ = host.open_target(&OpenTarget { path: w64, kind: OpenTargetKind::OpenFolder });
    json!({"ok": true})
}

/// silver:screenshot-set-cover — resize to width 960 jpeg q88 into the mod's
/// library dir as preview_SP.jpg. Electron reads the image with chromium's
/// nativeImage; the re-encoded bytes differ from any Rust encoder, so the
/// differential harness compares existence+dimensions for this file (declared
/// difference). `mod_dir` resolution is injected by the caller (needs tI list).
pub fn screenshot_set_cover(ctx: &Ctx, args: &Value, mod_dir: Option<PathBuf>) -> Value {
    let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let (_, fp, _) = match shot_safe(ctx, name) {
        Ok(x) => x,
        Err(e) => return super::err_vi(&e),
    };
    let dir = match mod_dir {
        Some(d) => d,
        None => return super::err_vi("Không tìm thấy mod đích để đặt ảnh bìa."),
    };
    let img = match image::open(&fp) {
        Ok(i) => i,
        Err(_) => return super::err_vi("Không đọc được ảnh chụp này."),
    };
    let resized = if img.width() > 960 {
        img.resize(960, u32::MAX, image::imageops::FilterType::Lanczos3)
    } else {
        img
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 88);
    use image::ImageEncoder;
    let rgb = resized.to_rgb8();
    if enc.write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).is_err() {
        return super::err_vi("encode failed");
    }
    let out = dir.join("preview_SP.jpg");
    if std::fs::write(&out, buf.into_inner()).is_err() {
        return super::err_vi("write failed");
    }
    json!({"ok": true})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::RecordingHost;

    fn tctx() -> (PathBuf, Ctx) {
        let dir = std::env::temp_dir().join(format!("sln-shottest-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()));
        let w64 = dir.join("game").join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&w64).unwrap();
        std::fs::write(w64.join("shot.png"), b"fakepng").unwrap();
        let ctx = Ctx {
            user_data: dir.join("ud"),
            game: Some(crate::game::GameLayout {
                root: dir.join("game"),
                exe: dir.join("game").join("SilverPalaceClient.exe"),
                bin_dir: w64,
                launcher: None,
            }),
        };
        (dir, ctx)
    }

    #[test]
    fn delete_uses_recycle_bin_and_validates() {
        let (dir, ctx) = tctx();
        let host = RecordingHost::new();
        let res = screenshots_delete(&ctx, "../evil.png", &host);
        assert_eq!(res["ok"], false);
        let res = screenshots_delete(&ctx, "shot.png", &host);
        assert_eq!(res["ok"], true);
        let w64 = &ctx.game.as_ref().unwrap().bin_dir;
        assert!(!w64.join("shot.png").exists(), "file moved to bin");
        assert_eq!(host.recorded()[0].op, "trash");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_dir_falls_back_to_folder() {
        let (dir, ctx) = tctx();
        let host = RecordingHost::new();
        let res = screenshots_open_dir(&ctx, Some("shot.png"), &host);
        assert_eq!(res["ok"], true);
        assert_eq!(host.recorded()[0].args["kind"].as_str().unwrap(), "ShowInFolder");
        let host2 = RecordingHost::new();
        let res = screenshots_open_dir(&ctx, Some("missing.png"), &host2);
        assert_eq!(res["ok"], true);
        assert_eq!(host2.recorded()[0].args["kind"].as_str().unwrap(), "OpenFolder");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
