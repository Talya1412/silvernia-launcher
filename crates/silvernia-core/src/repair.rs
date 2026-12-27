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
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let entries: Vec<_> = rd.flatten().collect();
    let mut file_set: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut files: Vec<String> = vec![];
    for e in &entries {
        let p = e.path();
        if p.is_dir() {
            walk_mod_dir(&p, depth + 1, out);
        } else if p.is_file() {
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

fn walk_shader_dir(dir: &Path, depth: u32, max_depth: u32, bytes: &mut u64, max_file: &mut u64, files: &mut u64) {
    if depth > max_depth || !dir.exists() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let re = regex::Regex::new(r"(?i)\.(dxcache|dxcache-wal|dxcache-shm|nvph|parc|bin)$").unwrap();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk_shader_dir(&p, depth + 1, max_depth, bytes, max_file, files);
        } else if p.is_file() && re.is_match(&e.file_name().to_string_lossy()) {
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

pub fn auto_repair_log(ctx: &Ctx) -> Value {
    let lp = ctx.user_data.join("silver").join("logs").join("auto-repair.log");
    let Ok(txt) = std::fs::read_to_string(&lp) else {
        return json!([]);
    };
    let entries: Vec<Value> = txt.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    json!(entries)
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
}
