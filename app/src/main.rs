#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod events;
mod overlay;
mod ipc;
mod writes_dispatch;
mod webtabs;
mod pack_drop;

use tauri::Manager;

fn main() {
    // testing/debug builds never touch the production WebView2 profile
    // (%LOCALAPPDATA%\com.silvernia.launcher): when the harness forgot
    // WEBVIEW2_USER_DATA_FOLDER the test profile is used instead.
    #[cfg(any(debug_assertions, feature = "testing"))]
    {
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
            let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned());
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", std::path::PathBuf::from(base).join("com.silvernia.launcher.test"));
        }
    }
    // P5: missing/old WebView2 — clear native message with the download link,
    // never a silent download or a bare crash.
    if !silvernia_core::webview2check::ensure_or_message() {
        std::process::exit(2);
    }
    tauri::Builder::default()
        .on_window_event(pack_drop::forward)
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(w) = app.get_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            // Electron `second-instance`: forward a silvernia:// deep link to the
            // renderer as `silver:oneclick` and remember it as pending.
            if let Some(oc) = silvernia_core::oneclick::parse(&args) {
                silvernia_core::oneclick::set_pending(oc.clone());
                crate::events::emit("silver:oneclick", oc);
            }
        }))
        .invoke_handler(tauri::generate_handler![
            ipc::ipc,
            webtabs::webtab_ensure,
            webtabs::webtab_bounds,
            webtabs::webtab_navigate,
            webtabs::webtab_destroy,
            webtabs::webtab_go,
            webtabs::webtab_eval,
            webtabs::webtab_can_go_back
        ])
        .setup(|app| {
            // P5: one-time migration of the Electron v1 localStorage keys.
            // Extracted before the window exists so the values ride the
            // initialization script — they land before any page script runs,
            // never 1.2s after the UI already read its defaults.
            let ls_init_script = {
                let ud = crate::ipc::user_data_dir();
                let mut scripts: Vec<String> = vec![];
                if let Some(kv) = silvernia_core::lsmigrate::migrate_once(&ud) {
                    scripts.push(silvernia_core::lsmigrate::injection_script(&kv));
                }
                // config.json is the authoritative language record: seed it into
                // localStorage before any page script so a stale/polluted value
                // from a shared WebView2 profile cannot win.
                let cfg_lang = std::fs::read_to_string(ud.join("config.json"))
                    .ok()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                    .and_then(|v| v.get("lang").and_then(|l| l.as_str()).map(|x| x.to_string()));
                if let Some(lang) = cfg_lang {
                    if matches!(lang.as_str(), "en" | "vi" | "zh") {
                        scripts.push(format!(
                            "(function(){{try{{localStorage.setItem(\"silvernia.ui.language\",{lang:?});}}catch(_){{}}}})();"
                        ));
                    }
                }
                if scripts.is_empty() { None } else { Some(scripts.join("\n")) }
            };

            // Mod overlay: global hotkey thread + the debounced mods watcher
            // (the panel window itself is created lazily on first open, like Electron).
            {
                overlay::spawn_hotkey_thread(app.handle().clone());
                overlay::spawn_watcher(app.handle().clone());
            }
            ipc::init(app.handle());
            // Electron startup: `_auPendingOc = _auParseOneClick(process.argv)` —
            // a deep link in the initial argv is delivered on the first mod-meta-get.
            {
                let argv: Vec<String> = std::env::args().collect();
                if let Some(oc) = silvernia_core::oneclick::parse(&argv) {
                    silvernia_core::oneclick::set_pending(oc);
                }
            }
            // silver mod queue watcher (Electron `_wsEnsureQueueWatcher`): while the
            // queue file is non-empty, poll every 2.5 s; once the game is no longer
            // running flush it with reason "game-exit" and emit the applied summary.
            {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    use std::sync::atomic::Ordering;
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(2500));
                        if silvernia_core::writes::queue::QUEUE_APPLYING.load(Ordering::SeqCst)
                            || silvernia_core::writes::queue::QUEUE_RESTARTING.load(Ordering::SeqCst)
                        {
                            continue;
                        }
                        let user_data = ipc::user_data_dir();
                        let ctx = silvernia_core::readers::Ctx {
                            user_data: user_data.clone(),
                            game: silvernia_core::game::resolve(&user_data),
                        };
                        let q = silvernia_core::writes::queue::read_queue(&ctx);
                        if q.is_empty() {
                            continue;
                        }
                        if silvernia_core::game::game_running() {
                            continue;
                        }
                        silvernia_core::writes::queue::QUEUE_APPLYING.store(true, Ordering::SeqCst);
                        let host = silvernia_core::host::select_host();
                        let env = silvernia_core::writes::engine::WriteEnv::new(&ctx, host.as_ref());
                        let summary = silvernia_core::writes::engine::flush_queue(&env, "game-exit");
                        let applied = summary.get("applied").and_then(|v| v.as_u64()).unwrap_or(0);
                        let failed = summary.get("failed").and_then(|v| v.as_u64()).unwrap_or(0);
                        if applied > 0 || failed > 0 {
                            use tauri::Emitter;
                            // `_wsFlushQueue` completion log — same line the manual
                            // flush path emits (reason game-exit here).
                            let reason = summary.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                            let vi_err = if failed > 0 { format!(", lỗi {}", failed) } else { String::new() };
                            let time = silvernia_core::writes::queue::iso_now();
                            let payload = serde_json::json!({"time": time, "text": {
                                "zh": format!("已自动应用排队 Mod 变更：成功 {}，失败 {}", applied, failed),
                                "en": format!("Đã tự động áp dụng hàng đợi mod ({}): thành công {}{}.", reason, applied, vi_err),
                            }});
                            let _ = handle.emit("sp:toolbox:on-log", &payload);
                            let _ = handle.emit("silver:mod-queue-applied", &summary);
                        }
                        silvernia_core::writes::queue::QUEUE_APPLYING.store(false, Ordering::SeqCst);
                    }
                });
            }
            app.manage(webtabs::WebTabs(std::sync::Mutex::new(std::collections::HashMap::new())));
            webtabs::setup_close_cleanup(app);
            let (work_w, work_h, work_x, work_y, scale) = app
                .primary_monitor()
                .ok()
                .flatten()
                .map(|m| {
                    let wa = m.work_area();
                    (
                        wa.size.width as f64,
                        wa.size.height as f64,
                        wa.position.x as f64,
                        wa.position.y as f64,
                        m.scale_factor(),
                    )
                })
                .unwrap_or((1920.0, 1040.0, 0.0, 0.0, 1.0));
            let scale = if scale > 0.0 { scale } else { 1.0 };
            let logical_work_w = work_w / scale;
            let logical_work_h = work_h / scale;
            let width = 1360.0f64.min(logical_work_w - 32.0).max(1080.0);
            let height = 840.0f64.min(logical_work_h - 32.0).max(680.0);
            let pos_x = (work_x / scale) + (logical_work_w - width) / 2.0;
            let pos_y = (work_y / scale) + (logical_work_h - height) / 2.0;
            let mut builder = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::App("index.html".into()));
            if let Some(script) = &ls_init_script {
                builder = builder.initialization_script(script);
            }
            let mut builder = builder
                .title("Silvernia Launcher")
                .inner_size(width, height)
                .min_inner_size(1080.0, 680.0)
                .position(pos_x.max(0.0), pos_y.max(0.0))
                .decorations(false)
                .visible(false)
                .background_color(tauri::utils::config::Color(20, 16, 13, 255));
            builder = builder.on_page_load(|window, payload| {
                if payload.event() == tauri::webview::PageLoadEvent::Finished {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            });
            let win = builder.build()?;
            let fallback = win.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                if !fallback.is_visible().unwrap_or(true) {
                    let _ = fallback.show();
                    let _ = fallback.set_focus();
                }
            });
            let win_ev = win.clone();
            let last_maxed = std::sync::Arc::new(std::sync::Mutex::new(Option::<bool>::None));
            let lm = last_maxed.clone();
            win.on_window_event(move |ev| {
                if let tauri::WindowEvent::Resized(_) = ev {
                    let w = &win_ev;
                    let maxed = w.is_maximized().unwrap_or(false);
                    let mut guard = lm.lock().unwrap();
                    if *guard != Some(maxed) {
                        *guard = Some(maxed);
                        drop(guard);
                        for ch in ["sp:toolbox:on-window-state", "toolbox:on-window-state"] {
                            let _ = tauri::Emitter::emit(w, "ipc-event", serde_json::json!({
                                "channel": ch,
                                "payload": {"maximized": maxed}
                            }));
                        }
                    }
                }
            });
            {
                let win2 = win.clone();
                crate::events::set_emitter(Box::new(move |channel: &str, payload: serde_json::Value| {
                    let _ = tauri::Emitter::emit(&win2, "ipc-event", serde_json::json!({
                        "channel": channel,
                        "payload": payload
                    }));
                }));
                // agent bridge ui/* routes forward to the same multiplexer as
                // `webContents.send("silver:agent-command", ...)` in Electron.
                let win3 = win.clone();
                silvernia_core::agentbridge::set_agent_emit(Box::new(move |channel: &str, payload: serde_json::Value| {
                    let _ = tauri::Emitter::emit(&win3, "ipc-event", serde_json::json!({
                        "channel": channel,
                        "payload": payload
                    }));
                }));
            }
            Ok(())
        })
        .run({
            let mut ctx = tauri::generate_context!();
            // testing/debug builds use a distinct identifier so the harness can
            // never collide with the user's installed production app: the
            // single-instance mutex, event window class and default data
            // locations are all derived from it (`com.silvernia.launcher-sim`).
            // Without this a running production launcher makes every harness
            // launch forward-and-exit silently.
            #[cfg(any(debug_assertions, feature = "testing"))]
            {
                // distinct per-profile identifier: the write batch and the
                // shadow test run several harness copies concurrently, and a
                // single shared test mutex would make them forward-and-exit
                // into each other exactly like the production collision did.
                // Two launches of the SAME copy still collapse correctly.
                let mut id = "com.silvernia.launcher.test".to_string();
                if let Ok(ud) = std::env::var("AZUR_USERDATA") {
                    use std::collections::hash_map::DefaultHasher;
                    use std::hash::{Hash, Hasher};
                    let mut h = DefaultHasher::new();
                    ud.to_lowercase().hash(&mut h);
                    id = format!("com.silvernia.launcher.test.{:x}", h.finish() % 0xffffffffu64);
                }
                ctx.config_mut().identifier = id;
            }
            ctx
        })
        .expect("error while running tauri application");
}
