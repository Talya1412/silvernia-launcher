//! `_wsInstallOne` — download + install one workshop mod, translated from Electron 1.7.6.11.
//! Downloads run in-process through workshopdl (the sp-helper download logic, moved into
//! silvernia-core) on top of core::net::download. Install routes through the same tI
//! archive/folder machinery as a manual import; when the game is running and the mod was
//! live-enabled, the update is queued instead (`ws-update`), exactly like Electron.

#[path = "transfer.rs"]
pub(crate) mod transferctl;

use super::engine::{effective_library, identity, live_installed, WriteEnv};
use super::queue::iso_now;
use super::{read_json, write_json};
use crate::mods::tiops::TiEnv;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn inst_file(user_data: &Path) -> PathBuf {
    user_data.join("silver-workshop-installed.json")
}

fn vi_file(user_data: &Path) -> PathBuf {
    user_data.join("silver-workshop-vi-cache.json")
}

fn nexus_key(user_data: &Path) -> Option<String> {
    let fp = user_data.join("nexus-api-key.txt");
    let raw = std::fs::read_to_string(fp).ok()?;
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(enc) = t.strip_prefix("enc:") {
        return crate::dpapi::decrypt_base64(enc).filter(|s| !s.trim().is_empty());
    }
    Some(t.to_string())
}

/// `_wsGbUrl`: explicit gbModUrl, else first gamebanana mods link in description texts.
pub fn gb_url_of(mod_rec: &Value) -> Option<String> {
    if let Some(u) = mod_rec.get("gbModUrl").and_then(|v| v.as_str()) {
        if !u.is_empty() {
            return Some(u.to_string());
        }
    }
    let mut txt = String::new();
    for k in ["description", "descriptionEn"] {
        if let Some(d) = mod_rec.get(k).and_then(|v| v.as_str()) {
            txt.push_str(d);
            txt.push(' ');
        }
    }
    let re = regex::Regex::new(r"https?://gamebanana\.com/mods/\d+").unwrap();
    re.find(&txt).map(|m| m.as_str().to_string())
}

pub struct InstallOutcome {
    pub payload: Value,
}

/// Download with the `_wsRunDl` shape: 2 attempts, 800ms apart; premium/key errors
/// are not retried. Returns the parsed helper-style result object.
fn run_dl<F>(mut f: F) -> Result<Value, String>
where
    F: FnMut() -> Result<String, String>,
{
    let mut last_err = String::new();
    for att in 0..2 {
        if att > 0 {
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
        match f() {
            Ok(s) => {
                return serde_json::from_str(&s).map_err(|e| format!("invalid download result json: {}", e));
            }
            Err(e) => {
                if e == "cancelled" || e.contains("cancelled") {
                    return Err(e);
                }
                if e.contains("NEXUS_PREMIUM_REQUIRED") || e.contains("NEXUS_KEY_REQUIRED") {
                    return Err(e);
                }
                last_err = e;
            }
        }
    }
    Err(last_err)
}

fn dl_dir() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("SilverPalaceToolbox-Cache").join("ws-downloads")
}

/// The full `_wsInstallOne`. `mod_rec` is the workshop item object from the renderer.
pub fn ws_install_one(env: &WriteEnv, mod_rec: &Value, auto_enable: bool) -> Value {
    let Some(game) = env.game.clone() else {
        return super::err_vi("Hãy chọn thư mục game Silver Palace ở trang chủ trước khi tải mod.");
    };
    let layout2 = crate::mods::plan::GameLayout2 { root: game.root.clone(), bin_dir: game.bin_dir.clone() };
    let mod_id = mod_rec.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
    let gb_url = gb_url_of(mod_rec);
    let nx_id = mod_rec.get("nexusModId").and_then(|v| v.as_i64()).unwrap_or(0);
    if gb_url.is_none() && nx_id == 0 {
        return json!({
            "ok": false,
            "fallbackExternal": true,
            "modId": mod_id,
            "message": "Mod này chỉ có trên Quark / PikPak (chưa có link tải trực tiếp).",
        });
    }

    // prevLive: installed record + live library scan
    let inst_map = match identity::registry(env) {
        Ok(v) => v,
        Err(e) => return identity::blocked(e),
    };
    let Some(source) = identity::source(mod_rec).filter(|_| mod_id > 0) else {
        return identity::blocked("invalid-source");
    };
    let prev_rec = inst_map.get(mod_id.to_string()).cloned().unwrap_or(json!(null));
    let prev_kind = prev_rec.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let items = super::engine::scan_items(env);
    let prev_live = if inst_map.get(mod_id.to_string()).is_some() && prev_kind != "extra" {
        if let Err(e) = identity::check_source(&prev_rec, mod_rec) { return identity::blocked(e); }
        match identity::verify(env, &inst_map, &mod_id.to_string(), &items) {
            Ok(it) => Some(it),
            Err(e) => return identity::blocked(e),
        }
    } else {
        None
    };
    let identity = match prev_live.map(|it| identity::queue_stamp(&prev_rec, &it.dir)).transpose() {
        Ok(v) => v,
        Err(e) => return identity::blocked(e),
    };
    let game_running = env.game_running();
    if prev_live.map(|p| p.enabled).unwrap_or(false) && game_running {
        let op = json!({"kind": "ws-update", "modId": mod_id, "modName": prev_live.unwrap().name,
            "autoEnable": auto_enable, "identity":identity, "targetSource":source, "targetVersion":mod_rec["version"]});
        return match super::engine::queuex::enqueue(&env.user_data, op, &env.clock) {
            Ok(q) => json!({
                "ok": true,
                "queued": true,
                "updated": false,
                "enabled": true,
                "queue": q,
                "modId": mod_id,
                "modName": prev_live.unwrap().name,
                "installed": live_installed(env),
            }),
            Err(e) => super::err_vi(&e.to_string()),
        };
    }

    // title resolution: prevLive.name || viCache nameVi || nameEn || name || Mod_{id}
    let vc = read_json(&vi_file(&env.user_data), json!({}));
    let vi_name = vc
        .get(mod_id.to_string())
        .and_then(|v| v.get("nameVi"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let title = if let Some(pl) = prev_live {
        pl.name.clone()
    } else if !vi_name.is_empty() {
        vi_name.to_string()
    } else {
        mod_rec
            .get("nameEn")
            .or_else(|| mod_rec.get("name"))
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Mod_{}", mod_id))
    };

    let inst_name = prev_live.map(|p| p.name.clone()).unwrap_or_else(|| crate::workshopdl::sanitize_filename(&title));
    if prev_live.is_none() && prev_kind != "extra"
        && (identity::claims(&inst_map, &inst_name).next().is_some()
            || items.iter().any(|it| it.name.to_lowercase() == inst_name.to_lowercase())) {
        return identity::blocked("name-in-use");
    }
    // A raw .pak import gathers all sibling files; isolate each download.
    let transfer_guard = match transferctl::begin(mod_id) {
        Ok(g) => g,
        Err(_) => return super::err_vi("Đã có một lượt tải đang chạy cho mod này."),
    };
    let dl_control = transfer_guard.control();
    let download = match Scratch::new(&dl_dir()) {
        Ok(d) => d,
        Err(e) => return super::err_vi(&e.to_string()),
    };
    let out_dir = download.0.clone();
    let dl: Value = if let Some(gb) = &gb_url {
        let variant = mod_rec.get("variantName").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let size = mod_rec.get("fileSize").and_then(|v| v.as_u64()).unwrap_or(0);
        let image = mod_rec.get("imageUrl").and_then(|v| v.as_str()).map(String::from);
        let (gb2, t2, out2) = (gb.clone(), title.clone(), out_dir.clone());
        match run_dl(|| {
            crate::workshopdl::download_workshop_mod_controlled(
                &gb2,
                &t2,
                &variant,
                size,
                image.as_deref(),
                &out2,
                Some(&dl_control),
            )
        }) {
            Ok(v) => v,
            Err(e) => {
                if dl_control.is_cancelled() || e == "cancelled" {
                    return super::err_vi("Đã hủy tải mod.");
                }
                return super::err_vi(&format!("Tải mod GameBanana thất bại: {}", e));
            }
        }
    } else {
        let nx_url = mod_rec
            .get("pageUrl")
            .and_then(|v| v.as_str())
            .map(String::from)
            .unwrap_or_else(|| format!("https://www.nexusmods.com/silverpalace/mods/{}?tab=files", nx_id));
        let Some(key) = nexus_key(&env.user_data) else {
            return json!({
                "ok": false,
                "fallbackExternal": true,
                "externalUrl": nx_url,
                "modId": mod_id,
                "message": "Chưa nhập Nexus API Key (Premium) — đang mở trang tải Nexus Mods.",
            });
        };
        let image = mod_rec.get("imageUrl").and_then(|v| v.as_str()).map(String::from);
        let (t2, out2) = (title.clone(), out_dir.clone());
        match run_dl(|| {
            crate::workshopdl::download_nexus_mod_controlled(
                nx_id as u64,
                &key,
                &t2,
                image.as_deref(),
                &out2,
                Some(&dl_control),
            )
        }) {
            Ok(v) => v,
            Err(e) => {
                if dl_control.is_cancelled() || e == "cancelled" {
                    return super::err_vi("Đã hủy tải mod.");
                }
                if e.contains("NEXUS_PREMIUM_REQUIRED") {
                    return json!({
                        "ok": false,
                        "fallbackExternal": true,
                        "externalUrl": nx_url,
                        "modId": mod_id,
                        "message": "Tài khoản Nexus thường không hỗ trợ tải trực tiếp qua API — đang mở trang Nexus trên trình duyệt.",
                    });
                }
                if e.contains("NEXUS_KEY_REQUIRED") {
                    return json!({
                        "ok": false,
                        "fallbackExternal": true,
                        "externalUrl": nx_url,
                        "modId": mod_id,
                        "message": "Chưa nhập Nexus API Key — đang mở trang Nexus Mods.",
                    });
                }
                return super::err_vi(&format!("Tải mod Nexus thất bại: {}", e));
            }
        }
    };
    if !dl.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) || dl.get("filePath").and_then(|v| v.as_str()).is_none() {
        return super::err_vi(if gb_url.is_some() {
            "Không nhận được tệp mod từ GameBanana."
        } else {
            "Không nhận được tệp mod từ Nexus Mods."
        });
    }
    if dl_control.is_cancelled() {
        return super::err_vi("Đã hủy tải mod.");
    }
    drop(transfer_guard);

    let archive_path = PathBuf::from(dl["filePath"].as_str().unwrap());
    let file = dl["gbFile"].as_str().unwrap_or("");
    if file.is_empty() || dl["gbModId"] != source["id"]
        || (prev_live.is_some() && !identity::file_matches(&prev_rec, file))
        || identity::check_source(&dl, mod_rec).is_err() {
        return identity::blocked("file-mismatch");
    }
    let direct_extra = matches!(
        archive_path.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref(),
        Some("asi") | Some("lua") | Some("ini") | Some("dll")
    );

    let run = env.tx_run(&layout2);
    let lib = effective_library(env, &layout2);
    let ti = match TiEnv::new(&layout2.root, lib.clone(), run) {
        Ok(t) => t,
        Err(e) => {
            return mods_err_value(&e);
        }
    };

    let stage = match Scratch::new(&lib) {
        Ok(d) => d,
        Err(e) => return super::err_vi(&e.to_string()),
    };
    // Import to a private library, never to an existing folder. Validate one
    // complete PAK set before switching the library and registry together.
    let staged = match TiEnv::new(&layout2.root, stage.0.clone(), env.tx_run(&layout2)) {
        Ok(t) => t,
        Err(e) => return mods_err_value(&e),
    };
    let pak_err = if direct_extra || prev_kind == "extra" {
        None
    } else {
        staged.import(std::slice::from_ref(&archive_path), "payload", "", None, false).err()
    };
    if direct_extra || prev_kind == "extra" || pak_err.is_some() {
        if prev_live.is_some() { return identity::blocked("invalid-replacement"); }
        if let Some(e) = &pak_err {
            if !matches!(e, crate::mods::ModsError::Invalid(s) if s.starts_with("Không tìm thấy tệp mod (")) {
                return mods_err_value(e);
            }
        }
        // fallback: extra-mods install (asi/lua/dll/ini or non-pak archives)
        let res = match crate::writes::extra_install::install_extra_from_path(env, &archive_path, &title, auto_enable, Some(mod_id)) {
            Ok(v) => v,
            Err(e) => {
                // if pakErr exists and is NOT the generic no-pak error, it wins
                if let Some(pe) = &pak_err {
                    let pj = pe.to_json();
                    let msg = pj["message"].as_str().unwrap_or("").to_string();
                    let generic = msg.contains("Không tìm thấy tệp mod") || msg.contains("没有找到 Mod 文件");
                    if !generic {
                        return mods_err_value(pe);
                    }
                }
                return mods_err_value(&e);
            }
        };
        let item = res.get("item").cloned().unwrap_or(json!(null));
        // registry: kind extra
        let mut inst = read_json(&inst_file(&env.user_data), json!({}));
        inst[mod_id.to_string()] = json!({
            "version": mod_rec.get("version").and_then(|v| v.as_str()).unwrap_or("1.0"),
            "updatedAt": mod_rec.get("updatedAt").and_then(|v| v.as_str()).unwrap_or(""),
            "modName": item.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            "kind": "extra",
            "extraId": item.get("id").and_then(|v| v.as_str()).unwrap_or(""),
            "extraType": item.get("type").and_then(|v| v.as_str()).unwrap_or(""),
            "gbFile": dl.get("gbFile").and_then(|v| v.as_str()).unwrap_or(""),
            "installedAt": iso_now(),
        });
        let _ = write_json(&inst_file(&env.user_data), &inst);
        return json!({
            "ok": true,
            "updated": res.get("updated").and_then(|v| v.as_bool()).unwrap_or(false),
            "queued": res.get("queued").and_then(|v| v.as_bool()).unwrap_or(false),
            "installedInGame": game_running,
            "kind": "extra",
            "extraType": item.get("type").and_then(|v| v.as_str()).unwrap_or(""),
            "enabled": item.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false),
            "queue": super::engine::queuex::read_queue(&env.user_data),
            "modId": mod_id,
            "modName": item.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            "gbFile": dl.get("gbFile").and_then(|v| v.as_str()).unwrap_or(""),
            "conflicts": [],
            "installed": live_installed(env),
        });
    }

    let payload = stage.0.join("payload");
    let mut receipt = json!({
        "version": mod_rec["version"].as_str().unwrap_or("1.0"),
        "updatedAt": mod_rec["updatedAt"].as_str().unwrap_or(""),
        "modName": inst_name, "gbFile":file, "installedAt": iso_now(),
        "verifiedSource":source, "verifiedFile":file,
    });
    receipt["contentFingerprint"] = match identity::fingerprint(&payload) {
        Ok(fp) => fp,
        Err(e) => return identity::blocked(e),
    };
    if let Err(e) = identity::commit(env, &ti, mod_id, &payload, receipt, identity.as_ref()) {
        return e;
    }
    let live_extracted = game_running;
    // cover: write preview into the library mod folder
    if let Some(cp) = dl.get("coverPath").and_then(|v| v.as_str()) {
        let cpp = Path::new(cp);
        if cpp.is_file() {
            if let Ok(data) = std::fs::read(cpp) {
                if data.len() <= 8 * 1024 * 1024 {
                    let ext = if cp.to_lowercase().contains(".png") {
                        ".png"
                    } else if cp.to_lowercase().contains(".webp") {
                        ".webp"
                    } else {
                        ".jpg"
                    };
                    if let Some(it) = super::engine::scan_items(env).iter().find(|x| x.name == inst_name) {
                        let dir = if it.folder.is_empty() {
                            lib.join(&it.name)
                        } else {
                            lib.join(&it.folder).join(&it.name)
                        };
                        let _ = super::engine::atomic_write(&dir.join(format!("preview_SP{}", ext)), &data);
                    }
                }
            }
        }
    }

    // auto-enable
    let mut auto_enable_err = String::new();
    let mut queued_toggle = false;
    let cur = super::engine::scan_items(env).into_iter().find(|x| x.name == inst_name);
    let mut now_enabled = cur.as_ref().map(|c| c.enabled).unwrap_or(false);
    let game_running = env.game_running();
    if auto_enable {
        if game_running {
            // queue the enable for game exit
            match identity::toggle_op(env, mod_id, &inst_name, true) {
                Ok(op) => match super::engine::queuex::enqueue(&env.user_data, op, &env.clock) {
                    Ok(_) => queued_toggle = true,
                    Err(e) => auto_enable_err = e.to_string(),
                },
                Err(reason) => auto_enable_err = reason.to_string(),
            }
        } else if cur.is_some() && !now_enabled {
            let run2 = env.tx_run(&layout2);
            if let Ok(ti2) = TiEnv::new(&layout2.root, lib.clone(), run2) {
                match ti2.enable(&inst_name, None) {
                    Ok(()) => now_enabled = true,
                    Err(e) => {
                        auto_enable_err = e.to_json()["message"].as_str().unwrap_or("error").to_string();
                    }
                }
            }
        }
    }

    if !live_extracted {
        super::engine::remember_after(env, &layout2, "install", "", false, &[], std::slice::from_ref(&inst_name));
    }

    json!({
        "ok": true,
        "updated": prev_live.is_some(),
        "installedInGame": live_extracted,
        "queued": queued_toggle,
        "enabled": now_enabled,
        "autoEnableErr": auto_enable_err,
        "conflicts": [],
        "conflictAssets": [],
        "queue": super::engine::queuex::read_queue(&env.user_data),
        "modId": mod_id,
        "modName": inst_name,
        "gbFile": dl.get("gbFile").and_then(|v| v.as_str()).unwrap_or(""),
        "installed": live_installed(env),
    })
}

fn mods_err_value(e: &crate::mods::ModsError) -> Value {
    super::engine::mods_err(e)
}

/// silver:workshop-install channel entry — Electron validates `{modId: int>0,
/// autoEnable?}` with zod and resolves the record from the merged workshop cache
/// (`_wsMergedItems`); the record is never taken from the payload.
/// Oracle fallback chain shared by the workshop write consumers:
/// live in-memory snapshot ?? load(mode) — which restores the cache even when
/// the network refresh fails — ?? the post-restore snapshot ?? raw cache file.
fn ws_snap_chain(user_data: &std::path::Path) -> Option<serde_json::Value> {
    let cachef = user_data.join("silver-workshop-cache.json");
    crate::modcatalog::snapshot(&cachef)
        .or_else(|| crate::modcatalog::load(&cachef, "sync").ok().flatten())
        .or_else(|| crate::modcatalog::snapshot(&cachef))
        .or_else(|| crate::readers::read_json_file(&cachef))
}

pub fn workshop_install(env: &WriteEnv, args: &Value) -> Value {
    if let Some(raw) = args.get("expectedRoot") {
        let normalize = |value: &str| {
            let trimmed = value.trim();
            if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
                return None;
            }
            let normalized = trimmed.replace('\\', "/");
            let normalized = normalized.trim_end_matches('/');
            if normalized.is_empty() { None } else { Some(normalized.to_lowercase()) }
        };
        let expected = raw.as_str().and_then(|value| normalize(value));
        let current = env
            .game
            .as_ref()
            .and_then(|game| normalize(game.root.to_string_lossy().as_ref()));
        if expected.is_none() || current.is_none() || expected != current {
            return super::err_vi("expectedRoot does not match the selected game directory");
        }
    }
    let mod_id = args.get("modId").and_then(|v| v.as_i64()).filter(|x| *x > 0);
    let Some(mod_id) = mod_id else {
        return super::err_vi("modId: Invalid input: expected number, received undefined");
    };
    let auto_enable = args.get("autoEnable").and_then(|v| v.as_bool()).unwrap_or(false);
    let snap = ws_snap_chain(&env.user_data);
    let extra = crate::readers::read_json_file(&env.user_data.join("silver-workshop-extra-cache.json"));
    let items = crate::workshop::merge_and_overlay(snap, extra);
    let Some(mod_rec) = items.iter().find(|x| x.get("id").and_then(|v| v.as_i64()) == Some(mod_id)) else {
        return super::err_vi("Không tìm thấy mod trong kho. Hãy làm mới danh sách.");
    };
    ws_install_one(env, mod_rec, auto_enable)
}

// re-export for the scan payload helper used in flush

/// `silver:transfer` — numeric-only control/status projection for active workshop downloads.
pub fn transfer(req: &serde_json::Value) -> serde_json::Value {
    transferctl::handle(req)
}

/// `silver:workshop-auto-download` — candidate selection + sequential `_wsInstallOne` loop,
/// translated from Electron 1.7.6.11.
pub fn auto_download(env: &WriteEnv, args: &Value) -> Value {
    let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("updates").to_string();
    let limit = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(5).clamp(1, 60);
    let snap = ws_snap_chain(&env.user_data);
    let extra = crate::readers::read_json_file(&env.user_data.join("silver-workshop-extra-cache.json"));
    let items = crate::workshop::merge_and_overlay(snap.clone(), extra);
    let inst_map = live_installed(env);
    let base = |downloaded: i64, skipped: i64, failed: i64, errors: Value, total: i64, installed: Value, skipped_running: bool| {
        json!({
            "ok": true,
            "mode": mode,
            "skippedRunning": skipped_running,
            "downloaded": downloaded,
            "skipped": skipped,
            "failed": failed,
            "errors": errors,
            "total": total,
            "installed": installed,
        })
    };
    if items.is_empty() {
        return base(0, 0, 0, json!([]), 0, inst_map, false);
    }
    if mode == "installed-updates" && env.game_running() {
        return json!({
            "ok": true, "mode": mode, "skippedRunning": true,
            "downloaded": 0, "skipped": 0, "failed": 0, "total": 0,
            "installed": inst_map,
        });
    }
    let has_nx = nexus_key(&env.user_data).is_some();
    use super::engine::identity::is_outdated;
    let can_dl = |m: &Value| -> bool {
        gb_url_of(m).is_some() || (has_nx && m.get("nexusModId").and_then(|v| v.as_i64()).unwrap_or(0) != 0)
    };
    // live view: records of mods the user removed must not count as installed
    let inst_read = inst_map.clone();
    let needs = |m: &Value| -> bool {
        if m.get("dupOfModulus").and_then(|v| v.as_bool()).unwrap_or(false) {
            return false;
        }
        if !can_dl(m) {
            return false;
        }
        let id = m.get("id").and_then(|v| v.as_i64()).unwrap_or(0).to_string();
        let rec = inst_read.get(&id);
        match rec {
            None => true,
            Some(r) => is_outdated(m, Some(r)),
        }
    };
    let notice_ids: std::collections::HashSet<i64> = {
        let mut s = std::collections::HashSet::new();
        if let Some(n) = snap.as_ref().and_then(|v| v.get("notice")) {
            for k in ["added", "updated"] {
                if let Some(arr) = n.get(k).and_then(|v| v.as_array()) {
                    for x in arr {
                        if let Some(id) = x.get("id").and_then(|v| v.as_i64()) {
                            s.insert(id);
                        }
                    }
                }
            }
        }
        s
    };
    let mut cands: Vec<Value> = vec![];
    if mode == "installed-updates" {
        cands = items
            .iter()
            .filter(|m| {
                let id = m.get("id").and_then(|v| v.as_i64()).unwrap_or(0).to_string();
                can_dl(m) && is_outdated(m, inst_read.get(&id))
            })
            .cloned()
            .collect();
    } else if mode == "notice" {
        cands = items
            .iter()
            .filter(|m| notice_ids.contains(&m.get("id").and_then(|v| v.as_i64()).unwrap_or(0)) && needs(m))
            .cloned()
            .collect();
    } else if mode == "updates" {
        cands = items
            .iter()
            .filter(|m| notice_ids.contains(&m.get("id").and_then(|v| v.as_i64()).unwrap_or(0)) && needs(m))
            .cloned()
            .collect();
        if cands.is_empty() {
            let mut all: Vec<Value> = items.iter().filter(|m| needs(m)).cloned().collect();
            all.sort_by(|x, y| {
                let xu = x.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                let yu = y.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                yu.cmp(xu).then(
                    y.get("id").and_then(|v| v.as_i64()).unwrap_or(0)
                        .cmp(&x.get("id").and_then(|v| v.as_i64()).unwrap_or(0)),
                )
            });
            cands = all.into_iter().take(limit as usize).collect();
        }
    } else {
        cands = items.iter().filter(|m| needs(m)).cloned().collect();
    }
    let total = cands.len() as i64;
    let mut downloaded = 0i64;
    let mut skipped = 0i64;
    let mut failed = 0i64;
    let mut errors: Vec<Value> = vec![];
    let mut last_inst = inst_map;
    for m in &cands {
        let r = ws_install_one(env, m, false);
        if r.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            downloaded += 1;
            if let Some(inst) = r.get("installed") {
                last_inst = inst.clone();
            }
        } else if r.get("fallbackExternal").and_then(|v| v.as_bool()).unwrap_or(false) {
            skipped += 1;
        } else {
            failed += 1;
            let em = r
                .pointer("/error/message/en")
                .or_else(|| r.pointer("/error/message/zh"))
                .and_then(|v| v.as_str())
                .or_else(|| r.get("message").and_then(|v| v.as_str()))
                .unwrap_or("install failed")
                .chars()
                .take(140)
                .collect::<String>();
            errors.push(json!({
                "id": m.get("id").and_then(|v| v.as_i64()).unwrap_or(0),
                "name": m.get("nameEn").or_else(|| m.get("name")).and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("#{}", m.get("id").and_then(|v| v.as_i64()).unwrap_or(0))),
                "message": em,
            }));
        }
    }
    base(downloaded, skipped, failed, json!(errors), total, last_inst, false)
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(root: &Path) -> std::io::Result<Self> {
        if crate::mods::has_reparse_ancestor_or_target(root) {
            return Err(std::io::Error::other("unsafe workshop directory"));
        }
        std::fs::create_dir_all(root)?;
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let p = root.join(format!(".sp-ws-{}-{n}", std::process::id()));
        std::fs::create_dir(&p)?;
        Ok(Self(p))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if !crate::mods::has_reparse_ancestor_or_target(&self.0) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod wsinstall_lookup_tests {
    #[test]
    fn merged_lookup_finds_gb_item() {
        let extra: serde_json::Value = serde_json::from_str(r####"{"ok": true, "syncedAt": "2026-01-01T00:00:00Z", "gamebanana": [{"id": 100555001, "kind": "pak", "gameId": "silver-palace", "catalogSource": "gamebanana", "gbModId": 555001, "gbModUrl": "https://gamebanana.com/mods/555001", "name": "GB Fixture Mod", "nameEn": "GB Fixture Mod", "characterName": "", "characterAliases": [], "author": "fixture", "description": "", "descriptionEn": "", "version": "1", "gameVersion": "v1.0", "imageUrl": "", "images": [], "tags": [{"name": "fixture", "nameEn": "fixture"}], "downloadCount": 0, "updatedAt": "", "fileSize": 397, "hasDirectInstall": true, "pageUrl": "https://gamebanana.com/mods/555001", "sources": [{"id": "gamebanana", "label": "GameBanana", "url": "https://gamebanana.com/mods/555001"}]}], "nexus": []}"####).unwrap();
        let items = crate::workshop::merge_and_overlay(None, Some(extra));
        let hit = items.iter().find(|x| x.get("id").and_then(|v| v.as_i64()) == Some(100555001));
        assert!(hit.is_some(), "item must be found; items: {}", items.len());
    }
}
