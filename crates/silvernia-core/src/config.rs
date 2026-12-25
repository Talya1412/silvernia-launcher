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
