use super::inspect::Package;
use super::units::{base_name, Unit, UnitKind};
use super::{nfc_lower, sanitize_rel, ModsResult, TriState};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct PlanFile {
    pub source: String,
    pub dest: PathBuf,
    pub size: u64,
    pub sha256: String,
    pub action: String,
    // for ini-merge entries: target ini basename (engine.ini etc.) instead of a file copy
    pub ini_merge: Option<IniMerge>,
}

#[derive(Clone, Debug)]
pub struct IniMerge {
    pub target_ini: PathBuf,
    pub merge_text: String,
}

#[derive(Clone, Debug)]
pub struct InstallPlan {
    pub files: Vec<PlanFile>,
    pub conflicts: Value,
    pub warnings: Vec<Value>,
    pub blocking: Vec<String>,
    pub requires_restart: bool,
    pub needs: Vec<String>,
    pub roots: BTreeMap<String, PathBuf>,
    pub mod_key: String,
    pub mod_name: String,
    // asi/extra units to install through the ExtraRegistry during apply
    pub extras: Vec<Value>,
    // variant/optional choices surfaced to the caller; refined after extraction (A5)
    pub choices: Vec<Value>,
}

impl InstallPlan {
    pub fn to_json(&self) -> Value {
        json!({
            "files": self.files.iter().map(|f| json!({
                "source": f.source,
                "dest": f.dest.to_string_lossy(),
                "size": f.size,
                "sha256": f.sha256,
                "action": f.action,
                "iniMerge": f.ini_merge.as_ref().map(|m| json!({"targetIni": m.target_ini.to_string_lossy()})),
            })).collect::<Vec<_>>(),
            "conflicts": self.conflicts,
            "warnings": self.warnings,
            "blocking": self.blocking,
            "requiresRestart": self.requires_restart,
            "extras": self.extras,
            "needs": self.needs,
            "modKey": self.mod_key,
            "modName": self.mod_name,
            "choices": self.choices,
        })
    }
}

#[derive(Clone, Debug)]
pub struct GameLayout2 {
    pub root: PathBuf,
    pub bin_dir: PathBuf,
}

impl GameLayout2 {
    pub fn paks_dir(&self) -> PathBuf {
        self.root.join("SilverPalace").join("Content").join("Paks")
    }
    pub fn aurora_mods(&self) -> PathBuf {
        self.paks_dir().join("AuroraMods")
    }
    pub fn library(&self) -> PathBuf {
        PathBuf::from(format!("{}.ToolboxMods", self.root.to_string_lossy()))
    }
    pub fn spf_dir(&self) -> PathBuf {
        self.aurora_mods().join("_SPF")
    }
    pub fn ue5_config(&self) -> PathBuf {
        self.root.join("SilverPalace").join("Saved").join("Config").join("WindowsClient")
    }
}

pub fn dest_for(unit: &Unit, game: &GameLayout2, lib_mod_dir: &Path) -> PathBuf {
    match unit.kind {
        UnitKind::Pak | UnitKind::SpfMod => lib_mod_dir.to_path_buf(),
        UnitKind::Asi | UnitKind::SpfPlugin => game.bin_dir.clone(),
        UnitKind::Ue4ssLua => game.bin_dir.join("ue4ss").join("Mods"),
        UnitKind::Ue4ssRuntime => game.bin_dir.clone(),
        UnitKind::ProxyDll => game.bin_dir.clone(),
        UnitKind::EngineIni => game.ue5_config(),
        _ => lib_mod_dir.to_path_buf(),
    }
}

pub fn mod_key_for(name: &str) -> String {
    crate::status::sha256_bytes(name.to_lowercase().as_bytes())[..16].to_string()
}

// receipt ownership lookup: returns the sha256 the owning receipt recorded for dest
pub fn receipt_owner(user_data: &Path, dest: &Path) -> Option<String> {
    let dir = super::apply::receipts_dir(user_data);
    let rd = std::fs::read_dir(&dir).ok()?;
    let want = dest.to_string_lossy().replace('/', "\\").to_lowercase();
    for e in rd.flatten() {
        if !e.path().extension().map(|x| x == "json").unwrap_or(false) {
            continue;
        }
        if let Some(v) = crate::readers::read_json_file(&e.path()) {
            if let Some(files) = v["files"].as_array() {
                for f in files {
                    let d = f["dest"].as_str().unwrap_or("").replace('/', "\\").to_lowercase();
                    if d == want {
                        return f["sha256"].as_str().map(String::from);
                    }
                }
            }
        }
    }
    None
}

pub struct PlanCtx<'a> {
    pub user_data: &'a Path,
    pub allow_replace: &'a [PathBuf],
    // identify proxy dll ownership: slot -> owner tag ("everlight", "other-loader", ...)
    pub proxy_owner: &'a dyn Fn(&Path) -> Option<String>,
    // the 1.7.6.11 extra-mods registry: when present, asi units are planned as
    // `extra` units installed through it inside the transaction. When absent the
    // plan carries the blocking refusal — there is no honest fallback.
    pub extra_registry: Option<&'a dyn super::ExtraRegistry>,
}

pub fn plan(
    package: &Package,
    choices: &BTreeMap<String, Vec<String>>,
    game: &GameLayout2,
    mod_name: &str,
    ctx: &PlanCtx,
) -> ModsResult<InstallPlan> {
    let lib = game.library();
    let lib_mod_dir = lib.join(mod_name);
    let mut files: Vec<PlanFile> = vec![];
    let warnings = package.warnings.clone();
    let mut blocking: Vec<String> = vec![];
    let mut extras: Vec<Value> = vec![];
    let mut needs = vec![];
    let mut requires_restart = false;

    let mut excluded_dirs: Vec<String> = vec![];
    let mut pending_choice = false;
    for c in &package.choices {
        if !choices.contains_key(&c.id) && c.kind == "choose-one" && c.options.len() > 1 {
            pending_choice = true;
        }
        let chosen = choices.get(&c.id).cloned().unwrap_or_else(|| c.default.clone());
        if c.kind == "choose-one" {
            for opt in &c.options {
                if !chosen.contains(opt) {
                    excluded_dirs.push(opt.to_lowercase());
                }
            }
        } else if chosen.is_empty() {
            excluded_dirs.extend(c.options.iter().map(|o| o.to_lowercase()));
        }
    }
    let excluded = |rel: &str| {
        let low = rel.to_lowercase().replace('/', "\\");
        excluded_dirs.iter().any(|d| !d.is_empty() && (low == *d || low.starts_with(&format!("{}\\", d))))
    };

    // item 9: duplicate destination = blocking error, tracked case-folded
    let mut dest_seen: BTreeMap<String, String> = BTreeMap::new();
    let mut roots: BTreeMap<String, PathBuf> = BTreeMap::new();

    for unit in &package.units {
        if unit.kind == UnitKind::Xxmi || unit.kind == UnitKind::Exe {
            continue;
        }
        if excluded(&unit.dir) {
            continue;
        }
        if unit.kind == UnitKind::SpfPlugin || unit.kind == UnitKind::SpfMod {
            // spec: mods need spf when it won't load — absent or disabled.
            let spf_present = super::spf::detect(&game.bin_dir).enabled;
            if !spf_present && !needs.contains(&"spf".to_string()) {
                needs.push("spf".into());
            }
        }
        let dest_root = dest_for(unit, game, &lib_mod_dir);
        roots.insert(format!("{:?}", unit.kind), dest_root.clone());

        // proxy dll slots owned by another loader block
        if unit.kind == UnitKind::ProxyDll {
            for f in &unit.files {
                let base = base_name(f);
                let slot = game.bin_dir.join(base);
                if slot.exists() {
                    if let Some(owner) = (ctx.proxy_owner)(&slot) {
                        if owner != "everlight" && owner != "silvernia" {
                            blocking.push(format!("proxy slot {} owned by another loader ({})", base, owner));
                        }
                    }
                }
            }
        }

        // engine ini units become section merges, never whole-file replacement
        if unit.kind == UnitKind::EngineIni {
            for f in &unit.files {
                if excluded(f) {
                    continue;
                }
                let low = base_name(f).to_lowercase();
                let target = game.ue5_config().join(match low.as_str() {
                    "engine.ini" => "Engine.ini",
                    "input.ini" => "Input.ini",
                    "gameusersettings.ini" => "GameUserSettings.ini",
                    "scalability.ini" => "Scalability.ini",
                    "game.ini" => "Game.ini",
                    _ => base_name(f),
                });
                files.push(PlanFile {
                    source: f.clone(),
                    dest: target.clone(),
                    size: package.listing.entries.iter().find(|e| e.rel == *f).map(|e| e.size).unwrap_or(0),
                    sha256: String::new(),
                    action: "ini-merge".into(),
                    ini_merge: Some(IniMerge { target_ini: target, merge_text: String::new() }),
                });
            }
            continue;
        }

        for f in &unit.files {
            if excluded(f) {
                continue;
            }
            let rel = sanitize_rel(f)?;
            let base = base_name(f);
            let dest = if unit.kind == UnitKind::Pak || unit.kind == UnitKind::SpfMod {
                let within = rel.strip_prefix(unit.dir.replace('/', "\\")).unwrap_or(rel.as_path());
                lib_mod_dir.join(within)
            } else if unit.kind == UnitKind::Ue4ssLua {
                // item 10: keep the real relative tree under Mods/<name>: everything
                // after the mods/<name>/ component of the source path is preserved
                let modname = unit.meta["name"].as_str().unwrap_or(&unit.stem);
                let rstr = rel.to_string_lossy().replace('\\', "/");
                let low = rstr.to_lowercase();
                let anchor = format!("mods/{}/", modname.to_lowercase());
                let within = if let Some(idx) = low.find(&anchor) {
                    rstr[idx + anchor.len()..].to_string()
                } else {
                    rel.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default()
                };
                dest_root.join(modname).join(within)
            } else if unit.kind == UnitKind::Asi {
                // item 10: plugins tree preserved when the source carries one
                let low = rel.to_string_lossy().to_lowercase().replace('/', "\\");
                if let Some(idx) = low.find("plugins\\") {
                    let sub = rel.to_string_lossy().replace('/', "\\")[idx + 8..].to_string();
                    game.bin_dir.join("plugins").join(sub)
                } else {
                    dest_root.join(base)
                }
            } else {
                dest_root.join(base)
            };
            let key = nfc_lower(&dest.to_string_lossy());
            if let Some(first) = dest_seen.get(&key) {
                blocking.push(format!("two units map to the same destination: {} and {} -> {}", first, f, dest.display()));
                continue;
            }
            dest_seen.insert(key, f.clone());

            let size = package.listing.entries.iter().find(|e| e.rel == *f).map(|e| e.size).unwrap_or(0);
            // item 4: replace only when receipt-owned or explicitly allowed; identical = skip
            let action = if dest.exists() {
                let existing_hash = super::apply::sha256_file(&dest)?;
                let owned = receipt_owner(ctx.user_data, &dest).map(|h| h == existing_hash).unwrap_or(false);
                let allowed = ctx.allow_replace.iter().any(|p| p == &dest);
                if owned || allowed {
                    requires_restart = true;
                    "replace"
                } else {
                    blocking.push(format!("conflict-existing-file: {}", dest.display()));
                    "conflict-existing-file"
                }
            } else {
                "create"
            };
            files.push(PlanFile {
                source: f.clone(),
                dest,
                size,
                sha256: String::new(),
                action: action.into(),
                ini_merge: None,
            });
        }
    }

    // asi units: installed through the extra-mods registry inside the transaction.
    // Without a registry in the ctx the plan refuses — there is no honest fallback.
    let asi_units: Vec<&super::units::Unit> = package.units.iter().filter(|u| u.kind == UnitKind::Asi).collect();
    if !asi_units.is_empty() {
        if ctx.extra_registry.is_some() {
            for u in &asi_units {
                extras.push(json!({
                    "stem": u.stem,
                    "dir": u.dir,
                    "files": u.files,
                }));
            }
        } else {
            blocking.push("extra-registry-unavailable: asi install requires the 1.7.6.11 extra-mods registry in the plan context".to_string());
        }
    }
    if files.iter().any(|f| f.action == "replace") {
        requires_restart = true;
    }
    // item 13: `no` only when every enabled container index was read. there is no utoc
    // index parser in the engine yet, so any deployed container is unreadable -> unknown.
    let am = game.aurora_mods();
    let unreadable: Vec<String> = if am.is_dir() {
        super::iostore::containers_in(&am)
            .into_iter()
            .filter(|p| {
                p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| x.eq_ignore_ascii_case("utoc"))
                    .unwrap_or(false)
            })
            .map(|p| p.to_string_lossy().to_string())
            .collect()
    } else {
        vec![]
    };
    let status = if unreadable.is_empty() { TriState::No } else { TriState::Unknown };
    let conflicts = json!({"status": status.to_json(), "groups": [], "unreadable": unreadable});
    if pending_choice {
        blocking.push("needs-choice".into());
    }
    let choice_json: Vec<Value> = if pending_choice {
        package
            .choices
            .iter()
            .map(|c| json!({"id": c.id, "kind": c.kind, "options": c.options, "default": c.default}))
            .collect()
    } else {
        vec![]
    };
    Ok(InstallPlan {
        files,
        extras,
        conflicts,
        warnings,
        blocking,
        requires_restart,
        needs,
        roots,
        mod_key: mod_key_for(mod_name),
        mod_name: mod_name.to_string(),
        choices: choice_json,
    })
}

// item 13: conflicts are computed after extraction to staging, sha256 filled in.
// identical-content destinations downgrade to skip-identical here, where hashes exist.
pub fn finalize_plan_conflicts(
    plan: &mut InstallPlan,
    extract: &dyn Fn(&str, &Path) -> ModsResult<()>,
    game: &GameLayout2,
    user_data: &Path,
) -> ModsResult<()> {
    finalize_plan_conflicts_with_package(plan, extract, game, user_data, None)
}

/// A5: after extraction, refine stem-based variant choices with the real asset
/// indexes: equal or >=80% overlapping sibling units stay choose-one; disjoint
/// means independent; unreadable keeps the stem choice flagged `unverified`.
pub fn finalize_plan_conflicts_with_package(
    plan: &mut InstallPlan,
    extract: &dyn Fn(&str, &Path) -> ModsResult<()>,
    game: &GameLayout2,
    user_data: &Path,
    package: Option<&super::inspect::Package>,
) -> ModsResult<()> {
    if let Some(pkg) = package {
        refine_choices(plan, pkg, extract);
    }
    // process-unique staging dir: parallel tests in the same process must never share it
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let staging = std::env::temp_dir().join(format!(
        "sln-planhash-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&staging)?;
    struct G(PathBuf);
    impl Drop for G {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _g = G(staging.clone());
    // extracted pak/utoc containers of the incoming mod, gathered in one flat dir so
    // the conflict scan can index the staged mod exactly like a deployed one
    let staged_mod_dir = staging.join("staged_mod");
    std::fs::create_dir_all(&staged_mod_dir)?;
    let mut staged_stem: Option<String> = None;
    let mut staged_hashes: BTreeMap<String, (String, u64)> = BTreeMap::new();
    for (i, pf) in plan.files.iter().enumerate() {
        if pf.action == "ini-merge" {
            continue;
        }
        let stage = staging.join(format!("{:06}", i));
        extract(&pf.source, &stage)?;
        let hash = super::apply::sha256_file(&stage)?;
        let len = std::fs::metadata(&stage).map(|m| m.len())?;
        staged_hashes.insert(pf.source.clone(), (hash, len));
        // collect extracted containers for the conflict index below
        let ext = pf.dest.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext == "utoc" || ext == "pak" {
            if let Some(fname) = pf.dest.file_name() {
                let staged_dst = staged_mod_dir.join(fname);
                if !super::has_reparse_ancestor_or_target(&stage)
                    && !super::has_reparse_ancestor_or_target(&staged_dst)
                {
                    let _ = std::fs::copy(&stage, &staged_dst);
                }
            }
            let is_utoc = ext == "utoc";
            let prefer = match &staged_stem {
                None => true,
                Some(_) => is_utoc,
            };
            if prefer {
                if let Some(s) = pf.dest.file_stem() {
                    staged_stem = Some(s.to_string_lossy().to_string());
                }
            }
        }
    }
    let mut identical = 0usize;
    for pf in plan.files.iter_mut() {
        if let Some((h, len)) = staged_hashes.get(&pf.source) {
            pf.sha256 = h.clone();
            if (pf.action.starts_with("conflict") || pf.action == "replace" || pf.action == "create") && pf.dest.exists() {
                let dh = super::apply::sha256_file(&pf.dest)?;
                if dh == *h && pf.size == *len {
                    // identical content is never a blocking conflict
                    pf.action = "skip-identical".into();
                    identical += 1;
                }
            }
        }
    }
    if identical > 0 {
        plan.blocking.retain(|b| {
            // drop blocking entries whose file turned out identical
            !plan.files.iter().any(|f| f.action == "skip-identical" && b.contains(&*f.dest.to_string_lossy().to_string()))
        });
    }
    // conflict scan: read utoc indexes of the staged pak sets of this mod and the
    // enabled mods, using the shared conflict base. The staged mod's extracted
    // containers are injected as a synthetic enabled entry; a same-named library
    // mod is excluded so replacing it never self-conflicts.
    let staged_arg = staged_stem
        .as_deref()
        .map(|s| (plan.mod_name.as_str(), s, staged_mod_dir.as_path()));
    let conflicts = super::conflicts::compute_conflicts_with_staged(&game.root, user_data, true, staged_arg);
    plan.conflicts = conflicts;
    Ok(())
}

pub fn stem_priority(stem: &str) -> i64 {
    let re = regex::Regex::new(r"_(\d+)_P$").unwrap();
    re.captures(stem)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok())
        .unwrap_or(0)
}

pub fn priority_stem(stem: &str, prio: i64) -> String {
    let re = regex::Regex::new(r"_(\d+)_P$").unwrap();
    let base = re.replace(stem, "").to_string();
    format!("{}_{}_P", base, prio)
}

pub fn strip_priority(stem: &str) -> String {
    let re = regex::Regex::new(r"_(\d+)_P$").unwrap();
    re.replace(stem, "").to_string()
}


/// pairwise asset-overlap refinement. Mutates plan.choices entries with a
/// `verdict` of confirmed|independent|unverified.
fn refine_choices(plan: &mut InstallPlan, pkg: &super::inspect::Package, extract: &dyn Fn(&str, &Path) -> ModsResult<()>) {
    if plan.choices.is_empty() {
        return;
    }
    let staging = std::env::temp_dir().join(format!(
        "sln-vrefine-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0)
    ));
    let _ = std::fs::create_dir_all(&staging);
    struct G(std::path::PathBuf);
    impl Drop for G {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _g = G(staging.clone());

    let mut refined: Vec<Value> = vec![];
    for choice in plan.choices.iter() {
        let mut c = choice.clone();
        let verdict = compute_choice_verdict(choice, pkg, extract, &staging);
        c["verdict"] = json!(verdict);
        refined.push(c);
    }
    plan.choices = refined;
}

fn compute_choice_verdict(
    choice: &Value,
    pkg: &super::inspect::Package,
    extract: &dyn Fn(&str, &Path) -> ModsResult<()>,
    staging: &Path,
) -> &'static str {
    if choice.get("kind").and_then(|v| v.as_str()) != Some("choose-one") {
        return "confirmed";
    }
    let options: Vec<String> = choice
        .get("options")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let mut sets: Vec<std::collections::HashSet<String>> = vec![];
    for (idx, opt) in options.iter().enumerate() {
        let olow = opt.to_lowercase().replace('/', "\\");
        let members: Vec<String> = pkg
            .listing
            .entries
            .iter()
            .filter(|e| !e.dir)
            .map(|e| e.rel.clone())
            .filter(|rel| {
                let low = rel.to_lowercase().replace('/', "\\");
                low.starts_with(&olow) && (low.ends_with(".utoc") || low.ends_with(".pak"))
            })
            .collect();
        if members.is_empty() {
            return "unverified";
        }
        let member = members
            .iter()
            .find(|m| m.to_lowercase().ends_with(".utoc"))
            .cloned()
            .unwrap_or_else(|| members[0].clone());
        let stage = staging.join(format!("v{}", idx));
        if extract(&member, &stage).is_err() {
            return "unverified";
        }
        match super::iostore::assets_of_file(&stage) {
            Some(m) => sets.push(m.keys().cloned().collect()),
            None => return "unverified",
        }
    }
    // empty index sets prove nothing
    if sets.iter().any(|s| s.is_empty()) {
        return "unverified";
    }
    for i in 0..sets.len() {
        for j in (i + 1)..sets.len() {
            let inter = sets[i].intersection(&sets[j]).count();
            let smaller = sets[i].len().min(sets[j].len()).max(1);
            if inter as f64 / smaller as f64 >= 0.8 || sets[i] == sets[j] {
                return "confirmed";
            }
        }
    }
    "independent"
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::units::{Unit, UnitKind};
    use serde_json::json;

    #[test]
    fn stem_priority_priority_stem_and_strip_priority() {
        assert_eq!(stem_priority("Mod_20_P"), 20);
        assert_eq!(stem_priority("Mod_0_P"), 0);
        assert_eq!(stem_priority("Mod"), 0);
        assert_eq!(stem_priority("Mod_10_p"), 0, "lowercase p does not match");

        assert_eq!(priority_stem("Mod_10_P", 50), "Mod_50_P");
        assert_eq!(priority_stem("Mod", 5), "Mod_5_P");

        assert_eq!(strip_priority("Mod_10_P"), "Mod");
        assert_eq!(strip_priority("Mod"), "Mod");
    }

    #[test]
    fn mod_key_for_and_dest_for_map_unit_kinds() {
        assert_eq!(mod_key_for("MyMod"), mod_key_for("mymod"), "case-insensitive key");
        let key = mod_key_for("MyMod");
        assert_eq!(key.len(), 16);
        assert!(key.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "lowercase hex: {}", key);

        let game = GameLayout2 {
            root: PathBuf::from("C:\\G\\SP"),
            bin_dir: PathBuf::from("C:\\G\\SP\\SilverPalace\\Binaries\\Win64"),
        };
        let lib = PathBuf::from("C:\\Lib\\M");
        let unit = |kind: UnitKind| Unit {
            kind,
            stem: "s".into(),
            files: vec![],
            dir: String::new(),
            meta: json!({}),
        };

        assert_eq!(dest_for(&unit(UnitKind::Pak), &game, &lib), lib.clone());
        assert_eq!(dest_for(&unit(UnitKind::SpfMod), &game, &lib), lib.clone());
        assert_eq!(dest_for(&unit(UnitKind::Asi), &game, &lib), game.bin_dir.clone());
        assert_eq!(dest_for(&unit(UnitKind::SpfPlugin), &game, &lib), game.bin_dir.clone());
        assert_eq!(dest_for(&unit(UnitKind::ProxyDll), &game, &lib), game.bin_dir.clone());
        assert_eq!(dest_for(&unit(UnitKind::Ue4ssRuntime), &game, &lib), game.bin_dir.clone());
        assert_eq!(
            dest_for(&unit(UnitKind::Ue4ssLua), &game, &lib),
            game.bin_dir.join("ue4ss").join("Mods")
        );
        assert_eq!(dest_for(&unit(UnitKind::EngineIni), &game, &lib), game.ue5_config());
    }

    #[test]
    fn receipt_owner_matches_dest_case_insensitively() {
        let ud = crate::testutil::unique_dir("receipt_owner");
        let rd = crate::mods::apply::receipts_dir(&ud);
        std::fs::create_dir_all(&rd).unwrap();
        std::fs::write(
            rd.join("r1.json"),
            serde_json::to_string(&json!({
                "files": [{"dest": "C:\\Lib\\Mod\\A.pak", "sha256": "deadbeef"}]
            }))
            .unwrap(),
        )
        .unwrap();

        assert_eq!(
            receipt_owner(&ud, Path::new("c:/lib/mod/a.pak")),
            Some("deadbeef".to_string())
        );
        assert_eq!(receipt_owner(&ud, Path::new("c:/lib/mod/other.pak")), None);

        let _ = std::fs::remove_dir_all(&ud);
    }
}
