//! Integration tests for sp:toolbox:launch / sp:toolbox:fast-launch (`writes::launch`).

use serde_json::json;
use silvernia_core::host::RecordingHost;
use silvernia_core::mods::GameRunning;
use silvernia_core::readers::Ctx;
use silvernia_core::writes::engine::WriteEnv;
use silvernia_core::writes::gfx::{dlss5::P, orch::GfxPaths, settings};
use silvernia_core::writes::launch::{self, LaunchCtx};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct FakeRunning(bool);
impl GameRunning for FakeRunning {
    fn running(&self) -> bool {
        self.0
    }
}

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "sln-launch-{}-{}-{}-{}",
        tag,
        std::process::id(),
        nanos,
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn game_layout(game_root: &Path, launcher: Option<PathBuf>) -> silvernia_core::game::GameLayout {
    let bin = game_root.join("SilverPalace").join("Binaries").join("Win64");
    std::fs::create_dir_all(&bin).unwrap();
    let paks = game_root.join("SilverPalace").join("Content").join("Paks");
    std::fs::create_dir_all(&paks).unwrap();
    std::fs::write(paks.join("pakchunk1-Project-WindowsClient.pak"), b"x").unwrap();
    silvernia_core::game::GameLayout {
        root: game_root.to_path_buf(),
        exe: game_root.join("SilverPalaceClient.exe"),
        bin_dir: bin,
        launcher,
    }
}

fn paths_for(base: &Path) -> GfxPaths {
    let resources = base.join("resources");
    GfxPaths {
        modules_dir: base.join("userdata").join("modules").join("silver"),
        data_dir: base.join("userdata").join("silver"),
        resources_dir: resources.clone(),
        runtime_dir: base.join("runtime-xess"),
        streamline_dir: base.join("runtime-streamline"),
        stage_dir: Some(resources.join("stage").join("modules")),
    }
}

fn make_lcx<'a>(
    ud: &Path,
    layout: &silvernia_core::game::GameLayout,
    host: &'a RecordingHost,
    running: &'a FakeRunning,
    res_dir: Option<PathBuf>,
) -> LaunchCtx<'a> {
    LaunchCtx {
        game_root: layout.root.to_string_lossy().to_string(),
        platform: String::new(),
        bin_dir: layout.bin_dir.clone(),
        launcher_exe: layout.launcher.as_ref().map(|p| p.to_string_lossy().to_string()),
        frame_source: "dlss5".into(),
        resources_dir: res_dir,
        host,
        lang: "en".into(),
        profile: settings::pt(None),
        signature_restored: false,
        mw: None,
        user_data: ud.to_path_buf(),
        game_running: running,
        signfix_apply: None,
    }
}

fn seed_dlss5_installed(bin_dir: &Path) {
    std::fs::write(
        bin_dir.join("sp-dlss5-install.json"),
        serde_json::to_string_pretty(&json!({"schemaVersion": 3, "status": "installed"})).unwrap(),
    )
    .unwrap();
    std::fs::write(
        bin_dir.join("ReShade.ini"),
        "[GENERAL]\r\nPresetPath=.\\DLSS5-XeFG-ReShade\\Presets\\Disabled.ini\r\n\r\n[INPUT]\r\nKeyOverlay=36,0,0,0\r\n",
    )
    .unwrap();
}

#[test]
fn launch_guards_running_and_missing_launcher() {
    let base = unique_dir("guards");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let host = RecordingHost::new();
    let game_root = base.join("game");
    let layout = game_layout(&game_root, Some(game_root.join("Launcher.exe")));

    let r_true = FakeRunning(true);
    let lcx_run = make_lcx(&ud, &layout, &host, &r_true, None);
    let err: P = launch::launch(&lcx_run, false).unwrap_err().err;
    assert_eq!(err.code, "game-running");
    assert_eq!(err.zh, "游戏已经在运行。");
    assert_eq!(err.en, "Game đang chạy rồi.");

    let r_false = FakeRunning(false);
    let layout_no_launcher = game_layout(&game_root, None);
    let lcx_nl = make_lcx(&ud, &layout_no_launcher, &host, &r_false, None);
    let err = launch::launch(&lcx_nl, false).unwrap_err().err;
    assert_eq!(err.code, "invalid-path");
    assert_eq!(err.zh, "未找到匹配的官方启动器，请在首页点击「选择启动器」，选择官方启动器目录里的 Launcher.exe。");
    assert_eq!(err.en, "Hãy chọn Launcher.exe chính thức của bản game này ở trang Chơi.");

    let err = launch::launch(&lcx_run, true).unwrap_err().err;
    assert_eq!(err.code, "game-running");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn launch_missing_game_files_warns_without_process_prelude() {
    let base = unique_dir("gamewarning");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let host = RecordingHost::with_script("spawn", json!(0));
    let game_root = base.join("game");
    let launcher_exe = game_root.join("Launcher.exe");
    std::fs::create_dir_all(&game_root).unwrap();
    std::fs::write(&launcher_exe, b"fake").unwrap();
    let layout = game_layout(&game_root, Some(launcher_exe));
    std::fs::write(
        game_root
            .join("SilverPalace")
            .join("Content")
            .join("Paks")
            .join("pakchunk1-Project-WindowsClient.pak"),
        b"",
    )
    .unwrap();
    let r_false = FakeRunning(false);
    let lcx = make_lcx(&ud, &layout, &host, &r_false, None);
    let prelude_calls = AtomicU64::new(0);

    let out = launch::launch_with_hooks(
        &lcx,
        false,
        || {
            prelude_calls.fetch_add(1, Ordering::Relaxed);
        },
        &|_| {},
    )
    .unwrap();

    assert_eq!(out.result["panelKey"], "");
    let warning = &out.result["gameWarning"];
    assert_eq!(warning["level"], "warn");
    assert_eq!(warning["official"], false);
    assert!(!warning["token"].as_str().unwrap_or_default().is_empty());
    assert!(warning["detail"]["en"].as_str().unwrap_or_default().contains("Content/Paks"));
    assert_eq!(out.logs.len(), 1);
    assert_eq!(prelude_calls.load(Ordering::Relaxed), 0);
    let rec = host.recorded();
    assert!(rec.iter().all(|c| c.op != "spawn" && c.op != "spawn_capture" && c.op != "open_url"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn launch_spawns_official_launcher_and_returns_panel_key() {
    let base = unique_dir("spawner");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let host = RecordingHost::with_script("spawn", json!(0));
    let game_root = base.join("game");
    let launcher_exe = game_root.join("Launcher.exe");
    std::fs::create_dir_all(&game_root).unwrap();
    std::fs::write(&launcher_exe, b"fake").unwrap();
    let layout = game_layout(&game_root, Some(launcher_exe.clone()));
    let r_false = FakeRunning(false);

    let lcx = make_lcx(&ud, &layout, &host, &r_false, None);
    let out = launch::launch(&lcx, false).unwrap();
    assert_eq!(out.result["panelKey"], "");
    assert!(out.result.get("fastLaunch").is_none());
    let exe_s = launcher_exe.to_string_lossy().to_string();
    assert_eq!(out.logs.len(), 1);
    assert_eq!(out.logs[0].0, format!("已打开官方启动器，请在启动器里点「开始游戏」：{}", exe_s));
    assert_eq!(out.logs[0].1, format!("Đã mở trình khởi chạy chính thức — hãy nhấn Chơi trong đó: {}", exe_s));
    let rec = host.recorded();
    let spawn = rec.iter().find(|c| c.op == "spawn_capture").expect("spawn_capture recorded");
    assert!(spawn.args["exe"].as_str().unwrap_or("").to_lowercase().ends_with("powershell.exe"));

    seed_dlss5_installed(&layout.bin_dir);
    let host2 = RecordingHost::with_script("spawn", json!(0));
    let lcx2 = make_lcx(&ud, &layout, &host2, &r_false, None);
    let out2 = launch::launch(&lcx2, false).unwrap();
    assert_eq!(out2.result["panelKey"], "Home");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn launch_taptap_opens_deeplink() {
    let base = unique_dir("taptap");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let host = RecordingHost::new();
    let game_root = base.join("TapTap").join("PC Games").join("754910").join("Game");
    let layout = game_layout(&game_root, None);
    let r_false = FakeRunning(false);

    let lcx = make_lcx(&ud, &layout, &host, &r_false, None);
    let out = launch::launch(&lcx, false).unwrap();
    assert_eq!(out.logs.len(), 1);
    assert_eq!(out.logs[0].0, "已通过 TapTap 平台启动《白银之城》（应用 ID 754910）。");
    assert_eq!(out.logs[0].1, "Đang mở Silver Palace qua TapTap (mã ứng dụng 754910).");
    let rec = host.recorded();
    let open = rec.iter().find(|c| c.op == "open_url").expect("open_url recorded");
    assert_eq!(
        open.args["url"],
        "taptap://taptap.com/app?app_id=754910&auto_launch=true&ch_src=desktop---&game_type=pc&platform=pc"
    );
    assert!(rec.iter().all(|c| c.op != "spawn"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn fast_launch_falls_back_to_launch_when_helper_missing_or_taptap() {
    let base = unique_dir("fallback");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let _paths = paths_for(&base);
    let game_root = base.join("game");
    let launcher_exe = game_root.join("Launcher.exe");
    std::fs::create_dir_all(&game_root).unwrap();
    std::fs::write(&launcher_exe, b"fake").unwrap();
    let layout = game_layout(&game_root, Some(launcher_exe.clone()));
    let r_false = FakeRunning(false);

    let host = RecordingHost::with_script("spawn", json!(0));
    let lcx = make_lcx(&ud, &layout, &host, &r_false, None);
    let out = launch::launch(&lcx, true).unwrap();
    assert!(out.result.get("fastLaunch").is_none());
    assert_eq!(out.logs.len(), 1);
    assert!(out.logs[0].0.starts_with("已打开官方启动器"));
    let rec = host.recorded();
    assert!(rec.iter().any(|c| c.op == "spawn_capture"));

    let tt_root = base.join("TapTap").join("PC Games").join("754910").join("Game");
    let tt_layout = game_layout(&tt_root, None);
    let host2 = RecordingHost::new();
    let lcx2 = make_lcx(&ud, &tt_layout, &host2, &r_false, None);
    let out2 = launch::launch(&lcx2, true).unwrap();
    assert!(out2.result.get("fastLaunch").is_none());
    let rec2 = host2.recorded();
    let open = rec2.iter().find(|c| c.op == "open_url").expect("open_url recorded");
    assert!(open.args["url"].as_str().unwrap().starts_with("taptap://"));
    assert!(rec2.iter().all(|c| c.op != "spawn_capture"));

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn apply_restart_records_launch_err_when_launcher_unvalidated() {
    let base = unique_dir("applyrestart");
    let ud = base.join("userdata");
    std::fs::create_dir_all(&ud).unwrap();
    let host = RecordingHost::new();
    let game_root = base.join("game");
    let layout = game_layout(&game_root, None);
    let ctx = Ctx { user_data: ud, game: Some(layout) };
    let running = FakeRunning(false);
    let env = WriteEnv::with_running(&ctx, &host, &running);

    let out = silvernia_core::writes::engine::mod_queue_apply_restart(&env, &json!({"fast": true}));
    assert_eq!(out["relaunched"], false);
    assert_eq!(out["fastLaunch"], false);
    assert_eq!(out["launchErr"], "Hãy chọn Launcher.exe chính thức của bản game này ở trang Chơi.");

    let _ = std::fs::remove_dir_all(&base);
}
