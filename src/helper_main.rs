#![windows_subsystem = "windows"]
#![allow(dead_code)]

mod config;
mod detect;
mod fast_launch;
mod patchers;
mod viet_hoa;
mod workshop;

use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const SFX_MAGIC: &[u8; 8] = b"SP174SFX";

fn arg_val(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn pack_sfx(stub_path: &Path, src_dir: &Path, out_exe: &Path, zstd_level: i32) -> Result<String, String> {
    let stub = fs::read(stub_path).map_err(|e| format!("Failed to read stub: {}", e))?;
    let archive_offset = stub.len() as u64;

    if let Some(parent) = out_exe.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // Stream TAR -> ZSTD into a temp archive file while hashing
    let tmp_zst = out_exe.with_extension("tar.zst.tmp");
    {
        let f = File::create(&tmp_zst).map_err(|e| e.to_string())?;
        let mut enc = zstd::stream::write::Encoder::new(f, zstd_level)
            .map_err(|e| format!("zstd encoder init failed: {}", e))?;
        let _ = enc.multithread(std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(4));
        {
            let mut tar_builder = tar::Builder::new(&mut enc);
            tar_builder
                .append_dir_all(".", src_dir)
                .map_err(|e| format!("tar append failed: {}", e))?;
            tar_builder.finish().map_err(|e| e.to_string())?;
        }
        enc.finish().map_err(|e| e.to_string())?;
    }

    // Compute SHA-256 and length of compressed archive
    let archive_len = fs::metadata(&tmp_zst).map_err(|e| e.to_string())?.len();
    let mut hasher = Sha256::new();
    {
        let mut f = File::open(&tmp_zst).map_err(|e| e.to_string())?;
        io::copy(&mut f, &mut hasher).map_err(|e| e.to_string())?;
    }
    let archive_hash: [u8; 32] = hasher.finalize().into();

    // Concatenate: [stub] + [tar.zst] + [offset u64] + [len u64] + [sha256 32B] + [magic 8B]
    let mut out = File::create(out_exe).map_err(|e| e.to_string())?;
    out.write_all(&stub).map_err(|e| e.to_string())?;
    {
        let mut f = File::open(&tmp_zst).map_err(|e| e.to_string())?;
        io::copy(&mut f, &mut out).map_err(|e| e.to_string())?;
    }
    out.write_all(&archive_offset.to_le_bytes()).map_err(|e| e.to_string())?;
    out.write_all(&archive_len.to_le_bytes()).map_err(|e| e.to_string())?;
    out.write_all(&archive_hash).map_err(|e| e.to_string())?;
    out.write_all(SFX_MAGIC).map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    drop(out);
    let _ = fs::remove_file(&tmp_zst);

    let total_len = fs::metadata(out_exe).map_err(|e| e.to_string())?.len();
    let final_sha = patchers::sha256_file(out_exe)?;
    Ok(serde_json::json!({
        "ok": true,
        "output": out_exe.to_string_lossy(),
        "stub_bytes": archive_offset,
        "archive_bytes": archive_len,
        "total_bytes": total_len,
        "sha256": final_sha,
    })
    .to_string())
}

fn extract_sfx(exe_path: &Path, out_dir: &Path) -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    const TRAILER_LEN: u64 = 56;
    let mut f = File::open(exe_path).map_err(|e| format!("Failed to open SFX exe: {}", e))?;
    let total = f.metadata().map_err(|e| e.to_string())?.len();
    if total < TRAILER_LEN {
        return Err("Invalid SFX exe (too small).".into());
    }
    f.seek(SeekFrom::End(-(TRAILER_LEN as i64))).map_err(|e| e.to_string())?;
    let mut trailer = [0u8; 56];
    f.read_exact(&mut trailer).map_err(|e| e.to_string())?;
    if &trailer[48..56] != SFX_MAGIC {
        return Err("Invalid SFX magic signature.".into());
    }
    let offset = u64::from_le_bytes(trailer[0..8].try_into().unwrap());
    let len = u64::from_le_bytes(trailer[8..16].try_into().unwrap());
    if offset + len + TRAILER_LEN != total {
        return Err("Corrupted SFX payload bounds.".into());
    }
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let limited = f.take(len);
    let dec = zstd::stream::read::Decoder::new(limited).map_err(|e| format!("zstd init failed: {}", e))?;
    let mut ar = tar::Archive::new(dec);
    ar.unpack(out_dir).map_err(|e| format!("tar unpack failed: {}", e))?;
    Ok(serde_json::json!({ "ok": true, "exe": exe_path.to_string_lossy(), "out_dir": out_dir.to_string_lossy(), "archive_bytes": len }).to_string())
}

fn run_cmd(args: &[String]) -> Result<String, String> {
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "fast-launch" => {
            let game_dir = arg_val(args, "--game-dir")
                .map(PathBuf::from)
                .or_else(detect::auto_detect_game_dir)
                .ok_or("Could not find Silver Palace folder")?;
            let launcher = arg_val(args, "--launcher")
                .map(PathBuf::from)
                .or_else(|| detect::auto_detect_launcher_exe(&game_dir))
                .ok_or("Could not find official Launcher.exe")?;
            let elevated = args.iter().any(|a| a == "--elevated");
            // test hook (compiled out of release): record instead of touching the
            // game / triggering UAC. Both harness sides run this same binary.
            if let Some(log) = silvernia_core::testenv::var("SLN_HELPER_RECORD") {
                use std::io::Write as _;
                let line = format!(
                    "{{\"op\":\"fast-launch\",\"exe\":\"{}\",\"args\":[\"--game-dir\",\"{}\",\"--launcher\",\"{}\"],\"cwd\":null}}
",
                    std::env::current_exe().map(|p| p.to_string_lossy().replace('\\', "\\\\")).unwrap_or_default(),
                    game_dir.to_string_lossy().replace('\\', "\\\\"),
                    launcher.to_string_lossy().replace('\\', "\\\\"),
                );
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log) {
                    let _ = f.write_all(line.as_bytes());
                }
                return Ok("FastLaunch recorded.".into());
            }
            if elevated || fast_launch::is_elevated() {
                fast_launch::run_fast_launch_worker(&game_dir, &launcher)?;
                Ok("FastLaunch completed.".into())
            } else {
                fast_launch::spawn_self_fast_launch(&game_dir, &launcher)
            }
        }
        "vi-status" => {
            let game_dir = arg_val(args, "--game-dir")
                .map(PathBuf::from)
                .ok_or("Missing --game-dir")?;
            let st = viet_hoa::detect_vimod_status(&game_dir);
            serde_json::to_string(&st).map_err(|e| e.to_string())
        }
        "vi-manifest" => {
            let m = viet_hoa::fetch_remote_manifest()?;
            serde_json::to_string(&m).map_err(|e| e.to_string())
        }
        "vi-enable" => {
            let game_dir = arg_val(args, "--game-dir")
                .map(PathBuf::from)
                .ok_or("Missing --game-dir")?;
            viet_hoa::enable_or_install_vimod(&game_dir)
        }
        "vi-disable" => {
            let game_dir = arg_val(args, "--game-dir")
                .map(PathBuf::from)
                .ok_or("Missing --game-dir")?;
            viet_hoa::disable_vimod(&game_dir)
        }
        "vi-setup" => viet_hoa::download_and_run_vitools_setup(),
        "vi-open-app" => viet_hoa::launch_vitools_app(),
        "vi-config-get" => {
            let game_dir = arg_val(args, "--game-dir").map(PathBuf::from);
            let cfg = viet_hoa::read_vi_config(game_dir.as_deref());
            serde_json::to_string(&cfg).map_err(|e| e.to_string())
        }
        "vi-config-set" => {
            let game_dir = arg_val(args, "--game-dir")
                .map(PathBuf::from)
                .ok_or("Missing --game-dir")?;
            let uid_hide = arg_val(args, "--uid-hide").as_deref() == Some("1");
            let uid_replace = arg_val(args, "--uid-replace").as_deref() == Some("1");
            let uid_text = arg_val(args, "--uid-text").unwrap_or_default();
            let font_kind = arg_val(args, "--font-kind").unwrap_or_else(|| "stock".into());
            let font_id = arg_val(args, "--font-id").unwrap_or_else(|| "be-vietnam-pro".into());
            let font_path = arg_val(args, "--font-path").unwrap_or_default();
            let font_size: u32 = arg_val(args, "--font-size")
                .and_then(|s| s.parse().ok())
                .unwrap_or(100);
            viet_hoa::apply_vi_config(
                &game_dir,
                uid_hide,
                uid_replace,
                &uid_text,
                &font_kind,
                &font_id,
                &font_path,
                font_size,
            )
        }
        "ws-translate" => {
            let input = PathBuf::from(arg_val(args, "--input").ok_or("Missing --input")?);
            let cache = PathBuf::from(arg_val(args, "--cache").ok_or("Missing --cache")?);
            let force = args.iter().any(|a| a == "--force");
            workshop::translate_workshop(&input, &cache, force)
        }
        "ws-download" => {
            let url = arg_val(args, "--url").ok_or("Missing --url")?;
            let title = arg_val(args, "--title").unwrap_or_else(|| "SilverPalaceMod".into());
            let variant = arg_val(args, "--variant").unwrap_or_default();
            let size: u64 = arg_val(args, "--size")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let image = arg_val(args, "--image-url");
            let out_dir = PathBuf::from(arg_val(args, "--out-dir").ok_or("Missing --out-dir")?);
            workshop::download_workshop_mod(
                &url,
                &title,
                &variant,
                size,
                image.as_deref(),
                &out_dir,
            )
        }
        "ws-fetch-extra" => {
            let cache = PathBuf::from(arg_val(args, "--cache").ok_or("Missing --cache")?);
            workshop::fetch_extra_catalogs(&cache)
        }
        "ws-download-nexus" => {
            let mod_id: u64 = arg_val(args, "--mod-id")
                .and_then(|s| s.parse().ok())
                .ok_or("Missing --mod-id")?;
            let api_key = arg_val(args, "--api-key").unwrap_or_default();
            let title = arg_val(args, "--title").unwrap_or_else(|| format!("NexusMod_{}", mod_id));
            let image = arg_val(args, "--image-url");
            let out_dir = PathBuf::from(arg_val(args, "--out-dir").ok_or("Missing --out-dir")?);
            workshop::download_nexus_mod(mod_id, &api_key, &title, image.as_deref(), &out_dir)
        }
        "patch-nr" => {
            let p = args.get(2).ok_or("Missing path")?;
            patchers::patch_dlss5_nr(Path::new(p))
        }
        "restore-nr" => {
            let p = args.get(2).ok_or("Missing path")?;
            patchers::restore_dlss5_nr(Path::new(p))
        }
        "patch-mfg" => {
            let p = args.get(2).ok_or("Missing path")?;
            patchers::patch_mfgunlock(Path::new(p))
        }
        "restore-mfg" => {
            let p = args.get(2).ok_or("Missing path")?;
            patchers::restore_mfgunlock(Path::new(p))
        }
        "pack-sfx" => {
            let stub = PathBuf::from(arg_val(args, "--stub").ok_or("Missing --stub")?);
            let dir = PathBuf::from(arg_val(args, "--dir").ok_or("Missing --dir")?);
            let out = PathBuf::from(arg_val(args, "--out").ok_or("Missing --out")?);
            let level: i32 = arg_val(args, "--level")
                .and_then(|s| s.parse().ok())
                .unwrap_or(11);
            pack_sfx(&stub, &dir, &out, level)
        }
        "extract-sfx" => {
            let exe = PathBuf::from(arg_val(args, "--exe").ok_or("Missing --exe")?);
            let out = PathBuf::from(arg_val(args, "--out-dir").ok_or("Missing --out-dir")?);
            extract_sfx(&exe, &out)
        }
        _ => Err(format!("Unknown command: {}", cmd)),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match run_cmd(&args) {
        Ok(out) => {
            let _ = writeln!(io::stdout(), "{}", out);
            std::process::exit(0);
        }
        Err(err) => {
            let _ = writeln!(io::stderr(), "{}", err);
            std::process::exit(1);
        }
    }
}
