use crate::config::Config;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct GameLayout {
    pub root: PathBuf,
    pub exe: PathBuf,
    pub bin_dir: PathBuf,
    pub launcher: Option<PathBuf>,
}

impl GameLayout {
    pub fn shipping_exe(&self) -> PathBuf {
        self.bin_dir.join("SilverPalaceClient-Win64-Shipping.exe")
    }
}

pub fn resolve(user_data: &Path) -> Option<GameLayout> {
    let silver_dir = user_data.join("silver");
    let cfg = if silver_dir.join("config.json").exists() {
        Config::load(&silver_dir)
    } else {
        Config::load(user_data)
    };
    if let Some(exe) = cfg.game_exe() {
        let exe_path = PathBuf::from(&exe);
        if exe_path.exists() {
            return Some(layout_from_exe(&exe_path, &cfg));
        }
    }
    for (root, launcher) in cfg.launcher_entries() {
        let root_path = canonical_case(&PathBuf::from(&root));
        let candidate = root_path.join("SilverPalaceClient.exe");
        if candidate.exists() {
            let mut layout = layout_from_exe(&candidate, &cfg);
            if !launcher.is_empty() {
                let lp = PathBuf::from(launcher);
                if launcher_valid(&lp) {
                    layout.launcher = Some(lp);
                }
            }
            return Some(layout);
        }
    }
    None
}


// Electron keeps the resolved game (incl. the selection source label) in memory
// for the process lifetime; the status object reflects it until restart. This
// process-global mirrors that: writes that select the game record the source,
// status reads it back when the root matches.
pub static SESSION_GAME_SOURCE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn set_session_game_source(root: &Path, source: &str) {
    if let Ok(mut g) = SESSION_GAME_SOURCE.lock() {
        *g = Some((root.to_string_lossy().to_lowercase().replace('/', "\\"), source.to_string()));
    }
}

pub fn session_game_source(root: &Path) -> Option<String> {
    let key = root.to_string_lossy().to_lowercase().replace('/', "\\");
    SESSION_GAME_SOURCE.lock().ok().and_then(|g| {
        g.as_ref().and_then(|(r, s)| if *r == key { Some(s.clone()) } else { None })
    })
}

fn is_launcher_program(name: &str) -> bool {
    // Electron Ft: /^SilverPalaceLauncher[A-Za-z]*\.exe$/i
    let lower = name.to_lowercase();
    if !lower.starts_with("silverpalacelauncher") || !lower.ends_with(".exe") {
        return false;
    }
    let mid = &lower["silverpalacelauncher".len()..lower.len() - 4];
    mid.chars().all(|c| c.is_ascii_alphabetic())
}

fn is_version_dir(name: &str) -> bool {
    // Electron tg: /^\d+(\.\d+){1,4}$/
    let parts: Vec<&str> = name.split('.').collect();
    if !(2..=5).contains(&parts.len()) {
        return false;
    }
    parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn dir_has_launcher_program(dir: &Path) -> bool {
    // Electron Kr: direct child files matching Ft.
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                if let Some(n) = p.file_name().and_then(|x| x.to_str()) {
                    if is_launcher_program(n) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

pub fn launcher_valid(exe: &Path) -> bool {
    // Port of Electron's yn/Ni structural validation: the launcher's directory
    // must yield at least one program (SilverPalaceLauncher*.exe), either in a
    // version-numbered subdirectory or directly. app.conf.dat only supplies the
    // optional gamePath; its absence does not invalidate the memo path.
    if !exe.is_file() {
        return false;
    }
    let Some(dir) = exe.parent() else { return false };
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                if let Some(n) = p.file_name().and_then(|x| x.to_str()) {
                    if is_version_dir(n) && dir_has_launcher_program(&p) {
                        return true;
                    }
                }
            }
        }
    }
    dir_has_launcher_program(dir)
}

fn layout_from_exe(exe: &Path, cfg: &Config) -> GameLayout {
    let root = exe.parent().map(canonical_case).unwrap_or_default();
    let launcher = cfg
        .launcher_entries()
        .into_iter()
        .find(|(root_key, _)| paths_equal(Path::new(root_key), &root))
        .map(|(_, exe)| PathBuf::from(exe))
        .filter(|p| launcher_valid(p));
    GameLayout {
        bin_dir: root.join("SilverPalace").join("Binaries").join("Win64"),
        root,
        exe: exe.to_path_buf(),
        launcher,
    }
}

pub fn canonical_case(p: &Path) -> PathBuf {
    match std::fs::canonicalize(p) {
        Ok(c) => {
            let s = c.to_string_lossy().to_string();
            let stripped = s.strip_prefix("\\\\?\\").map(|x| x.to_string()).unwrap_or(s);
            PathBuf::from(stripped)
        }
        Err(_) => p.to_path_buf(),
    }
}

pub fn paths_equal(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

fn norm(p: &Path) -> String {
    p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub fn game_running() -> bool {
    crate::process::find_process("SilverPalaceClient-Win64-Shipping.exe")
}

/// `_E` in the 1.7.6.11 bundle: the bilibili CN client dir name.
pub const BILI_DIR_NAME: &str = "Silver Palace BiliBili";
