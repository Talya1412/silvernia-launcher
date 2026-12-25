use super::archive::{list_archive, walk_folder, Entry, Listing};
use super::units::{base_name, dir_name, ext_of, is_pak_ext, stem_of, Unit, UnitKind};
use super::{nfc_lower, sanitize_rel, ModsError, ModsResult};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Package {
    pub source: String,
    pub units: Vec<Unit>,
    pub choices: Vec<Choice>,
    pub metadata: Value,
    pub listing: Listing,
    pub warnings: Vec<Value>,
    pub unknown: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub id: String,
    pub kind: String,
    pub options: Vec<String>,
    pub default: Vec<String>,
}

impl Package {
    pub fn to_json(&self) -> Value {
        json!({
            "source": self.source,
            "units": self.units.iter().map(|u| u.to_json()).collect::<Vec<_>>(),
            "choices": self.choices.iter().map(|c| json!({"id": c.id, "kind": c.kind, "options": c.options, "default": c.default})).collect::<Vec<_>>(),
            "metadata": self.metadata,
            "warnings": self.warnings,
            "unknown": self.unknown,
            "entries": self.listing.entries.len(),
        })
    }
}

const NESTED_EXT: [&str; 3] = ["zip", "7z", "rar"];

fn group_pak_sets(files: &[&Entry]) -> (Vec<Unit>, BTreeSet<String>, Vec<Value>) {
    let mut by_dir_stem: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut consumed = BTreeSet::new();
    let mut warnings = vec![];
    for e in files {
        let ext = ext_of(&e.rel);
        if !is_pak_ext(&ext) {
            continue;
        }
        let base = base_name(&e.rel);
        let stem = stem_of(base);
        let dir = dir_name(&e.rel).to_string();
        by_dir_stem.entry((dir, stem)).or_default().push(e.rel.clone());
    }
    let mut units = vec![];
    for ((dir, stem), mut rels) in by_dir_stem {
        rels.sort();
        let has_pak = rels.iter().any(|r| ext_of(r) == "pak");
        let has_utoc = rels.iter().any(|r| ext_of(r) == "utoc");
        let has_ucas = rels.iter().any(|r| ext_of(r) == "ucas");
        // item 8: iostore sets must be complete; utoc/ucas without pak = orphan (blocking)
        if !has_pak {
            for r in &rels {
                warnings.push(json!({"code": "orphan-pak-part", "file": r, "blocking": true, "detail": "utoc/ucas without matching .pak"}));
            }
            continue;
        }
        if (has_utoc || has_ucas) && !(has_utoc && has_ucas) {
            warnings.push(json!({"code": "incomplete-iostore-set", "stem": stem, "dir": dir, "blocking": true, "detail": "pak with only one of .utoc/.ucas"}));
        }
        for r in &rels {
            consumed.insert(r.clone());
        }
        units.push(Unit {
            kind: UnitKind::Pak,
            stem,
            files: rels,
            dir,
            meta: json!({}),
        });
    }
    (units, consumed, warnings)
}

pub fn detect_units(entries: &[Entry]) -> (Vec<Unit>, Vec<Choice>, Vec<Value>, Vec<String>) {
    let files: Vec<&Entry> = entries.iter().filter(|e| !e.dir).collect();
    let mut units = vec![];
    let (pak_units, mut consumed, mut warnings) = group_pak_sets(&files);
    units.extend(pak_units);

    // item 7: mod.ini turns its pak folder into an SpfMod; the ini stays with the pack
    let mod_inis: Vec<&&Entry> = files.iter().filter(|e| base_name(&e.rel).to_lowercase() == "mod.ini").collect();
    for mi in &mod_inis {
        let dir = dir_name(&mi.rel).to_string();
        consumed.insert(mi.rel.clone());
        // mark pak units in the same dir as spf mods; the ini file joins the unit
        let mut attached = false;
        for u in units.iter_mut() {
            if u.kind == UnitKind::Pak && u.dir == dir {
                u.kind = UnitKind::SpfMod;
                u.files.push(mi.rel.clone());
                u.meta["modIni"] = json!(mi.rel);
                attached = true;
            }
        }
        if !attached {
            // a mod.ini without pak siblings is a logic pack candidate
            units.push(Unit {
                kind: UnitKind::SpfMod,
                stem: stem_of(base_name(&dir)),
                files: vec![mi.rel.clone()],
                dir: dir.clone(),
                meta: json!({"modIni": mi.rel, "logicOnly": true}),
            });
        }
    }

    for e in &files {
        if consumed.contains(&e.rel) {
            continue;
        }
        let base = base_name(&e.rel).to_string();
        let ext = ext_of(&base);
        let low = base.to_lowercase();
        let dir = dir_name(&e.rel).to_string();
        let lowdir = dir.to_lowercase();
        match ext.as_str() {
            "asi" => {
                consumed.insert(e.rel.clone());
                if low == "spf.asi" {
                    units.push(Unit { kind: UnitKind::SpfPlugin, stem: stem_of(&base), files: vec![e.rel.clone()], dir, meta: json!({}) });
                } else {
                    units.push(Unit { kind: UnitKind::Asi, stem: stem_of(&base), files: vec![e.rel.clone()], dir, meta: json!({}) });
                }
            }
            "dll" => {
                if ["winmm.dll", "version.dll", "dinput8.dll", "dsound.dll", "dwmapi.dll", "xinput1_3.dll", "xinput1_4.dll", "dbghelp.dll", "dxgi.dll", "d3d12.dll"].contains(&low.as_str()) {
                    consumed.insert(e.rel.clone());
                    units.push(Unit { kind: UnitKind::ProxyDll, stem: stem_of(&base), files: vec![e.rel.clone()], dir, meta: json!({}) });
                }
            }
            "exe" => {
                consumed.insert(e.rel.clone());
                warnings.push(json!({"code": "exe-never-run", "file": e.rel}));
                units.push(Unit { kind: UnitKind::Exe, stem: stem_of(&base), files: vec![e.rel.clone()], dir, meta: json!({}) });
            }
            "ini" => {
                if lowdir.contains("reshade") || base.to_lowercase().ends_with("preset.ini") {
                    consumed.insert(e.rel.clone());
                    units.push(Unit { kind: UnitKind::ReshadePreset, stem: stem_of(&base), files: vec![e.rel.clone()], dir, meta: json!({}) });
                } else if ["engine.ini", "input.ini", "gameusersettings.ini", "scalability.ini", "game.ini"].contains(&low.as_str()) {
                    consumed.insert(e.rel.clone());
                    units.push(Unit { kind: UnitKind::EngineIni, stem: stem_of(&base), files: vec![e.rel.clone()], dir, meta: json!({"target": low}) });
                }
            }
            "lua" => {
                consumed.insert(e.rel.clone());
                let seg: Vec<&str> = dir.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
                let modname = if lowdir.contains("mods") {
                    seg.iter().rev().nth(1).map(|s| s.to_string()).unwrap_or_else(|| "lua-mod".into())
                } else {
                    stem_of(&base)
                };
                if let Some(u) = units.iter_mut().find(|u| u.kind == UnitKind::Ue4ssLua && u.meta["name"].as_str() == Some(&modname)) {
                    u.files.push(e.rel.clone());
                } else {
                    units.push(Unit {
                        kind: UnitKind::Ue4ssLua,
                        stem: modname.clone(),
                        files: vec![e.rel.clone()],
                        dir: dir.clone(),
                        meta: json!({"name": modname}),
                    });
                }
            }
            _ => {}
        }
    }

    // ue4ss runtime support files (dlls, enabled.txt) join the lua unit tree — item 10
    let ue4ss_support: Vec<&&Entry> = files
        .iter()
        .filter(|e| {
            if consumed.contains(&e.rel) {
                return false;
            }
            let low = e.rel.to_lowercase().replace('/', "\\");
            let ext = ext_of(&e.rel);
            (ext == "dll" || ext == "txt" || ext == "ini") && low.contains("mods\\") && !low.contains("reshade")
        })
        .collect();
    for x in &ue4ss_support {
        let seg: Vec<&str> = dir_name(&x.rel).split(['/', '\\']).filter(|s| !s.is_empty()).collect();
        let lowdir = dir_name(&x.rel).to_lowercase();
        if lowdir.contains("mods") {
            if let Some(modname) = seg.iter().rev().nth(1).map(|s| s.to_string()) {
                if let Some(u) = units.iter_mut().find(|u| u.kind == UnitKind::Ue4ssLua && u.meta["name"].as_str() == Some(&modname)) {
                    u.files.push(x.rel.clone());
                    consumed.insert(x.rel.clone());
                }
            }
        }
    }

    let has_ue4ss_runtime = files.iter().any(|e| {
        let low = e.rel.to_lowercase().replace('/', "\\");
        low.contains("ue4ss") && (low.ends_with("ue4ss.dll") || low.ends_with("ue4ss-settings.ini"))
    });
    if has_ue4ss_runtime {
        let rt_files: Vec<String> = files
            .iter()
            .filter(|e| e.rel.to_lowercase().contains("ue4ss") && !consumed.contains(&e.rel))
            .map(|e| e.rel.clone())
            .collect();
        for r in &rt_files {
            consumed.insert(r.clone());
        }
        if !rt_files.is_empty() {
            units.push(Unit { kind: UnitKind::Ue4ssRuntime, stem: "ue4ss".into(), files: rt_files, dir: String::new(), meta: json!({}) });
        }
    }

    let xxmi: Vec<&&Entry> = files.iter().filter(|e| {
        let low = e.rel.to_lowercase();
        ext_of(&e.rel) == "ini" && (low.contains("3dmigoto") || low.contains("xxmi") || low.contains("\\mods\\"))
    }).collect();
    for x in xxmi {
        if consumed.contains(&x.rel) {
            continue;
        }
        consumed.insert(x.rel.clone());
        warnings.push(json!({"code": "xxmi-unsupported", "file": x.rel}));
        units.push(Unit {
            kind: UnitKind::Xxmi,
            stem: stem_of(base_name(&x.rel)),
            files: vec![x.rel.clone()],
            dir: dir_name(&x.rel).to_string(),
            meta: json!({"unsupported": true, "reason": "xxmi-3dmigoto-not-loadable-by-everlight"}),
        });
    }

    // metadata sidecars stay with the library copy: mod.json/preview/readme attach to pak units
    for e in &files {
        if consumed.contains(&e.rel) {
            continue;
        }
        let low = base_name(&e.rel).to_lowercase();
        let is_sidecar = low == "mod.json" || low.starts_with("readme") || low.contains("preview") || low.contains("cover") || low == "icon.png" || low == "icon.dds";
        if is_sidecar {
            let dir = dir_name(&e.rel).to_string();
            if let Some(u) = units.iter_mut().find(|u| matches!(u.kind, UnitKind::Pak | UnitKind::SpfMod) && u.dir == dir) {
                u.files.push(e.rel.clone());
                consumed.insert(e.rel.clone());
            }
        }
    }

    // item 11: everything still unconsumed is listed as Unknown, never silently dropped
    let mut unknown: Vec<String> = vec![];
    for e in &files {
        if consumed.contains(&e.rel) {
            continue;
        }
        if NESTED_EXT.contains(&ext_of(&e.rel).as_str()) {
            continue; // nested archives handled separately
        }
        unknown.push(e.rel.clone());
        consumed.insert(e.rel.clone());
    }
    if !unknown.is_empty() {
        units.push(Unit {
            kind: UnitKind::Unknown,
            stem: "unknown".into(),
            files: unknown.clone(),
            dir: String::new(),
            meta: json!({"listed": true}),
        });
    }

    let choices = detect_variants(entries, &units);
    (units, choices, warnings, unknown)
}

// item 9: variants are same-stem pak sets (case-folded) in sibling folders;
// options keep original case; choose-one spans nested levels
pub fn detect_variants(entries: &[Entry], units: &[Unit]) -> Vec<Choice> {
    let mut choices = vec![];
    let mut stem_dirs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for u in units.iter().filter(|u| u.kind == UnitKind::Pak || u.kind == UnitKind::SpfMod) {
        stem_dirs.entry(u.stem.to_lowercase()).or_default().push(u.dir.clone());
    }
    let mut dirs: BTreeSet<String> = entries.iter().filter(|e| e.dir).map(|e| e.rel.to_lowercase().replace('/', "\\")).collect();
    for e in entries.iter().filter(|e| !e.dir) {
        let mut d = dir_name(&e.rel).to_string();
        while !d.is_empty() {
            dirs.insert(d.to_lowercase().replace('/', "\\"));
            d = match d.rfind(['/', '\\']) {
                Some(i) => d[..i].to_string(),
                None => String::new(),
            };
        }
    }
    let mut idx = 0;
    for (stem, mut dlist) in stem_dirs {
        dlist.sort();
        dlist.dedup();
        if dlist.len() > 1 {
            idx += 1;
            choices.push(Choice {
                id: format!("variant-{}-{}", idx, stem),
                kind: "choose-one".into(),
                options: dlist.clone(),
                default: vec![dlist[0].clone()],
            });
        }
    }
    let optional_dirs: Vec<String> = dirs.iter().filter(|d| d.contains("optional") || d.contains("addon") || d.contains("addons")).cloned().collect();
    for od in optional_dirs {
        idx += 1;
        choices.push(Choice {
            id: format!("optional-{}", idx),
            kind: "choose-any".into(),
            options: vec![od.clone()],
            default: vec![],
        });
    }
    choices
}

pub fn inspect_path(source: &Path) -> ModsResult<Package> {
    inspect_depth(source, 0)
}

fn inspect_depth(source: &Path, depth: u8) -> ModsResult<Package> {
    let listing = if source.is_dir() {
        walk_folder(source)?
    } else if source.is_file() {
        list_archive(source)?
    } else {
        return Err(ModsError::Invalid(format!("source missing: {}", source.display())));
    };
    for e in &listing.entries {
        if !e.dir {
            sanitize_rel(&e.rel)?;
        }
    }
    let mut warnings = vec![];
    let mut nested_units: Vec<Unit> = vec![];
    let mut nested_choices: Vec<Choice> = vec![];
    // item 11: nested archives at depth < 2 are inspected, not just warned about
    if depth < 2 {
        let nested: Vec<String> = listing.entries.iter().filter(|e| !e.dir && NESTED_EXT.contains(&ext_of(&e.rel).as_str())).map(|e| e.rel.clone()).collect();
        for n in &nested {
            match inspect_nested(source, n, depth + 1) {
                Ok(sub) => {
                    let sub_count = sub.units.len();
                    for mut u in sub.units {
                        // prefix nested unit dirs with the archive path so variants stay distinct
                        let prefix = n.trim_end_matches(&format!(".{}", ext_of(n))).replace('/', "\\");
                        u.dir = if u.dir.is_empty() { prefix.clone() } else { format!("{}\\{}", prefix, u.dir) };
                        u.meta["nestedIn"] = json!(n);
                        nested_units.push(u);
                    }
                    nested_choices.extend(sub.choices);
                    warnings.push(json!({"code": "nested-archive-inspected", "file": n, "units": sub_count}));
                }
                Err(e) => {
                    warnings.push(json!({"code": "nested-archive-unreadable", "file": n, "error": e.to_string()}));
                }
            }
        }
    }
    // item 12: duplicate detection on NFC + case-folded paths
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut dup = false;
    for e in listing.entries.iter().filter(|e| !e.dir) {
        if !seen.insert(nfc_lower(&e.rel.replace('/', "\\"))) {
            dup = true;
        }
    }
    if dup {
        return Err(ModsError::Unsafe("case-insensitive duplicate paths in archive".into()));
    }
    let (mut units, choices, mut w2, unknown) = detect_units(&listing.entries);
    warnings.append(&mut w2);
    // spf logic packs: read mod.ini content, tag type=logic so plan routes them to _SPF/logic
    for u in units.iter_mut() {
        if u.kind != UnitKind::SpfMod {
            continue;
        }
        let Some(ini_rel) = u.meta["modIni"].as_str().map(String::from) else { continue };
        if let Some(text) = read_entry_text(source, &ini_rel) {
            let ini = crate::ini::Ini::parse(&text);
            let ty = ini.get("mod", "type").unwrap_or_default().to_lowercase();
            u.meta["spfType"] = json!(ty);
            if ty == "logic" {
                u.meta["logicOnly"] = json!(true);
            }
        }
    }
    units.extend(nested_units);
    let mut all_choices = choices;
    all_choices.extend(nested_choices);
    let metadata = read_metadata(&listing);
    Ok(Package {
        source: source.to_string_lossy().to_string(),
        units,
        choices: all_choices,
        metadata,
        listing,
        warnings,
        unknown,
    })
}

fn inspect_nested(source: &Path, rel: &str, depth: u8) -> ModsResult<Package> {
    let tmp = std::env::temp_dir().join(format!("sln-nested-{}-{}", std::process::id(), rel.len()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    struct G(PathBuf);
    impl Drop for G {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _g = G(tmp.clone());
    let ext = ext_of(rel);
    let target = tmp.join(format!("nested.{}", ext));
    super::archive::extract_one(source, rel, &target)?;
    inspect_depth(&target, depth)
}

fn read_entry_text(source: &Path, rel: &str) -> Option<String> {
    if source.is_dir() {
        return std::fs::read_to_string(source.join(rel.replace('/', "\\"))).ok();
    }
    let tmp = std::env::temp_dir().join(format!("sln-ini-{}-{}", std::process::id(), rel.len()));
    std::fs::create_dir_all(&tmp).ok()?;
    let target = tmp.join("mod.ini");
    super::archive::extract_one(source, rel, &target).ok()?;
    let text = std::fs::read_to_string(&target).ok();
    let _ = std::fs::remove_dir_all(&tmp);
    text
}

fn read_metadata(listing: &Listing) -> Value {
    let mut out = json!({});
    for e in &listing.entries {
        let low = e.rel.to_lowercase();
        if base_name(&low) == "mod.json" {
            out["modJson"] = json!({"path": e.rel});
        }
        if base_name(&low) == "mod.ini" {
            out["modIni"] = json!({"path": e.rel});
        }
        if low.contains("readme") {
            out["readme"] = json!({"path": e.rel});
        }
        if (ext_of(&e.rel) == "png" || ext_of(&e.rel) == "jpg" || ext_of(&e.rel) == "webp")
            && (low.contains("preview") || low.contains("cover") || low.contains("icon")) {
                out["preview"] = json!({"path": e.rel});
            }
    }
    out
}
