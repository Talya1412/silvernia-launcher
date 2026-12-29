//! silver:backup-* channels — translated from the Electron `_bk*` block.
//! Snapshots of game/userData config files under <userData>/snapshots/<id>/.
use super::{read_json, write_json};
use crate::readers::Ctx;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub fn backup_root(ctx: &Ctx) -> PathBuf {
    ctx.user_data.join("snapshots")
}

/// Electron regex: /^backup-[0-9A-Za-z_-]{6,48}$/
fn id_ok(id: &str) -> bool {
    if !id.starts_with("backup-") {
        return false;
    }
    let rest = &id[7..];
    (6..=48).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

struct Target {
    key: &'static str,
    path: PathBuf,
    rel: &'static str,
}

/// `_bkTargets(gameDir)` — game config files (when a game is selected) plus the
/// three userData mod-state files.
fn targets(ctx: &Ctx) -> Vec<Target> {
    let mut out = Vec::new();
    if let Some(g) = &ctx.game {
        let cfg = g.root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        let w64 = g.bin_dir.clone();
        out.push(Target { key: "engine", path: cfg.join("Engine.ini"), rel: "game/Engine.ini" });
        out.push(Target { key: "gus", path: cfg.join("GameUserSettings.ini"), rel: "game/GameUserSettings.ini" });
        out.push(Target { key: "reshade", path: w64.join("ReShade.ini"), rel: "win64/ReShade.ini" });
        out.push(Target { key: "mfg", path: w64.join("MFGAdaUnlock.ini"), rel: "win64/MFGAdaUnlock.ini" });
        out.push(Target { key: "freecam", path: w64.join("ue4ss").join("Mods").join("FreeCamDither").join("freecam.ini"), rel: "win64/freecam.ini" });
        out.push(Target { key: "keys", path: w64.join("ue4ss").join("Mods").join("AutoReload").join("keys.txt"), rel: "win64/keys.txt" });
    }
    out.push(Target { key: "ws_inst", path: ctx.user_data.join("silver-workshop-installed.json"), rel: "userdata/silver-workshop-installed.json" });
    out.push(Target { key: "ws_extra", path: ctx.user_data.join("silver-extra-mods.json"), rel: "userdata/silver-extra-mods.json" });
    out.push(Target { key: "ws_queue", path: ctx.user_data.join("silver-mod-queue.json"), rel: "userdata/silver-mod-queue.json" });
    out
}

fn sha256_hex(buf: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(buf);
    hex_lower(&h.finalize())
}

fn hex_lower(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

/// `_bkMakeId`: backup-YYYYMMDD-HHMMSS in LOCAL time, numeric suffix on collision.
fn make_id(root: &Path) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    // local time: use the same civil conversion but apply the system local offset.
    // Windows local offset is read once via time crate-free approach: use `time` if
    // available; fallback to UTC. The id only needs to be unique+sorted; Electron
    // uses local time. We compute the local offset from the OS.
    let local = now + local_offset_seconds();
    let days = local.div_euclid(86400);
    let rem = local.rem_euclid(86400);
    let (y, m, d) = super::queue::iso_from_unix_civil(days);
    let base = format!(
        "backup-{:04}{:02}{:02}-{:02}{:02}{:02}",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    );
    let mut id = base.clone();
    let mut k = 1;
    while root.join(&id).exists() {
        k += 1;
        id = format!("{}-{}", base, k);
    }
    id
}

#[cfg(target_os = "windows")]
fn local_offset_seconds() -> i64 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    unsafe {
        let mut tzi: TIME_ZONE_INFORMATION = std::mem::zeroed();
        let r = GetTimeZoneInformation(&mut tzi);
        // Bias is minutes to ADD to local to get UTC, so local = utc - bias*60.
        // When in daylight time, DaylightBias applies as well.
        let mut bias = tzi.Bias;
        if r == 2 {
            bias += tzi.DaylightBias;
        } else if r == 1 {
            bias += tzi.StandardBias;
        }
        -(bias as i64) * 60
    }
}

#[cfg(not(target_os = "windows"))]
fn local_offset_seconds() -> i64 {
    0
}

/// `_bkCreate` — copies every existing target file into the snapshot, then the
/// manifest. `enabled_mods` is supplied by the caller (tI list of enabled names)
/// so this module stays independent of the mod engine wiring.
pub fn create(ctx: &Ctx, label: &str, enabled_mods: Vec<String>) -> Result<Value, String> {
    let root = backup_root(ctx);
    if crate::mods::has_reparse_ancestor_or_target(&root) {
        return Err("Refusing to create backup inside symlink or reparse point.".into());
    }
    let id = make_id(&root);
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    let mut total_bytes: u64 = 0;
    for tg in targets(ctx) {
        let buf = match std::fs::read(&tg.path) {
            Ok(b) => b,
            Err(_) => continue,
        };
        let dst = dir.join(tg.rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Some(p) = dst.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::write(&dst, &buf).map_err(|e| e.to_string())?;
        total_bytes += buf.len() as u64;
        files.push(json!({
            "key": tg.key,
            "rel": tg.rel,
            "size": buf.len(),
            "sha256": sha256_hex(&buf),
        }));
    }
    let label = {
        let t = label.trim();
        let cut: String = t.chars().take(80).collect();
        if cut.is_empty() { "Bản sao lưu nhanh".to_string() } else { cut }
    };
    let manifest = json!({
        "id": id,
        "label": label,
        "createdAt": super::queue::iso_now(),
        "gameDir": ctx.game.as_ref().map(|g| g.root.to_string_lossy().to_string()).unwrap_or_default(),
        "fileCount": files.len(),
        "totalBytes": total_bytes,
        "enabledModCount": enabled_mods.len(),
        "enabledMods": enabled_mods,
        "files": files,
    });
    write_json(&dir.join("manifest.json"), &manifest).map_err(|e| e.to_string())?;
    Ok(manifest)
}

pub fn list(ctx: &Ctx) -> Vec<Value> {
    let root = backup_root(ctx);
    let ents = match std::fs::read_dir(&root) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };
    let mut out = Vec::new();
    for ent in ents.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if !ent.file_type().map(|t| t.is_dir()).unwrap_or(false) || !id_ok(&name) {
            continue;
        }
        let mf = read_json(&ent.path().join("manifest.json"), Value::Null);
        if mf.get("id").is_some() {
            out.push(mf);
        }
    }
    out.sort_by(|a, b| {
        let ka = a.get("createdAt").and_then(|v| v.as_str()).unwrap_or("");
        let kb = b.get("createdAt").and_then(|v| v.as_str()).unwrap_or("");
        kb.cmp(ka)
    });
    out
}

/// silver:backup-create
pub fn backup_create(ctx: &Ctx, args: &Value, enabled_mods: Vec<String>) -> Value {
    let label = args.get("label").and_then(|v| v.as_str()).unwrap_or("");
    match create(ctx, label, enabled_mods) {
        Ok(mf) => json!({
            "ok": true,
            "created": mf,
            "dir": backup_root(ctx).to_string_lossy(),
            "items": list(ctx),
        }),
        Err(e) => super::err_vi(&e),
    }
}

/// silver:backup-restore — verify sha256 of every manifest file first, make a
/// safety snapshot, then write files back and reconcile enabled mods.
/// `toggle` is the injected mod-toggle operation (name, enabled) so the module
/// stays engine-independent; errors inside it are swallowed exactly like Electron.
pub fn backup_restore<F, G>(ctx: &Ctx, args: &Value, game_running: bool, enabled_mods_now: Vec<(String, bool)>, mut toggle: F, safety_enabled: G) -> Value
where
    F: FnMut(&str, bool),
    G: FnOnce() -> Vec<String>,
{
    let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if !id_ok(id) {
        return super::err_vi("Mã bản sao lưu không hợp lệ.");
    }
    if ctx.game.is_none() {
        return super::err_vi("Hãy chọn thư mục game Silver Palace trước.");
    }
    if game_running {
        return super::err_vi("Hãy thoát hẳn Silver Palace trước khi khôi phục cấu hình.");
    }
    let dir = backup_root(ctx).join(id);
    if crate::mods::has_reparse_ancestor_or_target(&dir) {
        return super::err_vi("Mã bản sao lưu không hợp lệ.");
    }
    let mf = read_json(&dir.join("manifest.json"), Value::Null);
    if mf.get("files").and_then(|v| v.as_array()).is_none() {
        return super::err_vi("Không đọc được manifest bản sao lưu.");
    }
    let files = mf["files"].as_array().unwrap();
    let mut verified: Vec<(String, String, Vec<u8>)> = Vec::new();
    for f in files {
        let rel = f.get("rel").and_then(|v| v.as_str()).unwrap_or("");
        // reject manifest rel paths that escape the snapshot directory
        let safe_rel = match crate::mods::sanitize_rel(rel) {
            Ok(p) => p,
            Err(_) => return super::err_vi(&format!("Đường dẫn tệp sao lưu không hợp lệ: {}", rel)),
        };
        let fp = dir.join(&safe_rel);
        if crate::mods::has_reparse_ancestor_or_target(&fp) {
            return super::err_vi(&format!("Đường dẫn tệp sao lưu không hợp lệ: {}", rel));
        }
        let buf = match std::fs::read(&fp) {
            Ok(b) => b,
            Err(_) => return super::err_vi(&format!("Thiếu tệp trong bản sao lưu: {}", rel)),
        };
        if let Some(want) = f.get("sha256").and_then(|v| v.as_str()) {
            if sha256_hex(&buf) != want {
                return super::err_vi(&format!("Tệp sao lưu bị hỏng (sai SHA-256): {}", rel));
            }
        }
        verified.push((f.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string(), rel.to_string(), buf));
    }
    let safety = match create(ctx, "Tự sao lưu trước khi khôi phục", safety_enabled()) {
        Ok(m) => m,
        Err(e) => return super::err_vi(&e),
    };
    let by_key: std::collections::HashMap<String, PathBuf> =
        targets(ctx).into_iter().map(|t| (t.key.to_string(), t.path)).collect();
    let mut restored_files = 0;
    for (key, _rel, buf) in &verified {
        let dst = match by_key.get(key) {
            Some(d) => d,
            None => continue,
        };
        if let Some(p) = dst.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        if std::fs::write(dst, buf).is_ok() {
            restored_files += 1;
        }
    }
    let mut toggled_on = 0;
    let mut toggled_off = 0;
    let mut missing_mods: Vec<String> = Vec::new();
    if let Some(want_arr) = mf.get("enabledMods").and_then(|v| v.as_array()) {
        let want: std::collections::HashSet<String> =
            want_arr.iter().filter_map(|x| x.as_str().map(|s| s.to_lowercase())).collect();
        let have: std::collections::HashSet<String> = enabled_mods_now.iter().map(|(n, _)| n.to_lowercase()).collect();
        for (name, enabled) in &enabled_mods_now {
            let should_on = want.contains(&name.to_lowercase());
            if *enabled != should_on {
                toggle(name, should_on);
                if should_on {
                    toggled_on += 1;
                } else {
                    toggled_off += 1;
                }
            }
        }
        for nm in want_arr.iter().filter_map(|x| x.as_str()) {
            if !have.contains(&nm.to_lowercase()) {
                missing_mods.push(nm.to_string());
            }
        }
    }
    json!({
        "ok": true,
        "id": id,
        "restoredFiles": restored_files,
        "safetyId": safety["id"],
        "toggledOn": toggled_on,
        "toggledOff": toggled_off,
        "missingMods": missing_mods,
        "items": list(ctx),
    })
}

/// silver:backup-delete — Electron uses fs.rm recursive force (NOT the recycle bin).
pub fn backup_delete(ctx: &Ctx, args: &Value) -> Value {
    let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if !id_ok(id) {
        return super::err_vi("Mã bản sao lưu không hợp lệ.");
    }
    let target = backup_root(ctx).join(id);
    // Never follow junctions/symlinks here: a crafted snapshot directory pointing
    // outside the backup root would turn delete into an arbitrary directory wipe.
    if crate::mods::has_reparse_ancestor_or_target(&target) {
        return super::err_vi("Mã bản sao lưu không hợp lệ.");
    }
    let _ = crate::mods::tx::safe_remove_entry(&target);
    json!({ "ok": true, "items": list(ctx) })
}

pub fn backup_id_is_valid(id: &str) -> bool {
    id_ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tctx() -> (PathBuf, Ctx) {
        let dir = std::env::temp_dir().join(format!("sln-bktest-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()));
        let gdir = dir.join("game");
        let cfg = gdir.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::write(cfg.join("Engine.ini"), b"[sec]\na=1\n").unwrap();
        let w64 = gdir.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&w64).unwrap();
        std::fs::write(w64.join("ReShade.ini"), b"reshade").unwrap();
        let ud = dir.join("ud");
        std::fs::create_dir_all(&ud).unwrap();
        std::fs::write(ud.join("silver-workshop-installed.json"), b"{}").unwrap();
        let ctx = Ctx {
            user_data: ud,
            game: Some(crate::game::GameLayout { root: gdir.clone(), exe: gdir.join("SilverPalaceClient.exe"), bin_dir: w64, launcher: None }),
        };
        (dir, ctx)
    }

    #[test]
    fn create_list_delete_roundtrip() {
        let (dir, ctx) = tctx();
        let mf = create(&ctx, "", vec!["Alpha".into()]).unwrap();
        assert!(mf["id"].as_str().unwrap().starts_with("backup-"));
        assert_eq!(mf["label"], "Bản sao lưu nhanh");
        assert_eq!(mf["fileCount"].as_u64().unwrap(), 3, "engine+reshade+ws_inst present");
        let items = list(&ctx);
        assert_eq!(items.len(), 1);
        let res = backup_delete(&ctx, &json!({"id": mf["id"].as_str().unwrap()}));
        assert_eq!(res["ok"], true);
        assert!(list(&ctx).is_empty());
        assert!(backup_delete(&ctx, &json!({"id": "../evil"}))["ok"] == false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_verifies_sha_and_restores() {
        let (dir, ctx) = tctx();
        let mf = create(&ctx, "x", vec![]).unwrap();
        let id = mf["id"].as_str().unwrap().to_string();
        // modify the live Engine.ini, then restore
        let engine = ctx.game.as_ref().unwrap().root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient").join("Engine.ini");
        std::fs::write(&engine, b"changed").unwrap();
        let res = backup_restore(&ctx, &json!({"id": id}), false, vec![], |_, _| {}, Vec::new);
        assert_eq!(res["ok"], true, "{}", res);
        assert_eq!(std::fs::read(&engine).unwrap(), b"[sec]\na=1\n");
        assert!(res["safetyId"].as_str().unwrap().starts_with("backup-"));
        // corrupt one backup file -> refuse before any restore
        let mf2 = create(&ctx, "y", vec![]).unwrap();
        let id2 = mf2["id"].as_str().unwrap().to_string();
        let bf = backup_root(&ctx).join(&id2).join("game").join("Engine.ini");
        std::fs::write(&bf, b"corrupt").unwrap();
        std::fs::write(&engine, b"changed2").unwrap();
        let res = backup_restore(&ctx, &json!({"id": id2}), false, vec![], |_, _| {}, Vec::new);
        assert_eq!(res["ok"], false);
        assert_eq!(std::fs::read(&engine).unwrap(), b"changed2", "nothing restored on corruption");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn id_validation() {
        assert!(backup_id_is_valid("backup-20240101-123456"));
        assert!(!backup_id_is_valid("backup-"));
        assert!(!backup_id_is_valid("backup-../../../etc"));
        assert!(!backup_id_is_valid("xbackup-20240101"));
    }

    #[test]
    fn restore_rejects_manifest_path_traversal() {
        let (dir, ctx) = tctx();
        let mf = create(&ctx, "t", vec![]).unwrap();
        let id = mf["id"].as_str().unwrap().to_string();
        // plant a secret OUTSIDE the snapshot and point the Engine.ini entry at it
        let secret = dir.join("secret.ini");
        std::fs::write(&secret, b"TOP_SECRET").unwrap();
        let mpath = backup_root(&ctx).join(&id).join("manifest.json");
        let mut mval: Value = serde_json::from_str(&std::fs::read_to_string(&mpath).unwrap()).unwrap();
        if let Some(files) = mval.get_mut("files").and_then(|v| v.as_array_mut()) {
            for f in files.iter_mut() {
                if f.get("key").and_then(|v| v.as_str()) == Some("engine") {
                    f["rel"] = serde_json::json!("../../../secret.ini");
                    f["sha256"] = serde_json::json!(sha256_hex(b"TOP_SECRET"));
                }
            }
        }
        std::fs::write(&mpath, serde_json::to_string(&mval).unwrap()).unwrap();
        let engine = ctx.game.as_ref().unwrap().root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient").join("Engine.ini");
        std::fs::write(&engine, b"live_untouched").unwrap();
        let res = backup_restore(&ctx, &json!({"id": id}), false, vec![], |_, _| {}, Vec::new);
        assert_eq!(res["ok"], false, "traversal rel must be rejected: {}", res);
        assert_eq!(std::fs::read(&engine).unwrap(), b"live_untouched", "live file never overwritten");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
