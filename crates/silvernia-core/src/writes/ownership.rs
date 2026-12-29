//! On-demand evidence only. Never use a preview as authorization for a write.
use super::engine::{effective_library, WriteEnv};
use crate::mods_scan;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

const LIMIT: usize = 100;
const ROOTS: [&str; 4] = [
    "AuroraMods",
    "SilverPalaceMods",
    "SilverPalaceToolbox",
    "SilverniaMods",
];

// Do not rely on the normal trusted-root exemptions, even for the library.
fn guard(path: &Path) -> Result<Option<fs::Metadata>, ()> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(());
    }
    let mut result = None;
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(()),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err(());
            }
        }
        if m.is_symlink() || (!m.is_file() && !m.is_dir()) {
            return Err(());
        }
        result = Some(m);
    }
    Ok(result)
}

type Signature = BTreeMap<String, String>;
struct Set {
    name: String,
    stem: String,
    files: Vec<PathBuf>,
    digest: Option<Result<Signature, ()>>,
}

impl Set {
    fn signature(&mut self) -> Result<&Signature, ()> {
        self.digest
            .get_or_insert_with(|| {
                self.files
                    .iter()
                    .map(|p| {
                        let before = guard(p)?.filter(|m| m.is_file()).ok_or(())?;
                        let hash = crate::status::sha256_file_strict(p).map_err(|_| ())?;
                        let after = guard(p)?.ok_or(())?;
                        if before.len() != after.len()
                            || before.modified().ok() != after.modified().ok()
                        {
                            return Err(());
                        }
                        Ok((
                            p.file_name()
                                .and_then(|s| s.to_str())
                                .ok_or(())?
                                .to_lowercase(),
                            hash,
                        ))
                    })
                    .collect()
            })
            .as_ref()
            .map_err(|_| ())
    }
}

#[derive(Default)]
struct Inventory {
    sets: Vec<Set>,
    issues: Vec<(String, &'static str)>,
}

// Mirror walk_library's folder/name layout, but never flatten listing errors or
// silently omit a linked sidecar. Deployment roots can also contain loose sets.
impl Inventory {
    fn visit(&mut self, dir: &Path, name: String, depth: usize, library: bool) {
        if let Err(issue) = self.list(dir, &name, depth, library) {
            self.issues.push((name, issue));
        }
    }

    fn list(
        &mut self,
        dir: &Path,
        name: &str,
        depth: usize,
        library: bool,
    ) -> Result<(), &'static str> {
        let io = "unreadable";
        match guard(dir).map_err(|_| io)? {
            None if depth == 0 && !library => return Ok(()),
            Some(m) if m.is_dir() => {}
            _ => return Err(io),
        }
        let mut groups = BTreeMap::<String, Vec<PathBuf>>::new();
        let mut children = BTreeMap::new();
        let mut other_files = false;
        for entry in fs::read_dir(dir).map_err(|_| io)? {
            let path = entry.map_err(|_| io)?.path();
            let leaf = path.file_name().and_then(|s| s.to_str()).ok_or(io)?;
            let m = guard(&path).map_err(|_| io)?.ok_or(io)?;
            if m.is_dir() {
                if !library || !leaf.starts_with('.') {
                    children.insert(leaf.to_owned(), path);
                }
            } else if path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| {
                    matches!(ext.to_ascii_lowercase().as_str(), "pak" | "utoc" | "ucas")
                })
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or(io)?
                    .to_lowercase();
                groups.entry(stem).or_default().push(path);
            } else {
                other_files = true;
            }
        }
        if depth > 0
            && !groups.is_empty()
            && (groups.len() != 1 || (!library && (other_files || !children.is_empty())))
        {
            return Err("ambiguous");
        }
        if depth == 0 || groups.is_empty() {
            if depth == 2 && !children.is_empty() && !library {
                return Err("ambiguous");
            }
            if depth < 2 {
                for (leaf, path) in children {
                    let rel = if depth == 0 {
                        leaf
                    } else {
                        format!("{name}/{leaf}")
                    };
                    self.visit(&path, rel, depth + 1, library);
                }
            }
        }
        if library && depth == 0 {
            return Ok(());
        }
        for (stem, files) in groups {
            let name = if depth == 0 {
                format!("./{stem}")
            } else {
                name.to_owned()
            };
            if mods_scan::vi_valid(&files) {
                self.sets.push(Set {
                    name,
                    stem,
                    files,
                    digest: None,
                });
            } else {
                self.issues.push((name, "invalid"));
            }
        }
        Ok(())
    }
}

fn classify(set: &mut Set, library: &mut Inventory) -> &'static str {
    let mut named = false;
    let mut matches = 0;
    let mut same_path = false;
    if set.signature().is_err() {
        return "unreadable";
    }
    for candidate in &mut library.sets {
        let same = candidate.name.to_lowercase() == set.name.to_lowercase();
        named |= same || candidate.stem == set.stem;
        if candidate.stem != set.stem {
            continue;
        }
        let Ok(signature) = candidate.signature() else {
            return "unreadable";
        };
        if set.signature() == Ok(signature) {
            matches += 1;
            same_path |= same;
        }
    }
    if !library.issues.is_empty() {
        "ambiguous"
    } else if matches == 1 && same_path {
        "verified"
    } else if matches > 0 {
        "ambiguous"
    } else if named {
        "changed"
    } else {
        "unmatched"
    }
}

fn preview(paks: &Path, lib: &Path) -> Value {
    // A relocated library aliasing the deployment tree cannot be independent
    // evidence, even if the configured paths are textually different.
    if matches!(guard(paks), Ok(Some(_))) && matches!(guard(lib), Ok(Some(_))) {
        let (Ok(a), Ok(b)) = (paks.canonicalize(), lib.canonicalize()) else {
            return json!({"ok":false,"error":"library"});
        };
        if a.starts_with(&b) || b.starts_with(&a) {
            return json!({"ok":false,"error":"library"});
        }
    }
    let mut library = Inventory::default();
    library.visit(lib, String::new(), 0, true);
    let mut rows = Vec::new();
    let mut counts = BTreeMap::new();
    let mut total = 0;
    for root in ROOTS {
        let mut deployed = Inventory::default();
        deployed.visit(&paks.join(root), String::new(), 0, false);
        let sets = deployed.sets.into_iter().map(|mut set| {
            let status = classify(&mut set, &mut library);
            (set.name, status)
        });
        for (name, status) in deployed.issues.into_iter().chain(sets) {
            total += 1;
            *counts.entry(status).or_insert(0usize) += 1;
            if rows.len() < LIMIT {
                rows.push(json!({"root":root,"name":name,"status":status}));
            }
        }
    }
    json!({"ok":true,"readOnly":true,"canMigrate":false,"reason":"loaderNotConfigured",
        "libraryIncomplete":!library.issues.is_empty(),"counts":counts,"total":total,
        "truncated":total > LIMIT,"rows":rows})
}

pub fn ownership(env: &WriteEnv) -> Value {
    let Some(layout) = env.layout() else {
        return json!({"ok":false,"error":"noGame"});
    };
    // Guard the relocation record before current_library reads it (mods_scan::mp_file).
    let key = layout
        .root
        .to_string_lossy()
        .replace('/', "\\")
        .to_lowercase();
    let record = env.user_data.join("silver-mod-paths").join(format!(
        "{}.json",
        crate::status::sha256_bytes(key.as_bytes())
    ));
    match guard(&record) {
        Ok(None) => (),
        Ok(Some(m)) if m.is_file() && m.len() <= 131072 && fs::read_to_string(&record).is_ok() => {
            ()
        }
        _ => return json!({"ok":false,"error":"library"}),
    }
    preview(&layout.paks_dir(), &effective_library(env, &layout))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, bytes: &[u8]) {
        let file = root.join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    #[test]
    fn verifies_complete_named_sets_not_just_pak_or_folder() {
        let d = crate::testutil::unique_dir("ownership");
        let lib = d.join("lib");
        let paks = d.join("paks");
        put(&lib, "Group/A/foo.pak", b"abc");
        put(&lib, "Group/A/foo.ucas", b"xyz");
        for root in ROOTS {
            put(&paks.join(root), "Group/A/foo.pak", b"abc");
        }
        put(&paks, "AuroraMods/Group/A/foo.ucas", b"xyz");
        put(&paks, "SilverPalaceMods/Group/A/foo.ucas", b"xYz");
        put(&paks, "SilverPalaceToolbox/Group/A/foo.ucas", b"xyz");
        put(&paks, "SilverPalaceToolbox/Group/A/foo.utoc", b"extra");
        put(&paks, "SilverniaMods/Other/bar.pak", b"abc");
        put(&paks, "SilverniaMods/Broken/baz.utoc", b"orphan");
        assert_eq!(preview(&paks, &paks.join("AuroraMods"))["ok"], false);
        let v = preview(&paks, &lib);
        assert_eq!(
            v["counts"],
            json!({"verified":1,"changed":3,"unmatched":1,"invalid":1})
        );
        assert_eq!(v["canMigrate"], false);
        assert_eq!(v["reason"], "loaderNotConfigured");
        put(&lib, "Other/foo.pak", b"abc");
        put(&lib, "Other/foo.ucas", b"xyz");
        let v = preview(&paks, &lib);
        assert_eq!(v["counts"]["ambiguous"], 1);
        assert!(v["counts"]["verified"].is_null());
        assert_eq!(
            fs::read(paks.join("SilverPalaceMods/Group/A/foo.ucas")).unwrap(),
            b"xYz"
        );
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn caps_rows_and_reports_unreadable_roots() {
        let d = crate::testutil::unique_dir("ownership-limit");
        let lib = d.join("lib");
        let paks = d.join("paks");
        fs::create_dir(&lib).unwrap();
        assert_eq!(preview(&paks, &lib)["total"], 0);
        put(&paks, "AuroraMods", b"not a folder");
        for n in 0..LIMIT {
            put(&paks, &format!("SilverniaMods/{n}.pak"), b"data");
        }
        let v = preview(&paks, &lib);
        assert_eq!(v["rows"].as_array().unwrap().len(), LIMIT);
        assert_eq!(v["counts"]["unreadable"], 1);
        assert_eq!(v["truncated"], true);
        assert_eq!(v["total"], LIMIT + 1);
        fs::remove_dir_all(d).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn refuses_junction_root() {
        let d = crate::testutil::unique_dir("ownership-junction");
        let paks = d.join("paks");
        fs::create_dir(&paks).unwrap();
        put(&d, "lib/A/a.pak", b"a");
        let junction = paks.join("AuroraMods");
        let result = std::process::Command::new("cmd.exe")
            .args(["/D", "/C", "mklink", "/J"])
            .arg(&junction)
            .arg(d.join("lib"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let v = preview(&paks, &d.join("lib"));
        fs::remove_dir(junction).unwrap();
        fs::remove_dir_all(d).unwrap();
        assert_eq!(v["counts"], json!({"unreadable":1}));
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_sidecar_and_root() {
        let d = crate::testutil::unique_dir("ownership-links");
        put(&d, "lib/A/a.pak", b"a");
        let paks = d.join("paks");
        put(&paks, "AuroraMods/A/a.pak", b"a");
        std::os::unix::fs::symlink(d.join("lib"), paks.join("SilverniaMods")).unwrap();
        std::os::unix::fs::symlink(d.join("lib/A/a.pak"), paks.join("AuroraMods/A/a.ucas"))
            .unwrap();
        assert_eq!(
            preview(&paks, &d.join("lib"))["counts"],
            json!({"unreadable":2})
        );
        fs::remove_dir_all(d).unwrap();
    }
}
