use crate::config::read_ray_tracing;
use crate::patchers::{
    sha256_file, verify_dlss5_nr, verify_mfgunlock, PatchState, STREAMLINE_21416_DLSSG_SHA256,
};
use crate::viet_hoa::{detect_vimod_status, ViModStatus};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct GameStatus {
    pub valid_game_dir: bool,
    pub game_running: bool,
    pub has_reshade: bool,
    pub has_dlss5_runtime: bool,
    pub dlss5_nr_state: PatchState,
    pub mfg_state: PatchState,
    pub streamline_21416: bool,
    pub has_backup: bool,
    pub ray_tracing: Option<bool>,
    pub vimod: ViModStatus,
}

impl Default for GameStatus {
    fn default() -> Self {
        Self {
            valid_game_dir: false,
            game_running: false,
            has_reshade: false,
            has_dlss5_runtime: false,
            dlss5_nr_state: PatchState::Missing,
            mfg_state: PatchState::Missing,
            streamline_21416: false,
            has_backup: false,
            ray_tracing: None,
            vimod: ViModStatus::default(),
        }
    }
}

pub fn is_valid_game_dir(dir: &Path) -> bool {
    dir.join("SilverPalace")
        .join("Binaries")
        .join("Win64")
        .join("SilverPalaceClient-Win64-Shipping.exe")
        .is_file()
}

pub fn auto_detect_game_dir() -> Option<PathBuf> {
    // 1. Check SilverPalaceViTools config.json
    if let Some(local) = dirs::data_local_dir() {
        let p = local.join("SilverPalaceViTools").join("config.json");
        if let Ok(s) = std::fs::read_to_string(p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                if let Some(d) = v.get("game_dir").and_then(|x| x.as_str()) {
                    let pb = PathBuf::from(d);
                    if is_valid_game_dir(&pb) {
                        return Some(pb);
                    }
                }
            }
        }
    }

    // 2. Check SilverPalaceToolbox config.json
    if let Some(roaming) = dirs::config_dir() {
        let p = roaming.join("SilverPalaceToolbox").join("silver").join("config.json");
        if let Ok(s) = std::fs::read_to_string(p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                for key in ["gameDir", "game_dir", "dir"] {
                    if let Some(d) = v.get(key).and_then(|x| x.as_str()) {
                        let pb = PathBuf::from(d);
                        if is_valid_game_dir(&pb) {
                            return Some(pb);
                        }
                    }
                }
            }
        }
    }

    // 3. Scan common drives
    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        for sub in [
            r"SilverPalaceLauncherGlobal\Silver Palace",
            r"Silver Palace",
            r"Games\Silver Palace",
            r"Games\SilverPalaceLauncherGlobal\Silver Palace",
            r"Program Files\Silver Palace",
            r"Program Files (x86)\Silver Palace",
        ] {
            let pb = PathBuf::from(format!("{}:\\{}", drive, sub));
            if is_valid_game_dir(&pb) {
                return Some(pb);
            }
        }
    }
    None
}

pub fn auto_detect_launcher_exe(game_dir: &Path) -> Option<PathBuf> {
    if let Some(parent) = game_dir.parent() {
        for name in ["Launcher.exe", "SilverPalaceLauncherGlobal.exe"] {
            let cand = parent.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

pub fn is_process_running(target_exe_lower: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                if name == target_exe_lower {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}

pub fn inspect_game(game_dir: &Path) -> GameStatus {
    let valid = is_valid_game_dir(game_dir);
    let running = is_process_running("silverpalaceclient-win64-shipping.exe");
    if !valid {
        return GameStatus {
            game_running: running,
            ..Default::default()
        };
    }

    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    let has_reshade = win64.join("d3d12.dll").is_file() || win64.join("dxgi.dll").is_file();
    let has_dlss5_runtime = win64.join("nvngx_dlssnr.dll").is_file();
    let dlss5_nr_state = verify_dlss5_nr(&win64.join("dlss5-nr.addon64"));
    let mfg_state = verify_mfgunlock(&win64.join("renodx-mfgunlock.addon64"));

    let sl_dlssg = game_dir
        .join("Engine")
        .join("Plugins")
        .join("SilverPalace")
        .join("StreamlineCore")
        .join("Binaries")
        .join("ThirdParty")
        .join("Win64")
        .join("sl.dlss_g.dll");
    let streamline_21416 = sha256_file(&sl_dlssg)
        .map(|h| h == STREAMLINE_21416_DLSSG_SHA256)
        .unwrap_or(false);

    let has_backup = game_dir
        .join("_Backups")
        .join("latest-mfg6x-backup.txt")
        .is_file();

    let ray_tracing = read_ray_tracing(game_dir);
    let vimod = detect_vimod_status(game_dir);

    GameStatus {
        valid_game_dir: true,
        game_running: running,
        has_reshade,
        has_dlss5_runtime,
        dlss5_nr_state,
        mfg_state,
        streamline_21416,
        has_backup,
        ray_tracing,
        vimod,
    }
}
