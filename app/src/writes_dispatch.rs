//! Write-channel dispatch: routes P1 write channels into silvernia_core::writes.
use crate::ipc::IpcState;
use serde_json::{json, Value};
use silvernia_core::readers::Ctx;
use silvernia_core::writes::{backup, engine, keys, likes, queue, shots, wsopen};

fn ctx_of(state: &IpcState) -> Ctx {
    Ctx {
        user_data: state.user_data.clone(),
        game: silvernia_core::game::resolve(&state.user_data),
    }
}

struct UreqLikes;

impl likes::LikeFetch for UreqLikes {
    fn request(&self, method: &str, url: &str, body: Option<&str>) -> Result<Value, String> {
        let ct = "application/json";
        let result = match (method, body) {
            ("POST", Some(b)) => ureq::post(url).header("content-type", ct).send(b),
            ("DELETE", Some(_b)) => ureq::delete(url).header("content-type", ct).call(),
            ("POST", None) => ureq::post(url).header("content-type", ct).send(""),
            ("DELETE", None) => ureq::delete(url).header("content-type", ct).call(),
            _ => ureq::get(url).header("content-type", ct).call(),
        };
        match result {
            Ok(r) => r.into_body().read_json::<Value>().map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        }
    }
}

fn env_for<'a>(ctx: &Ctx, host: &'a dyn silvernia_core::host::Host) -> engine::WriteEnv<'a> {
    engine::WriteEnv::new(ctx, host)
}


// ---------- gfx install/module orchestration wiring ----------

fn gfx_paths(ctx: &Ctx) -> silvernia_core::writes::gfx::orch::GfxPaths {
    let paths = silvernia_core::writes::gfx::orch::GfxPaths::for_user_data(&ctx.user_data);
    paths.migrate_legacy_modules(&ctx.user_data);
    paths
}

fn install_ctx<'a>(
    env: &engine::WriteEnv,
    paths: &'a silvernia_core::writes::gfx::orch::GfxPaths,
    host: &'a dyn silvernia_core::host::Host,
) -> Option<silvernia_core::writes::gfx::install::InstallCtx<'a>> {
    let game = env.game.as_ref()?;
    Some(silvernia_core::writes::gfx::install::InstallCtx {
        paths,
        host,
        bin_dir: game.bin_dir.clone(),
        game_root: game.root.to_string_lossy().to_string(),
        launcher_exe: game.launcher.clone().map(|p| p.to_string_lossy().to_string()),
        game_running: env.game_running(),
        lang: silvernia_core::writes::gfx::orch::MsConfig::load(&silvernia_core::writes::gfx::orch::GfxPaths::for_user_data(&env.user_data).data_dir)
            .data
            .get("lang")
            .and_then(|v| v.as_str())
            .unwrap_or("en")
            .to_string(),
    })
}

fn pr_value<T>(r: Result<T, silvernia_core::writes::gfx::dlss5::P>, ctx: &Ctx) -> Value {
    match r {
        Ok(_) => silvernia_core::status::toolbox_status(ctx, true),
        Err(e) => e.envelope(),
    }
}

fn no_game_err() -> silvernia_core::writes::gfx::dlss5::P {
    silvernia_core::writes::gfx::dlss5::P::new("state", "未选择游戏。", "Chưa chọn game.")
}

fn export_feedback_channel(env: &engine::WriteEnv, ctx: &Ctx, host: &dyn silvernia_core::host::Host) -> Value {
    use silvernia_core::writes::gfx::{feedback, mfg6x, orch};
    let Some(game) = env.game.as_ref() else {
        // Match exportFeedback's requireGame failure and leave other channels alone.
        return silvernia_core::writes::gfx::dlss5::P::new(
            "invalid-path",
            "请先在首页选择《白银之城》的游戏位置。",
            "Hãy chọn thư mục game Silver Palace ở trang Chơi trước.",
        ).envelope();
    };
    let ts = mfg6x::utc_timestamp_14();
    let default_name = format!("SilverPalaceToolbox-feedback-{}-{}.zip", &ts[..8], &ts[8..]);
    match feedback::with_save_choice(host, &default_name, |out_path| {
        // A cancelled native dialog must not inspect logs, migrate modules or create an archive.
        let paths = orch::GfxPaths::for_user_data(&ctx.user_data);
        let status = silvernia_core::status::toolbox_status(ctx, true);
        let mut extra = Vec::from(feedback::feedback_status_entries(&game.root, &status)?);
        extra.push(feedback::mod_loader_report_entry(&game.root, &game.bin_dir, &status, env.game_running())?);
        let saved_dir = game.root.join("SilverPalace").join("Saved");
        let local_app = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
        let executable = std::env::current_exe().ok();
        let toolbox = feedback::feedback_toolbox_root(&paths.data_dir, executable.as_deref(), !cfg!(debug_assertions));
        feedback::export_feedback_zip_in_layout(&game.bin_dir, &saved_dir, &paths.data_dir, toolbox.as_deref(), local_app.as_deref(), out_path, &extra)
    }) {
        Ok(Some(res)) => {
            crate::events::emit("sp:toolbox:on-log", json!({
                "zh": format!("反馈包已导出：{}", res.path.display()),
                "en": format!("Đã xuất gói chẩn đoán: {}", res.path.display()),
            }));
            let _ = host.open_target(&silvernia_core::host::OpenTarget {
                path: res.path.clone(), kind: silvernia_core::host::OpenTargetKind::ShowInFolder,
            });
            res.ipc_summary()
        }
        Ok(None) => Value::Null,
        Err(e) => e.envelope(),
    }
}

#[cfg(test)]
#[test]
fn export_without_game_has_the_original_localized_invalid_path_error() {
    let ctx = Ctx {
        user_data: std::env::temp_dir().join(format!("sln-feedback-no-game-{}", std::process::id())),
        game: None,
    };
    assert!(!ctx.user_data.exists());
    let host = silvernia_core::host::RecordingHost::new();
    let env = engine::WriteEnv::new(&ctx, &host);
    let reply = export_feedback_channel(&env, &ctx, &host);
    assert_eq!(reply, json!({"ok":false,"error":{"code":"invalid-path","message":{
        "zh":"请先在首页选择《白银之城》的游戏位置。",
        "en":"Hãy chọn thư mục game Silver Palace ở trang Chơi trước."
    }}}));
    assert!(host.recorded().is_empty());
    assert!(!ctx.user_data.exists());
}

fn gfx_dispatch(env: &engine::WriteEnv, ctx: &Ctx, host: &dyn silvernia_core::host::Host, channel: &str, a0: &Value) -> Option<Value> {
    use silvernia_core::writes::gfx::{install, orch};
    let paths = gfx_paths(ctx);
    let app_version = env!("CARGO_PKG_VERSION");
    let mk_mctx = |game_running: bool| orch::ModOpsCtx {
        paths: &paths,
        host,
        app_version,
        game_bin_dir: env.game.as_ref().map(|g| g.bin_dir.clone()),
        game_running,
    };
    let v = match channel {
        "sp:toolbox:install" => {
            let ic = install_ctx(env, &paths, host)?;
            let ev = silvernia_core::writes::gfx::orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            pr_value(install::with_lock(&ic, || install::install_locked(&ic, &ev, app_version)), ctx)
        }
        "sp:toolbox:recover" => {
            let ic = install_ctx(env, &paths, host)?;
            let ev = silvernia_core::writes::gfx::orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            pr_value(install::with_lock(&ic, || install::recover_locked(&ic, &ev).map(|_| Value::Null)), ctx)
        }
        "sp:toolbox:restore" => {
            let ic = install_ctx(env, &paths, host)?;
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let opts = install::RestoreOpts {
                deep_clean: a0.get("deepClean").and_then(|v| v.as_bool()).unwrap_or(false),
                remove_runtime: a0.get("removeRuntime").and_then(|v| v.as_bool()).unwrap_or(false),
                perfect: a0.get("perfect").and_then(|v| v.as_bool()).unwrap_or(false),
            };
            match install::with_lock(&ic, || install::restore_locked(&ic, &ev, &opts)) {
                Ok(cleaned) => serde_json::json!({"status": silvernia_core::status::toolbox_status(ctx, true), "cleaned": cleaned}),
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:restore-signature" => {
            let ic = install_ctx(env, &paths, host)?;
            let mut progress = |v: Value| crate::events::emit("sp:toolbox:on-progress", v);
            let mut log = |v: Value| crate::events::emit("sp:toolbox:on-log", v);
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let _ = (&mut progress, &mut log);
            pr_value(install::with_lock(&ic, || install::restore_signature_locked(&ic, &ev)), ctx)
        }
        "sp:toolbox:select-gpu-pack" => {
            let tier = a0.as_str().unwrap_or("").to_string();
            let mctx = mk_mctx(env.game_running());
            let paths = gfx_paths(ctx);
            let ic = install_ctx(env, &paths, host);
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let r = orch::select_gpu_pack_with(&mctx, &tier, &ev, |ev2| {
                let Some(ic) = ic.as_ref() else {
                    return Err(no_game_err());
                };
                install::with_lock(ic, || install::install_locked(ic, ev2, app_version))
            });
            pr_value(r, ctx)
        }
        "sp:toolbox:download-module" => {
            let id = a0.as_str().unwrap_or("");
            let mctx = mk_mctx(env.game_running());
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let r = orch::download_module(&mctx, id, &ev).map(|_| Value::Null);
            pr_value(r, ctx)
        }
        "sp:toolbox:import-module" => {
            let path = a0.as_str().unwrap_or("");
            if path.is_empty() {
                return Some(json!({"ok":false,"error":{"code":"validation","message":{"zh":"invalid string","en":"invalid string"}}}));
            }
            let mctx = mk_mctx(env.game_running());
            let paths = gfx_paths(ctx);
            let ic = install_ctx(env, &paths, host);
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let r = orch::import_module_file_with(&mctx, std::path::Path::new(path), &ev, |ev2| {
                let Some(ic) = ic.as_ref() else {
                    return Err(no_game_err());
                };
                install::with_lock(ic, || install::install_locked(ic, ev2, app_version))
            });
            pr_value(r.map(|_| Value::Null), ctx)
        }
        "sp:toolbox:browse-module" => {
            let picked = host.pick(&silvernia_core::host::PickOptions {
                title: "选择画质包（.sppack）".into(),
                filters: vec![("Silver Palace pack".into(), vec!["sppack".into()])],
                default_path: None,
                multi: false,
                directory: false,
            });
            match picked {
                Ok(Some(picked_paths)) => {
                    let Some(first) = picked_paths.first() else { return Some(Value::Null) };
                    let mctx = mk_mctx(env.game_running());
                    let ic = install_ctx(env, &paths, host);
                    let ev = orch::Events {
                        progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                        log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
                    };
                    let r = orch::import_module_file_with(&mctx, first, &ev, |ev2| {
                        let Some(ic) = ic.as_ref() else {
                            return Err(no_game_err());
                        };
                        install::with_lock(ic, || install::install_locked(ic, ev2, app_version))
                    });
                    pr_value(r.map(|_| Value::Null), ctx)
                }
                _ => Value::Null,
            }
        }
        "sp:toolbox:remove-module" => {
            let id = a0.as_str().unwrap_or("");
            let mctx = mk_mctx(env.game_running());
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let r = orch::remove_module(&mctx, id, &ev);
            pr_value(r, ctx)
        }
        "sp:toolbox:vi-enable" | "sp:toolbox:vi-disable" => {
            use silvernia_core::writes::vichan as vc;
            let enable = channel.ends_with("vi-enable");
            let root = match vc::ms_require_game(ctx.game.as_ref().map(|g| g.root.as_path())) {
                Ok(r) => r,
                Err(e) => return Some(e.envelope()),
            };
            let Some(res) = silvernia_core::status::resources_dir() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("missing-payload", "未找到内置 Rust 核心助手（sp-helper.exe）。", "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm.").envelope());
            };
            let r = if enable { vc::vi_enable(&res, &root) } else { vc::vi_disable(&res, &root) };
            match r {
                Ok(t) => {
                    if enable {
                        filter_events().log(&format!("越南语汉化：{}", t), &format!("Việt hóa game: {}", t));
                    } else {
                        filter_events().log(&format!("已关闭越南语汉化：{}", t), &format!("Đã tắt Việt hóa game: {}", t));
                    }
                    silvernia_core::status::toolbox_status(ctx, true)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:vi-setup" => {
            use silvernia_core::writes::vichan as vc;
            let Some(res) = silvernia_core::status::resources_dir() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("missing-payload", "未找到内置 Rust 核心助手（sp-helper.exe）。", "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm.").envelope());
            };
            match vc::vi_setup(&res) {
                Ok(t) => {
                    filter_events().log(&format!("已启动 SilverPalaceTools 越南语安装程序：{}", t), &format!("Đã tải và mở bộ cài SilverPalaceTools Việt hóa: {}", t));
                    silvernia_core::status::toolbox_status(ctx, true)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:vi-open-app" => {
            use silvernia_core::writes::vichan as vc;
            let Some(res) = silvernia_core::status::resources_dir() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("missing-payload", "未找到内置 Rust 核心助手（sp-helper.exe）。", "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm.").envelope());
            };
            match vc::vi_open_app(&res) {
                Ok(t) => {
                    filter_events().log(&format!("已打开 SilverPalaceTools：{}", t), "Đã mở ứng dụng SilverPalaceTools Việt hóa.");
                    json!({"ok": true})
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:vi-config-set" => {
            use silvernia_core::writes::vichan as vc;
            let root = match vc::ms_require_game(ctx.game.as_ref().map(|g| g.root.as_path())) {
                Ok(r) => r,
                Err(e) => return Some(e.envelope()),
            };
            let Some(res) = silvernia_core::status::resources_dir() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("missing-payload", "未找到内置 Rust 核心助手（sp-helper.exe）。", "Không tìm thấy công cụ lõi Rust (sp-helper.exe) đi kèm.").envelope());
            };
            let obj = if a0.is_object() { a0.clone() } else { json!({}) };
            match vc::vi_config_set(&res, &root, &obj) {
                Ok(msg) => {
                    filter_events().log(&msg, &msg);
                    let cfg = vc::vi_config_get(&res, Some(&root)).unwrap_or(Value::Null);
                    let mut out = silvernia_core::status::toolbox_status(ctx, true);
                    // electron shape: {ok:!0, message, status, config} — status nested, not top-level
                    out = json!({"ok": true, "message": msg, "status": out, "config": cfg});
                    out
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:cancel" => orch::cancel_module_download(),
        "sp:toolbox:set-frame-source" => {
            use silvernia_core::writes::gfx::{frame_proxy, install};
            let Some(game) = env.game.as_ref() else {
                return Some(no_game_err().envelope());
            };
            let mode = a0.as_str().unwrap_or("");
            let Some(ic) = install_ctx(env, &paths, host) else {
                return Some(no_game_err().envelope());
            };
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let game_root_str = game.root.to_string_lossy().to_string();
            let result = frame_proxy::set_frame_source(
                &game_root_str,
                &game.bin_dir,
                &paths.data_dir,
                mode,
                env.game_running(),
                || install::install_locked(&ic, &ev, app_version),
                || install::set_reshade_aside(&ic),
            );
            match result {
                Ok(()) => {
                    let (zh, en) = if mode == "none" {
                        (
                            "模式：原版画面。ReShade DLSS5 已移出游戏目录，设置已保存，换回时会自动装回。",
                            "Đã chuyển về đồ họa gốc và gỡ ReShade DLSS5 khỏi thư mục game. Khi bật lại, bạn vẫn có thể dùng các thiết lập cũ.",
                        )
                    } else {
                        (
                            "已启用 ReShade DLSS5 画质增强。帧生成建议优先使用游戏内置功能。",
                            "Đã bật tăng cường hình ảnh ReShade DLSS5. Nên ưu tiên tính năng tạo khung hình sẵn có trong game.",
                        )
                    };
                    crate::events::emit("sp:toolbox:on-log", json!({"zh": zh, "en": en}));
                    pr_value(Ok(()), ctx)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:set-reshade-proxy" => {
            use silvernia_core::writes::gfx::{frame_proxy, install};
            let Some(game) = env.game.as_ref() else {
                return Some(no_game_err().envelope());
            };
            let proxy = a0.as_str().unwrap_or("");
            let Some(ic) = install_ctx(env, &paths, host) else {
                return Some(no_game_err().envelope());
            };
            let ev = orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let game_root_str = game.root.to_string_lossy().to_string();
            let result = frame_proxy::set_reshade_proxy(
                &game_root_str,
                &game.bin_dir,
                &paths.data_dir,
                proxy,
                None,
                env.game_running(),
                || install::install_locked(&ic, &ev, app_version),
            );
            match result {
                Ok(changed) => {
                    if changed {
                        let (zh, en) = if proxy == "d3d12.dll" {
                            (
                                "ReShade 改为以 d3d12.dll 加载，不再需要签名修复。",
                                "ReShade đang được nạp qua d3d12.dll nên không cần sửa chữ ký nữa.",
                            )
                        } else {
                            (
                                "ReShade 改回以 dxgi.dll 加载（会自动做签名修复）。",
                                "ReShade đã chuyển về dxgi.dll và dùng lại bản sửa chữ ký.",
                            )
                        };
                        crate::events::emit("sp:toolbox:on-log", json!({"zh": zh, "en": en}));
                    }
                    pr_value(Ok(()), ctx)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:export-feedback" => export_feedback_channel(env, ctx, host),
        "sp:toolbox:open-module-netdisk" => {
            let id = a0.as_str().unwrap_or("");
            let link = orch::netdisk_link_for(None, id);
            let _ = host.open_url(&link);
            json!({"ok": true})
        }
        _ => return None,
    };
    Some(v)
}


// `_wsFlushQueue` completion log (main_full): emitted when anything was applied
// or failed, inside flush — hence before the apply-restart line when both fire.
fn emit_queue_flush_log(summary: &serde_json::Value) {
    let applied = summary.get("applied").and_then(|v| v.as_u64()).unwrap_or(0);
    let failed = summary.get("failed").and_then(|v| v.as_u64()).unwrap_or(0);
    if applied == 0 && failed == 0 {
        return;
    }
    let reason = summary.get("reason").and_then(|v| v.as_str()).unwrap_or("");
    let vi_err = if failed > 0 { format!(", lỗi {}", failed) } else { String::new() };
    filter_events().log_fmt(
        format!("已自动应用排队 Mod 变更：成功 {}，失败 {}", applied, failed),
        format!("Đã tự động áp dụng hàng đợi mod ({}): thành công {}{}.", reason, applied, vi_err),
    );
}

fn filter_events() -> silvernia_core::writes::gfx::orch::Events {
    silvernia_core::writes::gfx::orch::Events {
        progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
        log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
    }
}

/// zod issue JSON, 2-space pretty — the exact text electron surfaces when a
/// facade zod parse fails (code "io", zh == en == the issues array dump).
fn zod_issues_error(issues: Vec<Value>) -> Value {
    let txt = serde_json::to_string_pretty(&Value::Array(issues)).unwrap_or_default();
    json!({"ok":false,"error":{"code":"io","message":{"zh":txt,"en":txt}}})
}

fn zed_too_small(min: u64) -> Value {
    json!({"origin":"string","code":"too_small","minimum":min,"inclusive":true,"path":[],"message":format!("Too small: expected string to have >={} characters", min)})
}

fn zed_too_big(max: u64) -> Value {
    json!({"origin":"string","code":"too_big","maximum":max,"inclusive":true,"path":[],"message":format!("Too big: expected string to have <={} characters", max)})
}

fn zed_regex(pattern: &str) -> Value {
    json!({"origin":"string","code":"invalid_format","format":"regex","pattern":pattern,"path":[],"message":format!("Invalid string: must match pattern {}", pattern)})
}

/// `ed = z.object({token: z.string().regex(/^[a-f0-9]{64}$/), action: z.enum(["repair","skip","launcherOnly","continueGame"]), gameToken: z.string().regex(/^[a-f0-9]{64}$/).optional()}).strict()`
/// — the optional launch-args validation at the IPC boundary. Returns the zod
/// error envelope when the payload is present but malformed; None when valid/absent.
fn validate_launch_ed(a0: &Value) -> Option<Value> {
    if a0.is_null() {
        return None;
    }
    let mut issues = Vec::new();
    let Some(obj) = a0.as_object() else {
        let received = if a0.is_string() { "string" } else if a0.is_number() { "number" } else if a0.is_boolean() { "boolean" } else if a0.is_array() { "array" } else { "unknown" };
        issues.push(json!({"expected":"object","code":"invalid_type","path":[],"message":format!("Invalid input: expected object, received {}", received)}));
        return Some(zod_issues_error(issues));
    };
    let hex64 = |v: &Value| v.as_str().map(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())).unwrap_or(false);
    match obj.get("token") {
        None => issues.push(json!({"expected":"string","code":"invalid_type","path":["token"],"message":"Invalid input: expected string, received undefined"})),
        Some(t) => {
            if !hex64(t) {
                let mut issue = zed_regex("/^[a-f0-9]{64}$/");
                issue.as_object_mut().unwrap().insert("path".into(), json!(["token"]));
                issues.push(issue);
            }
        }
    }
    let action = obj.get("action").and_then(|a| a.as_str());
    match obj.get("action") {
        None => issues.push(json!({"expected":"string","code":"invalid_type","path":["action"],"message":"Invalid input: expected string, received undefined"})),
        Some(a) => {
            let ok = a.as_str().map(|s| matches!(s, "repair" | "skip" | "launcherOnly" | "continueGame")).unwrap_or(false);
            if !ok {
                issues.push(json!({"code":"invalid_value","values":["repair","skip","launcherOnly","continueGame"],"path":["action"],"message":"Invalid option: expected one of \"repair\"|\"skip\"|\"launcherOnly\"|\"continueGame\""}));
            }
        }
    }
    if let Some(game_token) = obj.get("gameToken") {
        if matches!(action, Some("launcherOnly" | "continueGame")) {
            issues.push(json!({"code":"unrecognized_keys","keys":["gameToken"],"path":[],"message":"Unrecognized key: \"gameToken\""}));
        } else if !hex64(game_token) {
            let mut issue = zed_regex("/^[a-f0-9]{64}$/");
            issue.as_object_mut().unwrap().insert("path".into(), json!(["gameToken"]));
            issues.push(issue);
        }
    }
    let extras: Vec<&String> = obj.keys().filter(|k| !matches!(k.as_str(), "token" | "action" | "gameToken")).collect();
    if !extras.is_empty() {
        let keys: Vec<Value> = extras.iter().map(|k| json!(k)).collect();
        let list = extras.iter().map(|k| format!("\"{}\"", k)).collect::<Vec<_>>().join(", ");
        let word = if extras.len() == 1 { "key" } else { "keys" };
        issues.push(json!({"code":"unrecognized_keys","keys":keys,"path":[],"message":format!("Unrecognized {}: {}", word, list)}));
    }
    if issues.is_empty() { None } else { Some(zod_issues_error(issues)) }
}

fn filter_dispatch(env: &engine::WriteEnv, ctx: &Ctx, host: &dyn silvernia_core::host::Host, channel: &str, args: &[Value]) -> Option<Value> {
    use silvernia_core::writes::gfx::filterops as fo;
    let paths = gfx_paths(ctx);
    let fctx = fo::FilterOpsCtx {
        paths: &paths,
        host,
        game_bin_dir: env.game.as_ref().map(|g| g.bin_dir.clone()),
        game_running: env.game_running(),
    };
    let ev = filter_events();
    let a0 = args.first().cloned().unwrap_or(Value::Null);
    let invalid = || json!({"ok":false,"error":{"code":"validation","message":{"zh":"invalid string","en":"invalid string"}}});
    // channels whose facade returns the post-op filters status
    let with_status = |r: silvernia_core::writes::gfx::dlss5::PR<Value>| -> Value {
        match r {
            Ok(_) => silvernia_core::filters::filters_status(ctx),
            Err(e) => e.envelope(),
        }
    };
    let v = match channel {
        "sp:filters:sync" => with_status(fo::sync(&fctx, &ev)),
        "sp:filters:apply" => {
            let Some(preset) = a0.as_str() else { return Some(invalid()) };
            let lower = preset.to_lowercase();
            let body = if lower.starts_with("user/") { &preset[5..] } else { preset };
            let regex_ok = !body.is_empty()
                && !body.contains('/')
                && !body.contains('\\')
                && !body.chars().any(|c| ":*?\"<>|".contains(c))
                && body.len() > 4
                && body.to_lowercase().ends_with(".ini");
            let mut issues = Vec::new();
            if preset.len() < 5 {
                issues.push(zed_too_small(5));
            }
            if preset.len() > 300 {
                issues.push(zed_too_big(300));
            }
            if !regex_ok {
                issues.push(zed_regex("/^(?:User\\/)?[^/\\\\:*?\"<>|]+\\.ini$/i"));
            }
            if !issues.is_empty() {
                return Some(zod_issues_error(issues));
            }
            with_status(fo::apply(&fctx, &ev, preset))
        }
        "sp:filters:import-pack" => {
            let Some(path) = a0.as_str() else { return Some(invalid()) };
            if path.is_empty() {
                return Some(invalid());
            }
            with_status(fo::import_pack(&fctx, &ev, path))
        }
        "sp:filters:browse-pack" => with_status(fo::browse_pack(&fctx, &ev)),
        "sp:filters:remove-pack" => with_status(fo::remove_pack(&fctx, &ev)),
        "sp:filters:import-presets" => {
            let Some(arr) = a0.as_array() else { return Some(invalid()) };
            if arr.is_empty() || arr.len() > 64 {
                return Some(invalid());
            }
            let inputs: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
            if inputs.len() != arr.len() || inputs.iter().any(|x| x.is_empty() || x.len() > 1024) {
                return Some(invalid());
            }
            match fo::import_presets(&fctx, &ev, &inputs) {
                Ok(report) => json!({"report": report, "status": silvernia_core::filters::filters_status(ctx)}),
                Err(e) => e.envelope(),
            }
        }
        "sp:filters:browse-presets" => {
            let picked = host.pick(&silvernia_core::host::PickOptions {
                title: "选择 ReShade 预设（.ini）或带预设和着色器的压缩包".into(),
                filters: vec![("预设或压缩包".into(), vec!["ini".into(), "zip".into(), "7z".into(), "rar".into()])],
                default_path: None,
                multi: true,
                directory: false,
            });
            match picked {
                Ok(Some(paths)) if !paths.is_empty() => {
                    let inputs: Vec<String> = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();
                    match fo::import_presets(&fctx, &ev, &inputs) {
                        Ok(report) => json!({"report": report, "status": silvernia_core::filters::filters_status(ctx)}),
                        Err(e) => e.envelope(),
                    }
                }
                _ => Value::Null,
            }
        }
        "sp:filters:remove-user-preset" => {
            let Some(name) = a0.as_str() else { return Some(invalid()) };
            if name.is_empty() {
                return Some(invalid());
            }
            with_status(fo::remove_user_preset(&fctx, &ev, name))
        }
        "sp:filters:set-cover" => {
            let Some(preset) = a0.as_str() else { return Some(invalid()) };
            if preset.is_empty() {
                return Some(invalid());
            }
            let data = args.get(1).and_then(|v| if v.is_null() { None } else { v.as_str() });
            with_status(fo::set_cover(&fctx, preset, data))
        }
        "sp:filters:open-folder" => {
            let which = a0.as_str().unwrap_or("");
            if which != "presets" && which != "user" {
                return Some(invalid());
            }
            match fo::open_folder(&fctx, which) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:filters:open-netdisk" => match fo::open_netdisk(&fctx) {
            Ok(v) => v,
            Err(e) => e.envelope(),
        },
        "sp:filters:download" => with_status(fo::download(&fctx, &ev, a0.as_str(), env!("CARGO_PKG_VERSION"))),
        _ => return None,
    };
    Some(v)
}

fn preset_dispatch(env: &engine::WriteEnv, ctx: &Ctx, host: &dyn silvernia_core::host::Host, channel: &str, args: &[Value]) -> Option<Value> {
    use silvernia_core::writes::gfx::filterops as fo;
    use silvernia_core::writes::gfx::presetops as po;
    let paths = gfx_paths(ctx);
    let fctx = fo::FilterOpsCtx {
        paths: &paths,
        host,
        game_bin_dir: env.game.as_ref().map(|g| g.bin_dir.clone()),
        game_running: env.game_running(),
    };
    let ev = filter_events();
    let (engine, max_mult) = silvernia_core::status::current_profile(ctx);
    let documents = silvernia_core::presets::documents_dir().unwrap_or_default();
    let user_dir = documents.join("SilverPalaceToolbox").join("Presets");
    let shared_dir = silvernia_core::presets::shared_dir().unwrap_or_default();
    let pctx = po::PresetOpsCtx { filters: &fctx, user_dir, shared_dir, engine, max_multiplier: max_mult };
    let a0 = args.first().cloned().unwrap_or(Value::Null);
    let invalid = || json!({"ok":false,"error":{"code":"validation","message":{"zh":"invalid string","en":"invalid string"}}});
    let v = match channel {
        "sp:presets:save-current" => match po::save_current(&pctx, &ev, &a0) {
            Ok(v) => v,
            Err(e) => e.envelope(),
        },
        "sp:presets:apply" => {
            let Some(id) = a0.as_str() else { return Some(invalid()) };
            match po::apply(&pctx, &ev, id) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:presets:export" => {
            let Some(id) = a0.as_str() else { return Some(invalid()) };
            let Some(dest) = args.get(1).and_then(|x| x.as_str()) else { return Some(invalid()) };
            match po::export_to(&pctx, &ev, id, dest) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:presets:import" => {
            let inputs: Vec<String> = if let Some(arr) = a0.as_array() {
                arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()
            } else if let Some(s) = a0.as_str() {
                vec![s.to_string()]
            } else {
                return Some(invalid());
            };
            match po::import_files(&pctx, &ev, &inputs) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:presets:remove" => {
            let Some(id) = a0.as_str() else { return Some(invalid()) };
            match po::remove(&pctx, &ev, id) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:presets:sync-to-shared" => {
            let Some(id) = a0.as_str() else { return Some(invalid()) };
            match po::sync_to_shared(&pctx, &ev, id) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:presets:adopt-shared" => {
            let Some(id) = a0.as_str() else { return Some(invalid()) };
            match po::adopt_shared(&pctx, &ev, id) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        "sp:presets:open-folder" => {
            let which = a0.as_str().unwrap_or("");
            match po::open_folder(&pctx, which) {
                Ok(v) => v,
                Err(e) => e.envelope(),
            }
        }
        _ => return None,
    };
    Some(v)
}


/// Returns Some(response) when the channel is a write channel we implement.
pub fn try_write(state: &IpcState, channel: &str, args: &[Value]) -> Option<Value> {
    let ctx = ctx_of(state);
    let host = silvernia_core::host::select_host();
    let host = host.as_ref();
    let a0 = args.first().cloned().unwrap_or(Value::Null);
    let env = env_for(&ctx, host);
    if matches!(
        channel,
        "sp:filters:sync"
            | "sp:filters:apply"
            | "sp:filters:import-pack"
            | "sp:filters:browse-pack"
            | "sp:filters:remove-pack"
            | "sp:filters:import-presets"
            | "sp:filters:browse-presets"
            | "sp:filters:remove-user-preset"
            | "sp:filters:set-cover"
            | "sp:filters:open-folder"
            | "sp:filters:open-netdisk"
            | "sp:filters:download"
    ) {
        return filter_dispatch(&env, &ctx, host, channel, args);
    }
    if matches!(
        channel,
        "sp:presets:save-current"
            | "sp:presets:apply"
            | "sp:presets:export"
            | "sp:presets:import"
            | "sp:presets:remove"
            | "sp:presets:sync-to-shared"
            | "sp:presets:adopt-shared"
            | "sp:presets:open-folder"
    ) {
        return preset_dispatch(&env, &ctx, host, channel, args);
    }
    if matches!(
        channel,
        "sp:toolbox:install"
            | "sp:toolbox:recover"
            | "sp:toolbox:restore"
            | "sp:toolbox:restore-signature"
            | "sp:toolbox:select-gpu-pack"
            | "sp:toolbox:download-module"
            | "sp:toolbox:import-module"
            | "sp:toolbox:browse-module"
            | "sp:toolbox:remove-module"
            | "sp:toolbox:cancel"
            | "sp:toolbox:set-frame-source"
            | "sp:toolbox:set-reshade-proxy"
            | "sp:toolbox:export-feedback"
            | "sp:toolbox:open-module-netdisk"
            | "sp:toolbox:vi-enable"
            | "sp:toolbox:vi-disable"
            | "sp:toolbox:vi-setup"
            | "sp:toolbox:vi-open-app"
            | "sp:toolbox:vi-config-set"
    ) {
        return gfx_dispatch(&env, &ctx, host, channel, &a0);
    }
    let v = match channel {
        "silver:auto-repair-run" => silvernia_core::repair::auto_repair_run(&ctx, &a0, host),
        "silver:auto-repair-export" => {
            let report = silvernia_core::repair::auto_repair_scan(&ctx);
            silvernia_core::repair::auto_repair_export(&ctx, env!("CARGO_PKG_VERSION"), report)
                .unwrap_or_else(|e| json!({
                    "ok": false,
                    "error": {"code":"io","message":{
                        "zh": format!("无法导出诊断报告：{e}"),
                        "en": format!("Không xuất được báo cáo chẩn đoán: {e}")
                    }}
                }))
        }
        "silver:mod-meta-set" => engine::mod_meta_set(&env, &a0),
        "silver:mod-rename" => engine::mod_rename(&env, &a0),
        "silver:mod-bulk-action" => engine::mod_bulk_action(&env, &a0),
        "silver:mod-set-priority" => {
            // capture the pre-change stem so the success log can mirror Electron's
            // `已调整 Mod 优先级（name → prio）` / `... = prio (newStem).` line.
            let pre_stem = a0.get("name").and_then(|v| v.as_str()).and_then(|nm| {
                engine::scan_items(&env).into_iter().find(|e| e.name == nm).map(|e| e.stem)
            });
            let out = engine::mod_set_priority(&env, &a0);
            if out.get("error").is_none() && out.get("queued").is_none() {
                if let (Some(nm), Some(pr), Some(stem)) = (
                    a0.get("name").and_then(|v| v.as_str()),
                    a0.get("priority").and_then(|v| v.as_i64()),
                    pre_stem,
                ) {
                    let new_stem = format!("{}_{}_P", engine::strip_prio_suffix(&stem), pr);
                    if new_stem != stem {
                        filter_events().log(
                            &format!("已调整 Mod 优先级（{} → {}）", nm, pr),
                            &format!("Đã đặt độ ưu tiên mod «{}» = {} ({}).", nm, pr, new_stem),
                        );
                    }
                }
            }
            out
        }
        "silver:mod-queue-remove" => queue::queue_remove(&ctx, &a0),
        "silver:mod-queue-flush" => {
            let out = engine::mod_queue_flush(&env);
            if out.get("error").is_none() {
                emit_queue_flush_log(&out);
            }
            out
        }
        "silver:mod-queue-apply-restart" => {
            // Electron `_wsApplyAndRestart` verbatim: kill game processes,
            // flush the queue, then relaunch through the real MS.launch /
            // MS.fastLaunch port (canFast = useFast && helper exe exists).
            let use_fast = a0.get("useFast").and_then(|v| v.as_bool()).unwrap_or(true);
            if silvernia_core::writes::queue::QUEUE_RESTARTING.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Some(json!({"ok":false,"error":{"code":"io","message":{"zh":"Đang thực hiện áp dụng & khởi động lại game…","en":"Đang thực hiện áp dụng & khởi động lại game…"}}}));
            }
            struct RestartGuard;
            impl Drop for RestartGuard {
                fn drop(&mut self) {
                    silvernia_core::writes::queue::QUEUE_RESTARTING.store(false, std::sync::atomic::Ordering::SeqCst);
                }
            }
            let _restart_guard = RestartGuard;
            if env.game_running() {
                for exe in ["silverpalaceclient-win64-shipping.exe", "silverpalaceclient.exe"] {
                    let _ = env.host.spawn(&silvernia_core::host::SpawnRequest {
                        exe: "taskkill.exe".into(),
                        args: vec!["/IM".into(), exe.into()],
                        elevated: false,
                        wait: true,
                    });
                }
                let deadline = std::time::Instant::now() + std::time::Duration::from_millis(3500);
                while env.game_running() && std::time::Instant::now() < deadline {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                if env.game_running() {
                    for exe in ["silverpalaceclient-win64-shipping.exe", "silverpalaceclient.exe"] {
                        let _ = env.host.spawn(&silvernia_core::host::SpawnRequest {
                            exe: "taskkill.exe".into(),
                            args: vec!["/F".into(), "/IM".into(), exe.into(), "/T".into()],
                            elevated: false,
                            wait: true,
                        });
                    }
                    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(5000);
                    while env.game_running() && std::time::Instant::now() < deadline {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                }
                if env.game_running() {
                    return Some(json!({"ok":false,"error":{"code":"io","message":{"zh":"Không thể đóng game Silver Palace tự động — hãy đóng game thủ công rồi thử lại.","en":"Không thể đóng game Silver Palace tự động — hãy đóng game thủ công rồi thử lại."}}}));
                }
            }
            // Electron sweeps leftover silverpalace processes and then sleeps
            // 400ms unconditionally before flushing (the sweep itself is a
            // no-op through the recording host — no matching processes exist).
            std::thread::sleep(std::time::Duration::from_millis(400));
            let mut out = engine::flush_queue(&env, "apply-restart");
            // the flush completion log precedes any launch-internal lines.
            emit_queue_flush_log(&out);
            // relaunch: canFast = useFast && helper exe present; otherwise
            // launch-enabled-tools first, exactly like Electron. Both paths go
            // through the verbatim MS launch port; errors become launchErr.
            let res_dir = silvernia_core::status::resources_dir();
            let helper = res_dir.as_ref().map(|r| r.join("silver").join("bin").join("sp-helper.exe"));
            let can_fast = use_fast && helper.as_ref().map(|h| h.is_file()).unwrap_or(false);
            if !can_fast {
                for (zh, vi) in engine::ws_launch_enabled_tools(&env, host) {
                    filter_events().log(&zh, &vi);
                }
            }
            let mut relaunched = false;
            let mut fast_launch = false;
            let mut launch_err = String::new();
            if let Some(game) = env.game.as_ref() {
                use silvernia_core::writes::launch as lp;
                let cfg = silvernia_core::writes::gfx::orch::MsConfig::load(&silvernia_core::writes::gfx::orch::GfxPaths::for_user_data(&ctx.user_data).data_dir);
                let root_str = game.root.to_string_lossy().to_string();
                let lang = cfg.data.get("lang").and_then(|v| v.as_str()).unwrap_or("en").to_string();
                let tier = silvernia_core::writes::gfx::settings::active_tier(&env).unwrap_or_default();
                let profile = silvernia_core::writes::gfx::settings::pt(if tier.is_empty() { None } else { Some(tier.as_str()) });
                let signature_restored = cfg.memo_get(&root_str, "signatureRestored").and_then(|v| v.as_bool()).unwrap_or(false);
                let launch_paths = gfx_paths(&ctx);
                let ic = install_ctx(&env, &launch_paths, host);
                let ev = silvernia_core::writes::gfx::orch::Events {
                    progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                    log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
                };
                let tier_for_closure = tier.clone();
                let signfix = || {
                    if let Some(ic) = ic.as_ref() {
                        silvernia_core::writes::gfx::install::apply_reshade_signature(ic, &ev, false, &tier_for_closure);
                    }
                };
                let lcx = lp::LaunchCtx {
                    game_root: root_str.clone(),
                    platform: String::new(),
                    bin_dir: game.bin_dir.clone(),
                    launcher_exe: game.launcher.clone().map(|pth| pth.to_string_lossy().to_string()),
                    frame_source: cfg.memo_frame_source(&root_str),
                    resources_dir: silvernia_core::status::resources_dir(),
                    host,
                    lang: lang.clone(),
                    profile,
                    signature_restored,
                    mw: None,
                    user_data: ctx.user_data.clone(),
                    game_running: env.running,
                    signfix_apply: Some(&signfix),
                };
                match lp::launch(&lcx, can_fast) {
                    Ok(lout) => {
                        let ev2 = filter_events();
                        for (zh, vi) in &lout.logs {
                            ev2.log(zh, vi);
                        }
                        if lout.result.get("gameWarning").is_some() || lout.result.get("modWarning").is_some() {
                            launch_err = lout.logs.last().map(|(_, vi)| vi.clone()).unwrap_or_default();
                        } else {
                            relaunched = true;
                            fast_launch = lout.result.get("fastLaunch").and_then(|v| v.as_bool()).unwrap_or(false);
                        }
                    }
                    Err(e) => {
                        // eager-log parity: lines collected before the failure were
                        // already visible in electron (e.g. the mod-loader check line).
                        let ev2 = filter_events();
                        for (zh, vi) in &e.logs {
                            ev2.log(zh, vi);
                        }
                        launch_err = e.err.en.clone();
                    }
                }
            } else {
                launch_err = "Hãy chọn thư mục Silver Palace trước.".to_string();
            }
            out["relaunched"] = json!(relaunched);
            out["fastLaunch"] = json!(fast_launch);
            out["launchErr"] = json!(launch_err);
            if out.get("error").is_none() {
                // restart completion line — the flush log already fired above.
                let applied = out.get("applied").and_then(|v| v.as_u64()).unwrap_or(0);
                let relaunched = out.get("relaunched").and_then(|v| v.as_bool()).unwrap_or(false);
                let fast = out.get("fastLaunch").and_then(|v| v.as_bool()).unwrap_or(false);
                let launch_err = out.get("launchErr").and_then(|v| v.as_str()).unwrap_or("");
                let zh_hint = if launch_err.is_empty() { String::new() } else { format!("，启动提示：{}", launch_err) };
                let vi_mid = if relaunched {
                    if fast { " và khởi động lại siêu nhanh (Rust FastLaunch)".to_string() } else { " và mở lại Silver Palace".to_string() }
                } else if !launch_err.is_empty() {
                    format!(" (chưa mở lại được game: {})", launch_err)
                } else {
                    String::new()
                };
                filter_events().log_fmt(
                    format!("已执行一键应用并重启游戏：应用 {} 项{}", applied, zh_hint),
                    format!("Đã áp dụng {} thay đổi mod{}.", applied, vi_mid),
                );
            }
            out
        }
        "silver:workshop-toggle" => engine::workshop_toggle(&env, &a0),
        "silver:workshop-install" => {
            let out = silvernia_core::writes::wsinstall::workshop_install(&env, &a0);
            // Electron's workshop install path logs a blank separator line
            // (observed verbatim: {zh:"",en:""} on success and failure alike).
            filter_events().log("", "");
            out
        }
        "silver:workshop-auto-download" => {
            // zod boundary: z.enum(["installed-updates","notice","updates","all"])
            // on `mode` — invalid values are rejected before any work (byte-parity
            // with the issues dump electron surfaces as code "io").
            const AUTODL_MODES: [&str; 4] = ["installed-updates", "notice", "updates", "all"];
            if let Some(mv) = a0.get("mode") {
                let valid = mv.as_str().map(|s| AUTODL_MODES.contains(&s)).unwrap_or(false);
                if !valid {
                    return Some(zod_issues_error(vec![json!({
                        "code": "invalid_value",
                        "values": AUTODL_MODES,
                        "path": ["mode"],
                        "message": "Invalid option: expected one of \"installed-updates\"|\"notice\"|\"updates\"|\"all\""
                    })]));
                }
            }
            silvernia_core::writes::wsinstall::auto_download(&env, &a0)
        }
        "silver:workshop-uninstall" => engine::workshop_uninstall(&env, &a0),
        "silver:workshop-open" => wsopen::workshop_open(&ctx, args, host),
        "silver:workshop-dismiss" => wsopen::workshop_dismiss(&ctx, &a0),
        "silver:workshop-nexus-key" => keys::workshop_nexus_key(&ctx, &a0),
        "silver:extra-mods-toggle" => engine::extra_mods_toggle(&env, &a0),
        "silver:extra-mods-import" => engine::extra_mods_import(&env),
        "sp:toolbox:mod-preview" => silvernia_core::writes::toolbox_small::mod_preview(&env, &a0),
        "sp:toolbox:mod-shortcut" => silvernia_core::writes::toolbox_small::mod_shortcut(&env, &a0),
        "sp:toolbox:pick-mod-library" => silvernia_core::writes::toolbox_small::pick_mod_library(&env),
        "sp:toolbox:relaunch-admin" => json!(silvernia_core::writes::toolbox_small::relaunch_admin(host, "silver")),
        "sp:toolbox:pick-mod-sources" => silvernia_core::writes::toolbox_small::pick_mod_sources(&env, &a0),
        "sp:toolbox:select-game" => {
            let input = a0.as_str().unwrap_or("");
            let cand = silvernia_core::writes::gfx::game_sel::qr(input, "manual");
            let out = silvernia_core::writes::gfx::game_sel::select_game(&env, input);
            // Electron's useGame logs the game-location line and the launcher
            // resolution line before returning status (main_full useGame).
            if out.get("error").is_none() {
                if let Some(c) = &cand {
                    let layout = silvernia_core::writes::gfx::game_sel::ua(&c.root);
                    let exe = layout.exe.to_string_lossy().to_string();
                    filter_events().log_fmt(
                        format!("游戏位置（{}）：{}", c.label_zh, exe),
                        format!("Thư mục game ({}): {}", c.label_en, exe),
                    );
                    let game_now = silvernia_core::game::resolve(&env.user_data);
                    let launcher = game_now.as_ref().and_then(|g| g.launcher.clone());
                    match launcher {
                        Some(lp) => {
                            let lps = lp.to_string_lossy().to_string();
                            filter_events().log_fmt(
                                format!("官方启动器：{}", lps),
                                format!("Trình khởi chạy chính thức: {}", lps),
                            );
                        }
                        None => filter_events().log(
                            "未找到匹配的官方启动器，请在首页选择启动器。",
                            "Chọn trình khởi chạy chính thức tương ứng ở trang chính.",
                        ),
                    }
                }
            }
            out
        }
        "sp:toolbox:browse-game" => silvernia_core::writes::gfx::game_sel::browse_game(&env),
        "sp:toolbox:browse-launcher" => silvernia_core::writes::gfx::game_sel::browse_launcher(&env),
        "sp:toolbox:launch" | "sp:toolbox:fast-launch" => {
            use silvernia_core::writes::launch as lp;
            let fast = channel.ends_with("fast-launch");
            // `ed.optional().parse(r)` at the IPC boundary — zod parse failures
            // surface as the issues-dump io envelope before any launch work.
            if let Some(err) = validate_launch_ed(&a0) {
                return Some(err);
            }
            let Some(game) = env.game.as_ref() else {
                // MS.requireGame verbatim
                return Some(silvernia_core::writes::gfx::dlss5::P::new("invalid-path", "请先选择《白银之城》的游戏位置。", "Hãy chọn thư mục Silver Palace trước.").envelope());
            };
            let cfg = silvernia_core::writes::gfx::orch::MsConfig::load(&silvernia_core::writes::gfx::orch::GfxPaths::for_user_data(&ctx.user_data).data_dir);
            let root_str = game.root.to_string_lossy().to_string();
            let lang = cfg.data.get("lang").and_then(|v| v.as_str()).unwrap_or("en").to_string();
            let tier = silvernia_core::writes::gfx::settings::active_tier(&env).unwrap_or_default();
            let profile = silvernia_core::writes::gfx::settings::pt(if tier.is_empty() { None } else { Some(tier.as_str()) });
            let signature_restored = cfg.memo_get(&root_str, "signatureRestored").and_then(|v| v.as_bool()).unwrap_or(false);
            // the verbatim applyReShadeSignature(false) closure — constructed exactly
            // like the install channels (same InstallCtx + Events), invoked inside
            // the launch gate so event ordering matches Electron.
            let launch_paths = gfx_paths(&ctx);
            let ic = install_ctx(&env, &launch_paths, host);
            let ev = silvernia_core::writes::gfx::orch::Events {
                progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
            };
            let tier_for_closure = tier.clone();
            let signfix = || {
                if let Some(ic) = ic.as_ref() {
                    silvernia_core::writes::gfx::install::apply_reshade_signature(ic, &ev, false, &tier_for_closure);
                }
            };
            // Electron IA.launch / IA.fastLaunch handler prelude (main_full):
            // `_wsFlushQueue("pre-launch")` on both channels; normal launch also
            // `_wsLaunchEnabledTools()` and `_consolidateInGameOverlays(binDir)`,
            // all catch-swallowed. The launch hook runs it only after the file guard.
            let bin_dir_for_prelude = game.bin_dir.clone();
            let prelude = || {
                let pre_summary = engine::flush_queue(&env, "pre-launch");
                emit_queue_flush_log(&pre_summary);
                if !fast {
                    for (zh, vi) in engine::ws_launch_enabled_tools(&env, host) {
                        filter_events().log(&zh, &vi);
                    }
                    silvernia_core::writes::gfx::mfg6x::consolidate_ingame_overlays(&bin_dir_for_prelude);
                }
            };
            let stage = |launch_stage: &str| {
                crate::events::emit("sp:toolbox:on-progress", json!({"launchStage": launch_stage}));
            };
            let lcx = lp::LaunchCtx {
                game_root: root_str.clone(),
                platform: String::new(),
                bin_dir: game.bin_dir.clone(),
                launcher_exe: game.launcher.clone().map(|p| p.to_string_lossy().to_string()),
                frame_source: cfg.memo_frame_source(&root_str),
                resources_dir: silvernia_core::status::resources_dir(),
                host,
                lang,
                profile,
                signature_restored,
                mw: if a0.is_object() { Some(&a0) } else { None },
                user_data: ctx.user_data.clone(),
                game_running: env.running,
                signfix_apply: Some(&signfix),
            };
            match lp::launch_with_hooks(&lcx, fast, prelude, &stage) {
                Ok(out) => {
                    let ev = filter_events();
                    for (zh, vi) in &out.logs {
                        ev.log(zh, vi);
                    }
                    out.result
                }
                Err(e) => {
                    let ev = filter_events();
                    for (zh, vi) in &e.logs {
                        ev.log(zh, vi);
                    }
                    e.err.envelope()
                }
            }
        }
        "sp:toolbox:save-settings" => {
            let out = silvernia_core::writes::gfx::settings::save_settings(&env, &a0);
            // Electron logs the completion line before returning status; the port
            // returns the status object on success and an error envelope otherwise.
            if out.get("error").is_none() {
                filter_events().log("DLSS5 设置已写入 ReShade.ini。", "Đã lưu thiết lập DLSS5 vào ReShade.ini.");
            }
            out
        }
        "sp:toolbox:set-ray-tracing" => {
            let on = a0.as_bool().unwrap_or(false);
            let out = silvernia_core::writes::gfx::toggles::set_ray_tracing(&env, on);
            if out.get("error").is_none() {
                if on {
                    filter_events().log("已开启游戏内光线追踪（Ray Tracing）。", "Đã bật Ray Tracing trong cấu hình game.");
                } else {
                    filter_events().log("已关闭游戏内光线追踪（推荐 8 GB 显存关闭以获得更高基础帧率）。", "Đã tắt Ray Tracing trong cấu hình game (khuyến nghị trên GPU 8 GB để tăng FPS nền).");
                }
            }
            out
        }
        "sp:toolbox:set-fast-boot" => {
            let on = a0.as_bool().unwrap_or(false);
            let out = silvernia_core::writes::gfx::toggles::set_fast_boot(&env, on);
            if out.get("error").is_none() {
                if on {
                    filter_events().log("Đã bật tăng tốc nạp game UE5 (FastBoot: async loading thread + background PSO cache).", "Đã bật tăng tốc nạp game UE5 (FastBoot: AsyncLoadingThread + PSO StartupMode=3 + tăng tốc streaming).");
                } else {
                    filter_events().log("Đã tắt tăng tốc nạp UE5 (khôi phục Engine.ini mặc định).", "Đã tắt tăng tốc nạp UE5 (gỡ các khóa FastBoot khỏi Engine.ini).");
                }
            }
            out
        }
        "sp:toolbox:set-low-latency" => {
            let on = a0.as_bool().unwrap_or(false);
            let out = silvernia_core::writes::gfx::toggles::set_low_latency(&env, on);
            if out.get("error").is_none() {
                if on {
                    filter_events().log("已开启低延迟优化（Reflex On+Boost、DXGI Waitable MaxFrameLatency=1、VRR Headroom、UE5 低延迟 CVar、DLSS5 NR 1 Pass 0.50×）。", "Đã bật chế độ Giảm độ trễ tối đa (Reflex On+Boost, DXGI Waitable MaxFrameLatency=1, VRR Headroom, UE5 low-latency CVars & DLSS5 NR 1 pass 0.50×).");
                } else {
                    filter_events().log("已恢复默认延迟/同步设置。", "Đã tắt chế độ giảm độ trễ tùy chỉnh và khôi phục mặc định.");
                }
            }
            out
        }
        "sp:toolbox:consolidate-ingame" => {
            let out = silvernia_core::writes::gfx::toggles::consolidate_in_game(&env);
            if out.get("error").is_none() {
                filter_events().log("Đã khôi phục 2 giao diện gốc đẹp (Home = DLSS5 NR, Alt+Home = MFG 6×) và dọn sạch addon thừa.", "Đã khôi phục 2 giao diện gốc đẹp & hoạt động live (Home = DLSS5 NR, Alt+Home = MFG 6×), giữ 1 thanh FPS và dọn sạch Silvernia Hub cũ, FGStats & addon thừa.");
            }
            out
        }
        "silver:extra-mods-delete" => engine::extra_mods_delete(&env, &a0),
        "silver:screenshots-delete" => {
            let name = a0.as_str().or_else(|| a0.get("name").and_then(|v| v.as_str())).unwrap_or("");
            shots::screenshots_delete(&ctx, name, host)
        }
        "silver:screenshots-open-dir" => {
            let name = a0.as_str().or_else(|| a0.get("name").and_then(|v| v.as_str())).map(String::from);
            shots::screenshots_open_dir(&ctx, name.as_deref(), host)
        }
        "silver:screenshot-set-cover" | "silver:screenshots-set-cover" => {
            let mod_name = a0.get("modName").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            let scan_ctx = Ctx { user_data: ctx.user_data.clone(), game: ctx.game.clone() };
            let items = silvernia_core::mods_scan::scan_library(&scan_ctx);
            let dir = items.iter().find(|i| i.name.to_lowercase() == mod_name).map(|i| i.dir.clone());
            shots::screenshot_set_cover(&ctx, &a0, dir)
        }
        "silver:backup-create" => {
            let enabled: Vec<String> = silvernia_core::mods_scan::scan_library(&ctx)
                .iter()
                .filter(|i| i.enabled)
                .map(|i| i.name.clone())
                .collect();
            backup::backup_create(&ctx, &a0, enabled)
        }
        "silver:backup-delete" => backup::backup_delete(&ctx, &a0),
        "silver:backup-open-dir" => {
            let root = backup::backup_root(&ctx);
            let _ = std::fs::create_dir_all(&root);
            let _ = host.open_target(&silvernia_core::host::OpenTarget {
                kind: silvernia_core::host::OpenTargetKind::OpenFolder,
                path: root.clone(),
            });
            json!({"ok": true, "dir": root.to_string_lossy()})
        }
        "silver:launch-args-set" => silvernia_core::writes::gfx::shell_small::launch_args_set(&env, a0.as_str().unwrap_or("")),
        "silver:fps-osd-set" => silvernia_core::writes::gfx::shell_small::fps_osd_set(&env, &a0),
        "silver:gemini-key-set" => silvernia_core::writes::gfx::shell_small::gemini_key_set(&env, &a0),
        "silver:app-update-prefs-set" => silvernia_core::writes::gfx::shell_small::app_update_prefs_set(&env, &a0),
        "silver:gh-star-repo" => {
            let put_star = |token: &str| -> Option<u16> {
                let url = format!("https://api.github.com/user/starred/{}", silvernia_core::writes::gfx::shell_small::GH_STAR_REPO);
                let resp = ureq::put(&url)
                    .header("authorization", &format!("Bearer {}", token))
                    .header("accept", "application/vnd.github+json")
                    .header("user-agent", "SilverniaLauncher/2.0.0")
                    .send_empty();
                match resp {
                    Ok(r) => Some(r.status().as_u16()),
                    Err(ureq::Error::StatusCode(code)) => Some(code),
                    Err(_) => None,
                }
            };
            silvernia_core::writes::gfx::shell_small::gh_star_repo(&env, host, &put_star)
        }
        "sp:toolbox:set-freecam-dither" => {
            use silvernia_core::writes::gfx::freecam;
            let Some(game) = env.game.as_ref() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("invalid-path", "请先在首页选择《白银之城》游戏位置。", "Hãy chọn thư mục Silver Palace ở trang Chơi trước.").envelope());
            };
            let paths = gfx_paths(&ctx);
            if !paths.resources_dir.is_dir() {
                return Some(silvernia_core::writes::gfx::dlss5::P::new(
                    "missing-payload",
                    "缺少内置资源目录，无法操作虚化自由视角。",
                    "Không tìm thấy thư mục tài nguyên đi kèm.",
                )
                .envelope());
            }
            let Some(enable) = a0.as_bool() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new(
                    "invalid-input", "无效的开关值。", "Giá trị bật/tắt không hợp lệ.",
                )
                .envelope());
            };
            let ev = filter_events();
            match freecam::toggle_for_profile(
                &game.root, &paths.resources_dir, &paths.data_dir, enable, env.game_running(),
            ) {
                Ok(_) => {
                    if enable {
                        ev.log("已开启虚化自由视角，可在功能 Mod 中查看按键。", "Đã bật FreeCam & Chống mờ. Xem phím tắt chi tiết trong mục Mod chức năng.");
                    } else {
                        ev.log("已关闭虚化自由视角。", "Đã tắt FreeCam và Anti-Dither.");
                    }
                    silvernia_core::status::toolbox_status(&ctx, true)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:save-freecam-config" => {
            use silvernia_core::writes::gfx::freecam;
            let Some(game) = env.game.as_ref() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("invalid-path", "请先在首页选择《白银之城》游戏位置。", "Hãy chọn thư mục Silver Palace ở trang Chơi trước.").envelope());
            };
            let paths = gfx_paths(&ctx);
            let resources = paths.resources_dir.is_dir().then_some(paths.resources_dir.as_path());
            let ev = filter_events();
            match freecam::save_for_profile(&game.root, resources, &paths.data_dir, &a0) {
                Ok(res) => {
                    let installed = res.config.get("installed").and_then(|v| v.as_bool()).unwrap_or(false);
                    if installed {
                        ev.log("已保存虚化自由视角设置，游戏运行中约 0.2 秒内生效。", "Đã lưu thiết lập FreeCam và Anti-Dither. Trò chơi sẽ áp dụng sau khoảng 0,2 giây.");
                    } else {
                        ev.log("已保存虚化自由视角设置，开启后生效。", "Đã lưu thiết lập FreeCam và Anti-Dither. Các thay đổi sẽ có hiệu lực khi bạn bật tính năng này.");
                    }
                    res.config
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:install-mfg6x" => {
            let Some(game) = env.game.as_ref() else {
                return silvernia_core::writes::gfx::dlss5::P::new("invalid-path", "请先在首页选择《白银之城》游戏位置。", "Hãy chọn thư mục Silver Palace ở trang Chơi trước.").envelope().into();
            };
            let paths = gfx_paths(&ctx);
            use silvernia_core::writes::gfx::mfg6x;
            let payload = paths.resources_dir.join("mfg6x");
            if !payload.is_dir() {
                return silvernia_core::writes::gfx::dlss5::P::new("missing-payload", "未找到内置 MFG 6× 组件包（resources\\silver\\mfg6x）。", "Không tìm thấy gói MFG 6× trong resources\\silver\\mfg6x.").envelope().into();
            }
            if env.game_running() {
                return silvernia_core::writes::gfx::dlss5::P::new("running", "请先关闭《白银之城》游戏后再安装 MFG 6×。", "Hãy đóng game Silver Palace trước khi cài MFG 6×.").envelope().into();
            }
            if silvernia_core::writes::gfx::install::status_of(&game.bin_dir) != "installed" {
                let Some(ic) = install_ctx(&env, &paths, host) else {
                    return silvernia_core::writes::gfx::dlss5::P::new("state", "未选择游戏。", "Chưa chọn game.").envelope().into();
                };
                let ev2 = silvernia_core::writes::gfx::orch::Events {
                    progress: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-progress", v)),
                    log: std::sync::Arc::new(|v: Value| crate::events::emit("sp:toolbox:on-log", v)),
                };
                if let Err(e) = silvernia_core::writes::gfx::install::with_lock(&ic, || {
                    silvernia_core::writes::gfx::install::install_locked(&ic, &ev2, env!("CARGO_PKG_VERSION"))
                }) {
                    return e.envelope().into();
                }
            }
            let mc = mfg6x::MfgCtx {
                game_root: &game.root,
                bin_dir: &game.bin_dir,
                resources_dir: &paths.resources_dir,
                game_running: env.game_running(),
            };
            match mfg6x::install_files(&mc) {
                Ok(()) => {
                    let ev = filter_events();
                    ev.log(
                        "已安装 MFG 6× + DLSS 5 NR 显存解锁与低延迟优化（Streamline 2.14.16 / DLSS 310.9.16），原文件已备份至 _Backups。",
                        "Đã cài MFG 6× + bỏ giới hạn VRAM + tối ưu giảm độ trễ (Streamline 2.14.16 / DLSS 310.9.16). Tệp gốc đã được sao lưu trong _Backups.",
                    );
                    silvernia_core::status::toolbox_status(&ctx, true)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:uninstall-mfg6x" => {
            let Some(game) = env.game.as_ref() else {
                return silvernia_core::writes::gfx::dlss5::P::new("invalid-path", "请先在首页选择《白银之城》游戏位置。", "Hãy chọn thư mục Silver Palace ở trang Chơi trước.").envelope().into();
            };
            if env.game_running() {
                return silvernia_core::writes::gfx::dlss5::P::new("running", "请先关闭《白银之城》游戏后再卸载 MFG 6×。", "Hãy đóng game Silver Palace trước khi gỡ MFG 6×.").envelope().into();
            }
            let paths = gfx_paths(&ctx);
            use silvernia_core::writes::gfx::mfg6x;
            let mc = mfg6x::MfgCtx {
                game_root: &game.root,
                bin_dir: &game.bin_dir,
                resources_dir: &paths.resources_dir,
                game_running: env.game_running(),
            };
            match mfg6x::uninstall(&mc) {
                Ok(()) => {
                    let ev = filter_events();
                    ev.log("已卸载 MFG 6× 并恢复原文件备份。", "Đã gỡ MFG 6× và khôi phục tệp gốc từ bản sao lưu.");
                    silvernia_core::status::toolbox_status(&ctx, true)
                }
                Err(e) => e.envelope(),
            }
        }
        "sp:toolbox:freecam-config" => {
            let Some(game) = env.game.as_ref() else {
                return Some(silvernia_core::writes::gfx::dlss5::P::new("invalid-path", "请先在首页选择《白银之城》游戏位置。", "Hãy chọn thư mục Silver Palace ở trang Chơi trước.").envelope());
            };
            let paths = gfx_paths(&ctx);
            let memo = silvernia_core::writes::gfx::game_sel::memo_get(&env.user_data, &game.root);
            let saved = memo.get("freeCamIni").and_then(|x| x.as_str()).map(|s| s.to_string());
            let resources = paths.resources_dir.is_dir().then_some(paths.resources_dir.as_path());
            silvernia_core::writes::gfx::freecam::freecam_config_values(&game.root, resources, saved.as_deref())
        }
"silver:proxy-dll-set" => {
            let mode = a0.get("mode").and_then(|v| v.as_str()).unwrap_or("").to_string();
            silvernia_core::writes::gfx::shell_small::proxy_dll_set(&env, &mode)
        }
        "silver:spf-status" => silvernia_core::writes::spf::spf_status(&env),
        "silver:mod-folders" => silvernia_core::writes::modfolders::mod_folders(&env),
        "silver:vi-preferences" => match silvernia_core::vietnam::preferences(None) {
            Ok(v) => v,
            Err(e) => json!({"ok": false, "error": e}),
        },
        "silver:vi-preferences-save" => {
            if env.game_running() {
                json!({"ok": false, "error": "game running"})
            } else {
                match silvernia_core::vietnam::preferences(Some(&a0)) {
                    Ok(v) => v,
                    Err(e) => json!({"ok": false, "error": e}),
                }
            }
        }
        "silver:spf-install" => silvernia_core::writes::spf::spf_install(&env, &a0),
        "silver:spf-toggle" => silvernia_core::writes::spf::spf_toggle(&env, &a0),
        "silver:spf-remove" => silvernia_core::writes::spf::spf_remove(&env),
        "silver:spf-pick" => {
            let title = args
                .first()
                .and_then(|a| a.get("title"))
                .and_then(|t| t.as_str())
                .unwrap_or("SPF.asi / ZIP")
                .to_string();
            let picked = host.pick(&silvernia_core::host::PickOptions {
                title,
                filters: vec![("SPF".into(), vec!["asi".into(), "zip".into()])],
                default_path: None,
                multi: false,
                directory: false,
            });
            match picked {
                Ok(Some(paths)) => match paths.first() {
                    Some(p) => json!({"path": p.to_string_lossy()}),
                    None => Value::Null,
                },
                _ => Value::Null,
            }
        }
        "silver:backup-restore" => {
            let items: Vec<(String, bool)> = silvernia_core::mods_scan::scan_library(&ctx)
                .iter()
                .map(|i| (i.name.clone(), i.enabled))
                .collect();
            let running = silvernia_core::game::game_running();
            let env2 = env_for(&ctx, host);
            let layout = env2.layout();
            let toggle = move |name: &str, on: bool| {
                if let Some(l) = layout.as_ref() {
                    if let Ok(ti) = silvernia_core::mods::tiops::TiEnv::new(&l.root, engine::effective_library(&env2, l), env2.tx_run(l)) {
                        let _ = if on { ti.enable(name, None) } else { ti.disable_or_delete(name, false) };
                    }
                }
            };
            let ctx3 = Ctx { user_data: ctx.user_data.clone(), game: ctx.game.clone() };
            let safety = move || {
                silvernia_core::mods_scan::scan_library(&ctx3)
                    .iter()
                    .filter(|i| i.enabled)
                    .map(|i| i.name.clone())
                    .collect()
            };
            backup::backup_restore(&ctx, &a0, running, items, toggle, safety)
        }
        "mods:workshop-toggle-like" | "silver:workshop-toggle-like" => {
            likes::workshop_toggle_like(&ctx, &UreqLikes, &a0)
        }
        "silver:agent-bridge-set-enabled" => silvernia_core::agentbridge::set_enabled(&ctx, a0.as_bool().unwrap_or(false)),
        "sp:toolbox:open-download" => silvernia_core::misc::open_download(&a0, host),
        "silver:app-update-download" => silvernia_core::update::app_update_download(|ev| crate::events::emit("silver:app-update-progress", ev)),
        "silver:app-update-apply" => silvernia_core::update::app_update_apply(host),
        "silver:workshop-translate" => silvernia_core::workshop::workshop_translate(&ctx, a0.as_bool().unwrap_or(false)),
        _ => {
            if channel == "sp:toolbox:mods" {
                let action = a0.get("action").and_then(|v| v.as_str()).unwrap_or("");
                if !action.is_empty() && action != "list" {
                    return Some(engine::toolbox_mods_write(&env, &a0));
                }
                return None;
            }
            return None;
        }
    };
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::IpcState;

    fn tdir(tag: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CTR: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "silvernia-wd-test-{}-{}-{}-{}",
            tag,
            std::process::id(),
            nanos,
            CTR.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn test_state(tag: &str) -> (IpcState, std::path::PathBuf) {
        let dir = tdir(tag);
        let st = IpcState {
            lang: std::sync::Mutex::new("en".into()),
            user_data: dir.clone(),
        };
        (st, dir)
    }

    #[test]
    fn no_game_err_and_try_write_routing() {
        let env = no_game_err().envelope();
        assert_eq!(env["ok"], false);
        assert_eq!(env["error"]["code"], "state");
        assert!(!env["error"]["message"]["zh"].as_str().unwrap().is_empty());
        assert!(!env["error"]["message"]["en"].as_str().unwrap().is_empty());

        let (st, dir) = test_state("routes");
        assert!(try_write(&st, "silver:does-not-exist", &[]).is_none());
        assert!(try_write(&st, "sp:toolbox:mods", &[json!({"action": "list"})]).is_none());
        assert!(try_write(&st, "sp:toolbox:mods", &[json!({})]).is_none());

        let cancel = try_write(&st, "sp:toolbox:cancel", &[]).expect("cancel handled");
        assert_eq!(cancel["ok"], true);

        let ab = try_write(&st, "silver:agent-bridge-set-enabled", &[json!(false)])
            .expect("agent-bridge handled");
        assert_eq!(ab["enabled"], false);
        assert_eq!(ab["running"], false);

        let ctx = Ctx { user_data: dir.clone(), game: None };
        let host = silvernia_core::host::select_host();
        let wenv = env_for(&ctx, host.as_ref());
        let fs = gfx_dispatch(&wenv, &ctx, host.as_ref(), "sp:toolbox:set-frame-source", &json!("none"))
            .expect("set-frame-source handled");
        assert_eq!(fs["ok"], false);
        assert_eq!(fs["error"]["code"], "state");

        let dither = try_write(&st, "sp:toolbox:set-freecam-dither", &[json!(true)])
            .expect("dither handled");
        assert_eq!(dither["ok"], false);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
