//! Wiring of the Everlight `sp:toolbox:mods` actions (loader / autoReload /
//! hotReload / liveSync / liveKeys) — orchestration order translated from the
//! tI dispatch in the 1.7.6.11 bundle (ti_dispatch.txt extraction):
//!   autoReload: rememberAutoReload -> disable: nA() (liveSync off, hot off);
//!               enable: loader present? wB full install; restore pref on error
//!   liveSync:   requires hot enabled + payload intact -> kg with key save/restore
//!   hotReload:  symlink/not-installed/integrity gates -> Aa / nA
//!   loader:     enable: mkdir deployed dir + wB (+ hot state refresh);
//!               disable: hot on -> nA first, then Ue(false)
//!   liveKeys:   validate -> OM when enabled; damaged/update -> state error

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::mods::everlight as ev;
use crate::mods::{ModsError, ModsResult};
use super::engine::{mods_err, scan_list_payload, WriteEnv};
use crate::mods::plan::GameLayout2;

pub(super) fn resources() -> ModsResult<ev::Resources> {
    let base = crate::status::resources_dir()
        .ok_or_else(|| ModsError::Invalid("resources dir unavailable".into()))?;
    // dev layout: <exe>/resources with silver/ beneath; repo layout points
    // SILVERNIA_RESOURCES at the resources root directly.
    let root = if base.join("silver").join("mod-loader").is_dir() {
        base.join("silver")
    } else {
        base
    };
    Ok(ev::Resources { root })
}

fn coded_err(e: &ModsError) -> Value {
    mods_err(e)
}

// ---- per-game settings persistence (Electron `I` = YE settings store) ----

fn mp_file(env: &WriteEnv) -> Option<PathBuf> {
    let game = env.game.as_ref()?;
    let dir = env.user_data.join("silver-mod-paths");
    let key = game.root.to_string_lossy().to_lowercase().replace('/', "\\");
    let hash = crate::status::sha256_bytes(key.as_bytes());
    Some(dir.join(format!("{}.json", hash)))
}

pub fn remember_auto_reload(env: &WriteEnv, enabled: bool) {
    if let Some(f) = mp_file(env) {
        let path = PathBuf::from(format!("{}.auto-reload", f.to_string_lossy()));
        crate::mods::modpaths::write_json_atomic(&path, &json!(enabled));
    }
}

pub fn auto_reload_pref(env: &WriteEnv) -> bool {
    if let Some(f) = mp_file(env) {
        let path = PathBuf::from(format!("{}.auto-reload", f.to_string_lossy()));
        if let Ok(s) = std::fs::read_to_string(&path) {
            return s.trim() == "true";
        }
    }
    true
}

pub fn remember_live_keys(env: &WriteEnv, keys: &Value) {
    if let Some(f) = mp_file(env) {
        let path = PathBuf::from(format!("{}.live-keys", f.to_string_lossy()));
        // Electron stores ji.parse(keys): ashleyReturn is absent unless provided.
        let mut obj = serde_json::Map::new();
        if let Some(t) = keys.get("toggle") {
            obj.insert("toggle".into(), t.clone());
        }
        if let Some(r) = keys.get("reload") {
            obj.insert("reload".into(), r.clone());
        }
        match keys.get("ashleyReturn") {
            Some(Value::Null) | None => {}
            Some(a) => {
                obj.insert("ashleyReturn".into(), a.clone());
            }
        }
        crate::mods::modpaths::write_json_atomic(&path, &Value::Object(obj));
    }
}

pub fn saved_live_keys(env: &WriteEnv) -> Option<Value> {
    let f = mp_file(env)?;
    let path = PathBuf::from(format!("{}.live-keys", f.to_string_lossy()));
    let v = crate::readers::read_json_file(&path)?;
    let toggle = v.get("toggle").and_then(|x| x.as_str())?;
    let reload = v.get("reload").and_then(|x| x.as_str())?;
    if toggle == reload {
        return None;
    }
    Some(json!({"toggle": toggle, "reload": reload}))
}

/// `nA` — disable hot mode fully: liveSync off first (when AutoReload present),
/// then Aa(false); re-enable liveSync when the hot toggle fails.
fn hot_disable_full(env: &WriteEnv, layout: &GameLayout2, res: &ev::Resources) -> ModsResult<()> {
    let bin = ev::bin_dir(&layout.root);
    let run = env.tx_run(layout);
    let ar = ev::autoreload_present(&bin);
    if ar {
        live_sync_apply(env, layout, res, false)?;
    }
    match ev::hot_toggle(&run, &layout.root, res, false) {
        Ok(()) => Ok(()),
        Err(e) => {
            if ar {
                let _ = live_sync_apply(env, layout, res, true);
            }
            Err(e)
        }
    }
}

/// `T` — kg wrapper with live-key save/restore.
fn live_sync_apply(env: &WriteEnv, layout: &GameLayout2, res: &ev::Resources, enable: bool) -> ModsResult<()> {
    let bin = ev::bin_dir(&layout.root);
    let run = env.tx_run(layout);
    if !enable && ev::autoreload_present(&bin) {
        if let Ok((toggle, reload, ashley)) = ev::live_keys_read(&bin) {
            remember_live_keys(env, &json!({"toggle": toggle, "reload": reload, "ashleyReturn": ashley}));
        }
    }
    ev::live_sync(&run, &layout.root, res, enable)?;
    if enable {
        if let Some(saved) = saved_live_keys(env) {
            let t = saved.get("toggle").and_then(|x| x.as_str()).unwrap_or("F12");
            let r = saved.get("reload").and_then(|x| x.as_str()).unwrap_or("F10");
            let a = saved.get("ashleyReturn").and_then(|x| x.as_str()).map(|s| s.to_string());
            let ar = a.as_deref();
            if ev::autoreload_state(&bin, res) == "enabled" {
                let _ = ev::live_keys_write(&run, &bin, res, t, r, ar);
            }
        }
    }
    Ok(())
}

/// The action handler — returns Some(payload) when the action was handled here.
pub fn everlight_action(env: &WriteEnv, layout: &GameLayout2, action: &str, args: &Value) -> Option<Value> {
    if !matches!(action, "loader" | "autoReload" | "hotReload" | "liveSync" | "liveKeys") {
        return None;
    }
    Some(dispatch(env, layout, action, args))
}

fn dispatch(env: &WriteEnv, layout: &GameLayout2, action: &str, args: &Value) -> Value {
    let res = match resources() {
        Ok(r) => r,
        Err(e) => return mods_err(&e),
    };
    let enabled = args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
    let bin = ev::bin_dir(&layout.root);
    if crate::writes::separation::separated(&layout.root)
        && matches!(action, "loader" | "autoReload" | "hotReload" | "liveSync")
    {
        return mods_err(&ev::separated_incompatible_error());
    }
    let result: ModsResult<()> = (|| {
        match action {
            "liveKeys" => {
                let keys = args.get("keys").cloned().unwrap_or(json!({}));
                let toggle = keys.get("toggle").and_then(|x| x.as_str()).unwrap_or("");
                let reload = keys.get("reload").and_then(|x| x.as_str()).unwrap_or("");
                let ashley_v = keys.get("ashleyReturn");
                let ashley = match ashley_v {
                    Some(Value::Bool(true)) => Some("ashley"),
                    Some(Value::String(s)) if s == "local" => Some("local"),
                    _ => None,
                };
                // Electron: `if state==="enabled" await OM(keys); else if (!I ||
                // state==="damaged" || state==="update") throw` — a missing/not-deployed
                // autoreload does NOT throw; the keys are only remembered.
                let state = ev::autoreload_state(&bin, &res);
                if crate::writes::separation::separated(&layout.root) && state != "available" {
                    return Err(ev::separated_incompatible_error());
                }
                if state == "enabled" {
                    let run = env.tx_run(layout);
                    ev::live_keys_write(&run, &bin, &res, toggle, reload, ashley)?;
                } else if state == "damaged" || state == "update" {
                    return Err(ModsError::Coded {
                        code: "state".into(),
                        zh: "请退出游戏后检查或更新自动重载组件。".into(),
                        en: "Hãy thoát game rồi kiểm tra hoặc cập nhật tự động nạp nóng.".into(),
                    });
                }
                remember_live_keys(env, &json!({"toggle": toggle, "reload": reload, "ashleyReturn": ashley_v}));
                Ok(())
            }
            "autoReload" => {
                let prev = auto_reload_pref(env);
                remember_auto_reload(env, enabled);
                let r = (|| {
                    if !enabled && ev::hot_enabled(&layout.root)? {
                        hot_disable_full(env, layout, &res)?;
                    }
                    if enabled {
                        let run = env.tx_run(layout);
                        // loader present? then full wB install
                        if ev::manifest_state(&bin.join(ev::loader_folder(ev::autoreload_present(&bin)))).is_some()
                            || ev::loader_deploy(&run, &layout.root, &res, true)?
                        {
                            ev::install_loader(&run, &layout.root, &res, true)?;
                        }
                    }
                    Ok(())
                })();
                if r.is_err() {
                    remember_auto_reload(env, prev);
                }
                r
            }
            "liveSync" => {
                if enabled {
                    let hot = ev::hot_enabled(&layout.root)?;
                    if !hot {
                        return Err(ModsError::Coded {
                            code: "state".into(),
                            zh: "请先开启外观热加载并检查组件。".into(),
                            en: "Hãy bật mod ngoại hình trực tiếp và kiểm tra thành phần trước.".into(),
                        });
                    }
                    ev::load_hot_payload(&res)?;
                }
                live_sync_apply(env, layout, &res, enabled)
            }
            "hotReload" => {
                if enabled {
                    // symlink gate
                    let paks = ev::project_dir(&layout.root).join("Content").join("Paks");
                    if crate::mods::is_reparse_point(&paks.join(ev::PAKS_AURORA)) {
                        return Err(ModsError::Coded {
                            code: "conflict".into(),
                            zh: "热重载目录是外部链接，已保留链接和文件。请继续使用普通模式。".into(),
                            en: "Thư mục nạp nóng là liên kết ngoài nên đã giữ nguyên. Hãy tiếp tục dùng chế độ thường.".into(),
                        });
                    }
                    let run = env.tx_run(layout);
                    if !ev::loader_deploy(&run, &layout.root, &res, true)? {
                        return Err(ModsError::Coded {
                            code: "not-installed".into(),
                            zh: "请先开启「使用 Mod」。".into(),
                            en: "Hãy bật Dùng mod trước.".into(),
                        });
                    }
                    if !ev::verify_loader(&layout.root, &bin, &res) {
                        return Err(ModsError::Coded {
                            code: "integrity".into(),
                            zh: "加载器不完整或需要更新，请从工具箱启动一次游戏，退出后重试。".into(),
                            en: "Trình nạp mod chưa đủ hoặc đã cũ. Hãy mở game từ launcher một lần, thoát ra rồi thử lại.".into(),
                        });
                    }
                    ev::hot_toggle(&run, &layout.root, &res, true)
                } else {
                    hot_disable_full(env, layout, &res)
                }
            }
            "loader" => {
                let run = env.tx_run(layout);
                if enabled {
                    // mkdir the deployed pak dir first (Electron does)
                    let hot = ev::hot_enabled(&layout.root)?;
                    let paks = ev::project_dir(&layout.root).join("Content").join("Paks");
                    let dir = paks.join(if hot { ev::PAKS_AURORA } else { ev::PAKS_NORMAL });
                    let _ = std::fs::create_dir_all(&dir);
                    let pref = auto_reload_pref(env);
                    ev::install_loader(&run, &layout.root, &res, pref)?;
                    // K(): bundled Anti-Dither injection — failure is non-fatal
                    // (Electron logs and continues).
                    if let Ok(ti) = crate::writes::engine::ti_env_pub(env, layout) {
                        let run2 = env.tx_run(layout);
                        // failure is non-fatal in Electron (console.warn only)
                        let _ = crate::mods::antidither::inject(&ti, &run2, &res);
                    }
                    Ok(())
                } else {
                    if ev::hot_enabled(&layout.root)? {
                        hot_disable_full(env, layout, &res)?;
                    }
                    ev::loader_deploy(&run, &layout.root, &res, false).map(|_| ())
                }
            }
            _ => Ok(()),
        }
    })();
    match result {
        Ok(()) => {
            // Electron persists the per-game enabled/order settings after every
            // successful mods action (I.remember inside the scan flow) — the
            // loader/autoReload paths create `.enabled` too.
            // liveKeys does not touch the enabled/order settings in Electron
            // (only loader/autoreload/hotreload flows persist them).
            if action != "liveKeys" {
                crate::writes::engine::remember_after(env, layout, action, "", false, &[], &[]);
            }
            scan_list_payload(env)
        }
        Err(e) => coded_err(&e),
    }
}

pub fn path_join_ascii(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split('/') {
        p = p.join(part);
    }
    p
}

// ---------- tests: per-game prefs / live keys / action gating ----------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::RecordingHost;
    use crate::readers::Ctx;

    fn mkenv(dir: &Path) -> (WriteEnv<'static>, GameLayout2) {
        let host: &'static RecordingHost = Box::leak(Box::new(RecordingHost::new()));
        let root = dir.join("game");
        let bin = root.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(root.join("SilverPalaceClient.exe"), b"fake").unwrap();
        let game = crate::game::GameLayout {
            bin_dir: bin.clone(),
            exe: root.join("SilverPalaceClient.exe"),
            root: root.clone(),
            launcher: None,
        };
        let ctx = Ctx { user_data: dir.join("ud"), game: Some(game) };
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        let env = WriteEnv::new(&ctx, host);
        (env, GameLayout2 { root, bin_dir: bin })
    }

    #[test]
    fn auto_reload_pref_defaults_true_and_roundtrips() {
        let dir = crate::testutil::unique_dir("evwire-ar");
        let (env, _) = mkenv(&dir);
        assert!(auto_reload_pref(&env), "default is true");
        remember_auto_reload(&env, false);
        assert!(!auto_reload_pref(&env), "false persisted");
        remember_auto_reload(&env, true);
        assert!(auto_reload_pref(&env), "true persisted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn live_keys_roundtrip_drops_null_ashley_and_rejects_duplicate_keys() {
        let dir = crate::testutil::unique_dir("evwire-keys");
        let (env, _) = mkenv(&dir);
        assert!(saved_live_keys(&env).is_none(), "nothing saved initially");

        remember_live_keys(&env, &json!({"toggle": "F12", "reload": "F10", "ashleyReturn": null}));
        let saved = saved_live_keys(&env).expect("keys saved");
        assert_eq!(saved["toggle"], "F12");
        assert_eq!(saved["reload"], "F10");

        // persisted file drops the null ashleyReturn entirely (Electron ji.parse semantics)
        let f = mp_file(&env).expect("mp file");
        let path = PathBuf::from(format!("{}.live-keys", f.to_string_lossy()));
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("ashleyReturn"), "null ashley dropped: {}", raw);

        // same key for toggle+reload is rejected by saved_live_keys
        remember_live_keys(&env, &json!({"toggle": "F10", "reload": "F10"}));
        assert!(saved_live_keys(&env).is_none(), "duplicate keys rejected");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn everlight_action_ignores_non_everlight_actions_and_path_join_ascii() {
        let dir = crate::testutil::unique_dir("evwire-gate");
        let (env, layout) = mkenv(&dir);
        assert!(everlight_action(&env, &layout, "enable", &json!({})).is_none());
        assert!(everlight_action(&env, &layout, "list", &json!({})).is_none());
        assert!(everlight_action(&env, &layout, "disable", &json!({})).is_none());

        let joined = path_join_ascii(Path::new("C:\\root"), "a/b/c.dll");
        assert_eq!(joined, PathBuf::from("C:\\root").join("a").join("b").join("c.dll"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
