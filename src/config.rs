use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub game_dir: String,
    pub launcher_exe: String,
    pub fast_launch: bool,
    pub lang: String, // "en" or "vi"
    #[serde(default)]
    pub launch_args: String,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            game_dir: String::new(),
            launcher_exe: String::new(),
            fast_launch: true,
            lang: "en".into(),
            launch_args: String::new(),
        }
    }
}

/// Split and sanitize user-supplied UE5 launch arguments (rejecting shell metacharacters).
pub fn sanitize_launch_args(raw: &str) -> Vec<String> {
    const BLOCKED: &[char] = &['&', '|', ';', '<', '>', '`', '$', '\r', '\n'];
    let mut out = Vec::new();
    for tok in raw.split_whitespace() {
        let t = tok.trim();
        if t.is_empty() || t.len() > 96 || t.chars().any(|c| BLOCKED.contains(&c)) {
            continue;
        }
        // Only allow standard flag prefixes (-flag, /flag) or simple key=val follow-ups
        if !(t.starts_with('-') || t.starts_with('/')) {
            continue;
        }
        out.push(t.to_string());
        if out.len() >= 16 {
            break;
        }
    }
    out
}

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("SilverPalaceManager")
}

pub fn prefs_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

pub fn load_prefs() -> AppPreferences {
    let p = prefs_path();
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

#[cfg(windows)]
pub(crate) fn is_reparse_point_cfg(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(p)
        .map(|m| m.file_attributes() & 0x400 != 0)
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub(crate) fn is_reparse_point_cfg(p: &Path) -> bool {
    fs::symlink_metadata(p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

pub(crate) fn safe_write_file(p: &Path, data: &[u8]) -> Result<(), String> {
    // Walk the full ancestor chain — a junctioned grandparent directory would
    // otherwise be silently traversed by create_dir_all, redirecting the write.
    {
        let mut cur = Some(p);
        while let Some(c) = cur {
            let is_sym = fs::symlink_metadata(c).map(|m| m.file_type().is_symlink()).unwrap_or(false);
            if is_sym || is_reparse_point_cfg(c) {
                return Err(format!("Refusing to write through symlink or reparse point: {}", c.display()));
            }
            cur = c.parent();
        }
    }
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if let Ok(md) = fs::symlink_metadata(p) {
        if md.file_type().is_symlink() || is_reparse_point_cfg(p) {
            return Err(format!("Refusing to overwrite symlink: {}", p.display()));
        }
    }
    static TMP_CTR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = TMP_CTR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let tmp = p.with_file_name(format!("{}.{}.{}.{}.tmp", fname, std::process::id(), nanos, seq));
    if let Ok(md) = fs::symlink_metadata(&tmp) {
        if md.file_type().is_symlink() || is_reparse_point_cfg(&tmp) {
            return Err(format!("Refusing to write temp symlink: {}", tmp.display()));
        }
    }
    {
        use std::io::Write as _;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        if let Err(e) = f.write_all(data) {
            drop(f);
            let _ = fs::remove_file(&tmp);
            return Err(e.to_string());
        }
    }
    // Re-walk the ancestor chain immediately before the rename: a junction swapped
    // in during the write must not redirect the final rename target (TOCTOU guard).
    {
        let mut cur = Some(p);
        while let Some(c) = cur {
            let is_sym = fs::symlink_metadata(c).map(|m| m.file_type().is_symlink()).unwrap_or(false);
            if is_sym || is_reparse_point_cfg(c) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("Refusing to write through symlink or reparse point: {}", c.display()));
            }
            cur = c.parent();
        }
    }
    if let Err(e) = fs::rename(&tmp, p) {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

pub fn save_prefs(prefs: &AppPreferences) -> Result<(), String> {
    let p = prefs_path();
    let body = serde_json::to_string_pretty(prefs).map_err(|e| e.to_string())?;
    safe_write_file(&p, body.as_bytes())
}

#[derive(Debug, Clone)]
pub struct GraphicsSettings {
    pub nr_enabled: bool,
    pub nr_passes: u8,
    pub nr_res_scale: f32,
    pub nr_frame_gen: bool,
    pub mfg_enabled: bool,
    pub mfg_multiplier: u8,
    pub mfg_dynamic: bool,
    pub mfg_perf_overlay: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            nr_enabled: true,
            nr_passes: 2,
            nr_res_scale: 0.65,
            nr_frame_gen: false,
            mfg_enabled: true,
            mfg_multiplier: 6,
            mfg_dynamic: true,
            mfg_perf_overlay: false,
        }
    }
}

pub fn ini_get(content: &str, section: &str, key: &str) -> Option<String> {
    let mut in_sec = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let name = &line[1..line.len() - 1];
            in_sec = name.eq_ignore_ascii_case(section);
            continue;
        }
        if in_sec {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

pub fn ini_merge_section(content: &str, section: &str, updates: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = if content.is_empty() {
        Vec::new()
    } else {
        content
            .replace("\r\n", "\n")
            .trim_end_matches('\n')
            .split('\n')
            .map(|s| s.to_string())
            .collect()
    };

    let mut sec_start: Option<usize> = None;
    let mut sec_end = lines.len();

    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        if t.starts_with('[') && t.ends_with(']') {
            let name = &t[1..t.len() - 1];
            if sec_start.is_some() {
                sec_end = i;
                break;
            }
            if name.eq_ignore_ascii_case(section) {
                sec_start = Some(i);
            }
        }
    }

    let mut kv_map: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    for (k, v) in updates {
        kv_map.insert(k.to_ascii_lowercase(), (*k, v.as_str()));
    }

    match sec_start {
        None => {
            if !lines.is_empty() && !lines.last().map(|l| l.trim().is_empty()).unwrap_or(true) {
                lines.push(String::new());
            }
            lines.push(format!("[{}]", section));
            for (k, v) in updates {
                lines.push(format!("{}={}", k, v));
            }
        }
        Some(start) => {
            let mut handled: Vec<String> = Vec::new();
            for line in &mut lines[start + 1..sec_end] {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with(';') {
                    continue;
                }
                if let Some((k, _)) = trimmed.split_once('=') {
                    let lk = k.trim().to_ascii_lowercase();
                    if let Some((orig_k, new_v)) = kv_map.get(&lk) {
                        *line = format!("{}={}", orig_k, new_v);
                        handled.push(lk);
                    }
                }
            }
            let mut insert_at = sec_end;
            while insert_at > start + 1 && lines[insert_at - 1].trim().is_empty() {
                insert_at -= 1;
            }
            for (k, v) in updates {
                let lk = k.to_ascii_lowercase();
                if !handled.contains(&lk) {
                    lines.insert(insert_at, format!("{}={}", k, v));
                    insert_at += 1;
                }
            }
        }
    }

    lines.join("\r\n") + "\r\n"
}

pub fn read_graphics_settings(game_dir: &Path) -> GraphicsSettings {
    let mut cfg = GraphicsSettings::default();
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");

    if let Ok(ini) = fs::read_to_string(win64.join("ReShade.ini")) {
        if let Some(v) = ini_get(&ini, "RenoDX.DLSS5", "NeuralUplift") {
            cfg.nr_enabled = v == "1";
        }
        if let Some(v) = ini_get(&ini, "RenoDX.DLSS5", "NRPasses") {
            if let Ok(n) = v.parse::<u8>() {
                cfg.nr_passes = n.clamp(1, 3);
            }
        }
        if let Some(v) = ini_get(&ini, "RenoDX.DLSS5", "NRResolutionScale") {
            if let Ok(f) = v.parse::<f32>() {
                cfg.nr_res_scale = f.clamp(0.5, 1.0);
            }
        }
        if let Some(v) = ini_get(&ini, "RenoDX.DLSS5", "NRFrameGen") {
            cfg.nr_frame_gen = v == "1";
        }
        if let Some(v) = ini_get(&ini, "RenoDX.MFGUnlock", "Enabled") {
            cfg.mfg_enabled = v == "1";
        }
        if let Some(v) = ini_get(&ini, "RenoDX.MFGUnlock", "ForceMultiplier")
            .or_else(|| ini_get(&ini, "RenoDX.MFGUnlock", "MaxCount"))
        {
            if let Ok(n) = v.parse::<u8>() {
                cfg.mfg_multiplier = n.clamp(2, 6);
            }
        }
        if let Some(v) = ini_get(&ini, "RenoDX.MFGUnlock", "DynamicMFG") {
            cfg.mfg_dynamic = v == "1";
        }
    }

    if let Ok(ada) = fs::read_to_string(win64.join("MFGAdaUnlock.ini")) {
        if let Some(v) = ini_get(&ada, "Overlay", "PerfOverlay") {
            cfg.mfg_perf_overlay = v == "1";
        }
    }
    cfg
}

pub fn write_graphics_settings(game_dir: &Path, cfg: &GraphicsSettings) -> Result<(), String> {
    let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
    fs::create_dir_all(&win64).map_err(|e| e.to_string())?;

    let reshade_path = win64.join("ReShade.ini");
    let existing = fs::read_to_string(&reshade_path).unwrap_or_default();

    let mult = cfg.mfg_multiplier.clamp(2, 6).to_string();
    let passes = cfg.nr_passes.clamp(1, 3).to_string();
    let scale = format!("{:.2}", cfg.nr_res_scale.clamp(0.5, 1.0));
    let nr_fg = if cfg.mfg_enabled { "0" } else if cfg.nr_frame_gen { "1" } else { "0" };

    let merged = ini_merge_section(
        &existing,
        "RenoDX.DLSS5",
        &[
            ("NeuralUplift", if cfg.nr_enabled { "1" } else { "0" }.into()),
            ("NRFrameGen", nr_fg.into()),
            ("NRHookPoint", "0".into()),
            ("NRPasses", passes),
            ("NRResolutionScale", scale),
            ("NRStyle", "1".into()),
            ("NRIntensity", "1".into()),
            ("NRVramBuffering", "0".into()),
        ],
    );

    let merged = ini_merge_section(
        &merged,
        "RenoDX.MFGUnlock",
        &[
            ("Enabled", if cfg.mfg_enabled { "1" } else { "0" }.into()),
            ("ForceMultiplier", mult.clone()),
            ("MaxCount", mult.clone()),
            ("DynamicMaxMultiplier", mult),
            ("DynamicMFG", if cfg.mfg_dynamic { "1" } else { "0" }.into()),
            ("DynamicTargetFPS", "0".into()),
            ("RuntimeSelectionMode", "1".into()),
            ("BlackwellFrameworkKernels", "1".into()),
            ("TemporalFix", "1".into()),
            ("AdaptiveQualityProfile", "3".into()),
            ("BoundaryArtifactMitigationMode", "1".into()),
            ("DlssFrameGenerationPreset", "2".into()),
            ("ExperimentalAdaptiveQuality", "1".into()),
            ("LatencyGuardMode", "2".into()),
        ],
    );
    safe_write_file(&reshade_path, merged.as_bytes()).map_err(|e| format!("Failed to save ReShade.ini: {}", e))?;

    let ada_path = win64.join("MFGAdaUnlock.ini");
    let existing_ada = fs::read_to_string(&ada_path).unwrap_or_else(|_| default_mfg_ada_ini());
    let ada = ini_merge_section(
        &existing_ada,
        "Overlay",
        &[("PerfOverlay", if cfg.mfg_perf_overlay { "1" } else { "0" }.into())],
    );
    let ada = ini_merge_section(
        &ada,
        "DLSS5",
        &[
            ("Enabled", "0".into()),
            ("Coexist", "1".into()),
            ("AllowUnsigned", "1".into()),
            ("ProtectHud", "1".into()),
        ],
    );
    let ada = ini_merge_section(&ada, "FrameWarp", &[("Enabled", "0".into())]);
    safe_write_file(&ada_path, ada.as_bytes()).map_err(|e| format!("Failed to save MFGAdaUnlock.ini: {}", e))?;

    Ok(())
}

pub fn default_mfg_ada_ini() -> String {
    [
        "[Panel]",
        "Window=1",
        "WindowKey=36",
        "WindowModifier=2",
        "WindowScale=115",
        "",
        "[Overlay]",
        "PerfOverlay=0",
        "PerfOverlayLevel=1",
        "PerfOverlayCorner=0",
        "PerfOverlayScale=100",
        "PerfOverlayOpacity=70",
        "PerfOverlayKey=119",
        "PerfOverlayModifier=2",
        "",
        "[DLSS5]",
        "Enabled=0",
        "Coexist=1",
        "AllowUnsigned=1",
        "ProtectHud=1",
        "",
        "[FrameWarp]",
        "Enabled=0",
        "",
    ]
    .join("\r\n")
}

pub fn read_ray_tracing(game_dir: &Path) -> Option<bool> {
    let ini_path = game_dir
        .join("SilverPalace")
        .join("Saved")
        .join("Config")
        .join("WindowsClient")
        .join("GameUserSettings.ini");
    let content = fs::read_to_string(ini_path).ok()?;
    let rt_flag = ini_get(&content, "RayTracing", "r.RayTracing.EnableinGame")
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let rt_qual = ini_get(&content, "ScalabilityGroups", "sg.RayTracingQuality")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
        > 0;
    Some(rt_flag || rt_qual)
}

pub fn set_ray_tracing(game_dir: &Path, enabled: bool) -> Result<(), String> {
    let saved = game_dir.join("SilverPalace").join("Saved");
    let ini_path = saved
        .join("Config")
        .join("WindowsClient")
        .join("GameUserSettings.ini");
    if !ini_path.is_file() {
        return Err("GameUserSettings.ini not found. Launch the game at least once first.".into());
    }
    let content = fs::read_to_string(&ini_path).map_err(|e| e.to_string())?;
    let merged = ini_merge_section(
        &content,
        "ScalabilityGroups",
        &[("sg.RayTracingQuality", if enabled { "3" } else { "0" }.into())],
    );
    let merged = ini_merge_section(
        &merged,
        "RayTracing",
        &[(
            "r.RayTracing.EnableinGame",
            if enabled { "True" } else { "False" }.into(),
        )],
    );
    safe_write_file(&ini_path, merged.as_bytes()).map_err(|e| format!("Failed to update GameUserSettings.ini: {}", e))?;

    let gfx_path = saved.join("LocalCache").join("GraphicsQuality.json");
    if gfx_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&gfx_path) {
            if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(obj) = json.as_object_mut() {
                    obj.insert("RayTracingEnabled".into(), serde_json::Value::Bool(enabled));
                    if let Ok(out) = serde_json::to_string_pretty(&json) {
                        let _ = safe_write_file(&gfx_path, out.as_bytes());
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ini_merge_preserves_other_sections() {
        let orig = "[GENERAL]\r\nShowFPS=1\r\n[RenoDX.DLSS5]\r\nNRPasses=1\r\n";
        let merged = ini_merge_section(orig, "RenoDX.DLSS5", &[("NRPasses", "2".into()), ("NeuralUplift", "1".into())]);
        let merged = ini_merge_section(&merged, "RenoDX.MFGUnlock", &[("Enabled", "1".into()), ("ForceMultiplier", "6".into())]);
        assert_eq!(ini_get(&merged, "GENERAL", "ShowFPS").as_deref(), Some("1"));
        assert_eq!(ini_get(&merged, "RenoDX.DLSS5", "NRPasses").as_deref(), Some("2"));
        assert_eq!(ini_get(&merged, "RenoDX.DLSS5", "NeuralUplift").as_deref(), Some("1"));
        assert_eq!(ini_get(&merged, "RenoDX.MFGUnlock", "ForceMultiplier").as_deref(), Some("6"));
    }

    #[test]
    fn safe_write_file_refuses_grandparent_junction() {
        // A junctioned GRANDPARENT directory must not be traversed — the write
        // would silently land in the junction target outside the intended tree.
        let dir = std::env::temp_dir().join(format!(
            "sln-cfgw-grand-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        #[cfg(windows)]
        {
            let outside = dir.join("outside");
            fs::create_dir_all(&outside).unwrap();
            let base = dir.join("base");
            fs::create_dir_all(&base).unwrap();
            let grand = base.join("grand");
            let st = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&grand)
                .arg(&outside)
                .output()
                .unwrap();
            if st.status.success() && grand.exists() {
                let res = safe_write_file(&grand.join("sub").join("cfg.ini"), b"bad");
                assert!(res.is_err(), "grandparent junction must be refused");
                assert!(!outside.join("sub").exists(), "must not create dirs inside junction target");
                let _ = fs::remove_dir(&grand);
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn safe_write_file_refuses_junction_parent_and_writes_cleanly() {
        let dir = std::env::temp_dir().join(format!(
            "sln-cfgw-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let clean = dir.join("clean");
        let fp = clean.join("settings.json");
        safe_write_file(&fp, b"{\"a\":1}").unwrap();
        assert_eq!(fs::read(&fp).unwrap(), b"{\"a\":1}");
        // no leftover temp files after a clean write
        let leftovers: Vec<_> = fs::read_dir(&clean)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "no tmp leftovers: {:?}", leftovers);

        #[cfg(windows)]
        {
            let outside = dir.join("outside");
            fs::create_dir_all(&outside).unwrap();
            let junc = dir.join("junc");
            let st = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&junc)
                .arg(&outside)
                .output()
                .unwrap();
            if st.status.success() && junc.exists() {
                let res = safe_write_file(&junc.join("settings.json"), b"bad");
                assert!(res.is_err(), "junction parent must be refused");
                assert!(!outside.join("settings.json").exists(), "must not write into junction target");
                let _ = fs::remove_dir(&junc);
            }
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
