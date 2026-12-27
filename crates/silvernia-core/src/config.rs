use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct Config {
    pub path: PathBuf,
    pub data: Value,
}

impl Config {
    pub fn load(user_data: &Path) -> Config {
        let path = user_data.join("config.json");
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or_else(|| json!({}));
        Config { path, data }
    }

    pub fn lang(&self) -> String {
        self.data.get("lang").and_then(|v| v.as_str()).unwrap_or("en").to_string()
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.data.get(key)
    }

    pub fn game_exe(&self) -> Option<String> {
        self.data.get("gameExe").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string())
    }

    pub fn launcher_entries(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        if let Some(games) = self.data.get("games").and_then(|v| v.as_object()) {
            for (k, v) in games {
                if let Some(exe) = v.get("launcherExe").and_then(|x| x.as_str()) {
                    out.push((k.clone(), exe.to_string()));
                }
            }
        }
        out
    }
}

pub fn load_ctx(ctx: &crate::readers::Ctx) -> Value {
    let silver = ctx.silver_dir();
    std::fs::read_to_string(silver.join("config.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or_else(|| json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_load_defaults_and_accessors() {
        let ud = crate::testutil::unique_dir("cfg-load");
        // missing file -> defaults
        let cfg = Config::load(&ud);
        assert_eq!(cfg.lang(), "en");
        assert!(cfg.game_exe().is_none());
        assert!(cfg.launcher_entries().is_empty());
        // valid config: lang, gameExe and per-game launcherExe entries
        std::fs::write(
            ud.join("config.json"),
            r#"{"lang":"vi","gameExe":"C:\\g\\client.exe","games":{"c:\\g":{"launcherExe":"C:\\l\\Launcher.exe"},"c:\\h":{"note":"no launcher"}}}"#,
        )
        .unwrap();
        let cfg = Config::load(&ud);
        assert_eq!(cfg.lang(), "vi");
        assert_eq!(cfg.game_exe().as_deref(), Some("C:\\g\\client.exe"));
        let entries = cfg.launcher_entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0], ("c:\\g".to_string(), "C:\\l\\Launcher.exe".to_string()));
        // corrupt json -> defaults again
        std::fs::write(ud.join("config.json"), "not json").unwrap();
        let cfg = Config::load(&ud);
        assert_eq!(cfg.lang(), "en");
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn load_ctx_prefers_silver_subdir_over_root() {
        let ud = crate::testutil::unique_dir("cfg-ctx");
        let ctx = crate::readers::Ctx { user_data: ud.clone(), game: None };
        // root config.json is used when no silver subdir exists
        std::fs::write(ud.join("config.json"), r#"{"lang":"en"}"#).unwrap();
        assert_eq!(load_ctx(&ctx)["lang"], "en");
        // silver/config.json shadows the root one once the dir exists
        let silver = ud.join("silver");
        std::fs::create_dir_all(&silver).unwrap();
        std::fs::write(silver.join("config.json"), r#"{"lang":"zh"}"#).unwrap();
        assert_eq!(load_ctx(&ctx)["lang"], "zh");
        let _ = std::fs::remove_dir_all(&ud);
    }
}
