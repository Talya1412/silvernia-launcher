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

// ---------- official launcher resolution: port of Electron Ni/yn/GI/Uh/Ks ----------
// (bundle 1.7.6.11 ~460900-462500 + resolveLauncher). Electron matches the
// official launcher to the game through app.conf.dat gamePath or the
// direct-child rule, walking 1-3 parents up from the game root.

#[derive(Clone, Debug)]
pub struct LauncherInfo {
    /// the exe actually used for launch: <root>/Launcher.exe when present,
    /// else the versioned program exe.
    pub exe: PathBuf,
    /// launcher directory (resolved).
    pub root: PathBuf,
    /// best SilverPalaceLauncher*.exe program (highest version dir wins).
    pub program: PathBuf,
    /// game root from app.conf.dat / bilibili Game dir, when the launcher knows it.
    pub game_path: Option<PathBuf>,
}

fn norm_slashes(p: &Path) -> PathBuf {
    PathBuf::from(p.to_string_lossy().replace('/', "\\"))
}

/// Os: resolve()+lowercase equality (B.resolve semantics, no symlink resolution).
fn os_eq(a: &Path, b: &Path) -> bool {
    norm(a) == norm(b)
}

/// Kr: direct child files of dir matching /^SilverPalaceLauncher[A-Za-z]*\.exe$/i.
fn kr(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                if let Some(n) = p.file_name().and_then(|x| x.to_str()) {
                    if is_launcher_program(n) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

fn version_parts(name: &str) -> Vec<u64> {
    name.split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect()
}

/// uh: numeric version comparison (ascending); used inverted for descending sort.
fn cmp_version(a: &str, b: &str) -> std::cmp::Ordering {
    let va = version_parts(a);
    let vb = version_parts(b);
    for i in 0..va.len().max(vb.len()) {
        let x = va.get(i).copied().unwrap_or(0);
        let y = vb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

/// xI: bilibili launcher dir /^SilverPalaceLauncherBiliBili(?:[-_ ].*)?$/i.
pub fn is_bili_launcher_dir(dir: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|x| x.to_str()) else { return false };
    let re = regex::Regex::new(r"(?i)^SilverPalaceLauncherBiliBili(?:[-_ ].*)?$").unwrap();
    re.is_match(name)
}

/// Ag+bI: app.conf.dat — first line is a JSON array; game path from
/// SilverPalacerPath ?? SilverPalacePath ?? GamePath, drive-absolute only.
fn conf_game_path(dir: &Path) -> Option<PathBuf> {
    let fp = dir.join("app.conf.dat");
    let meta = std::fs::metadata(&fp).ok()?;
    if !meta.is_file() || meta.len() > 256 * 1024 {
        return None;
    }
    let raw = std::fs::read_to_string(&fp).ok()?;
    let first = raw.trim_start_matches('\u{feff}').lines().next()?.trim().to_string();
    if !first.starts_with('[') {
        return None;
    }
    let arr: serde_json::Value = serde_json::from_str(&first).ok()?;
    let mut merged = serde_json::Map::new();
    if let Some(items) = arr.as_array() {
        for it in items {
            if let Some(obj) = it.as_object() {
                for (k, v) in obj {
                    merged.insert(k.clone(), v.clone());
                }
            }
        }
    }
    let gp = merged
        .get("SilverPalacerPath")
        .or_else(|| merged.get("SilverPalacePath"))
        .or_else(|| merged.get("GamePath"))
        .and_then(|v| v.as_str())
        .map(|x| x.trim().to_string())?;
    if gp.is_empty() {
        return None;
    }
    let fixed = gp.replace('/', "\\");
    // /^[a-z]:\\/i — drive-absolute only
    let b = fixed.as_bytes();
    if b.len() >= 3 && b[1] == b':' && b[2] == b'\\' && b[0].is_ascii_alphabetic() {
        Some(norm_slashes(Path::new(&fixed)))
    } else {
        None
    }
}

/// Vt: valid game install — client exe + shipping exe + Content/Paks dir.
fn vt_valid_game(root: &Path) -> bool {
    root.join("SilverPalaceClient.exe").is_file()
        && root
            .join("SilverPalace")
            .join("Binaries")
            .join("Win64")
            .join("SilverPalaceClient-Win64-Shipping.exe")
            .is_file()
        && root.join("SilverPalace").join("Content").join("Paks").is_dir()
}

/// Ni(t): structural scan of a launcher directory.
pub fn ni(dir: &Path) -> Option<LauncherInfo> {
    let dir = norm_slashes(dir);
    let launcher_exe = dir.join("Launcher.exe");
    let has_official = launcher_exe.is_file();
    // versioned subdirs (tg) with programs inside, sorted by version descending
    let mut found: Vec<(PathBuf, PathBuf)> = vec![];
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|x| x.to_str()) else { continue };
            if !is_version_dir(name) {
                continue;
            }
            if let Some(prog) = kr(&p).into_iter().next() {
                found.push((p, prog));
            }
        }
    }
    found.sort_by(|a, b| {
        let an = a.0.file_name().and_then(|x| x.to_str()).unwrap_or("");
        let bn = b.0.file_name().and_then(|x| x.to_str()).unwrap_or("");
        cmp_version(bn, an)
    });
    if found.is_empty() {
        for prog in kr(&dir) {
            found.push((dir.clone(), prog));
        }
    }
    if found.is_empty() {
        return None;
    }
    // app.conf.dat gamePath: first program dir that yields one wins
    let mut game_path = None;
    for (d, _) in &found {
        if let Some(gp) = conf_game_path(d) {
            game_path = Some(gp);
            break;
        }
    }
    if game_path.is_none() && is_bili_launcher_dir(&dir) {
        let cand = dir.join("Game").join(BILI_DIR_NAME);
        if vt_valid_game(&cand) {
            game_path = Some(norm_slashes(&cand));
        }
    }
    let program = found[0].1.clone();
    Some(LauncherInfo {
        exe: if has_official { launcher_exe } else { program.clone() },
        root: dir,
        program,
        game_path,
    })
}

/// yn(t): resolve launcher info from a user-picked or detected path
/// (Launcher.exe / SilverPalaceLauncher*.exe / a directory).
pub fn yn(path: &Path) -> Option<LauncherInfo> {
    let name = path.file_name().and_then(|x| x.to_str()).unwrap_or("");
    if name.eq_ignore_ascii_case("Launcher.exe") {
        return path.parent().and_then(ni);
    }
    if is_launcher_program(name) {
        // a program inside a version dir: the launcher root is two levels up
        if let Some(parent) = path.parent() {
            if let Some(grand) = parent.parent() {
                if let Some(info) = ni(grand) {
                    return Some(info);
                }
            }
            return ni(parent);
        }
        return None;
    }
    if path.is_dir() {
        if is_version_dir(name) {
            if let Some(info) = path.parent().and_then(ni) {
                return Some(info);
            }
        }
        return ni(path);
    }
    None
}

/// ua: /SilverPalace|Silver Palace|白银之城/i
fn ua_gameish(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("silverpalace") || low.contains("silver palace") || name.contains("白银之城")
}

/// GI(gameRoot, detected): match the official launcher to a game root.
/// 1. a detected launcher whose gamePath equals the root wins immediately;
/// 2. walk 1-3 parents up: Ni each; gamePath must equal the root, or — when the
///    launcher does not know its game — the direct-child rule: root is
///    <launcher>/<ua-ish> or <launcher>/Game/<anything>.
pub fn gi(game_root: &Path, detected: &[LauncherInfo]) -> Option<LauncherInfo> {
    let e = norm_slashes(game_root);
    for n in detected {
        if let Some(gp) = &n.game_path {
            if os_eq(gp, &e) {
                return Some(n.clone());
            }
        }
    }
    let mut cur = e.parent().map(|p| p.to_path_buf());
    for _depth in 0..3 {
        let Some(dir) = cur.clone() else { break };
        if dir.parent().is_none() {
            break;
        }
        if let Some(info) = ni(&dir) {
            if info.game_path.is_some() {
                if os_eq(info.game_path.as_ref().unwrap(), &e) {
                    return Some(info);
                }
            } else {
                // direct-child rule: relative path of e under the launcher root
                let rootstr = info.root.to_string_lossy().trim_end_matches('\\').to_lowercase();
                let estr = e.to_string_lossy().to_lowercase();
                if estr.len() > rootstr.len() + 1 && estr.starts_with(&rootstr) {
                    let rel = &e.to_string_lossy()[rootstr.len() + 1..];
                    let parts: Vec<&str> = rel.split(['\\', '/']).filter(|x| !x.is_empty()).collect();
                    if (parts.len() == 1 && ua_gameish(parts[0]))
                        || (parts.len() == 2 && parts[0].eq_ignore_ascii_case("game"))
                    {
                        return Some(info);
                    }
                }
            }
        }
        cur = dir.parent().map(|p| p.to_path_buf());
    }
    None
}

/// Uh: launcher region from the program/exe file name.
pub fn uh_region(info: &LauncherInfo) -> Option<&'static str> {
    let name = info
        .program
        .file_name()
        .or_else(|| info.exe.file_name())
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_string();
    let cn = regex::Regex::new(r"(?i)CN\.exe$").unwrap();
    let glb = regex::Regex::new(r"(?i)(Global|OS|Oversea)\.exe$").unwrap();
    if cn.is_match(&name) {
        return Some("cn");
    }
    if glb.is_match(&name) {
        return Some("global");
    }
    None
}

/// Ks(info, gameRoot, identity): the launcher must match the game.
pub fn ks(info: &LauncherInfo, game_root: &Path, region: &str, platform: Option<&str>) -> bool {
    let rootstr = info.root.to_string_lossy().replace('/', "\\").to_lowercase();
    if rootstr.contains("\\taptap\\pc games\\") {
        return false;
    }
    if let Some(lr) = uh_region(info) {
        if region != "unknown" && lr != region {
            return false;
        }
    }
    if info.game_path.is_none() {
        let game_bili = platform.map(|p| p == "bilibili").unwrap_or(false);
        if game_bili != is_bili_launcher_dir(&info.root) {
            return false;
        }
    }
    match &info.game_path {
        None => true,
        Some(gp) => os_eq(gp, game_root),
    }
}

pub static SESSION_LAUNCHER_SOURCE: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn set_session_launcher_source(root: &Path, source: &str) {
    if let Ok(mut g) = SESSION_LAUNCHER_SOURCE.lock() {
        *g = Some((root.to_string_lossy().to_lowercase().replace('/', "\\"), source.to_string()));
    }
}

pub fn session_launcher_source(root: &Path) -> Option<String> {
    let key = root.to_string_lossy().to_lowercase().replace('/', "\\");
    SESSION_LAUNCHER_SOURCE.lock().ok().and_then(|g| {
        g.as_ref().and_then(|(r, s)| if *r == key { Some(s.clone()) } else { None })
    })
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
    // Electron resolveLauncher: memo launcherExe first — validated through yn
    // and the Ks region/gamePath match — then Rh, which starts with the GI
    // parent-walk over the game root.
    let (region, platform, _) = crate::deploy::pa_identity(&root);
    let memo = cfg
        .launcher_entries()
        .into_iter()
        .find(|(root_key, _)| paths_equal(Path::new(root_key), &root))
        .map(|(_, exe)| PathBuf::from(exe));
    let mut launcher: Option<PathBuf> = None;
    if let Some(mp) = memo {
        if let Some(info) = yn(&mp) {
            if ks(&info, &root, &region, platform.as_deref()) {
                set_session_launcher_source(&root, "remembered");
                launcher = Some(info.exe);
            }
        }
    }
    if launcher.is_none() {
        if let Some(info) = gi(&root, &[]) {
            if ks(&info, &root, &region, platform.as_deref()) {
                set_session_launcher_source(&root, "launcher");
                launcher = Some(info.exe);
            }
        }
    }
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
