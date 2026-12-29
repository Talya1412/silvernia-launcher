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
        let rep = format!("${{1}}sg.RayTracingQuality={}\r\n", val);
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
        let rep = format!("${{1}}{}", if on { "true" } else { "false" });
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
            // oracle: split(/\r?\n/) then join("\r\n") — splitting on '\n' alone
            // leaves the '\r' on each line and produces \r\r\n.
            o = o
                .split('\n')
                .map(|r| r.strip_suffix('\r').unwrap_or(r))
                .filter(|r| !re.is_match(r.trim()))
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
                .map(|r| r.strip_suffix('\r').unwrap_or(r))
                .filter(|r| !re.is_match(r.trim()))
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
        if jp.exists() && !crate::mods::has_reparse_ancestor_or_target(&jp) {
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

// ---------- tests: ray tracing / fast boot / low latency / consolidate ----------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::RecordingHost;
    use crate::readers::Ctx;

    fn mkenv(dir: &Path, game_root: Option<std::path::PathBuf>) -> WriteEnv<'static> {
        let host: &'static RecordingHost = Box::leak(Box::new(RecordingHost::new()));
        let game = game_root.map(|root| crate::game::GameLayout {
            bin_dir: root.join("SilverPalace").join("Binaries").join("Win64"),
            exe: root.join("SilverPalaceClient.exe"),
            root,
            launcher: None,
        });
        let ctx = Ctx { user_data: dir.join("ud"), game };
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        WriteEnv::new(&ctx, host)
    }

    fn fake_game(dir: &Path) -> std::path::PathBuf {
        let root = dir.join("game");
        let w64 = root.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&w64).unwrap();
        std::fs::write(root.join("SilverPalaceClient.exe"), b"fake").unwrap();
        root
    }

    #[test]
    fn set_ray_tracing_toggles_ini_and_graphics_quality_json() {
        let dir = crate::testutil::unique_dir("raytracing");

        // no game -> error
        let env_nogame = mkenv(&dir, None);
        assert_eq!(set_ray_tracing(&env_nogame, true)["ok"], false);

        // game without GameUserSettings.ini -> not-found
        let root = fake_game(&dir);
        let env = mkenv(&dir, Some(root.clone()));
        let r = set_ray_tracing(&env, true);
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["code"], "not-found");

        // fixture files — GameUserSettings.ini starts WITHOUT sg.RayTracingQuality
        // so the insertion branch under [ScalabilityGroups] is exercised.
        let saved = root.join("SilverPalace").join("Saved");
        let cfgdir = saved.join("Config").join("WindowsClient");
        std::fs::create_dir_all(&cfgdir).unwrap();
        let ini = cfgdir.join("GameUserSettings.ini");
        std::fs::write(&ini, "[ScalabilityGroups]\r\nsg.ResolutionQuality=100\r\n").unwrap();
        let lcdir = saved.join("LocalCache");
        std::fs::create_dir_all(&lcdir).unwrap();
        let gfx = lcdir.join("GraphicsQuality.json");
        std::fs::write(&gfx, "{\"RayTracingEnabled\": false, \"Other\": 1}").unwrap();

        // enable
        let r = set_ray_tracing(&env, true);
        assert!(r.get("error").is_none(), "call errored: {}", r);
        let txt = std::fs::read_to_string(&ini).unwrap();
        assert!(txt.contains("[ScalabilityGroups]"), "section header preserved: {}", txt);
        assert!(txt.contains("sg.RayTracingQuality=3"), "rt quality 3 inserted: {}", txt);
        assert!(txt.contains("sg.ResolutionQuality=100"), "existing keys preserved: {}", txt);
        assert!(txt.contains("r.RayTracing.EnableinGame=True"), "rt enable flag: {}", txt);
        let gtxt = std::fs::read_to_string(&gfx).unwrap();
        let gv: Value = serde_json::from_str(&gtxt).unwrap_or_else(|_| panic!("valid json after write: {}", gtxt));
        assert_eq!(gv["RayTracingEnabled"], true, "gfx json enabled");
        assert_eq!(gv["Other"], 1, "other keys preserved");

        // disable
        let r = set_ray_tracing(&env, false);
        assert!(r.get("error").is_none(), "call errored: {}", r);
        let txt = std::fs::read_to_string(&ini).unwrap();
        assert!(txt.contains("sg.RayTracingQuality=0"), "rt quality 0: {}", txt);
        assert!(txt.contains("r.RayTracing.EnableinGame=False"), "rt disable flag: {}", txt);
        let gtxt = std::fs::read_to_string(&gfx).unwrap();
        let gv: Value = serde_json::from_str(&gtxt).unwrap_or_else(|_| panic!("valid json after write: {}", gtxt));
        assert_eq!(gv["RayTracingEnabled"], false, "gfx json disabled");
        assert_eq!(gv["Other"], 1, "other keys preserved");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_fast_boot_on_and_off_updates_marker_engine_and_reshade() {
        let dir = crate::testutil::unique_dir("fastboot");
        let root = fake_game(&dir);
        // marker present (fastboot currently off)
        std::fs::write(root.join(".sp-no-fastboot"), b"").unwrap();
        let cfgdir = root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        std::fs::create_dir_all(&cfgdir).unwrap();
        let engine = cfgdir.join("Engine.ini");
        std::fs::write(&engine, "[/Script/Engine.RendererSettings]\r\nCustomKey=1\r\n").unwrap();
        let w64 = root.join("SilverPalace").join("Binaries").join("Win64");
        let reshade = w64.join("ReShade.ini");
        std::fs::write(&reshade, "[GENERAL]\r\nPresetPath=\r\n").unwrap();

        let env = mkenv(&dir, Some(root.clone()));

        // enable fastboot
        let r = set_fast_boot(&env, true);
        assert!(r.get("error").is_none(), "call errored: {}", r);
        assert!(!root.join(".sp-no-fastboot").exists(), "marker removed");
        let eng = std::fs::read_to_string(&engine).unwrap();
        assert!(eng.contains("r.ShaderPipelineCache.StartupMode=3"), "startup mode: {}", eng);
        assert!(eng.contains("s.AsyncLoadingThreadEnabled=1"), "async loading: {}", eng);
        assert!(eng.contains("CustomKey=1"), "unrelated keys preserved: {}", eng);
        let rs = std::fs::read_to_string(&reshade).unwrap();
        assert!(rs.contains("SkipLoadingDisabledEffects=1"), "reshade skip: {}", rs);
        assert!(rs.contains("NoReloadOnInit=1"), "no-reload when preset empty: {}", rs);
        assert!(rs.contains("PresetTransitionDuration=0"), "transition zero: {}", rs);

        // disable fastboot
        let r = set_fast_boot(&env, false);
        assert!(r.get("error").is_none(), "call errored: {}", r);
        assert!(root.join(".sp-no-fastboot").exists(), "marker recreated");
        let eng = std::fs::read_to_string(&engine).unwrap();
        assert!(!eng.contains("r.ShaderPipelineCache.StartupMode"), "fastboot keys stripped: {}", eng);
        assert!(!eng.contains("s.AsyncLoadingThreadEnabled"), "streaming keys stripped: {}", eng);
        assert!(eng.contains("CustomKey=1"), "unrelated keys still preserved: {}", eng);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_low_latency_on_and_off_updates_engine_and_preserves_nonzero_dynamic_fps() {
        let dir = crate::testutil::unique_dir("lowlat");
        let root = fake_game(&dir);
        let cfgdir = root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
        std::fs::create_dir_all(&cfgdir).unwrap();
        let engine = cfgdir.join("Engine.ini");
        std::fs::write(&engine, "[/Script/Engine.RendererSettings]\r\nKeepMe=42\r\n").unwrap();
        let w64 = root.join("SilverPalace").join("Binaries").join("Win64");
        let reshade = w64.join("ReShade.ini");
        std::fs::write(&reshade, "[RenoDX.MFGUnlock]\r\nDynamicTargetFPS=144\r\n").unwrap();

        let env = mkenv(&dir, Some(root.clone()));

        // enable low latency
        let r = set_low_latency(&env, true);
        assert!(r.get("error").is_none(), "call errored: {}", r);
        let eng = std::fs::read_to_string(&engine).unwrap();
        assert!(eng.contains("r.Streamline.Reflex.Enable=1"), "reflex on: {}", eng);
        assert!(eng.contains("r.VSync=0"), "vsync off: {}", eng);
        assert!(eng.contains("KeepMe=42"), "unrelated keys preserved: {}", eng);
        let rs = std::fs::read_to_string(&reshade).unwrap();
        assert!(rs.contains("NRVramBuffering=2"), "vram buffering: {}", rs);
        assert!(rs.contains("ReflexModeOverride=3"), "reflex override: {}", rs);
        assert!(rs.contains("DynamicTargetFPS=144"), "non-zero dynamic fps preserved: {}", rs);

        // disable low latency
        let r = set_low_latency(&env, false);
        assert!(r.get("error").is_none(), "call errored: {}", r);
        let eng = std::fs::read_to_string(&engine).unwrap();
        assert!(!eng.contains("r.Streamline.Reflex.Enable"), "reflex keys stripped: {}", eng);
        assert!(!eng.contains("r.VSync"), "vsync key stripped: {}", eng);
        assert!(eng.contains("KeepMe=42"), "unrelated keys still preserved: {}", eng);
        let rs = std::fs::read_to_string(&reshade).unwrap();
        assert!(rs.contains("NRVramBuffering=0"), "vram buffering reset: {}", rs);
        assert!(rs.contains("ReflexModeOverride=0"), "reflex override reset: {}", rs);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn consolidate_in_game_removes_junk_updates_inis_and_filters_install_json() {
        let dir = crate::testutil::unique_dir("consolidate");
        let root = fake_game(&dir);
        let w64 = root.join("SilverPalace").join("Binaries").join("Win64");

        // junk overlay files
        for junk in ["silvernia-hub.addon64", "sp-filters.addon64", "fg-stats.addon64", "ReShade2.ini"] {
            std::fs::write(w64.join(junk), b"junk").unwrap();
        }
        std::fs::write(w64.join("MFGAdaUnlock.ini"), "[Panel]\r\nWindow=0\r\n[Overlay]\r\nPerfOverlay=1\r\n").unwrap();
        std::fs::write(w64.join("ReShade.ini"), "[RenoDX.DLSS5]\r\nNRUiRenderer=0\r\n[FGStats]\r\nShow=1\r\n").unwrap();
        std::fs::write(
            w64.join("sp-dlss5-install.json"),
            serde_json::to_string_pretty(&json!({
                "files": [
                    {"name": "fg-stats.addon64"},
                    {"name": "silvernia-hub.addon64"},
                    {"name": "d3d12.dll"},
                ]
            }))
            .unwrap(),
        )
        .unwrap();

        let env = mkenv(&dir, Some(root.clone()));
        let r = consolidate_in_game(&env);
        assert!(r.get("error").is_none(), "call errored: {}", r);

        for junk in ["silvernia-hub.addon64", "sp-filters.addon64", "fg-stats.addon64", "ReShade2.ini"] {
            assert!(!w64.join(junk).exists(), "{} removed", junk);
        }
        let mfg = std::fs::read_to_string(w64.join("MFGAdaUnlock.ini")).unwrap();
        assert!(mfg.contains("Window=1"), "panel window on: {}", mfg);
        assert!(mfg.contains("PerfOverlay=0"), "perf overlay off: {}", mfg);
        let rs = std::fs::read_to_string(w64.join("ReShade.ini")).unwrap();
        assert!(rs.contains("NRUiRenderer=1"), "ui renderer on: {}", rs);
        assert!(rs.contains("Show=0"), "fg stats off: {}", rs);
        assert!(rs.contains("ShowFPS=1"), "fps overlay defaulted on: {}", rs);
        assert!(rs.contains("FPSPosition=1"), "fps position defaulted: {}", rs);
        let meta: Value = serde_json::from_str(&std::fs::read_to_string(w64.join("sp-dlss5-install.json")).unwrap()).unwrap();
        let files = meta["files"].as_array().unwrap();
        assert_eq!(files.len(), 1, "only d3d12.dll kept: {}", meta);
        assert_eq!(files[0]["name"], "d3d12.dll");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
