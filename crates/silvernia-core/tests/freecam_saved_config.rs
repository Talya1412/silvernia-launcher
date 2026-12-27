use serde_json::{json, Map};
use silvernia_core::game::GameLayout;
use silvernia_core::readers::{freecam_config, Ctx};
use silvernia_core::writes::gfx::orch::{GfxPaths, MsConfig};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "freecam-read-{}-{n}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn context(&self, name: &str) -> Ctx {
        let root = self.0.join(name);
        let bin_dir = root.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&bin_dir).unwrap();
        Ctx {
            user_data: self.0.join("user"),
            game: Some(GameLayout {
                exe: root.join("SilverPalaceClient.exe"),
                root,
                bin_dir,
                launcher: None,
            }),
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
fn save_memo(ctx: &Ctx, ini: &str) {
    let paths = GfxPaths::for_user_data(&ctx.user_data);
    let mut cfg = MsConfig::load(&paths.data_dir);
    cfg.set_memo(
        &ctx.game.as_ref().unwrap().root.to_string_lossy(),
        &Map::from_iter([("freeCamIni".to_string(), json!(ini))]),
    )
    .unwrap();
}

#[test]
fn saved_settings_survive_read_and_are_scoped_to_game_root() {
    let f = Fixture::new();
    let first = f.context("game-one");
    let second = f.context("game-two");
    save_memo(&first, "key_toggle=F6\nspeed=1234\nanti_dither=0\n");
    save_memo(&second, "key_toggle=F7\nspeed=900\nanti_dither=1\n");
    let a = freecam_config(&first);
    let b = freecam_config(&second);
    assert_eq!(a["installed"], false);
    assert_eq!(a["values"]["key_toggle"], "F6");
    assert_eq!(a["values"]["speed"], 1234);
    assert_eq!(a["values"]["anti_dither"], false);
    assert_eq!(a["values"]["keyboard_hook"], true);
    assert!(a.get("lastAntiDither").is_none());
    assert_eq!(b["values"]["key_toggle"], "F7");
    assert_eq!(b["values"]["speed"], 900);
}

#[test]
fn installed_file_takes_precedence_and_reports_live_dither_state() {
    let f = Fixture::new();
    let ctx = f.context("game");
    save_memo(&ctx, "key_toggle=F6\nspeed=1234\n");
    let bin = &ctx.game.as_ref().unwrap().bin_dir;
    let mods = bin.join("ue4ss").join("Mods");
    let dir = mods.join("FreeCamDither");
    put(
        &dir.join("freecam.ini"),
        "key_toggle=F10\nspeed=800\nanti_dither=1\n",
    );
    // An INI alone does not establish an installed mod.
    let partial = freecam_config(&ctx);
    assert_eq!(partial["installed"], false);
    assert_eq!(partial["values"]["key_toggle"], "F10");
    put(&bin.join("dwmapi.dll"), "");
    put(&bin.join("ue4ss").join("UE4SS.dll"), "");
    put(&dir.join("spfc.dll"), "");
    put(&dir.join("Scripts").join("main.lua"), "");
    put(&mods.join("mods.txt"), "FreeCamDither : 1\n");
    put(&dir.join("dither_state.txt"), "0");
    let installed = freecam_config(&ctx);
    assert_eq!(installed["installed"], true);
    assert_eq!(installed["values"]["key_toggle"], "F10");
    assert_eq!(installed["values"]["speed"], 800);
    assert_eq!(installed["lastAntiDither"], false);
}
