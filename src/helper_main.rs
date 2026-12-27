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
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const SFX_MAGIC: &[u8; 8] = b"SP174SFX";

/// Bounds for SFX payload extraction: anti decompression-bomb / flooding caps.
const SFX_MAX_ENTRIES: usize = 20_000;
const SFX_MAX_UNPACKED: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB

fn arg_val(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn unpack_entry_guarded<R: Read>(
    entry: &mut tar::Entry<'_, R>,
    out_dir: &Path,
    total_bytes: &mut u64,
    max_bytes: u64,
) -> Result<(), String> {
    use std::path::Component;
    let et = entry.header().entry_type();
    let p = entry
        .path()
        .map_err(|e| format!("tar entry path unreadable: {}", e))?;
    if et.is_symlink() || et.is_hard_link() {
        return Err(format!(
            "tar symlink/hardlink entry rejected: {}",
            p.display()
        ));
    }
    if !et.is_file() && !et.is_dir() {
        return Err(format!(
            "unsupported tar entry type rejected: {}",
            p.display()
        ));
    }
    let mut rel = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::Normal(c) => rel.push(c),
            Component::CurDir => {}
            _ => return Err(format!("unsafe tar path rejected: {}", p.display())),
        }
    }
    if rel.as_os_str().is_empty() {
        return Ok(());
    }
    let dest = out_dir.join(&rel);
    if et.is_dir() {
        fs::create_dir_all(&dest).map_err(|e| format!("tar mkdir failed: {}", e))?;
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("tar mkdir failed: {}", e))?;
    }
    let remaining = max_bytes.saturating_sub(*total_bytes);
    let size = entry.header().size().map_err(|e| e.to_string())?;
    if size > remaining {
        return Err("tar unpacked-size limit exceeded".to_string());
    }
    let mut out_f = File::create(&dest).map_err(|e| format!("tar create failed: {}", e))?;
    let mut limited = (&mut *entry).take(remaining.saturating_add(1));
    let copied = io::copy(&mut limited, &mut out_f).map_err(|e| format!("tar write failed: {}", e))?;
    drop(out_f);
    if copied > remaining {
        let _ = fs::remove_file(&dest);
        return Err("tar unpacked-size limit exceeded".to_string());
    }
    *total_bytes = total_bytes.saturating_add(copied);
    Ok(())
}

fn unpack_tar_safe<R: Read>(
    reader: R,
    out_dir: &Path,
    max_entries: usize,
    max_bytes: u64,
) -> Result<(), String> {
    let mut ar = tar::Archive::new(reader);
    let mut count: usize = 0;
    let mut total_bytes: u64 = 0;
    let entries = ar.entries().map_err(|e| format!("tar read failed: {}", e))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("tar read failed: {}", e))?;
        count = count.saturating_add(1);
        if count > max_entries {
            return Err("tar max entries exceeded".to_string());
        }
        unpack_entry_guarded(&mut entry, out_dir, &mut total_bytes, max_bytes)?;
    }
    Ok(())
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
    if offset.checked_add(len).and_then(|s| s.checked_add(TRAILER_LEN)) != Some(total) {
        return Err("Corrupted SFX payload bounds.".into());
    }
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let limited = f.take(len);
    let dec = zstd::stream::read::Decoder::new(limited).map_err(|e| format!("zstd init failed: {}", e))?;
    unpack_tar_safe(dec, out_dir, SFX_MAX_ENTRIES, SFX_MAX_UNPACKED)?;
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


#[cfg(test)]
mod tests {
    use super::*;

    fn tdir(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CTR: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "silvernia-hm-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            CTR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn arg_val_extracts_flag_value_or_none() {
        let args: Vec<String> = ["sp-helper", "--game-dir", "C:\\Game", "--lonely"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(arg_val(&args, "--game-dir").as_deref(), Some("C:\\Game"));
        assert_eq!(arg_val(&args, "--missing"), None);
        assert_eq!(arg_val(&args, "--lonely"), None);
    }

    #[test]
    fn pack_sfx_and_extract_sfx_roundtrip_preserves_files() {
        let dir = tdir("sfx_rt");
        let stub = dir.join("stub.exe");
        fs::write(&stub, b"MZ-stub-16-bytes").unwrap(); // exactly 16 bytes

        let src = dir.join("src");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("root.bin"), [1u8, 2, 3, 4]).unwrap();
        fs::write(src.join("sub").join("hello.txt"), b"hello sfx").unwrap();

        let out_exe = dir.join("out.exe");
        let packed = pack_sfx(&stub, &src, &out_exe, 1).unwrap();
        let v: serde_json::Value = serde_json::from_str(&packed).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["stub_bytes"].as_u64().unwrap(), 16);
        let ab = v["archive_bytes"].as_u64().unwrap();
        assert!(ab > 0);
        assert_eq!(v["total_bytes"].as_u64().unwrap(), 16 + ab + 56);

        let extracted = dir.join("extracted");
        let unpacked = extract_sfx(&out_exe, &extracted).unwrap();
        let u: serde_json::Value = serde_json::from_str(&unpacked).unwrap();
        assert_eq!(u["ok"], true);
        assert_eq!(u["archive_bytes"].as_u64().unwrap(), ab);

        assert_eq!(fs::read(extracted.join("root.bin")).unwrap(), [1u8, 2, 3, 4]);
        assert_eq!(fs::read(extracted.join("sub").join("hello.txt")).unwrap(), b"hello sfx");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_sfx_rejects_short_bad_magic_and_bad_bounds() {
        let dir = tdir("sfx_err");

        // Short file
        let short = dir.join("short.exe");
        fs::write(&short, vec![0u8; 10]).unwrap();
        let err = extract_sfx(&short, &dir.join("o1")).unwrap_err();
        assert!(err.contains("too small"), "short: {}", err);

        // Bad magic
        let badmagic = dir.join("badmagic.exe");
        fs::write(&badmagic, vec![0u8; 56]).unwrap();
        let err = extract_sfx(&badmagic, &dir.join("o2")).unwrap_err();
        assert!(err.contains("magic"), "magic: {}", err);

        // Bad bounds: valid magic but len inconsistent with total
        let badbounds = dir.join("badbounds.exe");
        let mut buf = [0u8; 56];
        buf[0..8].copy_from_slice(&0u64.to_le_bytes()); // offset 0
        buf[8..16].copy_from_slice(&99u64.to_le_bytes()); // len 99 -> 0+99+56 != 56
        buf[48..56].copy_from_slice(SFX_MAGIC);
        fs::write(&badbounds, buf).unwrap();
        let err = extract_sfx(&badbounds, &dir.join("o3")).unwrap_err();
        assert!(err.contains("bounds"), "bounds: {}", err);

        // Overflow wrap-around: offset near u64::MAX makes naive offset+len+TRAILER_LEN
        // wrap back to `total`. Without checked_add this panics (debug) or bypasses
        // the bounds check (release). Must be rejected as corrupt bounds.
        let wrap = dir.join("wrap.exe");
        let mut wbuf = [0u8; 56];
        wbuf[0..8].copy_from_slice(&(u64::MAX - 55).to_le_bytes()); // offset
        wbuf[8..16].copy_from_slice(&56u64.to_le_bytes()); // len
        wbuf[48..56].copy_from_slice(SFX_MAGIC);
        fs::write(&wrap, wbuf).unwrap();
        let err = extract_sfx(&wrap, &dir.join("o4")).unwrap_err();
        assert!(err.contains("bounds"), "overflow bounds: {}", err);

        let _ = fs::remove_dir_all(&dir);
    }

    fn build_tar_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut buf);
            for &(path, data) in entries {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_entry_type(tar::EntryType::Regular);
                h.set_cksum();
                b.append_data(&mut h, path, data).unwrap();
            }
            b.finish().unwrap();
        }
        buf
    }

    fn build_symlink_tar_bytes() -> Vec<u8> {
        let mut buf = Vec::new();
        {
            let mut b = tar::Builder::new(&mut buf);
            let mut h = tar::Header::new_gnu();
            h.set_size(0);
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_cksum();
            b.append_data(&mut h, "evil-link", io::empty()).unwrap();
            b.finish().unwrap();
        }
        buf
    }

    #[test]
    fn unpack_tar_safe_rejects_symlink_and_enforces_byte_and_entry_limits() {
        let dir = tdir("tar_safe");

        // (a) symlink entries are rejected outright
        let out_a = dir.join("out_a");
        fs::create_dir_all(&out_a).unwrap();
        let err = unpack_tar_safe(
            io::Cursor::new(build_symlink_tar_bytes()),
            &out_a,
            SFX_MAX_ENTRIES,
            SFX_MAX_UNPACKED,
        )
        .unwrap_err();
        assert!(err.contains("symlink"), "symlink err: {}", err);

        // (b) byte cap: 64-byte file with a 32-byte cap errors and leaves no partial file
        let payload = vec![7u8; 64];
        let tar_bytes = build_tar_bytes(&[("big.bin", &payload)]);
        let out_b = dir.join("out_b");
        fs::create_dir_all(&out_b).unwrap();
        let err = unpack_tar_safe(io::Cursor::new(tar_bytes), &out_b, 10, 32).unwrap_err();
        assert!(err.contains("limit"), "byte cap err: {}", err);
        assert!(!out_b.join("big.bin").exists(), "partial file must be deleted");

        // (c) entry cap: 3 small files with max_entries=2 errors
        let three = build_tar_bytes(&[("a.txt", b"a"), ("b.txt", b"b"), ("c.txt", b"c")]);
        let out_c = dir.join("out_c");
        fs::create_dir_all(&out_c).unwrap();
        let err = unpack_tar_safe(io::Cursor::new(three), &out_c, 2, 1024).unwrap_err();
        assert!(err.contains("max entries"), "entry cap err: {}", err);

        // (d) traversal paths rejected (hand-crafted header: Builder::append_data
        // refuses `..` paths itself, so write the raw tar record directly)
        let mut evil = Vec::new();
        {
            let mut h = tar::Header::new_gnu();
            h.set_size(1);
            h.set_entry_type(tar::EntryType::Regular);
            h.as_mut_bytes()[0..13].copy_from_slice(b"../escape.txt");
            h.set_cksum();
            evil.extend_from_slice(h.as_bytes());
            evil.extend_from_slice(b"x");
            evil.extend(std::iter::repeat_n(0u8, 511)); // pad to 512-byte record
            evil.extend(std::iter::repeat_n(0u8, 1024)); // two zero blocks = EOF
        }
        let out_d = dir.join("out_d");
        fs::create_dir_all(&out_d).unwrap();
        let err = unpack_tar_safe(io::Cursor::new(evil), &out_d, 10, 1024).unwrap_err();
        assert!(err.contains("unsafe tar path"), "traversal err: {}", err);

        // (e) valid archive still unpacks byte-exact
        let good = build_tar_bytes(&[("sub/ok.txt", b"fine")]);
        let out_e = dir.join("out_e");
        fs::create_dir_all(&out_e).unwrap();
        unpack_tar_safe(io::Cursor::new(good), &out_e, 10, 1024).unwrap();
        assert_eq!(fs::read(out_e.join("sub").join("ok.txt")).unwrap(), b"fine");

        let _ = fs::remove_dir_all(&dir);
    }
}
