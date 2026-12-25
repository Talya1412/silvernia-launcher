use serde_json::Value;
use std::path::{Path, PathBuf};

pub const VIMOD_PAK_NAME: &str = "pakchunk99999-ViMod-WindowsClient_99_P.pak";
pub const VIMOD_DLL_NAME: &str = "xinput1_4.dll";

fn data_local_dir() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA").ok().map(PathBuf::from).filter(|p| !p.as_os_str().is_empty())
}

fn vitools_config_path() -> Option<PathBuf> {
    Some(data_local_dir()?.join("SilverPalaceViTools").join("config.json"))
}

pub fn find_vitools_exe() -> Option<PathBuf> {
    let p = data_local_dir()?.join("Programs").join("SilverPalaceTools Viet Hoa").join("silverpalace-vi-tools.exe");
    if p.is_file() { Some(p) } else { None }
}

pub fn read_vi_config(game_dir: Option<&Path>) -> Value {
    let installed_in_game = game_dir
        .map(|g| {
            let w64 = g.join("SilverPalace").join("Binaries").join("Win64");
            w64.join(VIMOD_PAK_NAME).is_file() && w64.join(VIMOD_DLL_NAME).is_file()
        })
        .unwrap_or(false);
    let mut uid_hide = true;
    let mut uid_replace = false;
    let mut uid_text = String::new();
    let mut vi_version = String::new();
    let mut font_kind = "stock".to_string();
    let mut font_id = "be-vietnam-pro".to_string();
    let mut font_path = String::new();
    let mut font_size_pct: u64 = 100;
    if let Some(cfg_p) = vitools_config_path() {
        if let Ok(raw) = std::fs::read_to_string(&cfg_p) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                if let Some(b) = v.get("uid_in_game").and_then(|x| x.as_bool()) {
                    uid_hide = b;
                }
                if let Some(b) = v.get("uid_replace").and_then(|x| x.as_bool()) {
                    uid_replace = b;
                }
                if let Some(s) = v.get("uid_text").and_then(|x| x.as_str()) {
                    uid_text = s.to_string();
                }
                if let Some(ver) = v.get("update").and_then(|u| u.get("translation_version")).and_then(|x| x.as_str()) {
                    vi_version = ver.to_string();
                }
                if let Some(gf) = v.get("game_font") {
                    if let Some(def) = gf.get("default") {
                        if let Some(k) = def.get("kind").and_then(|x| x.as_str()) {
                            font_kind = k.to_string();
                        }
                        if let Some(id) = def.get("id").and_then(|x| x.as_str()) {
                            if !id.is_empty() {
                                font_id = id.to_string();
                            }
                        }
                        if let Some(p) = def.get("path").and_then(|x| x.as_str()) {
                            font_path = p.to_string();
                        }
                    }
                    if let Some(sz) = gf.get("size_pct").and_then(|x| x.as_u64()) {
                        font_size_pct = sz.clamp(80, 130);
                    }
                }
            }
        }
    }
    serde_json::json!({
        "hasViTools": find_vitools_exe().is_some(),
        "installedInGame": installed_in_game,
        "viVersion": vi_version,
        "uidHide": uid_hide,
        "uidReplace": uid_replace,
        "uidText": uid_text,
        "fontKind": font_kind,
        "fontId": font_id,
        "fontPath": font_path,
        "fontSizePct": font_size_pct,
    })
}
