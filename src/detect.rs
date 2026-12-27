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
    let mut cands: Vec<(i32, PathBuf)> = Vec::new();
    let mut add = |pb: PathBuf, bonus: i32| {
        if !is_valid_game_dir(&pb) {
            return;
        }
        let low = pb.to_string_lossy().to_lowercase();
        if cands.iter().any(|(_, existing)| existing.to_string_lossy().to_lowercase() == low) {
            return;
        }
        let has_lch = if auto_detect_launcher_exe(&pb).is_some() { 20 } else { 0 };
        let has_cli = if pb.join("SilverPalaceClient.exe").is_file() { 15 } else { 0 };
        let has_rs = if pb.join("SilverPalace").join("Binaries").join("Win64").join("d3d12.dll").is_file() { 5 } else { 0 };
        cands.push((bonus + has_lch + has_cli + has_rs, pb));
    };

    // 1. Check SilverPalaceViTools config.json
    if let Some(local) = dirs::data_local_dir() {
        let p = local.join("SilverPalaceViTools").join("config.json");
        if let Ok(s) = std::fs::read_to_string(p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                if let Some(d) = v.get("game_dir").and_then(|x| x.as_str()) {
                    add(PathBuf::from(d), 75);
                }
            }
        }
    }

    // 2. Check SilverPalaceToolbox silver/config.json (+ config.lastgood.json fallback)
    if let Some(roaming) = dirs::config_dir() {
        for (fname, bonus) in [("config.json", 90), ("config.lastgood.json", 85)] {
            let p = roaming.join("SilverPalaceToolbox").join("silver").join(fname);
            if let Ok(s) = std::fs::read_to_string(p) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                    if let Some(exe) = v.get("gameExe").and_then(|x| x.as_str()) {
                        if !exe.trim().is_empty() {
                            if let Some(parent) = Path::new(exe).parent() {
                                add(parent.to_path_buf(), bonus);
                            }
                        }
                    }
                    for key in ["gameDir", "game_dir", "dir"] {
                        if let Some(d) = v.get(key).and_then(|x| x.as_str()) {
                            add(PathBuf::from(d), bonus);
                        }
                    }
                }
            }
        }
    }

    // 3. Scan Epic Games manifests (ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item)
    if let Some(pd) = std::env::var_os("ProgramData") {
        let manifests = PathBuf::from(pd)
            .join("Epic")
            .join("EpicGamesLauncher")
            .join("Data")
            .join("Manifests");
        if let Ok(rd) = std::fs::read_dir(manifests) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("item")).unwrap_or(false) {
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                            if let Some(loc) = v.get("InstallLocation").and_then(|x| x.as_str()) {
                                add(PathBuf::from(loc), 70);
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. Scan ALL mounted drives A-Z (Steam libraryfolders.vdf + common paths + bounded shallow scan)
    for drive in 'A'..='Z' {
        let root = PathBuf::from(format!("{}:\\", drive));
        if !root.exists() {
            continue;
        }
        for vdf_sub in [
            r"Program Files (x86)\Steam\steamapps\libraryfolders.vdf",
            r"SteamLibrary\steamapps\libraryfolders.vdf",
            r"Steam\steamapps\libraryfolders.vdf",
        ] {
            let vdf = root.join(vdf_sub);
            if let Ok(txt) = std::fs::read_to_string(&vdf) {
                for line in txt.lines() {
                    let t = line.trim();
                    if let Some(rest) = t.strip_prefix("\"path\"") {
                        let val = rest.trim().trim_matches('"').replace("\\\\", "\\");
                        if !val.is_empty() {
                            for name in ["Silver Palace", "SilverPalace"] {
                                add(PathBuf::from(&val).join("steamapps").join("common").join(name), 70);
                            }
                        }
                    }
                }
            }
        }
        for sub in [
            r"SilverPalaceLauncherGlobal\Silver Palace",
            r"Silver Palace",
            r"SilverPalace",
            r"Games\Silver Palace",
            r"Games\SilverPalaceLauncherGlobal\Silver Palace",
            r"Program Files\Silver Palace",
            r"Program Files (x86)\Silver Palace",
            r"Program Files\Epic Games\SilverPalace",
            r"Program Files\Epic Games\Silver Palace",
            r"Epic Games\SilverPalace",
            r"Epic Games\Silver Palace",
            r"Program Files (x86)\Steam\steamapps\common\Silver Palace",
            r"SteamLibrary\steamapps\common\Silver Palace",
            r"TapTap\PC Games\Silver Palace",
        ] {
            add(root.join(sub), 50);
        }
        // Depth-1 scan for Silver/Game/Steam/Epic/TapTap folders
        if let Ok(rd) = std::fs::read_dir(&root) {
            for ent in rd.flatten() {
                let p1 = ent.path();
                if !p1.is_dir() {
                    continue;
                }
                let nm = ent.file_name().to_string_lossy().to_lowercase();
                if matches!(nm.as_str(), "windows" | "$recycle.bin" | "system volume information" | "recovery" | "appdata") {
                    continue;
                }
                if nm.contains("silver") || nm.contains("game") || nm.contains("steam") || nm.contains("epic") || nm.contains("taptap") {
                    add(p1.clone(), 45);
                    if let Ok(rd2) = std::fs::read_dir(&p1) {
                        for ent2 in rd2.flatten() {
                            let p2 = ent2.path();
                            if p2.is_dir() {
                                let nm2 = ent2.file_name().to_string_lossy().to_lowercase();
                                if nm2.contains("silver") || nm2.contains("palace") {
                                    add(p2.clone(), 45);
                                    add(p2.join("Silver Palace"), 45);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    cands.sort_by_key(|a| std::cmp::Reverse(a.0));
    cands.into_iter().next().map(|(_, p)| p)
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
