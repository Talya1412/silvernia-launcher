//! Review is deliberately independent of scan_library: that scan filters out
//! precisely the malformed sets we need to show. No adoption or auto-repair.
use super::engine::{self, WriteEnv};
use crate::mods::{self, modpaths, ti, tx};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

type Files = BTreeMap<String, String>;
type Key = (String, String);

#[derive(Default)]
struct Set {
    files: Files,
    extra: bool,
    disabled: bool,
}

fn require(ok: bool) -> io::Result<()> {
    ok.then_some(())
        .ok_or_else(|| io::Error::other("unsafe or stale review"))
}

fn guard(p: &Path) -> io::Result<()> {
    require(
        p.is_absolute()
            && !p.components().any(|c| c == std::path::Component::ParentDir)
            && p.to_str().is_some()
            && !mods::has_reparse_ancestor_or_target(p),
    )
}

fn read_optional(path: &Path) -> io::Result<Option<Value>> {
    guard(path)?;
    if !path.try_exists()? {
        return Ok(None);
    }
    let md = fs::metadata(path)?;
    require(md.is_file() && md.len() <= 4 * 1024 * 1024)?;
    Ok(Some(serde_json::from_slice(&fs::read(path)?)?))
}

fn entries(dir: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    guard(dir)?;
    let mut out = Vec::new();
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let e = entry?;
            let p = e.path();
            guard(&p)?;
            let name = e
                .file_name()
                .into_string()
                .map_err(|_| io::Error::other("invalid name"))?;
            require(!name.contains(['/', '\\']) && mods::sanitize_rel(&name).is_ok())?;
            out.push((name, p));
        }
    }
    Ok(out)
}

fn digest(p: &Path) -> io::Result<String> {
    guard(p)?;
    require(fs::metadata(p)?.is_file())?;
    ti::sha256_file(p).ok_or_else(|| io::Error::other("cannot hash file"))
}

// Only [group/]mod, never recurse through arbitrary game or user trees.
fn inventory(root: &Path, deployed: bool) -> io::Result<BTreeMap<Key, Set>> {
    let mut sets = BTreeMap::new();
    let mut dirs = vec![];
    for (name, path) in entries(root)? {
        if !name.starts_with('.')
            && fs::metadata(&path)?.is_dir()
            && !(deployed && name.eq_ignore_ascii_case("_SPF"))
        {
            dirs.push((String::new(), name, path));
        }
    }
    while let Some((folder, name, path)) = dirs.pop() {
        let mut set = Set::default();
        let mut children = vec![];
        for (file, p) in entries(&path)? {
            if fs::metadata(&p)?.is_dir() {
                set.extra = true;
                if folder.is_empty() && !file.starts_with('.') {
                    children.push((name.clone(), file, p));
                }
                continue;
            }
            let low = file.to_lowercase();
            let off = deployed && low.ends_with(".pak.disabled");
            if off || ti::PAK_EXTS.iter().any(|ext| low.ends_with(ext)) {
                set.disabled |= off;
                set.files.insert(file, digest(&p)?);
            } else {
                set.extra = true;
            }
        }
        if set.files.is_empty() {
            dirs.extend(children);
        } else {
            sets.insert((folder, name), set);
        }
    }
    Ok(sets)
}

struct Repair {
    source: PathBuf,
    target: PathBuf,
    missing: String,
    expected: Files,
}

struct Issue {
    row: Value,
    repair: Option<Repair>,
}

fn scan(env: &WriteEnv) -> io::Result<Vec<Issue>> {
    let layout = env.layout().ok_or_else(|| io::Error::other("no game"))?;
    guard(&layout.root)?;
    require(layout.root.is_dir())?;
    let config = modpaths::game_file(&env.user_data, &layout.root);
    guard(&config)?;
    if config.try_exists()? {
        let md = fs::metadata(&config)?;
        require(md.is_file() && md.len() <= 32768)?;
    }
    let lib = engine::effective_library(env, &layout);
    guard(&lib)?;
    if config.try_exists()? {
        // Refuse fallback to another library when the redirect can't be
        // resolved by the same engine used by open/toggle.
        let raw = fs::read_to_string(&config)?;
        let redirect =
            serde_json::from_str::<String>(&raw).unwrap_or_else(|_| raw.trim().to_owned());
        require(Path::new(&redirect) == lib && lib.is_dir() && lib.file_name().is_some())?;
    }
    let game = ti::TiGame::new(&layout.root);
    guard(&layout.root.join(ti::HOT_RELOAD_MARK))?;
    let hot = game
        .hot_reload()
        .map_err(|_| io::Error::other("hot reload"))?;
    let deployed = game.deployed_root(hot);
    let enabled = read_optional(&config.with_extension("json.enabled"))?.unwrap_or(Value::Null);
    let lib_key = modpaths::de_hash(&modpaths::resolve_str(&lib).to_lowercase());
    let originals = inventory(&lib, false)?;
    let mut live = inventory(&deployed, true)?;
    let mut issues = vec![];
    for ((folder, name), original) in &originals {
        let key = (folder.clone(), name.clone());
        let mut copy = live.remove(&key).unwrap_or_default();
        let files = &original.files;
        let paths: Vec<PathBuf> = files.keys().map(PathBuf::from).collect();
        let valid = ti::vi_valid_set(&paths);
        let pak = paths
            .iter()
            .find(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pak")));
        let stem = pak.and_then(|p| p.file_stem()?.to_str()).unwrap_or("");
        let wanted = enabled["library"] == lib_key
            && enabled["items"]
                .as_array()
                .is_some_and(|a| a.contains(&json!(modpaths::item_key(name, stem))));
        let pure = ti::is_pure_pak(&paths);
        let mut duplicate = false;
        let mut local_hash = None;
        if pure {
            let p = game.sp_local_paks().join(&paths[0]);
            guard(&p)?;
            if p.try_exists()? {
                duplicate = !copy.files.is_empty();
                let hash = digest(&p)?;
                if duplicate {
                    local_hash = Some(hash);
                } else {
                    copy.files
                        .insert(files.keys().next().unwrap().clone(), hash);
                }
            }
        }
        let incomplete = valid && paths.len() == 2;
        let mut repair = None;
        let mut missing = Vec::new();
        let kind = if pak.is_none() {
            missing.push(".pak".to_string());
            "orphan"
        } else if !valid {
            "conflict"
        } else if incomplete {
            missing.push(
                if files.keys().any(|n| n.to_lowercase().ends_with(".utoc")) {
                    ".ucas"
                } else {
                    ".utoc"
                }
                .to_string(),
            );
            "incomplete"
        } else if copy.files.is_empty() {
            if !wanted {
                continue;
            }
            missing.extend(files.keys().cloned());
            "missing"
        } else {
            let mut normalized = copy.files.clone();
            if copy.disabled {
                let file = pak.unwrap().to_string_lossy();
                if let Some(hash) = normalized.remove(&format!("{file}.disabled")) {
                    duplicate |= normalized.insert(file.to_string(), hash).is_some();
                }
            }
            if !duplicate && &normalized == files {
                continue;
            }
            missing.extend(
                files
                    .keys()
                    .filter(|f| !normalized.contains_key(*f))
                    .cloned(),
            );
            // An enabled receipt alone isn't ownership. Require a complete
            // library triple and two byte-identical deployed files incl. PAK.
            if !hot
                && wanted
                && !copy.extra
                && !copy.disabled
                && files.len() == 3
                && missing.len() == 1
                && !missing[0].to_lowercase().ends_with(".pak")
                && normalized.len() == 2
                && normalized.iter().all(|(f, h)| files.get(f) == Some(h))
                && originals
                    .keys()
                    .filter(|(_, n)| n.eq_ignore_ascii_case(name))
                    .count()
                    == 1
            {
                repair = Some(Repair {
                    source: lib.join(folder).join(name),
                    target: deployed.join(folder).join(name),
                    missing: missing[0].clone(),
                    expected: files.clone(),
                });
            }
            "mismatch"
        };
        let token = modpaths::de_hash(
            &json!([
                lib,
                deployed,
                key,
                kind,
                files,
                copy.files,
                copy.extra,
                local_hash,
                wanted,
                duplicate,
                repair.is_some()
            ])
            .to_string(),
        );
        issues.push(Issue {
            row: json!({
                "token": token, "folder": folder, "name": name, "kind": kind,
                "files": files.keys().collect::<Vec<_>>(), "missing": missing,
                "canResync": repair.is_some()
            }),
            repair,
        });
    }
    for (key, copy) in live {
        let token =
            modpaths::de_hash(&json!([lib, deployed, key, "unmanaged", copy.files]).to_string());
        issues.push(Issue {
            row: json!({"token":token,"folder":key.0,"name":key.1,"kind":"unmanaged",
            "files":copy.files.keys().collect::<Vec<_>>(),"canResync":false}),
            repair: None,
        });
    }
    Ok(issues)
}

// run_tx's Move/CopyVerified replace existing targets. Use them ONLY in a
// private, freshly created backup directory. Publish one verified new file by
// hard link (atomic create-if-absent); never rename over a racing foreign file.
fn resync(env: &WriteEnv, plan: &Repair, token: &str) -> io::Result<PathBuf> {
    require(!env.game_running())?;
    let layout = env.layout().ok_or_else(|| io::Error::other("no game"))?;
    let run = env.tx_run(&layout);
    guard(&tx::journal_dir(&env.user_data))?;
    guard(&run.backup_volume_root.join(".silvernia-tx"))?;
    let backups = layout.root.join(".silver-review-backups");
    guard(&backups)?;
    fs::create_dir_all(&backups)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let dir = backups.join(format!("{now}-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let stage = dir.join("new.tmp");
    let mut ops = vec![];
    for (file, hash) in &plan.expected {
        let (from, to) = if file == &plan.missing {
            (plan.source.join(file), stage.clone())
        } else {
            (plan.target.join(file), dir.join(format!("{file}.bak")))
        };
        guard(&from)?;
        guard(&to)?;
        require(!to.try_exists()?)?;
        ops.push(tx::FsOp::CopyVerified {
            from,
            to,
            sha256: hash.clone(),
        });
    }
    tx::run_tx(
        &run,
        &ops,
        json!({"review":token}),
        json!({"kind":"review-backup"}),
    )
    .map_err(|_| io::Error::other("backup failed"))?;
    let dst = plan.target.join(&plan.missing);
    require(
        scan(env)?
            .iter()
            .any(|i| i.row["token"] == token && i.repair.is_some()),
    )?;
    require(digest(&stage)? == plan.expected[&plan.missing])?;
    guard(&dst)?;
    require(!env.game_running())?;
    fs::hard_link(&stage, dst)?;
    let _ = fs::remove_file(stage);
    Ok(dir)
}

fn handle(env: &WriteEnv, req: &Value) -> io::Result<Value> {
    let action = req["action"].as_str().unwrap_or("");
    require(matches!(
        action,
        "list" | "accept" | "ignore" | "reset" | "resync"
    ))?;
    let prefs = env.user_data.join("silver-mod-review.json");
    let mut choices = read_optional(&prefs)?.unwrap_or_else(|| json!({}));
    let map = choices
        .as_object_mut()
        .ok_or_else(|| io::Error::other("bad preferences"))?;
    require(map.iter().all(|(k, v)| {
        k.len() == 64
            && k.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(v.as_str(), Some("accept" | "ignore"))
    }))?;
    let mut issues = scan(env)?;
    let mut backup = None;
    if action != "list" {
        let token = req["token"].as_str().unwrap_or("");
        let issue = issues
            .iter()
            .find(|i| i.row["token"] == token)
            .ok_or_else(|| io::Error::other("stale token"))?;
        if action == "resync" {
            require(req["confirmed"] == true)?;
            let plan = issue
                .repair
                .as_ref()
                .ok_or_else(|| io::Error::other("unsafe repair"))?;
            backup = Some(resync(env, plan, token)?);
            issues = scan(env)?;
        } else {
            if action == "reset" {
                map.remove(token);
            } else {
                map.insert(token.to_owned(), json!(action));
            }
            require(map.len() <= 32000)?;
            engine::write_json_atomic(&prefs, &choices)
                .map_err(|_| io::Error::other("save failed"))?;
        }
    }
    let rows: Vec<_> = issues
        .into_iter()
        .map(|mut i| {
            let token = i.row["token"].as_str().unwrap();
            let choice = choices[token].clone();
            i.row["choice"] = choice;
            i.row
        })
        .collect();
    Ok(json!({"ok":true,"issues":rows,"backup":backup}))
}

pub fn review(env: &WriteEnv, req: &Value) -> Value {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let result = LOCK.lock().ok().and_then(|_lock| handle(env, req).ok());
    result.unwrap_or_else(|| {
        engine::err_envelope(
            "review",
            "检查失败，请刷新并检查文件。",
            "Review failed. Refresh and check the files.",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Running(bool);
    impl mods::GameRunning for Running {
        fn running(&self) -> bool {
            self.0
        }
    }

    fn fixture(test: impl FnOnce(&mut WriteEnv, PathBuf, PathBuf)) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        let base =
            std::env::temp_dir().join(format!("review-{}-{}", std::process::id(), now.as_nanos()));
        fs::create_dir(&base).unwrap();
        let root = base.join("game");
        let live = ti::TiGame::new(&root)
            .deployed_root(false)
            .join("group")
            .join("mod");
        let lib = base.join("game.ToolboxMods").join("group").join("mod");
        for d in [&lib, &live] {
            fs::create_dir_all(d).unwrap();
        }
        let host = crate::host::RecordingHost::new();
        let mut env = WriteEnv {
            user_data: base.join("ud"),
            game: Some(crate::game::GameLayout {
                exe: root.join("game.exe"),
                bin_dir: root.join("bin"),
                root,
                launcher: None,
            }),
            running: &Running(false),
            clock: engine::RealClock,
            host: &host,
        };
        test(&mut env, lib, live);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn decisions_are_scoped_to_exact_files() {
        fixture(|env, lib, live| {
            fs::write(lib.join("x.ucas"), b"a").unwrap();
            let list = json!({"action":"list"});
            let result = review(env, &list);
            assert_eq!(result["issues"][0]["kind"], "orphan");
            assert!(!env.user_data.exists());
            let token = &result["issues"][0]["token"];
            for action in ["ignore", "accept", "reset"] {
                assert_eq!(
                    review(env, &json!({"action":action,"token":token}))["ok"],
                    true
                );
                assert_eq!(
                    review(env, &list)["issues"][0]["choice"],
                    if action == "reset" {
                        Value::Null
                    } else {
                        json!(action)
                    }
                );
            }
            fs::write(lib.join("x.ucas"), b"b").unwrap();
            assert_eq!(
                review(env, &json!({"action":"ignore","token":token}))["ok"],
                false
            );
            fs::write(lib.join("x.pak"), b"pak").unwrap();
            assert_eq!(review(env, &list)["issues"][0]["kind"], "incomplete");
            fs::write(lib.join("x.utoc"), b"toc").unwrap();
            assert_eq!(review(env, &list)["issues"], json!([]));
            fs::write(live.join("x.pak"), b"foreign").unwrap();
            let row = review(env, &list)["issues"][0].clone();
            assert_eq!(row["kind"], "mismatch");
            assert_eq!(
                review(
                    env,
                    &json!({"action":"resync","confirmed":true,"token":row["token"]})
                )["ok"],
                false
            );
            assert_eq!(fs::read(live.join("x.pak")).unwrap(), b"foreign");
        });
    }

    #[test]
    fn pure_pak_and_unmanaged_files_are_report_only() {
        fixture(|env, lib, live| {
            let game = ti::TiGame::new(&env.game.as_ref().unwrap().root);
            let local = game.sp_local_paks();
            fs::create_dir_all(&local).unwrap();
            fs::write(lib.join("p.pak"), "pak").unwrap();
            fs::write(local.join("p.pak"), "pak").unwrap();
            let list = json!({"action":"list"});
            assert_eq!(review(env, &list)["issues"], json!([]));
            fs::write(local.join("p.pak"), "bad").unwrap();
            let row = review(env, &list)["issues"][0].clone();
            assert_eq!(row["kind"], "mismatch");
            assert_eq!(row["canResync"], false);
            fs::remove_file(lib.join("p.pak")).unwrap();
            fs::write(live.join("unmanaged.pak"), "unmanaged").unwrap();
            assert_eq!(review(env, &list)["issues"][0]["kind"], "unmanaged");
            let prefs = env.user_data.join("silver-mod-review.json");
            fs::create_dir_all(&env.user_data).unwrap();
            fs::write(&prefs, "not JSON").unwrap();
            assert_eq!(review(env, &list)["ok"], false);
            assert_eq!(fs::read(&prefs).unwrap(), b"not JSON");
        });
    }

    #[test]
    fn resync_requires_receipt_confirmation_idle_and_identity() {
        fixture(|env, lib, live| {
            for file in ["x.pak", "x.ucas", "x.utoc"] {
                fs::write(lib.join(file), file).unwrap();
                if file != "x.ucas" {
                    fs::write(live.join(file), file).unwrap();
                }
            }
            let list = json!({"action":"list"});
            assert_eq!(review(env, &list)["issues"][0]["canResync"], false);
            let root = &env.game.as_ref().unwrap().root;
            let receipt = modpaths::game_file(&env.user_data, root).with_extension("json.enabled");
            let key = modpaths::de_hash(
                &modpaths::resolve_str(lib.parent().unwrap().parent().unwrap()).to_lowercase(),
            );
            engine::write_json_atomic(
                &receipt,
                &json!({"library":key,"items":[modpaths::item_key("mod","x")]}),
            )
            .unwrap();
            let mut req =
                json!({"action":"resync","token":review(env,&list)["issues"][0]["token"]});
            assert_eq!(review(env, &req)["ok"], false);
            req["confirmed"] = json!(true);
            env.running = &Running(true);
            assert_eq!(review(env, &req)["ok"], false);
            env.running = &Running(false);
            fs::write(live.join("x.ucas"), "foreign").unwrap();
            assert_eq!(review(env, &req)["ok"], false);
            assert_eq!(fs::read(live.join("x.ucas")).unwrap(), b"foreign");
            fs::remove_file(live.join("x.ucas")).unwrap();
            let result = review(env, &req);
            assert_eq!(result["issues"], json!([]), "{result}");
            assert_eq!(fs::read(live.join("x.ucas")).unwrap(), b"x.ucas");
            let dir = Path::new(result["backup"].as_str().unwrap());
            assert_eq!(fs::read(dir.join("x.pak.bak")).unwrap(), b"x.pak");
        });
    }
}
