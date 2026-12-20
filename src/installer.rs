use crate::config::{app_data_dir, read_graphics_settings, write_graphics_settings, GraphicsSettings};
use crate::detect::is_process_running;
use crate::patchers::sync_install_json_for_win64;
use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const GITHUB_RELEASE_API_LATEST: &str =
    "https://api.github.com/repos/Talya1412/silverpalace-mfg6x/releases/latest";
pub const PACK_ASSET_NAME: &str = "SilverPalace-MFG6x-Pack.zip";
pub const FALLBACK_PACK_URL: &str =
    "https://github.com/Talya1412/silverpalace-mfg6x/releases/latest/download/SilverPalace-MFG6x-Pack.zip";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub timestamp: String,
    pub game_dir: String,
    pub backed_up: Vec<String>,
    pub added_files: Vec<String>,
}

pub fn cache_pack_path() -> PathBuf {
    app_data_dir().join("cache").join(PACK_ASSET_NAME)
}

fn find_local_pack() -> Option<PathBuf> {
    // 1. Next to current executable (offline drop-in)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join(PACK_ASSET_NAME);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    // 2. Local cache
    let cached = cache_pack_path();
    if cached.is_file() && fs::metadata(&cached).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        return Some(cached);
    }
    None
}

fn resolve_pack_download_url() -> (String, Option<String>) {
    let agent = ureq::Agent::new_with_defaults();
    if let Ok(mut resp) = agent
        .get(GITHUB_RELEASE_API_LATEST)
        .header("User-Agent", "SilverPalaceManager/2.0")
        .header("Accept", "application/vnd.github+json")
        .call()
    {
        if let Ok(json) = resp.body_mut().read_json::<serde_json::Value>() {
            if let Some(assets) = json.get("assets").and_then(|a| a.as_array()) {
                for a in assets {
                    let name = a.get("name").and_then(|s| s.as_str()).unwrap_or("");
                    if name == PACK_ASSET_NAME {
                        if let Some(url) = a.get("browser_download_url").and_then(|s| s.as_str()) {
                            let digest = a
                                .get("digest")
                                .and_then(|s| s.as_str())
                                .and_then(|s| s.strip_prefix("sha256:"))
                                .map(|s| s.to_string());
                            return (url.to_string(), digest);
                        }
                    }
                }
            }
        }
    }
    (FALLBACK_PACK_URL.to_string(), None)
}

pub fn download_file_with_progress<F>(
    url: &str,
    dest: &Path,
    expected_sha256: Option<&str>,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32, &str),
{
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = dest.with_extension("part");
    on_progress(0.02, "Connecting to download server...");

    let agent = ureq::Agent::new_with_defaults();
    let resp = agent
        .get(url)
        .header("User-Agent", "SilverPalaceManager/2.0")
        .call()
        .map_err(|e| format!("Download failed: {}", e))?;

    let total: u64 = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let mut reader = resp.into_body().into_reader();
    let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = [0u8; 65536];
    let mut downloaded: u64 = 0;

    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Read error: {}", e))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| format!("Write error: {}", e))?;
        use sha2::Digest;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        if total > 0 {
            let pct = (downloaded as f32 / total as f32).clamp(0.0, 1.0);
            let mb_done = downloaded as f64 / 1_048_576.0;
            let mb_tot = total as f64 / 1_048_576.0;
            on_progress(pct * 0.85, &format!("Downloading {:.1} / {:.1} MB...", mb_done, mb_tot));
        } else {
            let mb_done = downloaded as f64 / 1_048_576.0;
            on_progress(0.4, &format!("Downloading {:.1} MB...", mb_done));
        }
    }
    drop(out);

    if let Some(exp) = expected_sha256 {
        use sha2::Digest;
        let got_bytes = hasher.finalize();
        let mut got = String::with_capacity(64);
        for b in got_bytes {
            use std::fmt::Write;
            let _ = write!(&mut got, "{:02x}", b);
        }
        if !got.eq_ignore_ascii_case(exp) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("SHA-256 mismatch! Expected {}, got {}", exp, got));
        }
    }

    fs::rename(&tmp, dest).map_err(|e| format!("Failed to finalize download: {}", e))?;
    Ok(())
}

pub fn install_mfg6x_pack<F>(
    game_dir: &Path,
    force_redownload: bool,
    mut on_progress: F,
) -> Result<String, String>
where
    F: FnMut(f32, &str),
{
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Silver Palace is currently running. Please close the game first.".into());
    }

    let pack_path = if !force_redownload {
        if let Some(p) = find_local_pack() {
            on_progress(0.15, "Using cached MFG 6x pack...");
            p
        } else {
            let (url, sha) = resolve_pack_download_url();
            let dst = cache_pack_path();
            download_file_with_progress(&url, &dst, sha.as_deref(), &mut on_progress)?;
            dst
        }
    } else {
        let (url, sha) = resolve_pack_download_url();
        let dst = cache_pack_path();
        download_file_with_progress(&url, &dst, sha.as_deref(), &mut on_progress)?;
        dst
    };

    on_progress(0.87, "Creating automatic timestamped backup...");
    let file = File::open(&pack_path).map_err(|e| format!("Failed to open pack: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid pack ZIP: {}", e))?;

    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    let has_dlss5_nr = win64.join("nvngx_dlssnr.dll").is_file() || win64.join("dlss5-nr.addon64").is_file();
    let has_existing_reshade = win64.join("d3d12.dll").is_file() || win64.join("dxgi.dll").is_file();

    // Collect entries to extract (support both `payload/...` and direct `Engine/...` / `SilverPalace/...`)
    let mut entries: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().replace('\\', "/");
        let rel = if let Some(s) = raw_name.strip_prefix("payload/") {
            s.to_string()
        } else if let Some(idx) = raw_name.find("payload/") {
            raw_name[idx + "payload/".len()..].to_string()
        } else if raw_name.starts_with("Engine/") || raw_name.starts_with("SilverPalace/") {
            raw_name
        } else {
            continue;
        };

        let lower = rel.to_ascii_lowercase();
        // Skip dlss5-nr.addon64 if user does not have DLSS 5 NR installed
        if lower.ends_with("dlss5-nr.addon64") && !has_dlss5_nr {
            continue;
        }
        // Only install bundled ReShade d3d12.dll if no ReShade proxy is installed yet
        if lower.ends_with("silverpalace/binaries/win64/d3d12.dll") && has_existing_reshade {
            continue;
        }
        entries.push((i, rel));
    }

    if entries.is_empty() {
        return Err("Pack archive contained no installable files.".into());
    }

    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let backup_root = game_dir.join("_Backups");
    let backup_dir = backup_root.join(format!("Before-MFG6x-{}", stamp));
    fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;

    let mut backed_up = Vec::new();
    let mut added_files = Vec::new();

    for (_, rel) in &entries {
        let target = game_dir.join(rel.replace('/', "\\"));
        if target.is_file() {
            let bak_dst = backup_dir.join(rel.replace('/', "\\"));
            if let Some(p) = bak_dst.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            fs::copy(&target, &bak_dst).map_err(|e| e.to_string())?;
            backed_up.push(rel.clone());
        } else {
            added_files.push(rel.clone());
        }
    }

    for extra in [
        "SilverPalace/Binaries/Win64/ReShade.ini",
        "SilverPalace/Binaries/Win64/sp-dlss5-install.json",
    ] {
        let target = game_dir.join(extra.replace('/', "\\"));
        if target.is_file() {
            let bak_dst = backup_dir.join(extra.replace('/', "\\"));
            if let Some(p) = bak_dst.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            fs::copy(&target, &bak_dst).map_err(|e| e.to_string())?;
            backed_up.push(extra.to_string());
        }
    }

    let manifest = BackupManifest {
        timestamp: stamp,
        game_dir: game_dir.to_string_lossy().to_string(),
        backed_up: backed_up.clone(),
        added_files: added_files.clone(),
    };
    fs::write(
        backup_dir.join("backup-manifest.json"),
        serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        backup_root.join("latest-mfg6x-backup.txt"),
        backup_dir.to_string_lossy().as_bytes(),
    )
    .map_err(|e| e.to_string())?;

    on_progress(0.92, "Extracting Streamline 2.14.16, DLSS 310.9.16 & patched add-ons...");
    for (idx, rel) in &entries {
        let mut entry = archive.by_index(*idx).map_err(|e| e.to_string())?;
        let dst = game_dir.join(rel.replace('/', "\\"));
        if let Some(p) = dst.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&dst).map_err(|e| format!("Failed writing {}: {}", dst.display(), e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }

    on_progress(0.97, "Configuring ReShade.ini & syncing install manifest...");
    let mut cfg = read_graphics_settings(game_dir);
    cfg.mfg_enabled = true;
    cfg.mfg_multiplier = 6;
    cfg.mfg_dynamic = true;
    cfg.nr_frame_gen = false;
    if has_dlss5_nr {
        cfg.nr_enabled = true;
        cfg.nr_passes = 2;
    }
    write_graphics_settings(game_dir, &cfg)?;
    let _ = sync_install_json_for_win64(&win64);

    on_progress(1.0, "Installation complete!");
    Ok(format!(
        "Installed {} files (backed up {} existing files to _Backups).",
        entries.len(),
        backed_up.len()
    ))
}

pub fn uninstall_mfg6x(game_dir: &Path) -> Result<String, String> {
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Silver Palace is currently running. Please close the game first.".into());
    }

    let backup_root = game_dir.join("_Backups");
    let latest_ptr = backup_root.join("latest-mfg6x-backup.txt");
    let mut backup_dir: Option<PathBuf> = fs::read_to_string(&latest_ptr)
        .ok()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_dir());

    if backup_dir.is_none() && backup_root.is_dir() {
        let mut dirs_found: Vec<PathBuf> = fs::read_dir(&backup_root)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with("Before-MFG6x-"))
                        .unwrap_or(false)
            })
            .collect();
        dirs_found.sort();
        backup_dir = dirs_found.pop();
    }

    if let Some(bdir) = backup_dir {
        let mpath = bdir.join("backup-manifest.json");
        if mpath.is_file() {
            let raw = fs::read_to_string(&mpath).map_err(|e| e.to_string())?;
            let manifest: BackupManifest = serde_json::from_str(&raw).map_err(|e| e.to_string())?;

            let mut restored = 0usize;
            for rel in &manifest.backed_up {
                let src = bdir.join(rel.replace('/', "\\"));
                let dst = game_dir.join(rel.replace('/', "\\"));
                if src.is_file() {
                    if let Some(p) = dst.parent() {
                        let _ = fs::create_dir_all(p);
                    }
                    fs::copy(&src, &dst).map_err(|e| e.to_string())?;
                    restored += 1;
                }
            }
            let mut removed = 0usize;
            for rel in &manifest.added_files {
                let dst = game_dir.join(rel.replace('/', "\\"));
                if dst.is_file() {
                    let _ = fs::remove_file(&dst);
                    removed += 1;
                }
            }
            let _ = fs::remove_file(&latest_ptr);
            return Ok(format!(
                "Restored {} original files and removed {} added MFG files.",
                restored, removed
            ));
        }
    }

    // Fallback cleanup when no backup manifest exists
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    for f in ["renodx-mfgunlock.addon64", "MFGAdaUnlock.ini"] {
        let p = win64.join(f);
        if p.is_file() {
            let _ = fs::remove_file(p);
        }
    }
    let mut cfg = GraphicsSettings::default();
    cfg.mfg_enabled = false;
    let _ = write_graphics_settings(game_dir, &cfg);
    Ok("Removed MFG Unlock add-on and disabled [RenoDX.MFGUnlock].".into())
}
