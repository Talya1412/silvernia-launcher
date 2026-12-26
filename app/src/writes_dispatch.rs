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

/// Returns Some(response) when the channel is a write channel we implement.
pub fn try_write(state: &IpcState, channel: &str, args: &[Value]) -> Option<Value> {
    let ctx = ctx_of(state);
    let host = silvernia_core::host::select_host();
    let host = host.as_ref();
    let a0 = args.first().cloned().unwrap_or(Value::Null);
    let env = env_for(&ctx, host);
    let v = match channel {
        "silver:mod-meta-set" => engine::mod_meta_set(&env, &a0),
        "silver:mod-rename" => engine::mod_rename(&env, &a0),
        "silver:mod-bulk-action" => engine::mod_bulk_action(&env, &a0),
        "silver:mod-set-priority" => engine::mod_set_priority(&env, &a0),
        "silver:mod-queue-remove" => queue::queue_remove(&ctx, &a0),
        "silver:mod-queue-flush" => engine::mod_queue_flush(&env),
        "silver:mod-queue-apply-restart" => engine::mod_queue_apply_restart(&env, &a0),
        "silver:workshop-toggle" => engine::workshop_toggle(&env, &a0),
        "silver:workshop-install" => silvernia_core::writes::wsinstall::workshop_install(&env, &a0),
        "silver:workshop-auto-download" => silvernia_core::writes::wsinstall::auto_download(&env, &a0),
        "silver:workshop-uninstall" => engine::workshop_uninstall(&env, &a0),
        "silver:workshop-open" => wsopen::workshop_open(&ctx, args, host),
        "silver:workshop-dismiss" => wsopen::workshop_dismiss(&ctx, &a0),
        "silver:workshop-nexus-key" => keys::workshop_nexus_key(&ctx, &a0),
        "silver:extra-mods-toggle" => engine::extra_mods_toggle(&env, &a0),
        "silver:extra-mods-import" => engine::extra_mods_import(&env),
        "sp:toolbox:mod-preview" => silvernia_core::writes::toolbox_small::mod_preview(&env, &a0),
        "sp:toolbox:mod-shortcut" => silvernia_core::writes::toolbox_small::mod_shortcut(&env, &a0),
        "sp:toolbox:pick-mod-library" => silvernia_core::writes::toolbox_small::pick_mod_library(&env),
        "sp:toolbox:pick-mod-sources" => silvernia_core::writes::toolbox_small::pick_mod_sources(&env, &a0),
        "sp:toolbox:select-game" => {
            let input = a0.as_str().unwrap_or("");
            silvernia_core::writes::gfx::game_sel::select_game(&env, input)
        }
        "sp:toolbox:browse-game" => silvernia_core::writes::gfx::game_sel::browse_game(&env),
        "sp:toolbox:browse-launcher" => silvernia_core::writes::gfx::game_sel::browse_launcher(&env),
        "sp:toolbox:save-settings" => silvernia_core::writes::gfx::settings::save_settings(&env, &a0),
        "sp:toolbox:set-ray-tracing" => silvernia_core::writes::gfx::toggles::set_ray_tracing(&env, a0.as_bool().unwrap_or(false)),
        "sp:toolbox:set-fast-boot" => silvernia_core::writes::gfx::toggles::set_fast_boot(&env, a0.as_bool().unwrap_or(false)),
        "sp:toolbox:set-low-latency" => silvernia_core::writes::gfx::toggles::set_low_latency(&env, a0.as_bool().unwrap_or(false)),
        "sp:toolbox:consolidate-ingame" => silvernia_core::writes::gfx::toggles::consolidate_in_game(&env),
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
        "silver:proxy-dll-set" => {
            let mode = a0.get("mode").and_then(|v| v.as_str()).unwrap_or("").to_string();
            silvernia_core::writes::gfx::shell_small::proxy_dll_set(&env, &mode)
        }
        "silver:spf-status" => silvernia_core::writes::spf::spf_status(&env),
        "silver:spf-install" => silvernia_core::writes::spf::spf_install(&env, &a0),
        "silver:spf-toggle" => silvernia_core::writes::spf::spf_toggle(&env, &a0),
        "silver:spf-remove" => silvernia_core::writes::spf::spf_remove(&env),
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
