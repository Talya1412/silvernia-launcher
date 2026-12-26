//! set-ray-tracing / set-fast-boot / set-low-latency / consolidate-ingame —
//! exact ports of the 1.7.6.11 core methods incl. verbatim (sometimes
//! mis-translated in the original) texts. Mutations go through run_tx.
use super::settings::{encode_for_write, ha, ie, ma_write, read_err_envelope, require_game, se, te_read_edit};
use crate::mods::plan::GameLayout2;
use crate::mods::tx::FsOp;
use crate::writes::engine::{err_envelope, WriteEnv};
use serde_json::{json, Value};
use std::path::Path;

fn game_running() -> bool {
    crate::process::find_process("SilverPalaceClient-Win64-Shipping.exe") || crate::process::find_process("SilverPalaceClient.exe")
}

fn status_after(env: &WriteEnv) -> Value {
    crate::status::toolbox_status(
        &crate::readers::Ctx { user_data: env.user_data.clone(), game: crate::game::resolve(&env.user_data) },
        true,
    )
}

fn write_ops_run(env: &WriteEnv, layout: &GameLayout2, ops: &[FsOp]) -> Result<(), Value> {
    if ops.is_empty() {
        return Ok(());
    }
    let run = env.tx_run(layout);
    crate::mods::tx::run_tx(&run, ops, json!({}), json!({"kind": "gfx-toggles"}))
        .map(|_| ())
        .map_err(|e| err_envelope("io", &format!("写入文件失败：{}", e), &format!("Không ghi được tệp: {}", e)))
}

fn replace_line_regex(text: &str, pat: &str, replacement: &str) -> (String, bool) {
    let re = regex::Regex::new(pat).expect("valid regex");
    if re.is_match(text) {
        (re.replace(text, replacement).to_string(), true)
    } else {
        (text.to_string(), false)
    }
}

// ---------- set-ray-tracing ----------

pub fn set_ray_tracing(env: &WriteEnv, on: bool) -> Value {
    let game = match require_game(env) {
        Ok(g) => g,
        Err(e) => return e,
    };
    if game_running() {
        return err_envelope(
            "running",
            "请先关闭《白银之城》游戏后再修改光线追踪设置。",
            "Hãy đóng game Silver Palace trước khi đổi cài đặt Ray Tracing.",
        );
    }
    let saved = game.root.join("SilverPalace").join("Saved");
    let ini = saved.join("Config").join("WindowsClient").join("GameUserSettings.ini");
    let gfx = saved.join("LocalCache").join("GraphicsQuality.json");
    if !ini.is_file() {
        return err_envelope(
            "not-found",
            "未找到 GameUserSettings.ini，请先启动一次游戏生成配置文件。",
            "Không tìm thấy GameUserSettings.ini. Hãy mở game ít nhất một lần trước.",
        );
    }
    let mut ops = vec![];
    let ini_et = match te_read_edit(&ini) {
        Ok(Some(et)) => et,
        Ok(None) => unreachable!("existence checked above"),
        Err(e) => return read_err_envelope(&e),
    };
    let mut o = ini_et.text.clone();
    let val = if on { "3" } else { "0" };
    let (after, matched) = replace_line_regex(&o, r"(?m)^sg\.RayTracingQuality=\d+", &format!("sg.RayTracingQuality={}", val));
    if matched {
        o = after;
    } else {
        let re3 = regex::Regex::new(r"(?m)(^\[ScalabilityGroups\]\r?\n)").expect("re");
        let rep = format!("$1sg.RayTracingQuality={}\r\n", val);
        o = re3.replace(&o.clone(), rep.as_str()).to_string();
    }
    let enable = if on { "True" } else { "False" };
    let re4 = regex::Regex::new(r"(?im)^r\.RayTracing\.EnableinGame=(?:True|False)").expect("re");
    if re4.is_match(&o) {
        o = re4.replace(&o, format!("r.RayTracing.EnableinGame={}", enable)).to_string();
    } else {
        o = format!("{}\r\n\r\n[RayTracing]\r\nr.RayTracing.EnableinGame={}\r\n", o.trim_end(), enable);
    }
    ops.push(FsOp::WriteFile { path: ini.clone(), data: ini_et.encode(&o) });
    if gfx.is_file() {
        let gfx_et = match te_read_edit(&gfx) {
            Ok(Some(et)) => et,
            Ok(None) => unreachable!("is_file checked"),
            Err(e) => return read_err_envelope(&e),
        };
        let r = gfx_et.text.clone();
        let re5 = regex::Regex::new(r#"(?i)("RayTracingEnabled"\s*:\s*)(?:true|false)\b"#).expect("re");
        let rep = format!("$1{}", if on { "true" } else { "false" });
        let out = re5.replace(&r, rep.as_str()).to_string();
        if out != r {
            ops.push(FsOp::WriteFile { path: gfx.clone(), data: gfx_et.encode(&out) });
        }
    }
    let layout = GameLayout2 { root: game.root.clone(), bin_dir: game.bin_dir.clone() };
    if let Err(e) = write_ops_run(env, &layout, &ops) {
        return e;
    }
    status_after(env)
}

// ---------- set-fast-boot ----------

const FASTBOOT_OFF_KEYS: &str = r"(?i)^(?:r\.ShaderPipelineCache\.(?:StartupMode|BatchTime|BackgroundBatchTime)|r\.CreateShadersOnLoad|gc\.TimeBetweenPurgingPendingKillObjects|s\.AsyncLoadingThreadEnabled|s\.AsyncLoadingUseFullTimeLimit|s\.AsyncLoadingTimeLimit|s\.PriorityAsyncLoadingExtraTime|s\.UseBackgroundLevelStreaming|s\.LevelStreamingActorsUpdateTimeLimit|s\.LevelStreamingComponentsRegistrationGranularity)\s*=";

/// `_applyFastBootFile` — returns the ops to perform.
pub fn apply_fast_boot_file(root: &Path, on: bool) -> Result<Vec<FsOp>, crate::edittext::EditReadError> {
    let ini = root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient").join("Engine.ini");
    let mk = root.join(".sp-no-fastboot");
    let mut ops = vec![];
    if on {
        if mk.exists() {
            ops.push(FsOp::RemoveFile { path: mk.clone() });
        }
    } else if !mk.exists() {
        ops.push(FsOp::WriteFile { path: mk.clone(), data: vec![] });
    }
    if ini.is_file() || on {
        let ini_et = if ini.is_file() { te_read_edit(&ini)? } else { None };
        let mut o = if let Some(et) = &ini_et {
            et.text.clone()
        } else {
            "[/Script/Engine.RendererSettings]\r\n".to_string()
        };
        if on {
            o = ie(
                &o,
                "/Script/Engine.RendererSettings",
                &[
                    ("r.ShaderPipelineCache.StartupMode".into(), "3".into()),
                    ("r.ShaderPipelineCache.BatchTime".into(), "16.0".into()),
                    ("r.ShaderPipelineCache.BackgroundBatchTime".into(), "2.0".into()),
                    ("r.CreateShadersOnLoad".into(), "0".into()),
                    ("gc.TimeBetweenPurgingPendingKillObjects".into(), "60".into()),
                ],
            );
            o = ie(
                &o,
                "/Script/Engine.StreamingSettings",
                &[
                    ("s.AsyncLoadingThreadEnabled".into(), "1".into()),
                    ("s.AsyncLoadingUseFullTimeLimit".into(), "1".into()),
                    ("s.AsyncLoadingTimeLimit".into(), "15.0".into()),
                    ("s.PriorityAsyncLoadingExtraTime".into(), "30.0".into()),
                    ("s.UseBackgroundLevelStreaming".into(), "1".into()),
                    ("s.LevelStreamingActorsUpdateTimeLimit".into(), "10.0".into()),
                    ("s.LevelStreamingComponentsRegistrationGranularity".into(), "25".into()),
                ],
            );
        } else {
            let re = regex::Regex::new(FASTBOOT_OFF_KEYS).expect("re");
            o = o
                .split('\n')
                .filter(|r| !re.is_match(r.trim_end_matches('\r').trim()))
                .collect::<Vec<_>>()
                .join("\r\n");
        }
        let out = se(&o);
        ops.push(FsOp::WriteFile { path: ini.clone(), data: encode_for_write(ini_et.as_ref(), &out) });
    }
    let rs = root.join("SilverPalace").join("Binaries").join("Win64").join("ReShade.ini");
    if on && rs.is_file() {
        let rs_et = te_read_edit(&rs)?;
        let raw = rs_et.as_ref().map(|e| e.text.clone()).unwrap_or_default();
        if !raw.is_empty() {
            let pp = ha(&raw, "GENERAL", "PresetPath").unwrap_or_default().trim().to_lowercase();
            let dis = pp.is_empty() || pp.ends_with("disabled.ini");
            let upd = se(&ie(
                &raw,
                "GENERAL",
                &[
                    ("SkipLoadingDisabledEffects".into(), "1".into()),
                    ("NoReloadOnInit".into(), if dis { "1".into() } else { "0".into() }),
                    ("PresetTransitionDuration".into(), "0".into()),
                ],
            ));
            if upd != raw {
                ops.push(FsOp::WriteFile { path: rs, data: encode_for_write(rs_et.as_ref(), &upd) });
            }
        }
    }
    Ok(ops)
}

pub fn set_fast_boot(env: &WriteEnv, on: bool) -> Value {
    let game = match require_game(env) {
        Ok(g) => g,
        Err(e) => return e,
    };
    if game_running() {
        // note: the original ships the Vietnamese text in BOTH languages here — verbatim.
        return err_envelope(
            "running",
            "Hãy đóng game Silver Palace trước khi đổi chế độ tăng tốc nạp UE5.",
            "Hãy đóng game Silver Palace trước khi đổi chế độ tăng tốc nạp UE5.",
        );
    }
    let ops = match apply_fast_boot_file(&game.root, on) {
        Ok(o) => o,
        Err(e) => return read_err_envelope(&e),
    };
    let layout = GameLayout2 { root: game.root.clone(), bin_dir: game.bin_dir.clone() };
    if let Err(e) = write_ops_run(env, &layout, &ops) {
        return e;
    }
    status_after(env)
}

// ---------- set-low-latency ----------

const LOWLAT_OFF_KEYS: &str = r"(?i)^r\.(?:Streamline\.Reflex\.(?:Enable|Mode)|D3D12\.(?:MaxFrameLatency|AllowTearing)|VSync|OneFrameThreadLag|GTSyncType|Streaming\.(?:LimitPoolSizeToVRAM|PoolSize)|MotionBlurQuality|SceneColorFringeQuality)\s*=";

/// `_applyLowLatencyFiles`.
pub fn apply_low_latency_files(root: &Path, bin_dir: &Path, on: bool) -> Result<Vec<FsOp>, crate::edittext::EditReadError> {
    let mut ops = vec![];
    let ini = bin_dir.join("ReShade.ini");
    if ini.is_file() {
        let rs_et = te_read_edit(&ini)?;
        let raw = rs_et.as_ref().map(|e| e.text.clone()).unwrap_or_default();
        let n = if on {
            let mut n = ie(
                &raw,
                "RenoDX.DLSS5",
                &[
                    ("NRPasses".into(), "1".into()),
                    ("NRFollowInputRes".into(), "0".into()),
                    ("NRResolutionScale".into(), "0.50".into()),
                    ("NRVramBuffering".into(), "2".into()),
                    ("NROpticalFlowLevel".into(), "0".into()),
                    ("NROpticalFlowGrid".into(), "0".into()),
                    ("NROpticalFlowHalf".into(), "1".into()),
                ],
            );
            let cur_t = ha(&n, "RenoDX.MFGUnlock", "DynamicTargetFPS");
            let mut entries: Vec<(String, String)> = vec![
                ("ReflexModeOverride".into(), "3".into()),
                ("ReflexPacingMethod".into(), "0".into()),
                ("ReflexVrrHeadroomEnabled".into(), "1".into()),
                ("ReflexVrrHeadroomBasisPoints".into(), "300".into()),
            ];
            if !(cur_t.is_some() && cur_t.as_deref() != Some("0")) {
                entries.push(("DynamicTargetFPS".into(), "0".into()));
            }
            n = ie(&n, "RenoDX.MFGUnlock", &entries);
            n
        } else {
            let n = ie(
                &raw,
                "RenoDX.DLSS5",
                &[
                    ("NRVramBuffering".into(), "0".into()),
                    ("NROpticalFlowLevel".into(), "1".into()),
                    ("NROpticalFlowGrid".into(), "1".into()),
                    ("NROpticalFlowHalf".into(), "0".into()),
                ],
            );
            ie(
                &n,
                "RenoDX.MFGUnlock",
                &[
                    ("ReflexModeOverride".into(), "0".into()),
                    ("ReflexPacingMethod".into(), "0".into()),
                    ("ReflexVrrHeadroomEnabled".into(), "0".into()),
                ],
            )
        };
        let out = se(&n);
        ops.push(FsOp::WriteFile { path: ini.clone(), data: encode_for_write(rs_et.as_ref(), &out) });
    }
    let eng = root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient").join("Engine.ini");
    if eng.is_file() || on {
        let eng_et = if eng.is_file() { te_read_edit(&eng)? } else { None };
        let mut o = if let Some(et) = &eng_et {
            et.text.clone()
        } else {
            "[/Script/Engine.RendererSettings]\r\n".to_string()
        };
        if on {
            o = ie(
                &o,
                "/Script/Engine.RendererSettings",
                &[
                    ("r.Streamline.Reflex.Enable".into(), "1".into()),
                    ("r.Streamline.Reflex.Mode".into(), "3".into()),
                    ("r.D3D12.MaxFrameLatency".into(), "1".into()),
                    ("r.D3D12.AllowTearing".into(), "1".into()),
                    ("r.VSync".into(), "0".into()),
                    ("r.OneFrameThreadLag".into(), "0".into()),
                    ("r.GTSyncType".into(), "1".into()),
                    ("r.Streaming.LimitPoolSizeToVRAM".into(), "1".into()),
                    ("r.Streaming.PoolSize".into(), "2400".into()),
                    ("r.MotionBlurQuality".into(), "0".into()),
                    ("r.SceneColorFringeQuality".into(), "0".into()),
                ],
            );
        } else {
            let re = regex::Regex::new(LOWLAT_OFF_KEYS).expect("re");
            o = o
                .split('\n')
                .filter(|r| !re.is_match(r.trim_end_matches('\r').trim()))
                .collect::<Vec<_>>()
                .join("\r\n");
        }
        let out = se(&o);
        ops.push(FsOp::WriteFile { path: eng.clone(), data: encode_for_write(eng_et.as_ref(), &out) });
    }
    Ok(ops)
}

pub fn set_low_latency(env: &WriteEnv, on: bool) -> Value {
    let game = match require_game(env) {
        Ok(g) => g,
        Err(e) => return e,
    };
    if game_running() {
        return err_envelope(
            "running",
            "请先关闭《白银之城》游戏后再切换低延迟优化。",
            "Hãy đóng game Silver Palace trước khi đổi chế độ giảm độ trễ.",
        );
    }
    let ops = match apply_low_latency_files(&game.root, &game.bin_dir, on) {
        Ok(o) => o,
        Err(e) => return read_err_envelope(&e),
    };
    let layout = GameLayout2 { root: game.root.clone(), bin_dir: game.bin_dir.clone() };
    if let Err(e) = write_ops_run(env, &layout, &ops) {
        return e;
    }
    status_after(env)
}

// ---------- consolidate-ingame ----------

/// `_consolidateInGameOverlays` — best-effort per-file like Electron (each
/// write failure ignored there); the removals are force-rm with ignored
/// errors in the original, so they are direct (not journaled) here too.
pub fn consolidate_in_game_overlays(bin_dir: &Path) {
    for junk in ["silvernia-hub.addon64", "sp-filters.addon64", "fg-stats.addon64", "ReShade2.ini"] {
        let jp = bin_dir.join(junk);
        if jp.exists() {
            let _ = std::fs::remove_file(&jp);
        }
    }
    let mfg_ini = bin_dir.join("MFGAdaUnlock.ini");
    if mfg_ini.is_file() {
        let orig = match te_read_edit(&mfg_ini) {
            Ok(Some(et)) => et.text,
            _ => return,
        };
        let mut m = ie(&orig, "Panel", &[("Window".into(), "1".into())]);
        m = ie(&m, "Overlay", &[("PerfOverlay".into(), "0".into())]);
        let out = se(&m);
        if out != orig {
            let _ = ma_write(&mfg_ini, &out);
        }
    }
    let rs_ini = bin_dir.join("ReShade.ini");
    if rs_ini.is_file() {
        let orig = match te_read_edit(&rs_ini) {
            Ok(Some(et)) => et.text,
            _ => return,
        };
        let mut rt = orig.clone();
        if ha(&rt, "RenoDX.DLSS5", "NRUiRenderer").as_deref() == Some("0") {
            rt = ie(&rt, "RenoDX.DLSS5", &[("NRUiRenderer".into(), "1".into())]);
        }
        if ha(&rt, "FGStats", "Show").as_deref() != Some("0") {
            rt = ie(&rt, "FGStats", &[("Show".into(), "0".into())]);
        }
        if ha(&rt, "OVERLAY", "ShowFPS").is_none() {
            rt = ie(&rt, "OVERLAY", &[("ShowFPS".into(), "1".into()), ("FPSPosition".into(), "1".into())]);
        }
        let out = se(&rt);
        if out != orig {
            let _ = ma_write(&rs_ini, &out);
        }
    }
    let meta = bin_dir.join("sp-dlss5-install.json");
    if meta.is_file() {
        if let Ok(text) = std::fs::read_to_string(&meta) {
            if let Ok(mut m2) = serde_json::from_str::<Value>(&text) {
                let filtered_len = m2.get("files").and_then(|f| f.as_array()).map(|files| {
                    files
                        .iter()
                        .filter(|f| {
                            let name = f.get("name").and_then(|n| n.as_str()).unwrap_or("").to_lowercase();
                            !["fg-stats.addon64", "silvernia-hub.addon64"].contains(&name.as_str())
                        })
                        .count()
                });
                if let (Some(fl), Some(files)) = (filtered_len, m2.get("files").and_then(|f| f.as_array())) {
                    if fl != files.len() {
                        let kept: Vec<Value> = files
                            .iter()
                            .filter(|f| {
                                let name = f.get("name").and_then(|n| n.as_str()).unwrap_or("").to_lowercase();
                                !["fg-stats.addon64", "silvernia-hub.addon64"].contains(&name.as_str())
                            })
                            .cloned()
                            .collect();
                        m2["files"] = Value::Array(kept);
                        let mut ser = serde_json::to_string_pretty(&m2).unwrap_or_default();
                        // original writes JSON.stringify(m2,null,4)+"\n"
                        ser = super::settings::reindent4(&ser);
                        ser.push('\n');
                        let _ = std::fs::write(&meta, ser.as_bytes());
                    }
                }
            }
        }
    }
}

pub fn consolidate_in_game(env: &WriteEnv) -> Value {
    let game = match require_game(env) {
        Ok(g) => g,
        Err(e) => return e,
    };
    if game_running() {
        // verbatim: Vietnamese in both fields in the original.
        return err_envelope(
            "running",
            "Hãy đóng game Silver Palace trước khi đồng bộ bảng điều chỉnh trong game.",
            "Hãy đóng game Silver Palace trước khi đồng bộ bảng điều chỉnh trong game.",
        );
    }
    consolidate_in_game_overlays(&game.bin_dir);
    status_after(env)
}
