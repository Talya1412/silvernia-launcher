use crate::readers::{read_json_file, Ctx};
use crate::status::ha;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub fn auto_repair_scan_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis())
        .unwrap_or(0);
    let days = secs / 86400;
    let rem = secs % 86400;
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let mut y = 1970i64;
    let mut d = days as i64;
    loop {
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let dy = if leap { 366 } else { 365 };
        if d >= dy {
            d -= dy;
            y += 1;
        } else {
            break;
        }
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let months = [31i64, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut mo = 0i64;
    for (idx, &ml) in months.iter().enumerate() {
        if d < ml {
            mo = idx as i64 + 1;
            break;
        }
        d -= ml;
    }
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", y, mo, d + 1, h, m, s, millis)
}

fn z(p: &Path) -> bool {
    p.is_file()
}

fn exists(p: &Path) -> bool {
    p.exists()
}

fn file_size(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().map(|m| m.len())
}

fn identify_proxy(fp: &Path) -> &'static str {
    let Ok(meta) = std::fs::metadata(fp) else { return "empty" };
    if !meta.is_file() {
        return "empty";
    }
    let size = meta.len() as usize;
    let mut data: Vec<u8> = vec![];
    if let Ok(all) = std::fs::read(fp) {
        if size <= 16 * 1024 * 1024 {
            data = all;
        } else {
            let head = &all[..all.len().min(1024 * 1024)];
            let tail_start = all.len().saturating_sub(4 * 1024 * 1024);
            data = head.to_vec();
            data.extend_from_slice(&all[tail_start..]);
        }
    } else {
        return "unknown";
    }
    let txt = String::from_utf8_lossy(&data);
    let low = txt.to_lowercase();
    if low.contains("everlight") || low.contains("aurorateam") || low.contains("aurora's engine") {
        return "everlight";
    }
    if txt.contains("UE4SS") || low.contains("ue4ss") {
        return "ue4ss";
    }
    if low.contains("vimodloader") {
        return "vimod";
    }
    if low.contains("reshade") {
        return "reshade";
    }
    "unknown"
}

fn t3(zh: &str, en: &str, vi: &str) -> Value {
    json!({"zh": zh, "en": en, "vi": vi})
}

struct Items {
    list: Vec<Value>,
}

impl Items {
    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, id: &str, status: &str, title: Value, detail: Value, fixable: bool, fixed: bool, needs_restart: bool) {
        self.list.push(json!({
            "id": id,
            "status": status,
            "title": title,
            "detail": detail,
            "fixable": fixable,
            "fixed": fixed,
            "needsRestart": needs_restart,
        }));
    }
}

fn find_best_config_backup(ctx: &Ctx) -> Option<(String, Value)> {
    let mut cands: Vec<(String, Value, i64, u64)> = vec![];
    let mut push_file = |fp: &Path, src: String| {
        if let Some(j) = read_json_file(fp) {
            if j.get("gameExe").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) {
                let score = if j.get("gpuPack").is_some() { 4 } else { 0 }
                    + if j.get("games").and_then(|g| g.as_object()).map(|o| !o.is_empty()).unwrap_or(false) { 3 } else { 0 };
                let mtime = std::fs::metadata(fp).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                cands.push((src, j, score, mtime));
            }
        }
    };
    push_file(&ctx.user_data.join("silver").join("config.lastgood.json"), "config.lastgood.json".to_string());
    let bd = ctx.user_data.join("silver").join("backups");
    if bd.exists() {
        if let Ok(rd) = std::fs::read_dir(&bd) {
            let mut names: Vec<String> = rd
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with("config-") && n.ends_with(".json") {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect();
            names.sort();
            names.reverse();
            for n in names.into_iter().take(5) {
                push_file(&bd.join(&n), format!("backups/{}", n));
            }
        }
    }
    let silver_dir = ctx.user_data.join("silver");
    if silver_dir.exists() {
        if let Ok(rd) = std::fs::read_dir(&silver_dir) {
            let re = regex::Regex::new(r"(?i)^\.sp-.*\.tmp$").unwrap();
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if re.is_match(&n) {
                    push_file(&silver_dir.join(&n), format!("silver/{}", n));
                }
            }
        }
    }
    if cands.is_empty() {
        let mgr = std::env::var("LOCALAPPDATA").unwrap_or_default();
        if !mgr.is_empty() {
            if let Some(j) = read_json_file(&Path::new(&mgr).join("SilverPalaceManager").join("settings.json")) {
                if j.get("gameExe").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) {
                    return Some(("SilverPalaceManager/settings.json".to_string(), j));
                }
            }
        }
        return None;
    }
    cands.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.3.cmp(&a.3)));
    let best = cands.into_iter().next().unwrap();
    Some((best.0, best.1))
}

fn walk_mod_dir(dir: &Path, depth: u32, out: &mut (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>)) {
    if depth > 3 || !dir.exists() {
        return;
    }
    if crate::mods::is_reparse_point(dir) {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let entries: Vec<_> = rd.flatten().collect();
    let mut file_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut files: Vec<String> = vec![];
    for e in &entries {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        // never follow symlinks/junctions: a crafted mods tree must not loop the
        // scan or pull in files from outside the game directory.
        if ft.is_symlink() || crate::mods::is_reparse_point(&p) {
            continue;
        }
        if ft.is_dir() {
            walk_mod_dir(&p, depth + 1, out);
        } else if ft.is_file() {
            let n = e.file_name().to_string_lossy().to_string();
            file_set.insert(n.to_lowercase());
            files.push(n);
        }
    }
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    for f in &files {
        let fl = f.to_lowercase();
        let fp = dir.join(f);
        if fl.ends_with(".tmp") || fl.ends_with(".part") {
            if let Ok(meta) = std::fs::metadata(&fp) {
                let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                if now_ms.saturating_sub(mtime) > 300_000 {
                    out.1.push(fp);
                }
            }
        } else if fl.ends_with(".pak") {
            if file_size(&fp) == Some(0) {
                out.2.push(fp);
            }
        } else if fl.ends_with(".utoc") || fl.ends_with(".ucas") {
            let stem = fl.trim_end_matches(".utoc").trim_end_matches(".ucas");
            if !file_set.contains(&format!("{}.pak", stem)) {
                out.0.push(fp);
            }
        }
    }
}

fn shader_cache_dirs() -> Vec<PathBuf> {
    let la = std::env::var("LOCALAPPDATA").unwrap_or_default();
    if la.is_empty() {
        return vec![];
    }
    let base = Path::new(&la);
    vec![
        base.join("D3DSCache"),
        base.join("NVIDIA").join("DXCache"),
        base.join("AMD").join("DxCache"),
    ]
}

static SHADER_RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();

fn walk_shader_dir(dir: &Path, depth: u32, max_depth: u32, bytes: &mut u64, max_file: &mut u64, files: &mut u64) {
    if depth > max_depth || !dir.exists() {
        return;
    }
    if crate::mods::is_reparse_point(dir) {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let re = SHADER_RE.get_or_init(|| regex::Regex::new(r"(?i)\.(dxcache|dxcache-wal|dxcache-shm|nvph|parc|bin)$").unwrap());
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        // skip symlinks/junctions so the scan cannot loop or escape the tree
        if ft.is_symlink() || crate::mods::is_reparse_point(&p) {
            continue;
        }
        if ft.is_dir() {
            walk_shader_dir(&p, depth + 1, max_depth, bytes, max_file, files);
        } else if ft.is_file() && re.is_match(&e.file_name().to_string_lossy()) {
            if let Ok(meta) = std::fs::metadata(&p) {
                *bytes += meta.len();
                if meta.len() > *max_file {
                    *max_file = meta.len();
                }
                *files += 1;
            }
        }
    }
}

fn measure_shader_cache(game_dir: Option<&Path>) -> (u64, u64, u64) {
    let mut bytes = 0u64;
    let mut max_file = 0u64;
    let mut files = 0u64;
    if let Some(gd) = game_dir {
        let up = gd.join("SilverPalace").join("Saved").join("SilverPalace_PCD3D_SM6.upipelinecache");
        if z(&up) {
            if let Ok(meta) = std::fs::metadata(&up) {
                bytes += meta.len();
                if meta.len() > max_file {
                    max_file = meta.len();
                }
                files += 1;
            }
        }
    }
    for d in shader_cache_dirs() {
        walk_shader_dir(&d, 0, 2, &mut bytes, &mut max_file, &mut files);
    }
    (bytes, max_file, files)
}

fn read_encrypted_or_plain(fp: &Path) -> String {
    let Ok(raw) = std::fs::read_to_string(fp) else { return String::new() };
    raw.trim().to_string()
}

#[cfg(target_os = "windows")]
fn disk_free_gb(p: &Path) -> Option<f64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    let ok = unsafe {
        windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            windows::core::PCWSTR::from_raw(wide.as_ptr()),
            Some(&mut free_avail),
            Some(&mut total),
            Some(&mut total_free),
        )
    };
    if ok.is_ok() {
        Some((free_avail as f64 / (1024f64 * 1024.0 * 1024.0) * 10.0).round() / 10.0)
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn disk_free_gb(_p: &Path) -> Option<f64> {
    None
}

pub fn auto_repair_scan(ctx: &Ctx) -> Value {
    let mut items = Items { list: vec![] };
    let actions: Vec<String> = vec![];
    let running = crate::game::game_running();
    let dry_run = false;

    let cfg_path = ctx.user_data.join("silver").join("config.json");
    let cur_cfg = read_json_file(&cfg_path);
    let game_dir_str = cur_cfg
        .as_ref()
        .and_then(|c| c.get("gameExe"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let game_dir = game_dir_str
        .as_ref()
        .and_then(|exe| Path::new(exe).parent().map(|p| p.to_path_buf()));
    let w64 = ctx.bin_dir();
    let mgr_dir = Path::new(&std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SilverPalaceManager");

    let cfg_healthy = cur_cfg
        .as_ref()
        .map(|c| {
            c.get("gameExe").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) && c.get("gpuPack").is_some()
        })
        .unwrap_or(false);
    if cfg_healthy {
        items.push(
            "config_backup",
            "ok",
            t3("配置文件与自动备份", "Launcher Config & Backup", "Cấu hình & sao lưu launcher"),
            t3(
                "silver/config.json 完整，已保留滚动备份 config.lastgood.json。",
                "silver/config.json intact with rolling config.lastgood.json backup.",
                "silver/config.json đầy đủ và đã có bản dự phòng config.lastgood.json.",
            ),
            false,
            false,
            false,
        );
    } else if let Some((src, _data)) = find_best_config_backup(ctx) {
        items.push(
            "config_backup",
            "error",
            t3("配置文件丢失/被重置", "Launcher Config Recovery", "Khôi phục cấu hình launcher"),
            t3(
                &format!("检测到 silver/config.json 被重置，可从 {} 一键恢复。", src),
                &format!("silver/config.json is empty/incomplete. Recoverable from {}.", src),
                &format!("silver/config.json bị mất/trống — có thể khôi phục từ {}.", src),
            ),
            true,
            false,
            false,
        );
    } else {
        items.push(
            "config_backup",
            "warn",
            t3("配置文件丢失/被重置", "Launcher Config Recovery", "Khôi phục cấu hình launcher"),
            t3(
                "尚未选择游戏目录，也没有找到历史备份。",
                "No game path configured and no previous backup found.",
                "Chưa chọn thư mục game và chưa có bản sao lưu trước đó.",
            ),
            false,
            false,
            false,
        );
    }

    let w64_exists = w64.as_ref().map(|p| exists(p)).unwrap_or(false);
    if game_dir.is_none() || w64.is_none() || !w64_exists {
        items.push(
            "game_layout",
            "warn",
            t3("游戏目录", "Game Layout", "Thư mục game"),
            t3(
                "未检测到 Binaries\\Win64，请先在首页选择游戏路径。",
                "Binaries\\Win64 not found. Select your game folder on Play.",
                "Chưa thấy Binaries\\Win64. Hãy chọn lại thư mục game ở trang Chơi.",
            ),
            false,
            false,
            false,
        );
    } else {
        let (w, gd) = match (w64.as_ref(), game_dir.as_ref()) {
            (Some(w), Some(gd)) => (w, gd),
            _ => unreachable!("guarded by the condition above"),
        };
        let exe_ok = z(&w.join("SilverPalaceClient-Win64-Shipping.exe"));
        let cli_ok = z(&gd.join("SilverPalaceClient.exe"));
        let lch_ok = z(&gd.parent().unwrap_or(gd).join("Launcher.exe"));
        let detail = if exe_ok {
            t3(
                &format!("主程序完整 · Client: {} · Official Launcher: {}", if cli_ok { "OK" } else { "缺" }, if lch_ok { "OK" } else { "未找到" }),
                &format!("Shipping exe OK · Client: {} · Official Launcher: {}", if cli_ok { "OK" } else { "missing" }, if lch_ok { "OK" } else { "not found" }),
                &format!("Shipping exe OK · Client: {} · Launcher gốc: {}", if cli_ok { "OK" } else { "thiếu" }, if lch_ok { "OK" } else { "không thấy" }),
            )
        } else {
            t3(
                "缺少游戏主程序，请用官方启动器校验。",
                "Missing shipping exe. Verify via official launcher.",
                "Thiếu file exe chính — hãy kiểm tra bằng launcher gốc.",
            )
        };
        items.push(
            "game_layout",
            if exe_ok { "ok" } else { "error" },
            t3("游戏主程序与目录", "Game Executable & Layout", "Tệp thực thi & bố cục game"),
            detail,
            false,
            false,
            false,
        );
    }

    if w64_exists {
        let w = w64.as_ref().unwrap();
        let mut ev: Vec<String> = vec![];
        for s in ["dbghelp.dll", "winmm.dll", "version.dll"] {
            if identify_proxy(&w.join(s)) == "everlight" {
                ev.push(s.to_string());
            }
        }
        let mut zero_dlls: Vec<String> = vec![];
        for d in ["dwmapi.dll", "d3d12.dll", "xinput1_4.dll", "dbghelp.dll"] {
            let dp = w.join(d);
            if z(&dp) && file_size(&dp) == Some(0) {
                zero_dlls.push(d.to_string());
            }
        }
        let has_ue4ss = z(&w.join("dwmapi.dll"));
        let has_rs = z(&w.join("d3d12.dll"));
        let has_ml = z(&w.join("ModLoader").join("ModLoader.asi"));
        let broken_asi = z(&w.join("Everlight").join("Plugins").join("sp_sidekeys.asi"));
        if !zero_dlls.is_empty() {
            items.push(
                "proxy_dlls",
                "error",
                t3("受保护 DLL 损坏", "Protected Proxy DLLs", "Proxy DLL bảo vệ"),
                t3(
                    &format!("检测到 0 字节损坏 DLL：{}。", zero_dlls.join(", ")),
                    &format!("Corrupt 0-byte DLL(s) detected: {}.", zero_dlls.join(", ")),
                    &format!("Phát hiện DLL 0 byte bị hỏng: {}.", zero_dlls.join(", ")),
                ),
                false,
                false,
                false,
            );
        } else if ev.len() > 1 {
            items.push(
                "proxy_dlls",
                "warn",
                t3("Proxy DLL 冲突", "Proxy DLLs", "Proxy DLL bảo vệ"),
                t3(
                    &format!("检测到多个 Everlight 代理 DLL：{}。", ev.join(", ")),
                    &format!("Multiple Everlight proxies detected: {}.", ev.join(", ")),
                    &format!("Phát hiện trùng Proxy DLL Everlight: {}.", ev.join(", ")),
                ),
                false,
                false,
                false,
            );
        } else if broken_asi {
            items.push(
                "proxy_dlls",
                "warn",
                t3("损坏插件检测", "Proxy DLLs & ASI", "Proxy DLL & ASI"),
                t3(
                    "检测到已知崩溃插件 sp_sidekeys.asi。",
                    "Known broken plugin sp_sidekeys.asi detected.",
                    "Phát hiện plugin gây lỗi sp_sidekeys.asi.",
                ),
                true,
                false,
                false,
            );
        } else {
            let ev0 = ev.first().cloned().unwrap_or_default();
            items.push(
                "proxy_dlls",
                "ok",
                t3("受保护 Proxy DLL", "Protected Proxy DLLs", "Proxy DLL bảo vệ"),
                t3(
                    &format!(
                        "Everlight: {} · ModLoader: {} · UE4SS: {} · ReShade: {}",
                        if ev0.is_empty() { "无" } else { &ev0 },
                        if has_ml { "OK" } else { "无" },
                        if has_ue4ss { "OK" } else { "无" },
                        if has_rs { "OK" } else { "无" }
                    ),
                    &format!(
                        "Everlight: {} · ModLoader: {} · UE4SS: {} · ReShade: {}",
                        if ev0.is_empty() { "none" } else { &ev0 },
                        if has_ml { "OK" } else { "none" },
                        if has_ue4ss { "OK" } else { "none" },
                        if has_rs { "OK" } else { "none" }
                    ),
                    &format!(
                        "Everlight: {} · ModLoader: {} · UE4SS: {} · ReShade: {}",
                        if ev0.is_empty() { "trống" } else { &ev0 },
                        if has_ml { "OK" } else { "trống" },
                        if has_ue4ss { "OK" } else { "trống" },
                        if has_rs { "OK" } else { "trống" }
                    ),
                ),
                false,
                false,
                false,
            );
        }

        let rt_files = ["dlss5-nr.addon64", "renodx-mfgunlock.addon64", "nvngx_dlssnr.dll"];
        let mut present: Vec<&str> = vec![];
        let mut broken: Vec<&str> = vec![];
        for f in rt_files {
            let fp = w.join(f);
            if z(&fp) {
                match file_size(&fp) {
                    Some(0) | None => broken.push(f),
                    Some(_) => present.push(f),
                }
            }
        }
        let ada_path = w.join("MFGAdaUnlock.ini");
        let has_mfg = present.contains(&"renodx-mfgunlock.addon64");
        let persist = read_json_file(&mgr_dir.join("gfx_persist.json"));
        let miss_ada = has_mfg && !z(&ada_path) && persist.as_ref().and_then(|p| p.get("mfg_ada_ini")).is_some();
        if !broken.is_empty() {
            items.push(
                "dlss_mfg_runtime",
                "error",
                t3("DLSS5 / MFG 运行时", "DLSS5 & MFG Runtime", "DLSS5 & MFG Runtime"),
                t3(
                    &format!("检测到 0 字节损坏文件：{}。", broken.join(", ")),
                    &format!("Corrupt 0-byte runtime file(s): {}.", broken.join(", ")),
                    &format!("Tệp runtime 0 byte bị hỏng: {}.", broken.join(", ")),
                ),
                false,
                false,
                false,
            );
        } else if miss_ada {
            items.push(
                "dlss_mfg_runtime",
                "warn",
                t3("DLSS5 / MFG 运行时", "DLSS5 & MFG Runtime", "DLSS5 & MFG Runtime"),
                t3(
                    "缺少 MFGAdaUnlock.ini，可从持久化备份一键恢复。",
                    "MFGAdaUnlock.ini missing — recoverable from gfx_persist.json.",
                    "Thiếu MFGAdaUnlock.ini — có thể khôi phục từ gfx_persist.json.",
                ),
                true,
                false,
                false,
            );
        } else {
            items.push(
                "dlss_mfg_runtime",
                "ok",
                t3("DLSS5 / MFG 运行时", "DLSS5 & MFG Runtime", "DLSS5 & MFG Runtime"),
                if !present.is_empty() {
                    t3(
                        &format!("完整 ({}/3 组件已就绪)", present.len()),
                        &format!("Healthy ({}/3 runtime files OK).", present.len()),
                        &format!("Đầy đủ ({}/3 tệp runtime OK).", present.len()),
                    )
                } else {
                    t3(
                        "未安装可选 DLSS5/MFG 组件（正常）。",
                        "Optional DLSS5/MFG runtime not installed.",
                        "Chưa cài DLSS5/MFG (bình thường).",
                    )
                },
                false,
                false,
                false,
            );
        }

        let ini_path = w.join("ReShade.ini");
        if z(&ini_path) {
            let raw = std::fs::read_to_string(&ini_path).unwrap_or_default();
            let mut issues: Vec<&str> = vec![];
            if raw.trim().is_empty() {
                issues.push("empty");
            } else {
                if ha(&raw, "FGStats", "Show").as_deref() == Some("1") {
                    issues.push("fgstats");
                }
                if ha(&raw, "GENERAL", "EffectSearchPaths").is_none() {
                    issues.push("fxpath");
                }
                if ha(&raw, "GENERAL", "TextureSearchPaths").is_none() {
                    issues.push("txpath");
                }
                if ha(&raw, "GENERAL", "SkipLoadingDisabledEffects").as_deref() != Some("1") {
                    issues.push("skipfx");
                }
                if ha(&raw, "INPUT", "KeyFPS").as_deref() == Some("45,0,0,0")
                    || ha(&raw, "RenoDX.DLSS5", "NRToggleKey").as_deref() == Some("45,0,0,0")
                {
                    issues.push("insert");
                }
            }
            if !issues.is_empty() {
                items.push(
                    "reshade_ini",
                    "warn",
                    t3("ReShade.ini 配置", "ReShade.ini Health", "Cấu hình ReShade.ini"),
                    t3(
                        &format!("发现需修复项：{}。", issues.join(", ")),
                        &format!("Needs repair: {}.", issues.join(", ")),
                        &format!("Cần sửa: {}.", issues.join(", ")),
                    ),
                    true,
                    false,
                    false,
                );
            } else {
                items.push(
                    "reshade_ini",
                    "ok",
                    t3("ReShade.ini 配置", "ReShade.ini Health", "Cấu hình ReShade.ini"),
                    t3(
                        "路径、OSD、SkipLoadingDisabledEffects 与热键均健康。",
                        "Paths, OSD, SkipLoadingDisabledEffects & hotkeys are healthy.",
                        "Đường dẫn, OSD, tối ưu nạp shader & phím tắt đều sạch.",
                    ),
                    false,
                    false,
                    false,
                );
            }
        } else {
            items.push(
                "reshade_ini",
                "ok",
                t3("ReShade.ini 配置", "ReShade.ini Health", "Cấu hình ReShade.ini"),
                t3("尚未安装 ReShade（跳过）。", "ReShade not installed (skipped).", "Chưa cài ReShade (bỏ qua)."),
                false,
                false,
                false,
            );
        }
    }

    if let Some(gd) = &game_dir {
        let cfg_dir = gd.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        let mut bad_inis: Vec<&str> = vec![];
        for nm in ["Engine.ini", "GameUserSettings.ini"] {
            let fp = cfg_dir.join(nm);
            if !z(&fp) {
                continue;
            }
            if let Ok(buf) = std::fs::read(&fp) {
                if buf.contains(&0) {
                    bad_inis.push(nm);
                }
            }
        }
        if !bad_inis.is_empty() {
            items.push(
                "engine_ini",
                "warn",
                t3("UE5 INI 配置卫生", "UE5 INI Health", "Vệ sinh INI UE5"),
                t3(
                    &format!("检测到损坏空字节：{}。", bad_inis.join(", ")),
                    &format!("Corrupt null bytes in {}.", bad_inis.join(", ")),
                    &format!("Phát hiện byte rỗng hỏng trong {}.", bad_inis.join(", ")),
                ),
                true,
                false,
                false,
            );
        } else {
            items.push(
                "engine_ini",
                "ok",
                t3("UE5 INI 配置卫生", "UE5 INI Health", "Vệ sinh INI UE5"),
                t3(
                    "Engine.ini / GameUserSettings.ini 编码健康。",
                    "Engine.ini & GameUserSettings.ini encoding looks clean.",
                    "Cấu trúc Engine.ini & GameUserSettings.ini bình thường.",
                ),
                false,
                false,
                false,
            );
        }

        let scan_dirs = [
            gd.join("SilverPalace").join("Content").join("Paks").join("~mods"),
            gd.join("SilverPalace").join("Content").join("Paks").join("AuroraMods"),
            gd.join("SilverPalace").join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient"),
        ];
        let mut agg: (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) = (vec![], vec![], vec![]);
        for d in &scan_dirs {
            walk_mod_dir(d, 0, &mut agg);
        }
        if !agg.1.is_empty() {
            items.push(
                "mod_tmp",
                "warn",
                t3("Mod 残留临时文件", "Stale Mod Temp Files", "Tệp tạm sót trong thư mục Mod"),
                t3(
                    &format!("发现 {} 个 .tmp/.part 残留文件。", agg.1.len()),
                    &format!("Found {} leftover .tmp/.part file(s).", agg.1.len()),
                    &format!("Thấy {} tệp .tmp/.part sót.", agg.1.len()),
                ),
                true,
                false,
                false,
            );
        } else {
            items.push(
                "mod_tmp",
                "ok",
                t3("Mod 残留临时文件", "Stale Mod Temp Files", "Tệp tạm sót trong thư mục Mod"),
                t3(
                    "已扫描 ~mods / AuroraMods / SpLocalContent，无残留临时文件。",
                    "Scanned ~mods, AuroraMods & SpLocalContent — no temp leftovers.",
                    "Đã quét ~mods / AuroraMods / SpLocalContent — sạch tệp tạm.",
                ),
                false,
                false,
                false,
            );
        }
        let trio_bad = agg.0.len() + agg.2.len();
        items.push(
            "mod_trio",
            if trio_bad > 0 { "warn" } else { "ok" },
            t3("Mod 文件完整性", "Mod Trio & PAK Integrity", "Toàn vẹn bộ 3 .pak/.ucas/.utoc"),
            if trio_bad > 0 {
                t3(
                    &format!("发现 {} 个孤立 .ucas/.utoc，{} 个 0 字节 .pak。", agg.0.len(), agg.2.len()),
                    &format!("{} orphan .ucas/.utoc, {} zero-byte .pak file(s).", agg.0.len(), agg.2.len()),
                    &format!("{} tệp .ucas/.utoc thiếu .pak, {} tệp .pak 0 byte.", agg.0.len(), agg.2.len()),
                )
            } else {
                t3(
                    "所有 Mod .pak/.ucas/.utoc 成对完整且非空。",
                    "All .pak/.ucas/.utoc mod trios are paired and non-empty.",
                    "Mọi bộ mod .pak/.ucas/.utoc đều khớp và hợp lệ.",
                )
            },
            false,
            false,
            false,
        );
    }

    let json_paths = [
        ctx.user_data.join("config.json"),
        cfg_path.clone(),
        ctx.user_data.join("silver-workshop-cache.json"),
        ctx.user_data.join("silver-workshop-extra-cache.json"),
        ctx.user_data.join("silver-workshop-installed.json"),
        ctx.user_data.join("silver-extra-mods.json"),
        ctx.user_data.join("silver-mod-meta.json"),
        ctx.user_data.join("silver-mod-queue.json"),
        ctx.user_data.join("silvernia-update.json"),
        mgr_dir.join("gfx_persist.json"),
        mgr_dir.join("start_btn_cache.json"),
        mgr_dir.join("settings.json"),
    ];
    let mut bad_jsons = 0usize;
    for jp in &json_paths {
        if !z(jp) {
            continue;
        }
        if let Ok(txt) = std::fs::read_to_string(jp) {
            if serde_json::from_str::<Value>(&txt).is_err() {
                bad_jsons += 1;
            }
        }
    }
    let mut stale_tmps = 0usize;
    let silver_dir = ctx.user_data.join("silver");
    if silver_dir.exists() {
        if let Ok(rd) = std::fs::read_dir(&silver_dir) {
            let re = regex::Regex::new(r"(?i)^\.sp-.*\.tmp$").unwrap();
            let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !re.is_match(&n) {
                    continue;
                }
                if let Ok(meta) = std::fs::metadata(e.path()) {
                    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                    if now_ms.saturating_sub(mtime) > 600_000 {
                        stale_tmps += 1;
                    }
                }
            }
        }
    }
    if bad_jsons > 0 || stale_tmps > 0 {
        items.push(
            "json_caches",
            if bad_jsons > 0 { "error" } else { "warn" },
            t3("JSON 配置与临时文件", "Config JSON & Temp Hygiene", "JSON cấu hình & tệp .sp-*.tmp"),
            t3(
                &format!("发现 {} 个损坏 JSON、{} 个残留 .sp-*.tmp。", bad_jsons, stale_tmps),
                &format!("{} corrupt JSON(s), {} stale .sp-*.tmp file(s).", bad_jsons, stale_tmps),
                &format!("Phát hiện {} JSON hỏng, {} tệp .sp-*.tmp sót.", bad_jsons, stale_tmps),
            ),
            true,
            false,
            false,
        );
    } else {
        items.push(
            "json_caches",
            "ok",
            t3("JSON 配置与临时文件", "Config JSON & Temp Hygiene", "JSON cấu hình & tệp .sp-*.tmp"),
            t3(
                "12 项配置/缓存 JSON 均有效，无残留临时文件。",
                "All 12 configs/caches parse cleanly with no leftover temps.",
                "12 tệp JSON cấu hình & cache hợp lệ, không còn tệp tạm.",
            ),
            false,
            false,
            false,
        );
    }

    let key_files = [
        ctx.user_data.join("nexus-api-key.txt"),
        ctx.user_data.join("gemini-api-key.txt"),
    ];
    let mut plain_keys = 0usize;
    for kf in &key_files {
        if !z(kf) {
            continue;
        }
        let raw = read_encrypted_or_plain(kf);
        if !raw.is_empty() && !raw.starts_with("enc:") {
            plain_keys += 1;
        }
    }
    if plain_keys > 0 {
        items.push(
            "key_encryption",
            "warn",
            t3("API Key 安全加密", "API Key Encryption", "Mã hóa API Key (DPAPI)"),
            t3(
                &format!("{} 个密钥为明文存储，建议立即加密。", plain_keys),
                &format!("{} key(s) stored in plaintext — click Fix to encrypt.", plain_keys),
                &format!("{} API key chưa mã hóa — bấm Sửa để bảo vệ.", plain_keys),
            ),
            true,
            false,
            false,
        );
    } else {
        items.push(
            "key_encryption",
            "ok",
            t3("API Key 安全加密", "API Key Encryption", "Mã hóa API Key (DPAPI)"),
            t3(
                "所有已保存密钥均受 DPAPI 保护。",
                "All saved keys are DPAPI-encrypted (or unset).",
                "Tất cả API key đều được bảo vệ bằng DPAPI.",
            ),
            false,
            false,
            false,
        );
    }

    {
        let has_proto = std::process::Command::new("reg.exe")
            .args(["query", "HKCU\\Software\\Classes\\silvernia\\shell\\open\\command"])
            .output()
            .map(|o| {
                let txt = String::from_utf8_lossy(&o.stdout).to_lowercase();
                txt.contains("silvernia")
            })
            .unwrap_or(false);
        items.push(
            "protocol",
            if has_proto { "ok" } else { "warn" },
            t3("silvernia:// 协议", "silvernia:// Protocol", "Giao thức silvernia://"),
            if has_proto {
                t3("一键安装协议已注册。", "1-click silvernia:// handler is registered.", "Đã đăng ký tải 1 chạm silvernia://.")
            } else {
                t3(
                    "未注册 silvernia:// 一键安装协议。",
                    "silvernia:// 1-click handler is not registered.",
                    "Chưa đăng ký giao thức tải 1 chạm silvernia://.",
                )
            },
            !has_proto,
            false,
            false,
        );
    }

    {
        let mut checked: Vec<(String, f64)> = vec![];
        if let Some(gb) = disk_free_gb(&ctx.user_data) {
            checked.push(("AppData".to_string(), gb));
        }
        if let Some(gd) = &game_dir {
            if let Some(gb) = disk_free_gb(gd) {
                checked.push(("Game".to_string(), gb));
            }
        }
        if !checked.is_empty() {
            let low = checked.iter().any(|(_, gb)| *gb < 2.0);
            let zh = checked.iter().map(|(l, g)| format!("{}: {} GB", l, g)).collect::<Vec<_>>().join(" · ");
            let en = checked.iter().map(|(l, g)| format!("{}: {} GB free", l, g)).collect::<Vec<_>>().join(" · ");
            let vi = checked.iter().map(|(l, g)| format!("{}: còn {} GB", l, g)).collect::<Vec<_>>().join(" · ");
            items.push(
                "disk_space",
                if low { "warn" } else { "ok" },
                t3("磁盘可用空间", "Disk Space", "Dung lượng ổ đĩa trống"),
                json!({"zh": zh, "en": en, "vi": vi}),
                false,
                false,
                false,
            );
        }
    }

    {
        let (bytes, max_file, files) = measure_shader_cache(game_dir.as_deref());
        let total_mb = (bytes as f64 / (1024.0 * 1024.0)).round() as u64;
        let max_mb = (max_file as f64 / (1024.0 * 1024.0)).round() as u64;
        let bloated = max_file > 1_610_612_736 || bytes > 3_221_225_472;
        let size_txt = if total_mb >= 1024 {
            format!("{:.2} GB", total_mb as f64 / 1024.0)
        } else {
            format!("{} MB", total_mb)
        };
        let max_txt = if max_mb >= 1024 {
            format!("{:.2} GB", max_mb as f64 / 1024.0)
        } else {
            format!("{} MB", max_mb)
        };
        items.push(
            "dx12_shader_cache",
            if bloated { "warn" } else { "ok" },
            t3("DX12 着色器缓存", "DX12 Shader Cache", "Cache shader DX12"),
            if bloated {
                t3(
                    &format!("缓存偏大（{}，单文件最大 {}）。如遇 60% 加载 Fatal Error 可一键重置。", size_txt, max_txt),
                    &format!("Cache is large ({}, largest file {}). Reset if hitting 60% loading Fatal Error.", size_txt, max_txt),
                    &format!("Cache hơi lớn ({}, tệp lớn nhất {}). Xóa nếu bị Fatal Error ở 60% loading.", size_txt, max_txt),
                )
            } else {
                t3(
                    &format!("当前大小：{}（{} 个文件）。如遇 DX12 崩溃可点顶部按钮重置。", size_txt, files),
                    &format!("Current size: {} ({} file(s)). Use header button to reset if DX12 crashes.", size_txt, files),
                    &format!("Dung lượng hiện tại: {} ({} tệp). Dùng nút trên góc nếu bị crash DX12.", size_txt, files),
                )
            },
            bloated,
            false,
            false,
        );
    }

    let count = |st: &str| items.list.iter().filter(|x| x.get("status").and_then(|v| v.as_str()) == Some(st)).count();
    let fixable = items
        .list
        .iter()
        .filter(|x| x.get("fixable").and_then(|v| v.as_bool()).unwrap_or(false) && !x.get("fixed").and_then(|v| v.as_bool()).unwrap_or(false))
        .count();
    let mut out = Map::new();
    out.insert("scannedAt".into(), json!(auto_repair_scan_iso()));
    out.insert("running".into(), json!(running));
    out.insert("dryRun".into(), json!(dry_run));
    out.insert(
        "summary".into(),
        json!({
            "ok": count("ok"),
            "warn": count("warn"),
            "error": count("error"),
            "fixed": count("fixed"),
            "fixable": fixable,
        }),
    );
    out.insert("actions".into(), json!(actions));
    out.insert("items".into(), json!(items.list));
    Value::Object(out)
}

mod history;

pub fn auto_repair_log(ctx: &Ctx) -> Value {
    let path = ctx.user_data.join("silver").join("logs").join("auto-repair.log");
    let entries = std::fs::File::open(path)
        .and_then(|mut file| history::latest(&mut file))
        .unwrap_or_default();
    Value::Array(entries)
}

// ---------- write-side: auto-repair run / export (Electron `_arScanAndFix(true)`) ----------

fn ts_slug() -> String {
    auto_repair_scan_iso().replace([':', '.'], "-")[..19].to_string()
}

/// Copy a file to a backup destination only when neither side crosses a
/// symlink/reparse boundary anywhere in the ancestor chain.
fn safe_copy_backup(src: &Path, dst: &Path) -> bool {
    let src_bad = crate::mods::is_reparse_point(src)
        || std::fs::symlink_metadata(src).map(|m| m.file_type().is_symlink()).unwrap_or(false);
    if src_bad || crate::mods::has_reparse_ancestor_or_target(dst) {
        return false;
    }
    std::fs::copy(src, dst).is_ok()
}

fn append_repair_log(user_data: &Path, entry: &Value) {
    let lp = user_data.join("silver").join("logs").join("auto-repair.log");
    // never write the log through a symlink/junction anywhere in the chain —
    // a junctioned user_data or silver dir would redirect the append outside
    // the intended tree.
    if crate::mods::has_reparse_ancestor_or_target(&lp) {
        return;
    }
    if let Some(parent) = lp.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut obj = match entry {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };
    obj.insert("at".into(), json!(auto_repair_scan_iso()));
    let line = serde_json::to_string(&Value::Object(obj)).unwrap_or_default() + "\n";
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&lp) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// `_arSaveRollingBackup` — write config.lastgood.json plus a rolling
/// `backups/config-<ts>.json` copy, pruning to the 5 newest.
pub fn save_rolling_config_backup(user_data: &Path, cfg: &Value) -> bool {
    let game_exe = cfg.get("gameExe").and_then(|v| v.as_str()).unwrap_or("");
    if game_exe.trim().is_empty() {
        return false;
    }
    let pretty = serde_json::to_string_pretty(cfg).unwrap_or_default();
    let lg = user_data.join("silver").join("config.lastgood.json");
    // routed through the shared atomic writer (junction/reparse-aware) and the
    // user_data chain is verified up-front so a junctioned profile dir fails closed.
    if crate::mods::has_reparse_ancestor_or_target(user_data)
        || crate::writes::engine::atomic_write(&lg, pretty.as_bytes()).is_err()
    {
        return false;
    }
    let bd = user_data.join("silver").join("backups");
    let _ = std::fs::create_dir_all(&bd);
    let bp = bd.join(format!("config-{}.json", ts_slug()));
    if !crate::mods::has_reparse_ancestor_or_target(&bd) {
        if std::fs::symlink_metadata(&bp).is_err() {
            let _ = crate::writes::engine::atomic_write(&bp, pretty.as_bytes());
        }
    }
    if let Ok(rd) = std::fs::read_dir(&bd) {
        let mut names: Vec<String> = rd
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("config-") && n.ends_with(".json"))
            .collect();
        names.sort();
        while names.len() > 5 {
            let old = names.remove(0);
            let _ = std::fs::remove_file(bd.join(&old));
        }
    }
    true
}

/// `_arResetShaderCaches` — delete pipeline/shader cache files, counting
/// locked files as skipped. Returns (deleted, skipped, freed_mb).
fn reset_shader_caches(game_dir: Option<&Path>) -> (u64, u64, f64) {
    let mut deleted = 0u64;
    let mut skipped = 0u64;
    let mut freed = 0u64;
    let rm_file = |fp: &Path, deleted: &mut u64, skipped: &mut u64, freed: &mut u64| {
        let Ok(meta) = std::fs::metadata(fp) else { return };
        match std::fs::remove_file(fp) {
            Ok(()) => {
                *deleted += 1;
                *freed += meta.len();
            }
            Err(_) => *skipped += 1,
        }
    };
    if let Some(gd) = game_dir {
        let up = gd.join("SilverPalace").join("Saved").join("SilverPalace_PCD3D_SM6.upipelinecache");
        if z(&up) {
            rm_file(&up, &mut deleted, &mut skipped, &mut freed);
        }
    }
    let re = regex::Regex::new(r"(?i)\.(dxcache|dxcache-wal|dxcache-shm|nvph|parc|bin)$").unwrap();
    for d in shader_cache_dirs() {
        let mut stack = vec![(d, 0u32)];
        while let Some((dir, depth)) = stack.pop() {
            if depth > 2 || !dir.exists() {
                continue;
            }
            if let Ok(rd) = std::fs::read_dir(&dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        stack.push((p, depth + 1));
                    } else if p.is_file() && re.is_match(&e.file_name().to_string_lossy()) {
                        rm_file(&p, &mut deleted, &mut skipped, &mut freed);
                    }
                }
            }
        }
    }
    let freed_mb = ((freed as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;
    (deleted, skipped, freed_mb)
}

fn write_json_pretty2(path: &Path, v: &Value) -> bool {
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(path, serde_json::to_string_pretty(v).unwrap_or_default()).is_ok()
}

fn valid_lang(l: Option<&str>) -> bool {
    matches!(l, Some("en") | Some("vi") | Some("zh"))
}

/// `_arScanAndFix(true, opts)` — apply auto-repair mutations 1:1. `running`
/// is injected by `auto_repair_run` so tests can control it directly.
pub fn auto_repair_run_with_running(ctx: &Ctx, opts: &Value, host: &dyn crate::host::Host, running: bool) -> Value {
    let only_vec: Option<Vec<String>> = opts
        .get("only")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .filter(|v: &Vec<String>| !v.is_empty());
    let only_set: Option<std::collections::HashSet<String>> = only_vec.as_ref().map(|v| v.iter().cloned().collect());
    let dry_run = opts.get("dryRun").and_then(|v| v.as_bool()).unwrap_or(false);
    let force_shader_reset = opts.get("forceShaderReset").and_then(|v| v.as_bool()).unwrap_or(false);
    let can_fix = |id: &str| -> bool { !dry_run && only_set.as_ref().map(|s| s.contains(id)).unwrap_or(true) };

    let mut items = Items { list: vec![] };
    let mut actions: Vec<String> = vec![];
    let mut shader_reset: Option<Value> = None;
    let ts = ts_slug();

    let cfg_path = ctx.user_data.join("silver").join("config.json");
    let cur_cfg = read_json_file(&cfg_path);
    let game_dir_str = cur_cfg
        .as_ref()
        .and_then(|c| c.get("gameExe"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let game_dir = game_dir_str
        .as_ref()
        .and_then(|exe| Path::new(exe).parent().map(|p| p.to_path_buf()));
    let w64 = ctx.bin_dir();
    let mgr_dir = Path::new(&std::env::var("LOCALAPPDATA").unwrap_or_default()).join("SilverPalaceManager");

    // 1. config_backup
    let cfg_healthy = cur_cfg
        .as_ref()
        .map(|c| {
            c.get("gameExe").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false) && c.get("gpuPack").is_some()
        })
        .unwrap_or(false);
    if cfg_healthy {
        if !dry_run {
            if let Some(c) = cur_cfg.as_ref() {
                let _ = save_rolling_config_backup(&ctx.user_data, c);
            }
        }
        items.push(
            "config_backup",
            "ok",
            t3("配置文件与自动备份", "Launcher Config & Backup", "Cấu hình & sao lưu launcher"),
            t3(
                "silver/config.json 完整，已保留滚动备份 config.lastgood.json。",
                "silver/config.json intact with rolling config.lastgood.json backup.",
                "silver/config.json đầy đủ và đã có bản dự phòng config.lastgood.json.",
            ),
            false,
            false,
            false,
        );
    } else if let Some((src, data)) = find_best_config_backup(ctx) {
        let mut fixed = false;
        if can_fix("config_backup") {
            if cfg_path.is_file() {
                let _ = safe_copy_backup(&cfg_path, &cfg_path.with_file_name(format!("config.json.pre-repair-{}", ts)));
            }
            let cur_lang = cur_cfg.as_ref().and_then(|c| c.get("lang")).and_then(|v| v.as_str());
            let bak_lang = data.get("lang").and_then(|v| v.as_str());
            let keep_lang = if valid_lang(cur_lang) {
                cur_lang.unwrap()
            } else if valid_lang(bak_lang) {
                bak_lang.unwrap()
            } else {
                "en"
            };
            let mut merged = serde_json::Map::new();
            merged.insert("schemaVersion".into(), json!(1));
            if let Value::Object(m) = &data {
                for (k, v) in m {
                    merged.insert(k.clone(), v.clone());
                }
            }
            merged.insert("lang".into(), json!(keep_lang));
            let merged = Value::Object(merged);
            if write_json_pretty2(&cfg_path, &merged) {
                let _ = save_rolling_config_backup(&ctx.user_data, &merged);
                actions.push(format!("Restored silver/config.json from {}", src));
                fixed = true;
            }
        }
        items.push(
            "config_backup",
            if fixed { "fixed" } else { "error" },
            t3("配置文件丢失/被重置", "Launcher Config Recovery", "Khôi phục cấu hình launcher"),
            if fixed {
                t3(
                    &format!("已从 {} 恢复 gameExe / games / gpuPack（保留当前语言），请重启生效。", src),
                    &format!("Restored gameExe / games / gpuPack from {} (language preserved). Restart to refresh UI.", src),
                    &format!("Đã khôi phục gameExe / games / gpuPack từ {} (giữ ngôn ngữ hiện tại). Khởi động lại để áp dụng.", src),
                )
            } else {
                t3(
                    &format!("检测到 silver/config.json 被重置，可从 {} 一键恢复。", src),
                    &format!("silver/config.json is empty/incomplete. Recoverable from {}.", src),
                    &format!("silver/config.json bị mất/trống — có thể khôi phục từ {}.", src),
                )
            },
            true,
            fixed,
            fixed,
        );
    } else {
        items.push(
            "config_backup",
            "warn",
            t3("配置文件丢失/被重置", "Launcher Config Recovery", "Khôi phục cấu hình launcher"),
            t3(
                "尚未选择游戏目录，也没有找到历史备份。",
                "No game path configured and no previous backup found.",
                "Chưa chọn thư mục game và chưa có bản sao lưu trước đó.",
            ),
            false,
            false,
            false,
        );
    }

    // 2. game_layout — read-only, identical to scan
    let w64_exists = w64.as_deref().map(exists).unwrap_or(false);
    if game_dir.is_none() || w64.is_none() || !w64_exists {
        items.push(
            "game_layout",
            "warn",
            t3("游戏目录", "Game Layout", "Thư mục game"),
            t3(
                "未检测到 Binaries\\Win64，请先在首页选择游戏路径。",
                "Binaries\\Win64 not found. Select your game folder on Play.",
                "Chưa thấy Binaries\\Win64. Hãy chọn lại thư mục game ở trang Chơi.",
            ),
            false,
            false,
            false,
        );
    } else {
        let (w, gd) = match (w64.as_ref(), game_dir.as_ref()) {
            (Some(w), Some(gd)) => (w, gd),
            _ => unreachable!("guarded by the condition above"),
        };
        let exe_ok = z(&w.join("SilverPalaceClient-Win64-Shipping.exe"));
        let cli_ok = z(&gd.join("SilverPalaceClient.exe"));
        let lch_ok = z(&gd.parent().unwrap_or(gd).join("Launcher.exe"));
        let detail = if exe_ok {
            t3(
                &format!("主程序完整 · Client: {} · Official Launcher: {}", if cli_ok { "OK" } else { "缺" }, if lch_ok { "OK" } else { "未找到" }),
                &format!("Shipping exe OK · Client: {} · Official Launcher: {}", if cli_ok { "OK" } else { "missing" }, if lch_ok { "OK" } else { "not found" }),
                &format!("Shipping exe OK · Client: {} · Launcher gốc: {}", if cli_ok { "OK" } else { "thiếu" }, if lch_ok { "OK" } else { "không thấy" }),
            )
        } else {
            t3(
                "缺少游戏主程序，请用官方启动器校验。",
                "Missing shipping exe. Verify via official launcher.",
                "Thiếu file exe chính — hãy kiểm tra bằng launcher gốc.",
            )
        };
        items.push(
            "game_layout",
            if exe_ok { "ok" } else { "error" },
            t3("游戏主程序与目录", "Game Executable & Layout", "Tệp thực thi & bố cục game"),
            detail,
            false,
            false,
            false,
        );
    }

    if w64_exists {
        let w = w64.as_ref().unwrap().clone();

        // 3. proxy_dlls
        let mut ev: Vec<String> = vec![];
        for s in ["dbghelp.dll", "winmm.dll", "version.dll"] {
            if identify_proxy(&w.join(s)) == "everlight" {
                ev.push(s.to_string());
            }
        }
        let mut zero_dlls: Vec<String> = vec![];
        for d in ["dwmapi.dll", "d3d12.dll", "xinput1_4.dll", "dbghelp.dll"] {
            let dp = w.join(d);
            if z(&dp) && file_size(&dp) == Some(0) {
                zero_dlls.push(d.to_string());
            }
        }
        let has_ue4ss = z(&w.join("dwmapi.dll"));
        let has_rs = z(&w.join("d3d12.dll"));
        let has_ml = z(&w.join("ModLoader").join("ModLoader.asi"));
        let broken_asi = z(&w.join("Everlight").join("Plugins").join("sp_sidekeys.asi"));
        if !zero_dlls.is_empty() {
            items.push(
                "proxy_dlls",
                "error",
                t3("受保护 DLL 损坏", "Protected Proxy DLLs", "Proxy DLL bảo vệ"),
                t3(
                    &format!("检测到 0 字节损坏 DLL：{}。", zero_dlls.join(", ")),
                    &format!("Corrupt 0-byte DLL(s) detected: {}.", zero_dlls.join(", ")),
                    &format!("Phát hiện DLL 0 byte bị hỏng: {}.", zero_dlls.join(", ")),
                ),
                false,
                false,
                false,
            );
        } else if ev.len() > 1 {
            items.push(
                "proxy_dlls",
                "warn",
                t3("Proxy DLL 冲突", "Proxy DLLs", "Proxy DLL bảo vệ"),
                t3(
                    &format!("检测到多个 Everlight 代理 DLL：{}。", ev.join(", ")),
                    &format!("Multiple Everlight proxies detected: {}.", ev.join(", ")),
                    &format!("Phát hiện trùng Proxy DLL Everlight: {}.", ev.join(", ")),
                ),
                false,
                false,
                false,
            );
        } else if broken_asi {
            let mut fixed = false;
            if can_fix("proxy_dlls") && !running {
                let bp = w.join("Everlight").join("Plugins").join("sp_sidekeys.asi");
                let disabled = w.join("Everlight").join("Plugins").join(format!("sp_sidekeys.asi.disabled-{}", ts));
                if !crate::mods::has_reparse_ancestor_or_target(&bp)
                    && !crate::mods::has_reparse_ancestor_or_target(&disabled)
                    && std::fs::rename(&bp, &disabled).is_ok()
                    && !bp.exists()
                {
                    fixed = true;
                    actions.push("Disabled broken sp_sidekeys.asi".to_string());
                }
            }
            items.push(
                "proxy_dlls",
                if fixed { "fixed" } else { "warn" },
                t3("损坏插件检测", "Proxy DLLs & ASI", "Proxy DLL & ASI"),
                if fixed {
                    t3(
                        "已安全禁用已知损坏的 sp_sidekeys.asi。",
                        "Safely disabled known broken sp_sidekeys.asi.",
                        "Đã vô hiệu hóa an toàn sp_sidekeys.asi bị lỗi.",
                    )
                } else {
                    t3(
                        "检测到已知崩溃插件 sp_sidekeys.asi。",
                        "Known broken plugin sp_sidekeys.asi detected.",
                        "Phát hiện plugin gây lỗi sp_sidekeys.asi.",
                    )
                },
                true,
                fixed,
                false,
            );
        } else {
            let ev0 = ev.first().cloned().unwrap_or_default();
            items.push(
                "proxy_dlls",
                "ok",
                t3("受保护 Proxy DLL", "Protected Proxy DLLs", "Proxy DLL bảo vệ"),
                t3(
                    &format!(
                        "Everlight: {} · ModLoader: {} · UE4SS: {} · ReShade: {}",
                        if ev0.is_empty() { "无" } else { &ev0 },
                        if has_ml { "OK" } else { "无" },
                        if has_ue4ss { "OK" } else { "无" },
                        if has_rs { "OK" } else { "无" }
                    ),
                    &format!(
                        "Everlight: {} · ModLoader: {} · UE4SS: {} · ReShade: {}",
                        if ev0.is_empty() { "none" } else { &ev0 },
                        if has_ml { "OK" } else { "none" },
                        if has_ue4ss { "OK" } else { "none" },
                        if has_rs { "OK" } else { "none" }
                    ),
                    &format!(
                        "Everlight: {} · ModLoader: {} · UE4SS: {} · ReShade: {}",
                        if ev0.is_empty() { "trống" } else { &ev0 },
                        if has_ml { "OK" } else { "trống" },
                        if has_ue4ss { "OK" } else { "trống" },
                        if has_rs { "OK" } else { "trống" }
                    ),
                ),
                false,
                false,
                false,
            );
        }

        // 4. dlss_mfg_runtime
        let rt_files = ["dlss5-nr.addon64", "renodx-mfgunlock.addon64", "nvngx_dlssnr.dll"];
        let mut present: Vec<&str> = vec![];
        let mut broken: Vec<&str> = vec![];
        for f in rt_files {
            let fp = w.join(f);
            if z(&fp) {
                match file_size(&fp) {
                    Some(0) | None => broken.push(f),
                    Some(_) => present.push(f),
                }
            }
        }
        let ada_path = w.join("MFGAdaUnlock.ini");
        let has_mfg = present.contains(&"renodx-mfgunlock.addon64");
        let persist = read_json_file(&mgr_dir.join("gfx_persist.json"));
        let persist_ada = persist
            .as_ref()
            .and_then(|p| p.get("mfg_ada_ini"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let miss_ada = has_mfg && !z(&ada_path) && persist_ada.as_ref().map(|s| !s.is_empty()).unwrap_or(false);
        if !broken.is_empty() {
            items.push(
                "dlss_mfg_runtime",
                "error",
                t3("DLSS5 / MFG 运行时", "DLSS5 & MFG Runtime", "DLSS5 & MFG Runtime"),
                t3(
                    &format!("检测到 0 字节损坏文件：{}。", broken.join(", ")),
                    &format!("Corrupt 0-byte runtime file(s): {}.", broken.join(", ")),
                    &format!("Tệp runtime 0 byte bị hỏng: {}.", broken.join(", ")),
                ),
                false,
                false,
                false,
            );
        } else if miss_ada {
            let mut fixed = false;
            if can_fix("dlss_mfg_runtime") && !running {
                if let Some(content) = persist_ada.as_ref() {
                    if std::fs::write(&ada_path, content).is_ok() {
                        fixed = true;
                        actions.push("Restored MFGAdaUnlock.ini from gfx_persist.json".to_string());
                    }
                }
            }
            items.push(
                "dlss_mfg_runtime",
                if fixed { "fixed" } else { "warn" },
                t3("DLSS5 / MFG 运行时", "DLSS5 & MFG Runtime", "DLSS5 & MFG Runtime"),
                if fixed {
                    t3(
                        "已从 gfx_persist.json 恢复 MFGAdaUnlock.ini。",
                        "Restored MFGAdaUnlock.ini from gfx_persist.json.",
                        "Đã khôi phục MFGAdaUnlock.ini từ gfx_persist.json.",
                    )
                } else {
                    t3(
                        "缺少 MFGAdaUnlock.ini，可从持久化备份一键恢复。",
                        "MFGAdaUnlock.ini missing — recoverable from gfx_persist.json.",
                        "Thiếu MFGAdaUnlock.ini — có thể khôi phục từ gfx_persist.json.",
                    )
                },
                true,
                fixed,
                false,
            );
        } else {
            items.push(
                "dlss_mfg_runtime",
                "ok",
                t3("DLSS5 / MFG 运行时", "DLSS5 & MFG Runtime", "DLSS5 & MFG Runtime"),
                if !present.is_empty() {
                    t3(
                        &format!("完整 ({}/3 组件已就绪)", present.len()),
                        &format!("Healthy ({}/3 runtime files OK).", present.len()),
                        &format!("Đầy đủ ({}/3 tệp runtime OK).", present.len()),
                    )
                } else {
                    t3(
                        "未安装可选 DLSS5/MFG 组件（正常）。",
                        "Optional DLSS5/MFG runtime not installed.",
                        "Chưa cài DLSS5/MFG (bình thường).",
                    )
                },
                false,
                false,
                false,
            );
        }

        // 5. reshade_ini
        let ini_path = w.join("ReShade.ini");
        if z(&ini_path) {
            let raw = std::fs::read_to_string(&ini_path).unwrap_or_default();
            let mut issues: Vec<&str> = vec![];
            if raw.trim().is_empty() {
                issues.push("empty");
            } else {
                if ha(&raw, "FGStats", "Show").as_deref() == Some("1") {
                    issues.push("fgstats");
                }
                if ha(&raw, "GENERAL", "EffectSearchPaths").is_none() {
                    issues.push("fxpath");
                }
                if ha(&raw, "GENERAL", "TextureSearchPaths").is_none() {
                    issues.push("txpath");
                }
                if ha(&raw, "GENERAL", "SkipLoadingDisabledEffects").as_deref() != Some("1") {
                    issues.push("skipfx");
                }
                if ha(&raw, "INPUT", "KeyFPS").as_deref() == Some("45,0,0,0")
                    || ha(&raw, "RenoDX.DLSS5", "NRToggleKey").as_deref() == Some("45,0,0,0")
                {
                    issues.push("insert");
                }
            }
            if !issues.is_empty() {
                let mut fixed = false;
                if can_fix("reshade_ini") && !running {
                    if !raw.trim().is_empty() {
                        let bak = w.join(format!("ReShade.ini.bak-{}", ts));
                        let _ = safe_copy_backup(&ini_path, &bak);
                    }
                    if issues.contains(&"empty") {
                        let snaps_dir = ctx.user_data.join("snapshots");
                        let mut rest = String::new();
                        if snaps_dir.is_dir() {
                            if let Ok(rd) = std::fs::read_dir(&snaps_dir) {
                                let mut names: Vec<String> = rd
                                    .flatten()
                                    .map(|e| e.file_name().to_string_lossy().to_string())
                                    .filter(|n| n.starts_with("backup-"))
                                    .collect();
                                names.sort();
                                names.reverse();
                                for n in names {
                                    let cand = snaps_dir.join(&n).join("win64").join("ReShade.ini");
                                    if z(&cand) {
                                        if let Ok(txt) = std::fs::read_to_string(&cand) {
                                            if !txt.trim().is_empty() {
                                                rest = txt;
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if !rest.trim().is_empty() && std::fs::write(&ini_path, rest).is_ok() {
                            fixed = true;
                            actions.push("Restored empty ReShade.ini from snapshot".to_string());
                        }
                    } else {
                        let mut text = raw.clone();
                        if issues.contains(&"fgstats") {
                            text = crate::writes::gfx::settings::ie(&text, "FGStats", &[("Show".into(), "0".into())]);
                        }
                        if issues.contains(&"fxpath") {
                            text = crate::writes::gfx::settings::ie(
                                &text,
                                "GENERAL",
                                &[("EffectSearchPaths".into(), ".\\DLSS5-XeFG-ReShade\\Shaders\\**,.\\reshade-shaders\\Shaders\\**".into())],
                            );
                        }
                        if issues.contains(&"txpath") {
                            text = crate::writes::gfx::settings::ie(
                                &text,
                                "GENERAL",
                                &[("TextureSearchPaths".into(), ".\\DLSS5-XeFG-ReShade\\Textures\\**,.\\reshade-shaders\\Textures\\**".into())],
                            );
                        }
                        if issues.contains(&"skipfx") {
                            text = crate::writes::gfx::settings::ie(&text, "GENERAL", &[("SkipLoadingDisabledEffects".into(), "1".into())]);
                        }
                        if ha(&text, "INPUT", "KeyFPS").as_deref() == Some("45,0,0,0") {
                            text = crate::writes::gfx::settings::ie(&text, "INPUT", &[("KeyFPS".into(), "121,1,0,0".into())]);
                        }
                        if ha(&text, "RenoDX.DLSS5", "NRToggleKey").as_deref() == Some("45,0,0,0") {
                            text = crate::writes::gfx::settings::ie(&text, "RenoDX.DLSS5", &[("NRToggleKey".into(), "35,0,0,0".into())]);
                        }
                        if std::fs::write(&ini_path, &text).is_ok() {
                            fixed = true;
                            actions.push(format!("Repaired ReShade.ini ({})", issues.join(", ")));
                        }
                    }
                }
                items.push(
                    "reshade_ini",
                    if fixed { "fixed" } else { "warn" },
                    t3("ReShade.ini 配置", "ReShade.ini Health", "Cấu hình ReShade.ini"),
                    if fixed {
                        t3(
                            &format!("已备份并修复：{}。", issues.join(", ")),
                            &format!("Backed up and repaired: {}.", issues.join(", ")),
                            &format!("Đã sao lưu & sửa: {}.", issues.join(", ")),
                        )
                    } else {
                        t3(
                            &format!("发现需修复项：{}。", issues.join(", ")),
                            &format!("Needs repair: {}.", issues.join(", ")),
                            &format!("Cần sửa: {}.", issues.join(", ")),
                        )
                    },
                    true,
                    fixed,
                    false,
                );
            } else {
                items.push(
                    "reshade_ini",
                    "ok",
                    t3("ReShade.ini 配置", "ReShade.ini Health", "Cấu hình ReShade.ini"),
                    t3(
                        "路径、OSD、SkipLoadingDisabledEffects 与热键均健康。",
                        "Paths, OSD, SkipLoadingDisabledEffects & hotkeys are healthy.",
                        "Đường dẫn, OSD, tối ưu nạp shader & phím tắt đều sạch.",
                    ),
                    false,
                    false,
                    false,
                );
            }
        } else {
            items.push(
                "reshade_ini",
                "ok",
                t3("ReShade.ini 配置", "ReShade.ini Health", "Cấu hình ReShade.ini"),
                t3("尚未安装 ReShade（跳过）。", "ReShade not installed (skipped).", "Chưa cài ReShade (bỏ qua)."),
                false,
                false,
                false,
            );
        }
    }

    // 6. engine_ini + 7/8. mod files
    if let Some(gd) = &game_dir {
        let cfg_dir = gd.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        let mut bad_inis: Vec<(&str, PathBuf)> = vec![];
        for nm in ["Engine.ini", "GameUserSettings.ini"] {
            let fp = cfg_dir.join(nm);
            if !z(&fp) {
                continue;
            }
            if let Ok(buf) = std::fs::read(&fp) {
                if buf.contains(&0) {
                    bad_inis.push((nm, fp));
                }
            }
        }
        if !bad_inis.is_empty() {
            let mut fixed = false;
            if can_fix("engine_ini") && !running {
                let mut all_ok = true;
                let mut names: Vec<&str> = vec![];
                for (nm, fp) in &bad_inis {
                    let _ = safe_copy_backup(fp, &fp.with_file_name(format!("{}.bak-{}", nm, ts)));
                    if let Ok(buf) = std::fs::read(fp) {
                        let cleaned: Vec<u8> = buf.into_iter().filter(|b| *b != 0).collect();
                        if std::fs::write(fp, &cleaned).is_ok() {
                            names.push(nm);
                        } else {
                            all_ok = false;
                        }
                    } else {
                        all_ok = false;
                    }
                }
                if !names.is_empty() {
                    actions.push(format!("Stripped null bytes from {}", names.join(", ")));
                    fixed = all_ok || !names.is_empty();
                }
            }
            let names_joined = bad_inis.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ");
            items.push(
                "engine_ini",
                if fixed { "fixed" } else { "warn" },
                t3("UE5 INI 配置卫生", "UE5 INI Health", "Vệ sinh INI UE5"),
                if fixed {
                    t3(
                        &format!("已备份并清理 {} 空字节。", names_joined),
                        &format!("Backed up and cleaned null bytes in {}.", names_joined),
                        &format!("Đã sao lưu & dọn null bytes trong {}.", names_joined),
                    )
                } else {
                    t3(
                        &format!("检测到损坏空字节：{}。", names_joined),
                        &format!("Corrupt null bytes in {}.", names_joined),
                        &format!("Phát hiện byte rỗng hỏng trong {}.", names_joined),
                    )
                },
                true,
                fixed,
                false,
            );
        } else {
            items.push(
                "engine_ini",
                "ok",
                t3("UE5 INI 配置卫生", "UE5 INI Health", "Vệ sinh INI UE5"),
                t3(
                    "Engine.ini / GameUserSettings.ini 编码健康。",
                    "Engine.ini & GameUserSettings.ini encoding looks clean.",
                    "Cấu trúc Engine.ini & GameUserSettings.ini bình thường.",
                ),
                false,
                false,
                false,
            );
        }

        let scan_dirs = [
            gd.join("SilverPalace").join("Content").join("Paks").join("~mods"),
            gd.join("SilverPalace").join("Content").join("Paks").join("AuroraMods"),
            gd.join("SilverPalace").join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient"),
        ];
        let mut agg: (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) = (vec![], vec![], vec![]);
        for d in &scan_dirs {
            walk_mod_dir(d, 0, &mut agg);
        }
        if !agg.1.is_empty() {
            let mut fixed = false;
            if can_fix("mod_tmp") && !running {
                for f in &agg.1 {
                    let _ = std::fs::remove_file(f);
                }
                actions.push(format!("Removed {} stale mod .tmp/.part files", agg.1.len()));
                fixed = true;
            }
            items.push(
                "mod_tmp",
                if fixed { "fixed" } else { "warn" },
                t3("Mod 残留临时文件", "Stale Mod Temp Files", "Tệp tạm sót trong thư mục Mod"),
                if fixed {
                    t3(
                        &format!("已清理 {} 个残留临时文件。", agg.1.len()),
                        &format!("Removed {} stale .tmp/.part file(s).", agg.1.len()),
                        &format!("Đã dọn {} tệp .tmp/.part sót.", agg.1.len()),
                    )
                } else {
                    t3(
                        &format!("发现 {} 个 .tmp/.part 残留文件。", agg.1.len()),
                        &format!("Found {} leftover .tmp/.part file(s).", agg.1.len()),
                        &format!("Thấy {} tệp .tmp/.part sót.", agg.1.len()),
                    )
                },
                true,
                fixed,
                false,
            );
        } else {
            items.push(
                "mod_tmp",
                "ok",
                t3("Mod 残留临时文件", "Stale Mod Temp Files", "Tệp tạm sót trong thư mục Mod"),
                t3(
                    "已扫描 ~mods / AuroraMods / SpLocalContent，无残留临时文件。",
                    "Scanned ~mods, AuroraMods & SpLocalContent — no temp leftovers.",
                    "Đã quét ~mods / AuroraMods / SpLocalContent — sạch tệp tạm.",
                ),
                false,
                false,
                false,
            );
        }
        let trio_bad = agg.0.len() + agg.2.len();
        items.push(
            "mod_trio",
            if trio_bad > 0 { "warn" } else { "ok" },
            t3("Mod 文件完整性", "Mod Trio & PAK Integrity", "Toàn vẹn bộ 3 .pak/.ucas/.utoc"),
            if trio_bad > 0 {
                t3(
                    &format!("发现 {} 个孤立 .ucas/.utoc，{} 个 0 字节 .pak。", agg.0.len(), agg.2.len()),
                    &format!("{} orphan .ucas/.utoc, {} zero-byte .pak file(s).", agg.0.len(), agg.2.len()),
                    &format!("{} tệp .ucas/.utoc thiếu .pak, {} tệp .pak 0 byte.", agg.0.len(), agg.2.len()),
                )
            } else {
                t3(
                    "所有 Mod .pak/.ucas/.utoc 成对完整且非空。",
                    "All .pak/.ucas/.utoc mod trios are paired and non-empty.",
                    "Mọi bộ mod .pak/.ucas/.utoc đều khớp và hợp lệ.",
                )
            },
            false,
            false,
            false,
        );
    }

    // 9. json_caches
    let json_paths = [
        ctx.user_data.join("config.json"),
        cfg_path.clone(),
        ctx.user_data.join("silver-workshop-cache.json"),
        ctx.user_data.join("silver-workshop-extra-cache.json"),
        ctx.user_data.join("silver-workshop-installed.json"),
        ctx.user_data.join("silver-extra-mods.json"),
        ctx.user_data.join("silver-mod-meta.json"),
        ctx.user_data.join("silver-mod-queue.json"),
        ctx.user_data.join("silvernia-update.json"),
        mgr_dir.join("gfx_persist.json"),
        mgr_dir.join("start_btn_cache.json"),
        mgr_dir.join("settings.json"),
    ];
    let mut bad_json_paths: Vec<PathBuf> = vec![];
    for jp in &json_paths {
        if !z(jp) {
            continue;
        }
        if let Ok(txt) = std::fs::read_to_string(jp) {
            if serde_json::from_str::<Value>(&txt).is_err() {
                bad_json_paths.push(jp.clone());
            }
        }
    }
    let mut stale_tmp_paths: Vec<PathBuf> = vec![];
    let silver_dir = ctx.user_data.join("silver");
    if silver_dir.exists() {
        if let Ok(rd) = std::fs::read_dir(&silver_dir) {
            let re = regex::Regex::new(r"(?i)^\.sp-.*\.tmp$").unwrap();
            let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !re.is_match(&n) {
                    continue;
                }
                if let Ok(meta) = std::fs::metadata(e.path()) {
                    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
                    if now_ms.saturating_sub(mtime) > 600_000 {
                        stale_tmp_paths.push(e.path());
                    }
                }
            }
        }
    }
    if !bad_json_paths.is_empty() || !stale_tmp_paths.is_empty() {
        let mut fixed = false;
        if can_fix("json_caches") {
            if !stale_tmp_paths.is_empty() && !z(&ctx.user_data.join("silver").join("config.lastgood.json")) {
                if let Some((_src, data)) = find_best_config_backup(ctx) {
                    let _ = save_rolling_config_backup(&ctx.user_data, &data);
                }
            }
            for jp in &bad_json_paths {
                let fname = jp.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let target = jp.with_file_name(format!("{}.corrupt-{}", fname, ts));
                if !crate::mods::has_reparse_ancestor_or_target(jp)
                    && !crate::mods::has_reparse_ancestor_or_target(&target)
                {
                    let _ = std::fs::rename(jp, &target);
                }
            }
            for tp in &stale_tmp_paths {
                if !crate::mods::has_reparse_ancestor_or_target(tp) {
                    let _ = std::fs::remove_file(tp);
                }
            }
            if !bad_json_paths.is_empty() {
                actions.push(format!("Quarantined {} corrupt JSON file(s)", bad_json_paths.len()));
            }
            if !stale_tmp_paths.is_empty() {
                actions.push(format!("Cleaned {} stale .sp-*.tmp file(s)", stale_tmp_paths.len()));
            }
            fixed = true;
        }
        items.push(
            "json_caches",
            if fixed {
                "fixed"
            } else if !bad_json_paths.is_empty() {
                "error"
            } else {
                "warn"
            },
            t3("JSON 配置与临时文件", "Config JSON & Temp Hygiene", "JSON cấu hình & tệp .sp-*.tmp"),
            if fixed {
                t3(
                    &format!("已隔离 {} 个损坏 JSON、清理 {} 个过期 .sp-*.tmp（已先保底备份）。", bad_json_paths.len(), stale_tmp_paths.len()),
                    &format!("Quarantined {} corrupt JSON(s) & cleaned {} stale .sp-*.tmp (backup preserved first).", bad_json_paths.len(), stale_tmp_paths.len()),
                    &format!("Đã cách ly {} JSON lỗi & dọn {} tệp .sp-*.tmp cũ (đã sao lưu an toàn trước).", bad_json_paths.len(), stale_tmp_paths.len()),
                )
            } else {
                t3(
                    &format!("发现 {} 个损坏 JSON、{} 个残留 .sp-*.tmp。", bad_json_paths.len(), stale_tmp_paths.len()),
                    &format!("{} corrupt JSON(s), {} stale .sp-*.tmp file(s).", bad_json_paths.len(), stale_tmp_paths.len()),
                    &format!("Phát hiện {} JSON hỏng, {} tệp .sp-*.tmp sót.", bad_json_paths.len(), stale_tmp_paths.len()),
                )
            },
            true,
            fixed,
            false,
        );
    } else {
        items.push(
            "json_caches",
            "ok",
            t3("JSON 配置与临时文件", "Config JSON & Temp Hygiene", "JSON cấu hình & tệp .sp-*.tmp"),
            t3(
                "12 项配置/缓存 JSON 均有效，无残留临时文件。",
                "All 12 configs/caches parse cleanly with no leftover temps.",
                "12 tệp JSON cấu hình & cache hợp lệ, không còn tệp tạm.",
            ),
            false,
            false,
            false,
        );
    }

    // 10. key_encryption
    let key_files = [
        ctx.user_data.join("nexus-api-key.txt"),
        ctx.user_data.join("gemini-api-key.txt"),
    ];
    let mut plain_keys: Vec<(PathBuf, String)> = vec![];
    for kf in &key_files {
        if !z(kf) {
            continue;
        }
        let raw = read_encrypted_or_plain(kf);
        if !raw.is_empty() && !raw.starts_with("enc:") {
            plain_keys.push((kf.clone(), raw));
        }
    }
    if !plain_keys.is_empty() && crate::dpapi::available() {
        let mut fixed = false;
        if can_fix("key_encryption") {
            let mut count = 0usize;
            for (kf, raw) in &plain_keys {
                if let Some(enc) = crate::dpapi::encrypt_base64(raw.as_bytes()) {
                    if std::fs::write(kf, format!("enc:{}", enc)).is_ok() {
                        count += 1;
                    }
                }
            }
            if count > 0 {
                actions.push(format!("DPAPI-encrypted {} API key(s)", count));
                fixed = true;
            }
        }
        items.push(
            "key_encryption",
            if fixed { "fixed" } else { "warn" },
            t3("API Key 安全加密", "API Key Encryption", "Mã hóa API Key (DPAPI)"),
            if fixed {
                t3(
                    &format!("已使用 Windows DPAPI 加密 {} 个密钥。", plain_keys.len()),
                    &format!("Encrypted {} API key(s) with Windows DPAPI.", plain_keys.len()),
                    &format!("Đã mã hóa {} API key bằng Windows DPAPI.", plain_keys.len()),
                )
            } else {
                t3(
                    &format!("{} 个密钥为明文存储，建议立即加密。", plain_keys.len()),
                    &format!("{} key(s) stored in plaintext — click Fix to encrypt.", plain_keys.len()),
                    &format!("{} API key chưa mã hóa — bấm Sửa để bảo vệ.", plain_keys.len()),
                )
            },
            true,
            fixed,
            false,
        );
    } else {
        items.push(
            "key_encryption",
            "ok",
            t3("API Key 安全加密", "API Key Encryption", "Mã hóa API Key (DPAPI)"),
            t3(
                "所有已保存密钥均受 DPAPI 保护。",
                "All saved keys are DPAPI-encrypted (or unset).",
                "Tất cả API key đều được bảo vệ bằng DPAPI.",
            ),
            false,
            false,
            false,
        );
    }

    // 11. protocol
    {
        let has_proto = match host.registry_read("HKCU\\Software\\Classes\\silvernia\\shell\\open\\command", "") {
            Ok(Some(v)) => v.to_lowercase().contains("silvernia"),
            _ => false,
        };
        if !has_proto && can_fix("protocol") {
            let exe = std::env::var("PORTABLE_EXECUTABLE_FILE")
                .ok()
                .filter(|s| !s.is_empty())
                .or_else(|| std::env::current_exe().ok().map(|p| p.to_string_lossy().to_string()))
                .unwrap_or_default();
            let spawns = [
                vec![
                    "add".to_string(),
                    "HKCU\\Software\\Classes\\silvernia".to_string(),
                    "/ve".to_string(),
                    "/d".to_string(),
                    "URL:Silvernia Launcher".to_string(),
                    "/f".to_string(),
                ],
                vec![
                    "add".to_string(),
                    "HKCU\\Software\\Classes\\silvernia".to_string(),
                    "/v".to_string(),
                    "URL Protocol".to_string(),
                    "/d".to_string(),
                    "".to_string(),
                    "/f".to_string(),
                ],
                vec![
                    "add".to_string(),
                    "HKCU\\Software\\Classes\\silvernia\\shell\\open\\command".to_string(),
                    "/ve".to_string(),
                    "/d".to_string(),
                    format!("\"{}\" \"%1\"", exe),
                    "/f".to_string(),
                ],
            ];
            let mut all_ok = true;
            for args in &spawns {
                let req = crate::host::SpawnRequest { exe: "reg.exe".into(), args: args.clone(), elevated: false, wait: true };
                match host.spawn(&req) {
                    Ok(Some(0)) => {}
                    _ => {
                        all_ok = false;
                        break;
                    }
                }
            }
            if all_ok {
                actions.push("Registered silvernia:// HKCU protocol".to_string());
                items.push(
                    "protocol",
                    "fixed",
                    t3("silvernia:// 协议", "silvernia:// Protocol", "Giao thức silvernia://"),
                    t3(
                        "已修复一键安装协议注册。",
                        "Repaired 1-click silvernia:// protocol handler.",
                        "Đã khôi phục đăng ký giao thức tải 1 chạm silvernia://.",
                    ),
                    true,
                    true,
                    false,
                );
            } else {
                items.push(
                    "protocol",
                    "warn",
                    t3("silvernia:// 协议", "silvernia:// Protocol", "Giao thức silvernia://"),
                    t3("注册失败，请以正常权限重试。", "Could not register protocol handler.", "Không đăng ký được giao thức silvernia://."),
                    true,
                    false,
                    false,
                );
            }
        } else {
            items.push(
                "protocol",
                if has_proto { "ok" } else { "warn" },
                t3("silvernia:// 协议", "silvernia:// Protocol", "Giao thức silvernia://"),
                if has_proto {
                    t3("一键安装协议已注册。", "1-click silvernia:// handler is registered.", "Đã đăng ký tải 1 chạm silvernia://.")
                } else {
                    t3(
                        "未注册 silvernia:// 一键安装协议。",
                        "silvernia:// 1-click handler is not registered.",
                        "Chưa đăng ký giao thức tải 1 chạm silvernia://.",
                    )
                },
                !has_proto,
                false,
                false,
            );
        }
    }

    // 12. disk_space — read-only
    {
        let mut checked: Vec<(String, f64)> = vec![];
        if let Some(gb) = disk_free_gb(&ctx.user_data) {
            checked.push(("AppData".to_string(), gb));
        }
        if let Some(gd) = &game_dir {
            if let Some(gb) = disk_free_gb(gd) {
                checked.push(("Game".to_string(), gb));
            }
        }
        if !checked.is_empty() {
            let low = checked.iter().any(|(_, gb)| *gb < 2.0);
            let zh = checked.iter().map(|(l, g)| format!("{}: {} GB", l, g)).collect::<Vec<_>>().join(" · ");
            let en = checked.iter().map(|(l, g)| format!("{}: {} GB free", l, g)).collect::<Vec<_>>().join(" · ");
            let vi = checked.iter().map(|(l, g)| format!("{}: còn {} GB", l, g)).collect::<Vec<_>>().join(" · ");
            items.push(
                "disk_space",
                if low { "warn" } else { "ok" },
                t3("磁盘可用空间", "Disk Space", "Dung lượng ổ đĩa trống"),
                json!({"zh": zh, "en": en, "vi": vi}),
                false,
                false,
                false,
            );
        }
    }

    // 13. dx12_shader_cache
    {
        let (bytes, max_file, files) = measure_shader_cache(game_dir.as_deref());
        let total_mb = (bytes as f64 / (1024.0 * 1024.0)).round() as u64;
        let max_mb = (max_file as f64 / (1024.0 * 1024.0)).round() as u64;
        let bloated = max_file > 1_610_612_736 || bytes > 3_221_225_472;
        let size_txt = if total_mb >= 1024 {
            format!("{:.2} GB", total_mb as f64 / 1024.0)
        } else {
            format!("{} MB", total_mb)
        };
        let max_txt = if max_mb >= 1024 {
            format!("{:.2} GB", max_mb as f64 / 1024.0)
        } else {
            format!("{} MB", max_mb)
        };
        if can_fix("dx12_shader_cache") && (bloated || force_shader_reset) {
            if running {
                shader_reset = Some(json!({"deleted": 0, "skipped": 0, "freedMB": 0, "blockedRunning": true}));
                items.push(
                    "dx12_shader_cache",
                    "warn",
                    t3("DX12 着色器缓存", "DX12 Shader Cache", "Cache shader DX12"),
                    t3(
                        "请先关闭 Silver Palace 再清理 DX12 缓存。",
                        "Close Silver Palace first before resetting DX12 shader cache.",
                        "Hãy đóng Silver Palace trước khi xóa cache shader DX12.",
                    ),
                    true,
                    false,
                    false,
                );
            } else {
                let (deleted, skipped, freed_mb) = reset_shader_caches(game_dir.as_deref());
                shader_reset = Some(json!({"deleted": deleted, "skipped": skipped, "freedMB": freed_mb, "blockedRunning": false}));
                actions.push(format!(
                    "Reset DX12 shader cache ({} files, {} MB freed{})",
                    deleted,
                    freed_mb,
                    if skipped > 0 { format!(", {} locked skipped", skipped) } else { String::new() }
                ));
                items.push(
                    "dx12_shader_cache",
                    "fixed",
                    t3("DX12 着色器缓存", "DX12 Shader Cache", "Cache shader DX12"),
                    t3(
                        &format!(
                            "已清理 {} 个缓存文件（释放 {} MB{}），下次启动将自动重建。",
                            deleted,
                            freed_mb,
                            if skipped > 0 { format!("，跳过 {} 个占用文件", skipped) } else { String::new() }
                        ),
                        &format!(
                            "Cleared {} cache file(s) ({} MB freed{}). Rebuilds on next launch.",
                            deleted,
                            freed_mb,
                            if skipped > 0 { format!(", {} locked skipped", skipped) } else { String::new() }
                        ),
                        &format!(
                            "Đã xóa {} tệp cache (giải phóng {} MB{}), sẽ tự tạo lại khi mở game.",
                            deleted,
                            freed_mb,
                            if skipped > 0 { format!(", bỏ qua {} tệp đang khóa", skipped) } else { String::new() }
                        ),
                    ),
                    false,
                    true,
                    false,
                );
            }
        } else {
            items.push(
                "dx12_shader_cache",
                if bloated { "warn" } else { "ok" },
                t3("DX12 着色器缓存", "DX12 Shader Cache", "Cache shader DX12"),
                if bloated {
                    t3(
                        &format!("缓存偏大（{}，单文件最大 {}）。如遇 60% 加载 Fatal Error 可一键重置。", size_txt, max_txt),
                        &format!("Cache is large ({}, largest file {}). Reset if hitting 60% loading Fatal Error.", size_txt, max_txt),
                        &format!("Cache hơi lớn ({}, tệp lớn nhất {}). Xóa nếu bị Fatal Error ở 60% loading.", size_txt, max_txt),
                    )
                } else {
                    t3(
                        &format!("当前大小：{}（{} 个文件）。如遇 DX12 崩溃可点顶部按钮重置。", size_txt, files),
                        &format!("Current size: {} ({} file(s)). Use header button to reset if DX12 crashes.", size_txt, files),
                        &format!("Dung lượng hiện tại: {} ({} tệp). Dùng nút trên góc nếu bị crash DX12.", size_txt, files),
                    )
                },
                bloated,
                false,
                false,
            );
        }
    }

    let count = |st: &str| items.list.iter().filter(|x| x.get("status").and_then(|v| v.as_str()) == Some(st)).count();
    let fixable = items
        .list
        .iter()
        .filter(|x| x.get("fixable").and_then(|v| v.as_bool()).unwrap_or(false) && !x.get("fixed").and_then(|v| v.as_bool()).unwrap_or(false))
        .count();
    let summary = json!({
        "ok": count("ok"),
        "warn": count("warn"),
        "error": count("error"),
        "fixed": count("fixed"),
        "fixable": fixable,
    });
    let mut out = Map::new();
    out.insert("scannedAt".into(), json!(auto_repair_scan_iso()));
    out.insert("running".into(), json!(running));
    out.insert("dryRun".into(), json!(dry_run));
    out.insert("summary".into(), summary.clone());
    out.insert("actions".into(), json!(actions.clone()));
    out.insert("items".into(), json!(items.list));
    if let Some(sr) = &shader_reset {
        out.insert("shaderReset".into(), sr.clone());
    }
    if !dry_run && !actions.is_empty() {
        let only_val = match &only_vec {
            Some(v) => json!(v),
            None => json!("all"),
        };
        append_repair_log(
            &ctx.user_data,
            &json!({"kind": "repair", "only": only_val, "actions": actions, "summary": summary}),
        );
    }
    Value::Object(out)
}

/// Public entry — resolves game-running state and delegates.
pub fn auto_repair_run(ctx: &Ctx, opts: &Value, host: &dyn crate::host::Host) -> Value {
    auto_repair_run_with_running(ctx, opts, host, crate::game::game_running())
}

/// Persist an already collected scan. Keeping collection separate allows callers
/// to supply a fixture report without inspecting the host during tests.
pub fn auto_repair_export(ctx: &Ctx, version: &str, report: Value) -> std::io::Result<Value> {
    write_repair_report(&ctx.user_data, version, report, &auto_repair_scan_iso())
}

fn write_repair_report(user_data: &Path, version: &str, report: Value, exported_at: &str) -> std::io::Result<Value> {
    use std::io::Write;
    let dir = user_data.join("silver").join("logs");
    std::fs::create_dir_all(&dir)?;
    let stamp = exported_at.chars().take(19).map(|c| if c == ':' || c == '.' { '-' } else { c }).collect::<String>();
    let summary = report.get("summary").cloned().unwrap_or(Value::Null);
    let payload = json!({"version": version, "exportedAt": exported_at, "report": report});
    let bytes = serde_json::to_vec_pretty(&payload).map_err(std::io::Error::other)?;
    for suffix in 0u32.. {
        let name = if suffix == 0 { format!("repair-report-{stamp}.json") } else { format!("repair-report-{stamp}-{suffix}.json") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(error) = file.write_all(&bytes) {
                    drop(file);
                    let _ = std::fs::remove_file(&path);
                    return Err(error);
                }
                return Ok(json!({"path": path.to_string_lossy(), "summary": summary}));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod export_tests {
    use super::*;

    fn ctx_at(ud: &std::path::Path) -> Ctx {
        Ctx { user_data: ud.to_path_buf(), game: None }
    }

    #[test]
    fn identify_proxy_classifies_signatures_and_missing_files() {
        let ud = crate::testutil::unique_dir("repair-proxy");
        std::fs::create_dir_all(&ud).unwrap();
        assert_eq!(identify_proxy(&ud.join("missing.dll")), "empty");
        assert_eq!(identify_proxy(&ud), "empty", "directory -> empty");
        let cases = [
            ("Everlight proxy shim", "everlight"),
            ("UE4SS loader", "ue4ss"),
            ("ViModLoader hook", "vimod"),
            ("ReShade overlay", "reshade"),
            ("plain bytes", "unknown"),
        ];
        for (i, (content, want)) in cases.iter().enumerate() {
            let fp = ud.join(format!("f{}.dll", i));
            std::fs::write(&fp, content).unwrap();
            assert_eq!(identify_proxy(&fp), *want, "content {:?}", content);
        }
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn walk_mod_dir_finds_orphans_and_zero_byte_paks_without_false_positives() {
        let dir = crate::testutil::unique_dir("repair-walkmod");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ok.pak"), b"data").unwrap();
        std::fs::write(dir.join("ok.utoc"), b"x").unwrap();
        std::fs::write(dir.join("ok.ucas"), b"x").unwrap();
        std::fs::write(dir.join("zero.pak"), b"").unwrap();
        std::fs::write(dir.join("orphan.utoc"), b"x").unwrap();
        std::fs::write(dir.join("orphan2.ucas"), b"x").unwrap();
        std::fs::write(dir.join("fresh.tmp"), b"x").unwrap();
        let mut out: (Vec<PathBuf>, Vec<PathBuf>, Vec<PathBuf>) = (vec![], vec![], vec![]);
        walk_mod_dir(&dir, 0, &mut out);
        assert_eq!(out.0.len(), 2, "orphans: {:?}", out.0);
        let onames: Vec<String> = out.0.iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert!(onames.contains(&"orphan.utoc".to_string()));
        assert!(onames.contains(&"orphan2.ucas".to_string()));
        assert!(!onames.contains(&"ok.utoc".to_string()), "ok.utoc has a pak");
        assert!(out.1.is_empty(), "fresh tmp not flagged: {:?}", out.1);
        assert_eq!(out.2.len(), 1, "zero pak: {:?}", out.2);
        assert_eq!(out.2[0].file_name().unwrap().to_string_lossy(), "zero.pak");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_rolling_config_backup_and_find_best_config_backup() {
        let ud = crate::testutil::unique_dir("repair-backup");
        std::fs::create_dir_all(&ud).unwrap();
        let ctx = ctx_at(&ud);
        assert!(!save_rolling_config_backup(&ud, &json!({"gameExe": "  "})));
        assert!(!ud.join("silver").join("config.lastgood.json").exists());
        let bd = ud.join("silver").join("backups");
        std::fs::create_dir_all(&bd).unwrap();
        for i in 1..=6 {
            std::fs::write(bd.join(format!("config-2020-01-0{}.json", i)), serde_json::to_string(&json!({"gameExe": "C:\\G\\sp.exe"})).unwrap()).unwrap();
        }
        assert!(save_rolling_config_backup(&ud, &json!({"gameExe": "C:\\G\\sp.exe"})));
        assert!(ud.join("silver").join("config.lastgood.json").exists(), "lastgood written");
        let count = std::fs::read_dir(&bd).unwrap().flatten().filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("config-") && n.ends_with(".json")
        }).count();
        assert!(count <= 5, "pruned to <= 5, got {}", count);
        std::fs::write(
            bd.join("config-2099-01-01.json"),
            serde_json::to_string(&json!({"gameExe": "C:\\G\\sp.exe", "gpuPack": "nv", "games": {"a": {}}})).unwrap(),
        )
        .unwrap();
        let (src, val) = find_best_config_backup(&ctx).expect("a backup should be found");
        assert_eq!(src, "backups/config-2099-01-01.json", "richest backup chosen");
        assert_eq!(val["gpuPack"], json!("nv"));
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn append_repair_log_and_auto_repair_log_roundtrip_and_skip_malformed() {
        let ud = crate::testutil::unique_dir("repair-log");
        std::fs::create_dir_all(&ud).unwrap();
        let ctx = ctx_at(&ud);
        assert_eq!(auto_repair_log(&ctx), json!([]));
        append_repair_log(&ud, &json!({"action": "fix1"}));
        let lp = ud.join("silver").join("logs").join("auto-repair.log");
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().append(true).open(&lp).unwrap();
        f.write_all(b"not-json\n").unwrap();
        drop(f);
        append_repair_log(&ud, &json!({"action": "fix2"}));
        let arr = auto_repair_log(&ctx);
        let entries = arr.as_array().expect("array");
        assert_eq!(entries.len(), 2, "malformed line skipped: {}", arr);
        assert_eq!(entries[0]["action"], json!("fix2"));
        assert_eq!(entries[1]["action"], json!("fix1"));
        for e in entries {
            assert!(e["at"].as_str().map(|s| !s.is_empty()).unwrap_or(false), "at stamped");
        }
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn valid_lang_ts_slug_and_scan_iso_format() {
        assert!(valid_lang(Some("en")));
        assert!(valid_lang(Some("vi")));
        assert!(valid_lang(Some("zh")));
        assert!(!valid_lang(Some("fr")));
        assert!(!valid_lang(Some("")));
        assert!(!valid_lang(None));
        let iso = auto_repair_scan_iso();
        assert_eq!(iso.len(), 24, "iso len: {}", iso);
        assert!(iso.ends_with('Z'), "trailing Z: {}", iso);
        assert_eq!(&iso[10..11], "T", "T separator at idx 10: {}", iso);
        let slug = ts_slug();
        assert_eq!(slug.len(), 19, "slug len: {}", slug);
        assert!(!slug.contains(':'), "no colon: {}", slug);
        assert!(!slug.contains('.'), "no dot: {}", slug);
    }

    #[test]
    fn exports_fixture_report_without_clobbering_same_second() {
        let root = std::env::temp_dir().join(format!("silvernia-repair-export-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let report = json!({"summary": {"ok": 1}, "items": [], "actions": []});
        let timestamp = "2026-12-26T10:11:12.123Z";
        let first = write_repair_report(&root, "2.0.0", report.clone(), timestamp).unwrap();
        let second = write_repair_report(&root, "2.0.0", report.clone(), timestamp).unwrap();
        let a = PathBuf::from(first["path"].as_str().unwrap());
        let b = PathBuf::from(second["path"].as_str().unwrap());
        assert_eq!(a.file_name().unwrap(), "repair-report-2026-12-26T10-11-12.json");
        assert_ne!(a, b);
        assert_eq!(first["summary"], report["summary"]);
        for path in [a, b] {
            let content: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!(content, json!({"version": "2.0.0", "exportedAt": timestamp, "report": report}));
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn walk_mod_dir_and_walk_shader_dir_skip_windows_junctions() {
        let dir = crate::testutil::unique_dir("repair-walk-junc");
        let root = dir.join("root");
        let outside = dir.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("empty.pak"), b"").unwrap();
        std::fs::write(outside.join("ext_empty.pak"), b"").unwrap();
        std::fs::write(root.join("a.dxcache"), b"1234").unwrap();
        std::fs::write(outside.join("ext.dxcache"), vec![0u8; 100]).unwrap();

        let junc = root.join("junc");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }

        // walk_mod_dir: only the real zero-byte pak, never the junctioned one
        let mut out = (vec![], vec![], vec![]);
        walk_mod_dir(&root, 0, &mut out);
        assert_eq!(out.2.len(), 1, "only real empty.pak reported: {:?}", out.2);
        assert!(out.2[0].ends_with("empty.pak"));
        assert!(!out.2.iter().any(|p| p.ends_with("ext_empty.pak")), "no external escape");

        // walk_shader_dir: only the real 4-byte dxcache counted
        let (mut bytes, mut max_f, mut files) = (0u64, 0u64, 0u64);
        walk_shader_dir(&root, 0, 3, &mut bytes, &mut max_f, &mut files);
        assert_eq!(files, 1, "only real dxcache counted");
        assert_eq!(bytes, 4, "external 100-byte file excluded");

        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
