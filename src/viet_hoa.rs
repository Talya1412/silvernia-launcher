use crate::config::app_data_dir;
use crate::detect::is_process_running;
use crate::patchers::sha256_file;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Launch a Windows executable via `ShellExecuteExW` so binaries requiring UAC
/// elevation (e.g., `silverpalace-vi-tools.exe` or setup installers) trigger
/// the standard UAC prompt instead of failing with `ERROR_ELEVATION_REQUIRED`
/// (os error 740), and without inheriting stdout/stderr pipes.
pub fn shell_launch(exe: &Path, work_dir: Option<&Path>) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb = to_wide("open");
    let file = to_wide(&exe.to_string_lossy());
    let dir_w = work_dir.map(|d| to_wide(&d.to_string_lossy()));
    let dir_ptr = dir_w
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or(PCWSTR::null());

    unsafe {
        let com_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_FLAG_NO_UI,
            hwnd: HWND::default(),
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR::null(),
            lpDirectory: dir_ptr,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let res = ShellExecuteExW(&mut sei);
        if com_init.is_ok() {
            CoUninitialize();
        }
        res.map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                "UAC elevation was cancelled by user.".to_string()
            } else {
                format!("Failed to launch {}: {}", exe.display(), e)
            }
        })
    }
}

pub const VI_TOOLS_MANIFEST_URL: &str = "https://assets.silverpalacetools.com/vi-tools/manifest.json";
pub const VIMOD_PAK_NAME: &str = "pakchunk99999-ViMod-WindowsClient_99_P.pak";
pub const VIMOD_DLL_NAME: &str = "xinput1_4.dll";

#[derive(Debug, Clone, Default, Serialize)]
pub struct ViModStatus {
    pub installed_in_game: bool,
    pub pak_sha256_short: String,
    pub local_version: String,
    pub local_strings: u64,
    pub has_cached_build: bool,
    pub has_vitools_app: bool,
    pub vitools_exe: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteManifest {
    pub app: ViRemoteApp,
    pub translation: ViRemoteTranslation,
    pub installer: ViRemoteInstaller,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteApp {
    pub version: String,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteTranslation {
    pub version: String,
    pub game_version: String,
    pub string_count: u64,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ViRemoteInstaller {
    pub name: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
}

pub fn find_vitools_exe() -> Option<PathBuf> {
    let p = dirs::data_local_dir()?
        .join("Programs")
        .join("SilverPalaceTools Viet Hoa")
        .join("silverpalace-vi-tools.exe");
    if p.is_file() { Some(p) } else { None }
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

    let exe = find_vitools_exe();
    ViModStatus {
        installed_in_game,
        pak_sha256_short,
        local_version,
        local_strings,
        has_cached_build: cached_vimod_source_dir().is_some(),
        has_vitools_app: exe.is_some(),
        vitools_exe: exe.map(|p| p.to_string_lossy().to_string()),
    }
}

pub fn fetch_remote_manifest() -> Result<ViRemoteManifest, String> {
    let agent = ureq::Agent::new_with_defaults();
    let mut resp = agent
        .get(VI_TOOLS_MANIFEST_URL)
        .header("User-Agent", "SilverPalaceToolbox/1.7.4")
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
        return download_and_run_vitools_setup();
    };
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    fs::create_dir_all(&win64).map_err(|e| e.to_string())?;
    fs::copy(src_dir.join(VIMOD_PAK_NAME), win64.join(VIMOD_PAK_NAME))
        .map_err(|e| format!("Failed copying ViMod PAK: {}", e))?;
    fs::copy(src_dir.join(VIMOD_DLL_NAME), win64.join(VIMOD_DLL_NAME))
        .map_err(|e| format!("Failed copying ViMod loader DLL: {}", e))?;
    Ok("Vietnamese translation (ViMod) enabled in game.".into())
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
    shell_launch(&exe, exe.parent())
        .map_err(|e| format!("Failed to launch SilverPalaceTools: {}", e))?;
    Ok("Launched SilverPalaceTools Viet Hoa.".into())
}

pub fn download_and_run_vitools_setup() -> Result<String, String> {
    let manifest = fetch_remote_manifest()?;
    let cache = app_data_dir().join("cache");
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let dst = cache.join(&manifest.installer.name);

    let need_dl = !dst.is_file()
        || sha256_file(&dst)
            .map(|h| !h.eq_ignore_ascii_case(&manifest.installer.sha256))
            .unwrap_or(true);

    if need_dl {
        let tmp = dst.with_extension("part");
        let agent = ureq::Agent::new_with_defaults();
        let resp = agent
            .get(&manifest.installer.url)
            .header("User-Agent", "SilverPalaceToolbox/1.7.4")
            .call()
            .map_err(|e| format!("Download failed: {}", e))?;
        let mut reader = resp.into_body().into_reader();
        let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
        let mut hasher = sha2::Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            hasher.update(&buf[..n]);
        }
        drop(out);
        let got_bytes = hasher.finalize();
        let mut got = String::with_capacity(64);
        for b in got_bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut got, "{:02x}", b);
        }
        if !got.eq_ignore_ascii_case(&manifest.installer.sha256) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("SHA-256 mismatch for {}", manifest.installer.name));
        }
        fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    }

    shell_launch(&dst, dst.parent())
        .map_err(|e| format!("Failed to launch setup: {}", e))?;
    Ok(format!(
        "Launched {} (v{}, verified SHA-256).",
        manifest.installer.name, manifest.app.version
    ))
}
