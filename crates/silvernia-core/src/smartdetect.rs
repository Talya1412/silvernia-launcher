use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn norm_dir(raw: &str) -> Option<PathBuf> {
    let d = raw.trim().trim_matches('"').trim_end_matches(['\\', '/']).to_string();
    if d.len() < 4 {
        return None;
    }
    let mut dir = PathBuf::from(&d);
    let lower = d.to_lowercase();
    if lower.ends_with(".exe") {
        dir = dir.parent()?.to_path_buf();
        let ds = dir.to_string_lossy().to_lowercase();
        if ds.ends_with("\\binaries\\win64") {
            dir = dir.parent()?.parent()?.parent()?.to_path_buf();
        }
    }
    Some(dir)
}

fn is_valid_game_dir(dir: &Path) -> bool {
    dir.join("SilverPalace").join("Binaries").join("Win64").join("SilverPalaceClient-Win64-Shipping.exe").is_file()
}

fn find_launcher_exe(game_dir: &Path) -> Option<PathBuf> {
    let parent = game_dir.parent()?;
    [parent.join("Launcher.exe"), parent.join("SilverPalaceLauncherGlobal.exe"), game_dir.join("Launcher.exe")].into_iter().find(|cand| cand.is_file())
}

struct Cand {
    dir: PathBuf,
    game_exe: PathBuf,
    launcher_exe: Option<PathBuf>,
    source: String,
    score: i64,
}

fn run_hidden(program: &str, args: &[&str], timeout_ms: u64) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.creation_flags(0x08000000);
    cmd.stdin(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    let child = cmd.stdout(std::process::Stdio::piped()).spawn().ok()?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(timeout_ms);
    let mut child = child;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let mut out = String::new();
                if let Some(mut so) = child.stdout.take() {
                    use std::io::Read;
                    let mut buf = Vec::new();
                    let _ = so.read_to_end(&mut buf);
                    out = String::from_utf8_lossy(&buf).to_string();
                }
                return Some(out);
            }
            Ok(None) => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            Err(_) => return None,
        }
    }
}

fn add_cand(cands: &mut HashMap<String, Cand>, raw: &str, source: &str, bonus: i64) {
    let dir = match norm_dir(raw) {
        Some(d) => d,
        None => return,
    };
    let key = dir.to_string_lossy().to_lowercase();
    if let Some(prev) = cands.get_mut(&key) {
        if bonus > prev.score {
            prev.score = bonus;
            prev.source = source.to_string();
        }
        return;
    }
    if !is_valid_game_dir(&dir) {
        return;
    }
    let launcher = find_launcher_exe(&dir);
    let has_cli = dir.join("SilverPalaceClient.exe").is_file();
    let has_rs = dir.join("SilverPalace").join("Binaries").join("Win64").join("d3d12.dll").is_file();
    let has_vi = dir.join("SilverPalace").join("Binaries").join("Win64").join("xinput1_4.dll").is_file();
    let score = bonus + if launcher.is_some() { 20 } else { 0 } + if has_cli { 15 } else { 0 } + if has_rs { 5 } else { 0 } + if has_vi { 5 } else { 0 };
    let game_exe = if has_cli { dir.join("SilverPalaceClient.exe") } else { dir.join("SilverPalace").join("Binaries").join("Win64").join("SilverPalaceClient-Win64-Shipping.exe") };
    cands.insert(key, Cand { dir, game_exe, launcher_exe: launcher, source: source.to_string(), score });
}

fn read_json_safe(p: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

pub fn smart_detect(user_data: &Path) -> Value {
    let mut cands: HashMap<String, Cand> = HashMap::new();
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let prog_data = std::env::var("ProgramData").unwrap_or_default();
    let cfg_files: Vec<(PathBuf, &str, i64)> = vec![
        (user_data.join("silver").join("config.json"), "silver/config.json", 90),
        (user_data.join("silver").join("config.lastgood.json"), "config.lastgood.json", 85),
        (PathBuf::from(&local_app).join("SilverPalaceManager").join("settings.json"), "SilverPalaceManager", 80),
        (PathBuf::from(&local_app).join("SilverPalaceViTools").join("config.json"), "SilverPalaceViTools", 75),
    ];
    for (fp, src, sc) in cfg_files {
        let j = match read_json_safe(&fp) {
            Some(v) => v,
            None => continue,
        };
        for key in ["gameExe", "game_dir", "gameDir"] {
            if let Some(v) = j.get(key).and_then(|x| x.as_str()) {
                add_cand(&mut cands, v, src, sc);
            }
        }
    }
    for exe in crate::process::game_process_paths() {
        let lower = exe.to_lowercase();
        if lower.ends_with("launcher.exe") {
            if let Some(dir) = PathBuf::from(&exe).parent() {
                add_cand(&mut cands, &dir.join("Silver Palace").to_string_lossy(), "running-launcher", 100);
            }
        } else {
            add_cand(&mut cands, &exe, "running-process", 100);
        }
    }
    let reg_keys = [
        "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        "HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    ];
    let re_reg = regex::Regex::new(r"(?i)^\s*(InstallLocation|DisplayIcon|UninstallString)\s+REG_[A-Z_]+\s+(.+)$").unwrap();
    let re_strip = regex::Regex::new(r",\d+$").unwrap();
    for rk in reg_keys {
        if let Some(out) = run_hidden("reg.exe", &["query", rk, "/s", "/f", "Silver", "/d"], 3500) {
            for ln in out.split("\r\n").flat_map(|l| l.split('\n')) {
                let mm = match re_reg.captures(ln) {
                    Some(m) => m,
                    None => continue,
                };
                let raw = mm[2].trim();
                let stripped = re_strip.replace(raw, "");
                let val = stripped.trim().trim_matches('"');
                if val.to_lowercase().contains("silver") {
                    add_cand(&mut cands, val, "registry-uninstall", 65);
                    if val.to_lowercase().ends_with(".exe") {
                        if let Some(dir) = PathBuf::from(val).parent() {
                            add_cand(&mut cands, &dir.join("Silver Palace").to_string_lossy(), "registry-uninstall", 65);
                        }
                    }
                }
            }
        }
    }
    if let Some(out) = run_hidden("reg.exe", &["query", "HKCU\\Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\Shell\\MuiCache"], 3000) {
        let re_mui = regex::Regex::new(r"(?i)^\s*([A-Za-z]:\\[^:]+\.exe)(?:\.[^ \t]+)?\s+REG_SZ").unwrap();
        for ln in out.split("\r\n").flat_map(|l| l.split('\n')) {
            if !ln.to_lowercase().contains("silverpalace") {
                continue;
            }
            if let Some(mm) = re_mui.captures(ln) {
                add_cand(&mut cands, &mm[1], "muicache", 60);
            }
        }
    }
    let mut steam_roots: Vec<String> = vec![];
    for (rk, rv) in [("HKCU\\Software\\Valve\\Steam", "SteamPath"), ("HKLM\\SOFTWARE\\WOW6432Node\\Valve\\Steam", "InstallPath")] {
        if let Some(out) = run_hidden("reg.exe", &["query", rk, "/v", rv], 2500) {
            if let Some(mm) = regex::Regex::new(&format!(r"(?i){}\s+REG_SZ\s+(.+)", rv)).unwrap().captures(&out) {
                steam_roots.push(mm[1].trim().replace('/', "\\"));
            }
        }
    }
    let mut steam_libs: Vec<String> = steam_roots.clone();
    for sr in &steam_roots {
        let vdf = PathBuf::from(sr).join("steamapps").join("libraryfolders.vdf");
        if vdf.is_file() {
            if let Ok(txt) = std::fs::read_to_string(&vdf) {
                static RE_PATH: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
                let re_path = RE_PATH.get_or_init(|| regex::Regex::new(r#""path"\s+"([^"]+)""#).unwrap());
                for m in re_path.captures_iter(&txt) {
                    steam_libs.push(m[1].replace("\\\\", "\\"));
                }
            }
        }
    }
    for lib in steam_libs {
        for nm in ["Silver Palace", "SilverPalace"] {
            add_cand(&mut cands, &PathBuf::from(&lib).join("steamapps").join("common").join(nm).to_string_lossy(), "steam-library", 70);
        }
    }
    let epic_dir = PathBuf::from(&prog_data).join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
    if epic_dir.is_dir() {
        if let Ok(rd) = std::fs::read_dir(&epic_dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_lowercase();
                if !name.ends_with(".item") {
                    continue;
                }
                if let Some(j) = read_json_safe(&ent.path()) {
                    let disp = j.get("DisplayName").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let loc = j.get("InstallLocation").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if !loc.is_empty() && (disp + &loc).to_lowercase().contains("silver") {
                        add_cand(&mut cands, &loc, "epic-manifest", 70);
                    }
                }
            }
        }
    }
    let skip = ["windows", "$recycle.bin", "system volume information", "recovery", "perflogs", "node_modules", ".git", "appdata", "winsxs"];
    let common_subs = [
        "SilverPalaceLauncherGlobal\\Silver Palace",
        "Silver Palace",
        "SilverPalace",
        "Games\\Silver Palace",
        "Games\\SilverPalaceLauncherGlobal\\Silver Palace",
        "Program Files\\Silver Palace",
        "Program Files (x86)\\Silver Palace",
        "Program Files\\Epic Games\\SilverPalace",
        "Program Files\\Epic Games\\Silver Palace",
        "Epic Games\\SilverPalace",
        "Epic Games\\Silver Palace",
        "SteamLibrary\\steamapps\\common\\Silver Palace",
        "TapTap\\PC Games\\Silver Palace",
    ];
    let re_scan1 = regex::Regex::new(r"(?i)silver|game|白银|steam|epic|taptap").unwrap();
    let re_scan2 = regex::Regex::new(r"(?i)silver|palace|白银").unwrap();
    for code in b'A'..=b'Z' {
        let drive = format!("{}:\\", code as char);
        if !Path::new(&drive).exists() {
            continue;
        }
        for sub in common_subs {
            add_cand(&mut cands, &format!("{}{}", drive, sub), "drive-common", 50);
        }
        if let Ok(rd) = std::fs::read_dir(&drive) {
            for ent in rd.flatten() {
                if !ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) || crate::mods::is_reparse_point(&ent.path()) {
                    continue;
                }
                let name = ent.file_name().to_string_lossy().to_string();
                if skip.contains(&name.to_lowercase().as_str()) {
                    continue;
                }
                if re_scan1.is_match(&name) {
                    let p1 = PathBuf::from(&drive).join(&name);
                    add_cand(&mut cands, &p1.to_string_lossy(), "drive-scan", 45);
                    if let Ok(rd2) = std::fs::read_dir(&p1) {
                        for e2 in rd2.flatten() {
                            if !e2.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) || crate::mods::is_reparse_point(&e2.path()) {
                                continue;
                            }
                            let n2 = e2.file_name().to_string_lossy().to_string();
                            if skip.contains(&n2.to_lowercase().as_str()) {
                                continue;
                            }
                            if re_scan2.is_match(&n2) {
                                add_cand(&mut cands, &p1.join(&n2).to_string_lossy(), "drive-scan", 45);
                                add_cand(&mut cands, &p1.join(&n2).join("Silver Palace").to_string_lossy(), "drive-scan", 45);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut results: Vec<&Cand> = cands.values().collect();
    results.sort_by_key(|c| std::cmp::Reverse(c.score));
    let to_json = |c: &Cand| {
        json!({
            "dir": c.dir.to_string_lossy().replace('/', "\\"),
            "gameExe": c.game_exe.to_string_lossy().replace('/', "\\"),
            "launcherExe": c.launcher_exe.as_ref().map(|p| p.to_string_lossy().replace('/', "\\")),
            "source": c.source,
            "score": c.score
        })
    };
    let best = results.first().map(|c| to_json(c)).unwrap_or(Value::Null);
    let arr: Vec<Value> = results.iter().map(|c| to_json(c)).collect();
    json!({"best": best, "candidates": arr})
}

/// `sp:toolbox:detect` — Electron handler merge: base `core.detect()` results
/// first, then smart-detect candidates not already present (dedup by lowercase
/// dir). Base detect validates remembered paths (config gameExe + current game)
/// and in Electron additionally scans launcher system sources via `Th`; here the
/// smart scan covers those same sources (registry/config/running processes), so
/// base contributes the validated remembered entries and smart contributes the
/// system-wide scan.
pub fn toolbox_detect(user_data: &Path, remembered: &[String]) -> Value {
    let mut merged: Vec<Value> = vec![];
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for rem in remembered {
        if rem.is_empty() {
            continue;
        }
        let exe = PathBuf::from(rem);
        if !exe.is_file() {
            continue;
        }
        // remembered entries may be either the launcher exe or the client exe;
        // dir is the game root (parent of SilverPalaceClient.exe) or the
        // Silver Palace folder containing the client.
        let dir = if exe.file_name().map(|n| n.to_string_lossy().to_lowercase()) == Some("silverpalaceclient.exe".into()) {
            exe.parent().map(|p| p.to_path_buf())
        } else {
            exe.parent().map(|p| p.join("Silver Palace"))
        };
        let Some(dir) = dir else { continue };
        if !dir.is_dir() {
            continue;
        }
        let key = dir.to_string_lossy().to_lowercase();
        if seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        merged.push(json!({
            "exe": exe.to_string_lossy().replace('/', "\\"),
            "dir": dir.to_string_lossy().replace('/', "\\"),
            "source": {"zh": "已记住的位置", "en": "Vị trí đã lưu"},
        }));
    }
    let extra = smart_detect(user_data);
    for c in extra.get("candidates").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let k = c.get("dir").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
        if k.is_empty() || seen.contains(&k) {
            continue;
        }
        seen.insert(k);
        merged.push(json!({
            "exe": c.get("gameExe"),
            "dir": c.get("dir"),
            "source": c.get("source"),
            "launcher": c.get("launcherExe"),
            "region": "global",
            "channel": "official",
        }));
    }
    json!(merged)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_valid_game_dir(root: &Path) -> PathBuf {
        let game = root.join("Silver Palace");
        let win64 = game.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();
        std::fs::write(win64.join("SilverPalaceClient-Win64-Shipping.exe"), b"x").unwrap();
        game
    }

    #[test]
    fn norm_dir_strips_quotes_slashes_and_unwraps_exe_paths() {
        // too short after trimming -> None
        assert!(norm_dir("C:\\").is_none());
        assert!(norm_dir("ab").is_none());
        // quotes and trailing slashes stripped
        assert_eq!(
            norm_dir("\"C:\\Games\\Silver Palace\\\""),
            Some(PathBuf::from("C:\\Games\\Silver Palace"))
        );
        // direct client exe unwraps to its parent dir
        assert_eq!(
            norm_dir("C:\\Games\\Silver Palace\\SilverPalaceClient.exe"),
            Some(PathBuf::from("C:\\Games\\Silver Palace"))
        );
        // shipping exe inside Binaries\\Win64 unwraps three levels to the game root
        assert_eq!(
            norm_dir("C:\\Games\\Silver Palace\\SilverPalace\\Binaries\\Win64\\SilverPalaceClient-Win64-Shipping.exe"),
            Some(PathBuf::from("C:\\Games\\Silver Palace"))
        );
    }

    #[test]
    fn is_valid_game_dir_and_find_launcher_exe_probe_disk_layout() {
        let ud = crate::testutil::unique_dir("sd-layout");
        let game_dir = ud.join("Silver Palace");
        std::fs::create_dir_all(&game_dir).unwrap();
        // empty dir is not a valid game dir and has no launcher
        assert!(!is_valid_game_dir(&game_dir));
        assert!(find_launcher_exe(&game_dir).is_none());
        // shipping exe makes it valid
        let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&win64).unwrap();
        std::fs::write(win64.join("SilverPalaceClient-Win64-Shipping.exe"), b"x").unwrap();
        assert!(is_valid_game_dir(&game_dir));
        // launcher inside the game dir is found
        std::fs::write(game_dir.join("Launcher.exe"), b"x").unwrap();
        assert_eq!(find_launcher_exe(&game_dir), Some(game_dir.join("Launcher.exe")));
        // launcher in the parent takes priority (checked first)
        std::fs::write(ud.join("Launcher.exe"), b"x").unwrap();
        assert_eq!(find_launcher_exe(&game_dir), Some(ud.join("Launcher.exe")));
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn add_cand_scores_bonuses_selects_exe_and_deduplicates_case_insensitively() {
        let ud = crate::testutil::unique_dir("sd-addcand");
        let mut cands: HashMap<String, Cand> = HashMap::new();

        // invalid dir is ignored entirely
        let bogus = ud.join("nothing-here");
        add_cand(&mut cands, &bogus.to_string_lossy(), "s0", 50);
        assert!(cands.is_empty());

        // valid dir with only the shipping exe: score == bonus, no extras
        let root_a = ud.join("a");
        std::fs::create_dir_all(&root_a).unwrap();
        let game_a = make_valid_game_dir(&root_a);
        add_cand(&mut cands, &game_a.to_string_lossy(), "s1", 50);
        assert_eq!(cands.len(), 1);
        let key_a = game_a.to_string_lossy().to_lowercase();
        {
            let c = &cands[&key_a];
            assert_eq!(c.score, 50);
            assert_eq!(c.source, "s1");
            assert!(c.game_exe.ends_with("SilverPalaceClient-Win64-Shipping.exe"));
            assert!(c.launcher_exe.is_none());
        }

        // case-insensitive dedupe: lower bonus does not overwrite
        let upper_a = game_a.to_string_lossy().to_uppercase();
        add_cand(&mut cands, &upper_a, "low", 40);
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[&key_a].score, 50);
        assert_eq!(cands[&key_a].source, "s1");

        // higher bonus overwrites score and source
        add_cand(&mut cands, &upper_a, "high", 90);
        assert_eq!(cands.len(), 1);
        assert_eq!(cands[&key_a].score, 90);
        assert_eq!(cands[&key_a].source, "high");

        // second valid dir with all extras: launcher(+20) + client exe(+15) + reshade(+5) + vimod(+5)
        let root_b = ud.join("b");
        std::fs::create_dir_all(&root_b).unwrap();
        let game_b = make_valid_game_dir(&root_b);
        std::fs::write(game_b.join("SilverPalaceClient.exe"), b"x").unwrap();
        std::fs::write(root_b.join("Launcher.exe"), b"x").unwrap();
        let win64_b = game_b.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::write(win64_b.join("d3d12.dll"), b"x").unwrap();
        std::fs::write(win64_b.join("xinput1_4.dll"), b"x").unwrap();
        add_cand(&mut cands, &game_b.to_string_lossy(), "s2", 50);
        assert_eq!(cands.len(), 2);
        let key_b = game_b.to_string_lossy().to_lowercase();
        let cb = &cands[&key_b];
        assert_eq!(cb.score, 95);
        assert!(cb.game_exe.ends_with("SilverPalaceClient.exe"));
        assert!(cb.launcher_exe.is_some());
        let _ = std::fs::remove_dir_all(&ud);
    }
}
