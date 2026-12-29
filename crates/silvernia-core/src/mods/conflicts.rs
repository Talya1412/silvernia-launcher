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
    compute_conflicts_with_staged(game_root, user_data, enabled_only, None)
}

/// `staged` optionally injects a not-yet-installed mod: `(mod_name, stem, staged_dir)`
/// where `staged_dir` holds the extracted `.utoc`/`.pak` container files of the
/// incoming mod. Any library entry with the same (case-insensitive) name is dropped
/// first so replacing/updating an existing mod never self-conflicts.
pub fn compute_conflicts_with_staged(game_root: &Path, user_data: &Path, enabled_only: bool, staged: Option<(&str, &str, &Path)>) -> Value {
    let ctx = ctx_for(game_root, user_data);
    let mut items = crate::mods_scan::scan_library(&ctx);
    if let Some((name, stem, staged_dir)) = staged {
        items.retain(|it| !it.name.eq_ignore_ascii_case(name));
        items.push(crate::mods_scan::ModItem {
            name: name.to_string(),
            folder: String::new(),
            stem: stem.to_string(),
            enabled: true,
            size_bytes: 0,
            added_at: 0,
            updated_at: 0,
            dir: staged_dir.to_path_buf(),
            outfit: None,
            preview: None,
        });
    }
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
    // tri-state:  only when every enabled container index was actually read;
    // any io-unreadable container makes the result  with the list.
    let mut unreadable: Vec<String> = vec![];
    for it in &refs {
        let dir = it.dir.as_path();
        let has_container = std::fs::read_dir(dir)
            .map(|rd| rd.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.ends_with(".utoc") || n.ends_with(".pak")
            }))
            .unwrap_or(false);
        if has_container && super::iostore::scan_container_assets(dir).is_none() {
            unreadable.push(it.dir.to_string_lossy().to_string());
        }
    }
    let status = if !unreadable.is_empty() {
        "unknown"
    } else if res["groups"].as_array().map(|a| !a.is_empty()).unwrap_or(false) {
        "yes"
    } else {
        "no"
    };
    json!({
        "status": status,
        "groups": groups,
        "unreadable": unreadable,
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


#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn per_asset_breakdown_groups_stems_by_asset() {
        let g = json!({"mods": [
            {"stem": "A_10_P", "assets": ["SK_1.uasset", "T_1.uasset"]},
            {"stem": "B_20_P", "assets": ["SK_1.uasset"]}
        ]});
        let out = per_asset_breakdown(&g);
        assert_eq!(
            out,
            json!({
                "SK_1.uasset": ["A_10_P", "B_20_P"],
                "T_1.uasset": ["A_10_P"]
            }),
            "stems grouped per asset"
        );
    }

    #[test]
    fn ctx_for_builds_expected_game_layout() {
        let ctx = ctx_for(Path::new("C:\\G\\SP"), Path::new("C:\\UD"));
        assert_eq!(ctx.user_data, PathBuf::from("C:\\UD"));
        let g = ctx.game.as_ref().expect("game present");
        assert_eq!(g.root, PathBuf::from("C:\\G\\SP"));
        assert_eq!(g.bin_dir, PathBuf::from("C:\\G\\SP\\SilverPalace\\Binaries\\Win64"));
        assert_eq!(g.exe.file_name().unwrap().to_string_lossy(), "SilverPalaceClient-Win64-Shipping.exe");
    }
}
