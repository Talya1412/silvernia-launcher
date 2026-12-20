use crate::config::app_data_dir;
use crate::detect::is_process_running;
use crate::installer::download_file_with_progress;
use crate::patchers::sha256_file;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VI_TOOLS_MANIFEST_URL: &str = "https://assets.silverpalacetools.com/vi-tools/manifest.json";
pub const VI_TOOLS_WEB_URL: &str = "https://silverpalacetools.com/vi/viet-hoa";

pub const VIMOD_PAK_NAME: &str = "pakchunk99999-ViMod-WindowsClient_99_P.pak";
pub const VIMOD_DLL_NAME: &str = "xinput1_4.dll";

#[derive(Debug, Clone, Default)]
pub struct ViModStatus {
    pub installed_in_game: bool,
    pub pak_sha256_short: String,
    pub local_version: String,
    pub local_strings: u64,
    pub has_cached_build: bool,
    pub vitools_exe: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ViRemoteManifest {
    pub app: ViRemoteApp,
    pub translation: ViRemoteTranslation,
    pub installer: ViRemoteInstaller,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ViRemoteApp {
    pub version: String,
    pub notes: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ViRemoteTranslation {
    pub version: String,
    pub game_version: String,
    pub string_count: u64,
    pub notes: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ViRemoteInstaller {
    pub name: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
}

pub fn find_vitools_exe() -> Option<PathBuf> {
    if let Some(local) = dirs::data_local_dir() {
        let p = local
            .join("Programs")
            .join("SilverPalaceTools Viet Hoa")
            .join("silverpalace-vi-tools.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn vitools_mod_build_win64() -> Option<PathBuf> {
    let p = dirs::data_local_dir()?
        .join("SilverPalaceViTools")
        .join("mod_build")
        .join("SilverPalace")
        .join("Binaries")
        .join("Win64");
    if p.join(VIMOD_PAK_NAME).is_file() && p.join(VIMOD_DLL_NAME).is_file() {
        Some(p)
    } else {
        None
    }
}

fn manager_vimod_stash_dir() -> PathBuf {
    app_data_dir().join("vimod_stash")
}

fn cached_vimod_source_dir() -> Option<PathBuf> {
    if let Some(p) = vitools_mod_build_win64() {
        return Some(p);
    }
    let stash = manager_vimod_stash_dir();
    if stash.join(VIMOD_PAK_NAME).is_file() && stash.join(VIMOD_DLL_NAME).is_file() {
        return Some(stash);
    }
    None
}

pub fn detect_vimod_status(game_dir: &Path) -> ViModStatus {
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    let pak = win64.join(VIMOD_PAK_NAME);
    let dll = win64.join(VIMOD_DLL_NAME);
    let installed_in_game = pak.is_file() && dll.is_file();

    let pak_sha256_short = if installed_in_game {
        sha256_file(&pak)
            .map(|h| h[..12.min(h.len())].to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };

    let mut local_version = String::new();
    let mut local_strings = 0u64;
    if let Some(local) = dirs::data_local_dir() {
        let cfg_p = local.join("SilverPalaceViTools").join("config.json");
        if let Ok(raw) = fs::read_to_string(cfg_p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(ver) = v
                    .get("update")
                    .and_then(|u| u.get("translation_version"))
                    .and_then(|s| s.as_str())
                {
                    local_version = ver.to_string();
                }
            }
        }
        let man_p = local
            .join("SilverPalaceViTools")
            .join("mod_build")
            .join("mod_manifest.json");
        if let Ok(raw) = fs::read_to_string(man_p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(n) = v.get("total_strings").and_then(|x| x.as_u64()) {
                    local_strings = n;
                }
            }
        }
    }

    ViModStatus {
        installed_in_game,
        pak_sha256_short,
        local_version,
        local_strings,
        has_cached_build: cached_vimod_source_dir().is_some(),
        vitools_exe: find_vitools_exe(),
    }
}

pub fn fetch_remote_manifest() -> Result<ViRemoteManifest, String> {
    let agent = ureq::Agent::new_with_defaults();
    let mut resp = agent
        .get(VI_TOOLS_MANIFEST_URL)
        .header("User-Agent", "SilverPalaceManager/2.0")
        .call()
        .map_err(|e| format!("Failed to reach silverpalacetools.com: {}", e))?;
    resp.body_mut()
        .read_json::<ViRemoteManifest>()
        .map_err(|e| format!("Invalid manifest JSON: {}", e))
}

pub fn enable_or_install_vimod(game_dir: &Path) -> Result<String, String> {
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Silver Palace is currently running. Please close the game first.".into());
    }
    let Some(src_dir) = cached_vimod_source_dir() else {
        return Err("NO_LOCAL_BUILD".into());
    };
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    fs::create_dir_all(&win64).map_err(|e| e.to_string())?;
    fs::copy(src_dir.join(VIMOD_PAK_NAME), win64.join(VIMOD_PAK_NAME))
        .map_err(|e| format!("Failed copying ViMod PAK: {}", e))?;
    fs::copy(src_dir.join(VIMOD_DLL_NAME), win64.join(VIMOD_DLL_NAME))
        .map_err(|e| format!("Failed copying ViMod loader DLL: {}", e))?;
    Ok("Vietnamese translation (ViMod) enabled in game!".into())
}

pub fn disable_vimod(game_dir: &Path) -> Result<String, String> {
    if is_process_running("silverpalaceclient-win64-shipping.exe") {
        return Err("Silver Palace is currently running. Please close the game first.".into());
    }
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    let pak = win64.join(VIMOD_PAK_NAME);
    let dll = win64.join(VIMOD_DLL_NAME);
    let stash = manager_vimod_stash_dir();
    fs::create_dir_all(&stash).map_err(|e| e.to_string())?;

    if pak.is_file() {
        let _ = fs::copy(&pak, stash.join(VIMOD_PAK_NAME));
        fs::remove_file(&pak).map_err(|e| e.to_string())?;
    }
    if dll.is_file() {
        let _ = fs::copy(&dll, stash.join(VIMOD_DLL_NAME));
        fs::remove_file(&dll).map_err(|e| e.to_string())?;
    }
    let log = win64.join("vimod_loader.log");
    if log.is_file() {
        let _ = fs::remove_file(log);
    }
    Ok("Vietnamese translation disabled (cached locally for instant re-enable).".into())
}

pub fn launch_vitools_app() -> Result<String, String> {
    let Some(exe) = find_vitools_exe() else {
        return Err("SilverPalaceTools Viet Hoa is not installed yet.".into());
    };
    Command::new(&exe)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .spawn()
        .map_err(|e| format!("Failed to launch SilverPalaceTools: {}", e))?;
    Ok("Launched SilverPalaceTools Viet Hoa.".into())
}

pub fn download_and_run_vitools_setup<F>(mut on_progress: F) -> Result<String, String>
where
    F: FnMut(f32, &str),
{
    on_progress(0.05, "Fetching manifest from assets.silverpalacetools.com...");
    let manifest = fetch_remote_manifest()?;
    let dst = app_data_dir().join("cache").join(&manifest.installer.name);

    let need_dl = !dst.is_file()
        || sha256_file(&dst)
            .map(|h| !h.eq_ignore_ascii_case(&manifest.installer.sha256))
            .unwrap_or(true);

    if need_dl {
        download_file_with_progress(
            &manifest.installer.url,
            &dst,
            Some(&manifest.installer.sha256),
            &mut on_progress,
        )?;
    }
    on_progress(0.95, "Launching official SilverPalaceTools installer...");
    Command::new(&dst)
        .spawn()
        .map_err(|e| format!("Failed to launch setup: {}", e))?;
    on_progress(1.0, "Installer launched.");
    Ok(format!(
        "Launched {} (v{}, verified SHA-256).",
        manifest.installer.name, manifest.app.version
    ))
}
