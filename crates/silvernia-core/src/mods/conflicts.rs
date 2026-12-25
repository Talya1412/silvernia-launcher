use super::plan::stem_priority;
use crate::game::GameLayout;
use crate::readers::Ctx;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

pub fn ctx_for(game_root: &Path, user_data: &Path) -> Ctx {
    let root = game_root.to_path_buf();
    let bin_dir = root.join("SilverPalace").join("Binaries").join("Win64");
    Ctx {
        user_data: user_data.to_path_buf(),
        game: Some(GameLayout {
            exe: bin_dir.join("SilverPalaceClient-Win64-Shipping.exe"),
            bin_dir,
            root,
            launcher: None,
        }),
    }
}

pub fn compute_conflicts(game_root: &Path, user_data: &Path, enabled_only: bool) -> Value {
    let ctx = ctx_for(game_root, user_data);
    let items = crate::mods_scan::scan_library(&ctx);
    let refs: Vec<&crate::mods_scan::ModItem> = if enabled_only {
        items.iter().filter(|i| i.enabled).collect()
    } else {
        items.iter().collect()
    };
    let res = crate::mods_scan::compute_conflicts(&refs);
    let mut groups = res["groups"].clone();
    if let Some(arr) = groups.as_array_mut() {
        for g in arr.iter_mut() {
            if let Some(mods) = g["mods"].as_array_mut() {
                for m in mods.iter_mut() {
                    let stem = m["stem"].as_str().unwrap_or("").to_string();
                    let prio = stem_priority(&stem);
                    m["priorityOrder"] = json!(prio);
                }
                mods.sort_by_key(|m| -m["priorityOrder"].as_i64().unwrap_or(0));
                if let Some(first) = mods.first() {
                    let w = first["stem"].as_str().unwrap_or("").to_string();
                    g["winner"] = json!(w);
                }
            }
        }
    }
    json!({
        "status": if res["groups"].as_array().map(|a| !a.is_empty()).unwrap_or(false) { "yes" } else { "no" },
        "groups": groups,
        "scannedCount": res["scannedCount"],
        "elapsedMs": res["elapsedMs"],
    })
}

pub fn per_asset_breakdown(group: &Value) -> Value {
    let mut by_asset: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Some(mods) = group["mods"].as_array() {
        for m in mods {
            let stem = m["stem"].as_str().unwrap_or("").to_string();
            if let Some(assets) = m["assets"].as_array() {
                for a in assets {
                    if let Some(p) = a.as_str() {
                        by_asset.entry(p.to_string()).or_default().push(stem.clone());
                    }
                }
            }
        }
    }
    json!(by_asset)
}
