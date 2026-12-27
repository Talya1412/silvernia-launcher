//! Integration tests for silver:auto-repair-run / silver:auto-repair-export.

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::readers::Ctx;
use silvernia_core::repair;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-ar-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ctx(user_data: &Path) -> Ctx {
    Ctx { user_data: user_data.to_path_buf(), game: None }
}

fn items_of(report: &serde_json::Value) -> &Vec<serde_json::Value> {
    report.get("items").and_then(|v| v.as_array()).expect("items array")
}

fn item<'a>(report: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    items_of(report).iter().find(|i| i.get("id").and_then(|v| v.as_str()) == Some(id)).expect("item present")
}

#[test]
fn config_backup_recovery_and_rolling_pruning() {
    let base = unique_dir("cfgbak");
    let ud = base.join("userdata");
    let silver = ud.join("silver");
    std::fs::create_dir_all(&silver).unwrap();
    std::fs::write(silver.join("config.json"), json!({"schemaVersion":1,"gameExe":"X:\\Game\\SilverPalaceClient.exe","lang":"vi"}).to_string()).unwrap();
    let good = json!({"schemaVersion":1,"gameExe":"X:\\Game\\SilverPalaceClient.exe","lang":"zh","gpuPack":"rtx2040","games":{"k":{}}});
    std::fs::write(silver.join("config.lastgood.json"), serde_json::to_string_pretty(&good).unwrap()).unwrap();

    let host = RecordingHost::new();
    let c = ctx(&ud);
    let report = repair::auto_repair_run_with_running(&c, &json!({}), &host, false);

    let it = item(&report, "config_backup");
    assert_eq!(it.get("status").and_then(|v| v.as_str()), Some("fixed"), "config recovered, got: {}", it);
    assert_eq!(it.get("needsRestart").and_then(|v| v.as_bool()), Some(true));
    let new_cfg: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(silver.join("config.json")).unwrap()).unwrap();
    assert_eq!(new_cfg.get("gpuPack").and_then(|v| v.as_str()), Some("rtx2040"));
    assert_eq!(new_cfg.get("lang").and_then(|v| v.as_str()), Some("vi"), "current language preserved over backup");
    let pre: Vec<_> = std::fs::read_dir(&silver)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("config.json.pre-repair-"))
        .collect();
    assert_eq!(pre.len(), 1, "pre-repair backup written");
    let log_path = silver.join("logs").join("auto-repair.log");
    assert!(log_path.is_file(), "repair log exists");
    let log_text = std::fs::read_to_string(&log_path).unwrap();
    assert!(log_text.contains("\"kind\":\"repair\""), "log has repair entry: {}", log_text);
    assert!(log_text.contains("Restored silver/config.json"), "log records restore action");

    let bd = silver.join("backups");
    std::fs::create_dir_all(&bd).unwrap();
    for i in 0..8 {
        std::fs::write(bd.join(format!("config-2026-01-{:02}T00-00-00.json", i + 1)), "{}").unwrap();
    }
    assert!(repair::save_rolling_config_backup(&ud, &good));
    let remaining: Vec<_> = std::fs::read_dir(&bd).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("config-")).collect();
    assert_eq!(remaining.len(), 5, "rolling backups pruned to 5, got {}", remaining.len());

    let report2 = repair::auto_repair_run_with_running(&c, &json!({}), &host, false);
    let it2 = item(&report2, "config_backup");
    assert_eq!(it2.get("status").and_then(|v| v.as_str()), Some("ok"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn reshade_ini_and_engine_ini_and_broken_asi_repairs() {
    let base = unique_dir("repairs");
    let ud = base.join("userdata");
    let game = base.join("game");
    let bin = game.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin).unwrap();
    let silver = ud.join("silver");
    std::fs::create_dir_all(&silver).unwrap();
    std::fs::write(
        silver.join("config.json"),
        json!({"schemaVersion":1,"gameExe":game.join("SilverPalaceClient.exe").to_string_lossy(),"gpuPack":"rtx2040"}).to_string(),
    )
    .unwrap();
    std::fs::write(
        bin.join("ReShade.ini"),
        "[GENERAL]\r\nSomeKey=1\r\n\r\n[FGStats]\r\nShow=1\r\n\r\n[INPUT]\r\nKeyFPS=45,0,0,0\r\n\r\n[RenoDX.DLSS5]\r\nNRToggleKey=45,0,0,0\r\n",
    )
    .unwrap();
    let cfg_dir = game.join("SilverPalace").join("Saved").join("Config").join("WindowsClient");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    let mut engine_bytes = b"[x]\r\ny=1\r\n".to_vec();
    engine_bytes.push(0u8);
    engine_bytes.extend_from_slice(b"z=2\r\n");
    std::fs::write(cfg_dir.join("Engine.ini"), &engine_bytes).unwrap();
    let plugins = bin.join("Everlight").join("Plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("sp_sidekeys.asi"), b"broken").unwrap();

    let mut c = ctx(&ud);
    c.game = Some(silvernia_core::game::GameLayout {
        root: game.clone(),
        exe: game.join("SilverPalaceClient.exe"),
        bin_dir: bin.clone(),
        launcher: None,
    });
    let host = RecordingHost::new();
    let report = repair::auto_repair_run_with_running(&c, &json!({}), &host, false);

    let ri = item(&report, "reshade_ini");
    assert_eq!(ri.get("status").and_then(|v| v.as_str()), Some("fixed"), "reshade fixed, got: {}", ri);
    let ini = std::fs::read_to_string(bin.join("ReShade.ini")).unwrap();
    assert!(ini.contains("Show=0"), "fgstats disabled: {}", ini);
    assert!(ini.contains("EffectSearchPaths="), "fxpath added: {}", ini);
    assert!(ini.contains("TextureSearchPaths="), "txpath added: {}", ini);
    assert!(ini.contains("SkipLoadingDisabledEffects=1"), "skipfx added: {}", ini);
    assert!(ini.contains("KeyFPS=121,1,0,0"), "insert migrated: {}", ini);
    assert!(ini.contains("NRToggleKey=35,0,0,0"), "nr key migrated: {}", ini);
    let bak: Vec<_> = std::fs::read_dir(&bin).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("ReShade.ini.bak-")).collect();
    assert_eq!(bak.len(), 1, "ini backup exists");

    let ei = item(&report, "engine_ini");
    assert_eq!(ei.get("status").and_then(|v| v.as_str()), Some("fixed"), "engine ini fixed, got: {}", ei);
    let cleaned = std::fs::read(cfg_dir.join("Engine.ini")).unwrap();
    assert!(!cleaned.contains(&0), "null bytes stripped");
    let ebak: Vec<_> = std::fs::read_dir(&cfg_dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Engine.ini.bak-")).collect();
    assert_eq!(ebak.len(), 1, "engine backup exists");

    let pd = item(&report, "proxy_dlls");
    assert_eq!(pd.get("status").and_then(|v| v.as_str()), Some("fixed"), "asi disabled, got: {}", pd);
    assert!(!plugins.join("sp_sidekeys.asi").exists(), "asi renamed away");
    let disabled: Vec<_> = std::fs::read_dir(&plugins).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("sp_sidekeys.asi.disabled-")).collect();
    assert_eq!(disabled.len(), 1);

    let base2 = unique_dir("running");
    let ud2 = base2.join("userdata");
    let game2 = base2.join("game");
    let bin2 = game2.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin2).unwrap();
    let silver2 = ud2.join("silver");
    std::fs::create_dir_all(&silver2).unwrap();
    std::fs::write(
        silver2.join("config.json"),
        json!({"schemaVersion":1,"gameExe":game2.join("SilverPalaceClient.exe").to_string_lossy(),"gpuPack":"rtx2040"}).to_string(),
    )
    .unwrap();
    std::fs::write(bin2.join("ReShade.ini"), "[FGStats]\r\nShow=1\r\n").unwrap();
    let mut c2 = ctx(&ud2);
    c2.game = Some(silvernia_core::game::GameLayout {
        root: game2.clone(),
        exe: game2.join("SilverPalaceClient.exe"),
        bin_dir: bin2.clone(),
        launcher: None,
    });
    let report2 = repair::auto_repair_run_with_running(&c2, &json!({}), &host, true);
    let ri2 = item(&report2, "reshade_ini");
    assert_eq!(ri2.get("status").and_then(|v| v.as_str()), Some("warn"), "no fix while game running");
    assert!(std::fs::read_to_string(bin2.join("ReShade.ini")).unwrap().contains("Show=1"), "file untouched");

    let report3 = repair::auto_repair_run_with_running(&c2, &json!({"dryRun": true}), &host, false);
    let ri3 = item(&report3, "reshade_ini");
    assert_eq!(ri3.get("status").and_then(|v| v.as_str()), Some("warn"), "no fix in dryRun");
    assert!(std::fs::read_to_string(bin2.join("ReShade.ini")).unwrap().contains("Show=1"), "file untouched in dryRun");

    let report4 = repair::auto_repair_run_with_running(&c2, &json!({"only": ["mod_tmp"]}), &host, false);
    assert!(std::fs::read_to_string(bin2.join("ReShade.ini")).unwrap().contains("Show=1"), "only-filter excludes other repairs");
    let _ = report4;

    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&base2);
}

#[test]
fn json_caches_quarantine_and_mod_tmp_cleanup() {
    let base = unique_dir("jsonq");
    let ud = base.join("userdata");
    let silver = ud.join("silver");
    std::fs::create_dir_all(&silver).unwrap();
    std::fs::write(silver.join("config.json"), json!({"schemaVersion":1,"gameExe":"X:\\Game\\SilverPalaceClient.exe","gpuPack":"rtx2040"}).to_string()).unwrap();
    std::fs::write(ud.join("silver-mod-meta.json"), "{not valid json").unwrap();
    let tmp = silver.join(".sp-test.tmp");
    std::fs::write(&tmp, b"tmp").unwrap();
    backdate(&tmp, 3600);

    let host = RecordingHost::new();
    let c = ctx(&ud);
    let report = repair::auto_repair_run_with_running(&c, &json!({"only": ["json_caches"]}), &host, false);
    let jc = item(&report, "json_caches");
    assert_eq!(jc.get("status").and_then(|v| v.as_str()), Some("fixed"), "json caches fixed, got: {}", jc);
    assert!(!ud.join("silver-mod-meta.json").exists(), "corrupt json moved away");
    let quarantined: Vec<_> = std::fs::read_dir(&ud).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("silver-mod-meta.json.corrupt-")).collect();
    assert_eq!(quarantined.len(), 1, "corrupt quarantine file exists");
    assert!(!tmp.exists(), "stale .sp-*.tmp removed");
    let actions = report.get("actions").and_then(|v| v.as_array()).unwrap();
    let joined: Vec<String> = actions.iter().filter_map(|v| v.as_str().map(String::from)).collect();
    assert!(joined.iter().any(|a| a.contains("Quarantined 1 corrupt JSON")), "actions: {:?}", joined);
    assert!(joined.iter().any(|a| a.contains("Cleaned 1 stale")), "actions: {:?}", joined);

    let report2 = repair::auto_repair_run_with_running(&c, &json!({"only": ["json_caches"]}), &host, false);
    let jc2 = item(&report2, "json_caches");
    assert_eq!(jc2.get("status").and_then(|v| v.as_str()), Some("ok"), "all clean after repair");

    let _ = std::fs::remove_dir_all(&base);
}

fn backdate(p: &Path, secs_ago: u64) {
    #[cfg(target_os = "windows")]
    {
        let ps = format!("(Get-Item '{}').LastWriteTime = (Get-Date).AddSeconds(-{})", p.to_string_lossy().replace('\\', "\\\\"), secs_ago);
        let _ = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (p, secs_ago);
    }
}

#[test]
fn protocol_registration_via_recording_host() {
    let base = unique_dir("proto");
    let ud = base.join("userdata");
    let silver = ud.join("silver");
    std::fs::create_dir_all(&silver).unwrap();
    std::fs::write(silver.join("config.json"), json!({"schemaVersion":1,"gameExe":"X:\\Game\\SilverPalaceClient.exe","gpuPack":"rtx2040"}).to_string()).unwrap();

    let host = RecordingHost::with_script("spawn", json!(0));
    let c = ctx(&ud);
    let report = repair::auto_repair_run_with_running(&c, &json!({"only": ["protocol"]}), &host, false);
    let pr = item(&report, "protocol");
    assert_eq!(pr.get("status").and_then(|v| v.as_str()), Some("fixed"), "protocol registered, got: {}", pr);

    let rec = host.recorded();
    let spawns: Vec<_> = rec.iter().filter(|c| c.op == "spawn" && c.args["exe"] == json!("reg.exe")).collect();
    assert_eq!(spawns.len(), 3, "3 reg add commands, got {}", spawns.len());
    let all_args: Vec<String> = spawns
        .iter()
        .flat_map(|s| s.args["args"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>())
        .collect();
    assert!(all_args.contains(&"HKCU\\Software\\Classes\\silvernia".to_string()), "base key: {:?}", all_args);
    assert!(all_args.iter().any(|a| a.contains("shell\\open\\command")), "command key: {:?}", all_args);
    assert!(all_args.iter().any(|a| a.contains("%1")), "launch template: {:?}", all_args);

    let host2 = RecordingHost::with_script("registry_read", json!("C:\\silvernia.exe \"%1\""));
    let report2 = repair::auto_repair_run_with_running(&c, &json!({"only": ["protocol"]}), &host2, false);
    let pr2 = item(&report2, "protocol");
    assert_eq!(pr2.get("status").and_then(|v| v.as_str()), Some("ok"), "already registered is ok");
    assert!(!host2.recorded().iter().any(|c| c.op == "spawn"), "no reg writes when registered");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn auto_repair_export_writes_report_file() {
    let base = unique_dir("arexport");
    let ud = base.join("userdata");
    let silver = ud.join("silver");
    std::fs::create_dir_all(&silver).unwrap();
    std::fs::write(silver.join("config.json"), json!({"schemaVersion":1,"gameExe":"X:\\Game\\SilverPalaceClient.exe","gpuPack":"rtx2040"}).to_string()).unwrap();

    let c = ctx(&ud);
    let rep = repair::auto_repair_scan(&c);
    let res = repair::auto_repair_export(&c, "2.0.0-test", rep).expect("export ok");
    let path_str = res.get("path").and_then(|v| v.as_str()).expect("path");
    let out_path = PathBuf::from(path_str);
    assert!(out_path.is_file(), "report file exists at {}", path_str);
    assert!(path_str.contains("repair-report-"), "report name pattern");

    let written: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out_path).unwrap()).unwrap();
    assert_eq!(written.get("version").and_then(|v| v.as_str()), Some("2.0.0-test"));
    assert!(written.get("exportedAt").and_then(|v| v.as_str()).is_some());
    let report = written.get("report").expect("report key");
    assert!(report.get("summary").is_some(), "report has summary");
    assert!(report.get("items").and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false), "report has items");
    assert!(res.get("summary").is_some());
    assert!(!silver.join("logs").join("auto-repair.log").exists(), "export does not write repair log");

    let _ = std::fs::remove_dir_all(&base);
}
