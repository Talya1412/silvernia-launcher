//! Manual loader maintenance. Unlike ts_scan (launch), inspect never writes.
use crate::mods::{apply::sha256_file, everlight as ev, plan::GameLayout2, tx};
use crate::writes::{engine::WriteEnv, evwire};
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Instant,
};

// The IPC has no path or plan arguments. Require a recent, matching preview
// and consume it once, including when a repair fails.
static PREVIEW: Mutex<Option<(Instant, Scan)>> = Mutex::new(None);
static BACKUP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[derive(Default, PartialEq)]
struct Scan {
    root: PathBuf,
    profile: PathBuf,
    mode: &'static str,
    issues: Vec<Value>,
    files: Vec<(PathBuf, Option<String>)>,
    copies: Vec<(PathBuf, PathBuf, String)>,
    writes: Vec<(PathBuf, Vec<u8>)>,
    blocked: bool,
}

impl Scan {
    fn issue(&mut self, cause: &str, path: &Path) {
        self.blocked |= !matches!(
            cause,
            "missing" | "old" | "damaged" | "wrong-folder" | "starting" | "missing-engine" | "stale-log"
        );
        self.issues.push(json!({"cause":cause,"path":path}));
    }
    fn repairable(&self) -> bool {
        !self.blocked && (!self.copies.is_empty() || !self.writes.is_empty())
    }
    fn report(&self) -> Value {
        json!({"ok":true,"root":self.root,"mode":self.mode,"issues":self.issues,
            "healthy":self.issues.is_empty(),"repairable":self.repairable()})
    }
}

fn failure(cause: &str, path: &Path) -> Value {
    json!({"ok":false,"repairable":false,"issues":[{"cause":cause,"path":path}]})
}

fn normalized_hash(path: &Path) -> Result<Option<String>, Value> {
    ev::hash_possibly_normalized(path).map_err(|_| failure("io", path))
}

fn valid_autoreload_record(dir: &Path) -> Option<Vec<String>> {
    let text = fs::read_to_string(dir.join(ev::AUTORELOAD_RECORD)).ok()?;
    if text.len() > 2048 {
        return None;
    }
    let v: Value = serde_json::from_str(&text).ok()?;
    if v.get("name").and_then(|x| x.as_str()) != Some(ev::AUTORELOAD_RECORD_NAME) {
        return None;
    }
    let added: Vec<String> = v
        .get("added")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    added.iter().all(|x| ev::UE4SS_FILES.contains(&x.as_str())).then_some(added)
}

fn log_diagnostic(bin: &Path, auto: bool, hot: bool) -> Option<(&'static str, PathBuf)> {
    let log = bin.join(if auto { "ModLoader.log" } else { "Everlight.log" });
    let Ok(meta) = fs::symlink_metadata(&log) else {
        return Some(("starting", log));
    };
    if !meta.is_file()
        || meta.file_type().is_symlink()
        || crate::mods::is_reparse_point(&log)
        || meta.len() > 32 * 1024 * 1024
    {
        return Some(("stale-log", log));
    }
    let Ok(text) = fs::read_to_string(&log) else {
        return Some(("stale-log", log));
    };
    let lines: Vec<&str> = text.split('\n').collect();
    let is_marker = |line: &str| {
        let low = line.to_lowercase();
        (low.contains("<proxy:") || low.contains("<everlight:"))
            && low.contains("loaded. host=\"silverpalaceclient-win64-shipping.exe\"")
    };
    let Some(start) = lines.iter().rposition(|line| is_marker(line)) else {
        return Some(("stale-log", log));
    };
    let session = &lines[start..];
    let low_first = session[0].to_lowercase();
    let pid = low_first.find("pid=").and_then(|pos| {
        low_first[pos + 4..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .ok()
    });
    let pid_current = if cfg!(windows) {
        pid.is_some_and(crate::process::pid_alive)
    } else {
        pid.is_some()
    };
    if !pid_current {
        return Some(("stale-log", log));
    }
    if !session.iter().any(|line| line.contains("<Everlight:") && line.contains("Everlight finished.")) {
        return Some(("starting", log));
    }
    let joined = session.join(" ").to_lowercase();
    let mut folder = None;
    let mut search = 0usize;
    while let Some(pos) = joined[search..].find("config loaded.") {
        let at = search + pos;
        if let Some(fp) = joined[at..].find("folder=\"") {
            let rest = &joined[at + fp + 8..];
            folder = Some(rest.chars().take_while(|c| !matches!(c, '"' | '\\' | '/' | '\r' | '\n')).collect::<String>());
            break;
        }
        search = at + 1;
    }
    if hot && folder.as_deref() != Some("auroramods") {
        return Some(("wrong-folder", log));
    }
    let mut engine: Option<bool> = None;
    for line in session {
        let low = line.to_lowercase();
        if low.contains("everlightenginelib-x64.asi") || low.contains("hotreloadenginelib-x64.asi") {
            engine = Some(
                !low.contains("not present")
                    && !low.contains("skipping")
                    && !low.contains("fail")
                    && !low.contains("error")
                    && low.split(|c: char| !c.is_alphanumeric()).any(|word| word == "loaded"),
            );
        }
    }
    if hot && engine != Some(true) {
        return Some(("missing-engine", log));
    }
    None
}

// Check even the launcher-owned ancestors (including redirected profiles).
fn guard(path: &Path) -> Result<(), Value> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err(failure("unsafe", path));
    }
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        match fs::symlink_metadata(p) {
            Ok(m) if m.file_type().is_symlink() || crate::mods::is_reparse_point(p) => {
                return Err(failure("unsafe", p))
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(_) => return Err(failure("io", p)),
        }
    }
    Ok(())
}

fn fingerprint(path: &Path) -> Result<Option<String>, Value> {
    guard(path)?;
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && m.len() <= 32 * 1024 * 1024 => {
            sha256_file(path).map(Some).map_err(|_| failure("io", path))
        }
        _ => Err(failure("unsafe", path)),
    }
}

// Use the same trusted pins as the asset pipeline, not the installed payload.
fn pinned(rel: &str) -> &'static str {
    include_str!("../../../../tools/silver-manifest.sha256")
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(hash, name)| (name == rel).then_some(hash))
        .unwrap_or("")
}

fn inspect(
    layout: &GameLayout2,
    run: &tx::TxRun,
    res: &ev::Resources,
    pin: fn(&str) -> &'static str,
    running: bool,
) -> Result<Scan, Value> {
    let root = &layout.root;
    let bin = &layout.bin_dir;
    guard(bin)?;
    if *bin != ev::bin_dir(root) || !bin.is_dir() {
        return Err(failure("wrong-folder", root));
    }
    let mut s = Scan {
        root: root.clone(),
        profile: run.user_data.to_owned(),
        ..Scan::default()
    };
    let ar = bin.join(ev::AUTORELOAD_DIR);
    guard(&ar.join(ev::AUTORELOAD_RECORD))?;
    let auto = ev::autoreload_present(bin);
    let record = root.join(ev::HOT_RECORD);
    fingerprint(&record)?;
    let hot = ev::hot_enabled(root).map_err(|_| failure("marker", &record))?;
    s.mode = if auto {
        "AutoReload"
    } else if hot {
        "HotReload"
    } else {
        "Everlight"
    };
    let dir = bin.join(ev::loader_folder(auto));
    let other = bin.join(ev::loader_folder(!auto));
    guard(&other)?;
    if other.exists() {
        s.issue("foreign", &other);
    }
    let marker = dir.join(ev::MANIFEST_CURRENT);
    let legacy = dir.join(ev::MANIFEST_LEGACY);
    let mark = fingerprint(&marker)?;
    let old = fingerprint(&legacy)?;
    if mark.is_none() && old.is_none() && !dir.exists() && !hot && !auto {
        let wrapper = root.join("dbghelp.dll");
        let local = bin.join("dbghelp.dll");
        if fingerprint(&wrapper)?.is_none() && fingerprint(&local)?.is_none() {
            s.issue("absent", &dir);
            return Ok(s);
        }
    }
    if mark.is_some() == old.is_some() || ev::manifest_state(&dir).is_none() {
        s.issue("marker", &dir);
    }
    s.files.extend([(marker, mark), (legacy, old)]);
    if ar.exists() || auto {
        for name in ev::UE4SS_FILES {
            guard(&bin.join(name))?;
        }
        for name in [
            "Scripts/main.lua",
            "AutoReload.dll",
            "enabled.txt",
            ev::KEYS_FILE,
        ] {
            guard(&ar.join(name))?;
        }
        let mut embedded_ok = true;
        for name in ["embedded/AutoReload.dll", "embedded/main.lua"] {
            let src = res.root.join(name);
            if fingerprint(&src)?.as_deref() != Some(pin(name)) {
                embedded_ok = false;
                s.issue("payload", &src);
            }
        }
        if !auto || !hot {
            s.issue("auto", &ar);
        } else if let Some(added) = valid_autoreload_record(&ar) {
            for (target_name, source, key) in [
                ("AutoReload.dll", res.embedded_autoreload_dll(), "embedded/AutoReload.dll"),
                ("Scripts/main.lua", res.embedded_autoreload_lua(), "embedded/main.lua"),
            ] {
                let target = ar.join(target_name);
                let before = fingerprint(&target)?;
                let source_hash = fingerprint(&source)?;
                s.files.push((target.clone(), before.clone()));
                if !embedded_ok || source_hash.as_deref() != Some(pin(key)) {
                    continue;
                }
                if before.is_none() {
                    s.issue("missing", &target);
                    s.copies.push((source, target, source_hash.unwrap()));
                } else if before != source_hash {
                    s.issue("damaged", &target);
                    s.copies.push((source, target, source_hash.unwrap()));
                }
            }
            let enabled = ar.join("enabled.txt");
            match fs::metadata(&enabled) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    s.issue("missing", &enabled);
                    s.files.push((enabled.clone(), None));
                    s.writes.push((enabled, Vec::new()));
                }
                Ok(m) if m.is_file() && m.len() == 0 => {
                    let hash = fingerprint(&enabled)?;
                    s.files.push((enabled, hash));
                }
                Ok(_) => s.issue("foreign", &enabled),
                Err(_) => return Err(failure("io", &enabled)),
            }
            let keys = ar.join(ev::KEYS_FILE);
            if !keys.exists() {
                s.issue("missing", &keys);
                s.files.push((keys.clone(), None));
                s.writes.push((
                    keys,
                    ev::format_keys(ev::DEFAULT_TOGGLE, ev::DEFAULT_RELOAD, None).into_bytes(),
                ));
            } else if ev::live_keys_read(bin).is_err() {
                s.issue("foreign", &keys);
            } else {
                let hash = fingerprint(&keys)?;
                s.files.push((keys, hash));
            }
            for name in ev::UE4SS_FILES {
                let target = bin.join(name);
                let source = res.freecam_res(name);
                let key = format!("freecam-dither/{name}");
                let source_hash = fingerprint(&source)?;
                let before = fingerprint(&target)?;
                s.files.push((target.clone(), before.clone()));
                if source_hash.as_deref() != Some(pin(&key)) {
                    s.issue("payload", &source);
                    continue;
                }
                if before.is_none() {
                    s.issue("missing-engine", &target);
                    if added.iter().any(|x| x.as_str() == name) {
                        s.copies.push((source, target, source_hash.unwrap()));
                    } else {
                        s.issue("auto", &ar);
                    }
                } else if before != source_hash {
                    if added.iter().any(|x| x.as_str() == name) {
                        s.issue("damaged", &target);
                        s.copies.push((source, target, source_hash.unwrap()));
                    } else {
                        s.issue("foreign", &target);
                    }
                }
            }
        } else {
            s.issue("auto", &ar);
        }
    }
    if hot {
        for (source_name, target_name, sha) in ev::RN {
            let rel = if auto { ev::zt(target_name) } else { target_name.to_string() };
            let deployed = bin.join(rel);
            let before = fingerprint(&deployed)?;
            let Some(payload_dir) = res.hot_payload_dir() else {
                s.issue("payload", &res.root);
                continue;
            };
            let source = source_name
                .split('/')
                .fold(payload_dir, |path, part| path.join(part));
            let key = format!("HotReload/{source_name}");
            let source_raw = fingerprint(&source)?;
            let pinned_hash = pin(&key);
            let expected = if pinned_hash.is_empty() { sha } else { pinned_hash };
            if normalized_hash(&source)?.as_deref() != Some(expected) {
                s.issue("payload", &source);
                continue;
            }
            let actual = normalized_hash(&deployed)?;
            let copy_hash = source_raw.unwrap();
            s.files.push((deployed.clone(), before.clone()));
            if before.is_none() {
                s.issue("missing", &deployed);
                s.copies.push((source, deployed, copy_hash));
            } else if actual.as_deref() != Some(expected) {
                s.issue("damaged", &deployed);
                s.copies.push((source, deployed, copy_hash));
            }
        }
    } else {
        for (_, target, _) in ev::RN {
            if target != ev::SIG_TARGET && fingerprint(&bin.join(target))?.is_some() {
                s.issue("foreign", &bin.join(target));
            }
        }
    }
    for (rel, target) in ev::file_table(root, bin, auto).into_iter().rev() {
        if hot && rel == ev::SIG_TARGET {
            continue;
        }
        let before = fingerprint(&target)?;
        let (src, key) = match (auto, rel.as_str()) {
            (true, "dbghelp.dll") => (
                res.embedded_wrapper(),
                "embedded/dbghelp-wrapper.dll".to_owned(),
            ),
            (true, "Everlight/Everlight.asi") => (
                res.embedded_loader(),
                "embedded/everlight-hot.asi".to_owned(),
            ),
            _ => (res.loader_res(&rel), format!("mod-loader/{rel}")),
        };
        let Some(hash) = fingerprint(&src)? else {
            s.issue("payload", &src);
            continue;
        };
        if hash != pin(&key) {
            s.issue("payload", &src);
            continue;
        }
        let separated_root = rel == ev::SIG_TARGET && crate::writes::separation::separated(root);
        let separated_sig = separated_root && ev::separated_verified(root, bin);
        let state = if before.is_none() {
            "missing"
        } else if separated_sig {
            separated_sig_state(&src, &target)?
        } else {
            ev::classify(&rel, &target, res, auto).map_err(|_| failure("io", &target))?
        };
        s.files.push((target.clone(), before));
        if state != "current" {
            s.issue(state, &target);
            if !separated_root {
                s.copies.push((src, target, hash));
            }
        }
    }
    if running {
        if let Some((cause, path)) = log_diagnostic(bin, auto, hot) {
            s.issue(cause, &path);
        }
    }
    Ok(s)
}

fn separated_sig_state(src: &Path, target: &Path) -> Result<&'static str, Value> {
    let classic = fs::read(src).map_err(|_| failure("io", src))?;
    let candidate = fs::read(target).map_err(|_| failure("io", target))?;
    Ok(if ev::silvernia_sig_matches(&classic, &candidate) {
        "current"
    } else {
        "foreign"
    })
}

#[cfg(test)]
mod separated_sig_regression {
    use super::*;

    #[test]
    fn transformed_sig_is_current_and_foreign_sig_is_preserved() {
        let tmp = crate::testutil::unique_dir("loader-health-sig");
        let classic = tmp.join("classic.sig");
        let candidate = tmp.join("candidate.sig");
        fs::write(&classic, b"Before\r\nFolder = SilverPalaceMods\r\nAfter\r\n").unwrap();
        fs::write(&candidate, b"Before\nFolder = SilverniaMods\nAfter\n").unwrap();
        assert_eq!(separated_sig_state(&classic, &candidate).unwrap(), "current");
        fs::write(&candidate, b"Before\nFolder = SilverniaMods\nAfter changed\n").unwrap();
        assert_eq!(separated_sig_state(&classic, &candidate).unwrap(), "foreign");
        assert_eq!(
            fs::read(&candidate).unwrap(),
            b"Before\nFolder = SilverniaMods\nAfter changed\n"
        );
        fs::remove_dir_all(tmp).unwrap();
    }
}

fn backup(s: &Scan, dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir(dir)?;
    for (path, hash) in &s.files {
        let Some(hash) = hash else { continue };
        let dst = dir.join(path.strip_prefix(&s.root).unwrap());
        fs::create_dir_all(dst.parent().unwrap())?;
        let mut f = fs::File::create_new(&dst)?;
        std::io::copy(&mut fs::File::open(path)?, &mut f)?;
        f.sync_all()?;
        if sha256_file(&dst).ok().as_ref() != Some(hash) {
            return Err(std::io::Error::other("backup mismatch"));
        }
    }
    let mut index = fs::File::create_new(dir.join("snapshot.json"))?;
    index.write_all(&serde_json::to_vec(
        &json!({"root":s.root,"files":s.files}),
    )?)?;
    index.sync_all()
}

fn maintain(
    layout: &GameLayout2,
    run: &tx::TxRun,
    res: &ev::Resources,
    pin: fn(&str) -> &'static str,
    repair: bool,
    preview: &mut Option<(Instant, Scan)>,
) -> Result<Value, Value> {
    let previous = preview.take();
    let scan = || inspect(layout, run, res, pin, run.game_running.running());
    let s = scan()?;
    if !repair {
        let mut report = s.report();
        if run.game_running.running() {
            report["running"] = json!(true);
            report["repairable"] = json!(false);
        } else if s.repairable() {
            *preview = Some((Instant::now(), s));
        }
        return Ok(report);
    }
    if run.game_running.running() {
        return Err(failure("running", &s.root));
    }
    if !s.repairable()
        || !previous.is_some_and(|(time, prior)| time.elapsed().as_secs() < 300 && prior == s)
    {
        return Err(failure("stale", &s.root));
    }
    let dir = run.user_data.join("loader-backups").join(format!(
        "{}-{}-{}",
        run.clock.now_ms(),
        std::process::id(),
        BACKUP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    guard(&dir)?;
    let journal = tx::journal_dir(run.user_data);
    guard(&journal)?;
    if journal.exists()
        && fs::read_dir(&journal)
            .map_err(|_| failure("io", &journal))?
            .next()
            .is_some()
    {
        return Err(failure("pending", &journal));
    }
    let scratch = run.backup_volume_root.join(".silvernia-tx");
    guard(&scratch)?;
    if scratch.exists() {
        return Err(failure("pending", &scratch));
    }
    backup(&s, &dir).map_err(|_| failure("backup", &dir))?;
    let mut ops: Vec<_> = s
        .copies
        .iter()
        .map(|(src, target, hash)| tx::FsOp::CopyVerified {
            from: src.clone(),
            to: target.clone(),
            sha256: hash.clone(),
        })
        .collect();
    ops.extend(s.writes.iter().map(|(path, data)| tx::FsOp::WriteFile {
        path: path.clone(),
        data: data.clone(),
    }));
    if scan()? != s {
        return Err(failure("stale", &s.root));
    }
    if run.game_running.running() {
        return Err(failure("running", &s.root));
    }
    let result = tx::run_tx(
        run,
        &ops,
        json!({}),
        json!({"action":"loader-repair","backup":dir}),
    );
    let mut report = match result {
        Ok(_) => scan().map(|x| x.report()).unwrap_or_else(|e| e),
        Err(_) => failure("io", &s.root),
    };
    report["backup"] = json!(dir);
    report["repaired"] = json!(report["healthy"] == true);
    report["repairable"] = json!(false);
    Ok(report)
}

pub fn loader_health(env: &WriteEnv, repair: bool) -> Value {
    let Ok(mut preview) = PREVIEW.lock() else {
        return failure("io", &env.user_data);
    };
    let Some(layout) = env.layout() else {
        *preview = None;
        return failure("game", Path::new(""));
    };
    let Ok(res) = evwire::resources() else {
        *preview = None;
        return failure("payload", Path::new(""));
    };
    maintain(
        &layout,
        &env.tx_run(&layout),
        &res,
        pinned,
        repair,
        &mut preview,
    )
    .unwrap_or_else(|e| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Game(AtomicBool);
    impl crate::mods::GameRunning for Game {
        fn running(&self) -> bool {
            self.0.load(Ordering::Relaxed)
        }
    }
    fn sample(_: &str) -> &'static str {
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    }
    fn put(p: &Path, data: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }
    #[test]
    fn synthetic_preview_repair_and_guards() {
        assert_eq!(pinned("mod-loader/dbghelp.dll"), ev::DBGHELP_SHA256);
        let tmp = crate::testutil::unique_dir("loader-health");
        let root = tmp.join("Thành phố 白银");
        let bin = ev::bin_dir(&root);
        let layout = GameLayout2 {
            root,
            bin_dir: bin.clone(),
        };
        let game = Game(AtomicBool::new(false));
        let profile = tmp.join("profile");
        let run = crate::mods::library::tx_run_for(
            &profile,
            &layout,
            &game,
            &crate::writes::engine::RealClock,
        );
        let res = ev::Resources {
            root: tmp.join("resources"),
        };
        let mut preview = None;
        let mut request = |repair| {
            maintain(&layout, &run, &res, sample, repair, &mut preview).unwrap_or_else(|e| e)
        };
        fs::create_dir_all(&bin).unwrap();
        assert_eq!(request(false)["issues"][0]["cause"], "absent");
        let marker = bin.join("Everlight").join(ev::MANIFEST_CURRENT);
        put(&marker, ev::manifest_text().as_bytes());
        let target = layout.root.join("dbghelp.dll");
        for (rel, path) in ev::file_table(&layout.root, &bin, false) {
            put(&res.loader_res(&rel), b"abc");
            if path != target {
                put(&path, b"abc");
            }
        }
        assert_eq!(request(false)["repairable"], true);
        assert!(!target.exists() && !profile.exists());
        put(&target, b"external");
        assert_eq!(request(true)["issues"][0]["cause"], "stale");
        assert_eq!(request(false)["issues"][0]["cause"], "foreign");
        assert_eq!(fs::read(&target).unwrap(), b"external");
        fs::remove_file(&target).unwrap();
        request(false);
        game.0.store(true, Ordering::Relaxed);
        assert_eq!(request(true)["issues"][0]["cause"], "running");
        game.0.store(false, Ordering::Relaxed);
        assert_eq!(request(true)["issues"][0]["cause"], "stale");
        put(&res.loader_res("dbghelp.dll"), b"wrong");
        assert_eq!(request(false)["repairable"], false);
        put(&res.loader_res("dbghelp.dll"), b"abc");
        assert_eq!(request(false)["repairable"], true);
        let report = request(true);
        assert_eq!(report["repaired"], true, "{report}");
        let backup = Path::new(report["backup"].as_str().unwrap());
        assert!(backup.join("snapshot.json").is_file());
        assert_eq!(
            fs::read(backup.join(marker.strip_prefix(&layout.root).unwrap())).unwrap(),
            ev::manifest_text().as_bytes()
        );
        assert_eq!(fs::read(&target).unwrap(), b"abc");
        assert_eq!(request(false)["healthy"], true);
        fs::remove_dir_all(tmp).unwrap();
    }
    #[test]
    fn synthetic_autoreload_hot_repair_preserves_preferences() {
        let tmp = crate::testutil::unique_dir("loader-auto-repair");
        let root = tmp.join("game");
        let bin = ev::bin_dir(&root);
        let layout = GameLayout2 {
            root,
            bin_dir: bin.clone(),
        };
        let game = Game(AtomicBool::new(false));
        let profile = tmp.join("profile");
        let run = crate::mods::library::tx_run_for(
            &profile,
            &layout,
            &game,
            &crate::writes::engine::RealClock,
        );
        let res = ev::Resources {
            root: tmp.join("resources"),
        };
        fs::create_dir_all(&bin).unwrap();
        put(&layout.root.join(ev::HOT_RECORD), ev::HOT_RECORD_TEXT.as_bytes());
        let ar = bin.join(ev::AUTORELOAD_DIR);
        let record_text = serde_json::to_string(&serde_json::json!({
            "name": ev::AUTORELOAD_RECORD_NAME,
            "added": ev::UE4SS_FILES,
            "guide": null,
        }))
        .unwrap();
        put(&ar.join(ev::AUTORELOAD_RECORD), record_text.as_bytes());
        put(&bin.join("ModLoader").join(ev::MANIFEST_CURRENT), ev::manifest_text().as_bytes());
        for name in ["embedded/AutoReload.dll", "embedded/main.lua", "embedded/dbghelp-wrapper.dll", "embedded/everlight-hot.asi"] {
            put(&res.root.join(name), b"abc");
        }
        for name in ev::UE4SS_FILES {
            put(&res.freecam_res(name), b"abc");
            put(&bin.join(name), b"abc");
        }
        for (source, target, _) in ev::RN {
            let path = source.split('/').fold(res.root.join("HotReload"), |p, part| p.join(part));
            put(&path, b"abc");
            put(&bin.join(ev::zt(target)), b"abc");
        }
        for (rel, target) in ev::file_table(&layout.root, &bin, true) {
            put(&res.loader_res(&rel), b"abc");
            put(&target, b"abc");
        }
        put(&ar.join("Scripts/main.lua"), b"abc");
        put(&ar.join("enabled.txt"), b"");
        put(&ar.join(ev::KEYS_FILE), b"F11 F9");
        let engine = bin.join(ev::zt(ev::RN[0].1));
        put(&engine, b"bad");
        let mut preview = None;
        let mut request = |repair| {
            maintain(&layout, &run, &res, sample, repair, &mut preview).unwrap_or_else(|e| e)
        };
        let first = request(false);
        assert_eq!(first["repairable"], true, "{first}");
        assert!(first["issues"].as_array().unwrap().iter().any(|x| x["cause"].as_str() == Some("damaged")), "{first}");
        let report = request(true);
        assert_eq!(report["healthy"], true, "{report}");
        assert_eq!(fs::read(ar.join("AutoReload.dll")).unwrap(), b"abc");
        assert_eq!(fs::read(&engine).unwrap(), b"abc");
        assert_eq!(fs::read(ar.join(ev::KEYS_FILE)).unwrap(), b"F11 F9");
        let backup = Path::new(report["backup"].as_str().unwrap());
        assert_eq!(
            fs::read(backup.join(engine.strip_prefix(&layout.root).unwrap())).unwrap(),
            b"bad"
        );
        fs::remove_dir_all(tmp).unwrap();
    }
    #[test]
    fn synthetic_log_diagnostics() {
        let tmp = crate::testutil::unique_dir("loader-log");
        let bin = tmp.join("bin");
        fs::create_dir_all(&bin).unwrap();
        assert_eq!(log_diagnostic(&bin, false, true).unwrap().0, "starting");
        let log = bin.join("Everlight.log");
        let pid = std::process::id();
        put(&log, b"old boot without a proxy session\n");
        assert_eq!(log_diagnostic(&bin, false, true).unwrap().0, "stale-log");
        put(
            &log,
            format!("<Proxy: loaded. host=\"SilverPalaceClient-Win64-Shipping.exe\" pid={pid}\n").as_bytes(),
        );
        assert_eq!(log_diagnostic(&bin, false, true).unwrap().0, "starting");
        put(
            &log,
            format!("<Proxy: loaded. host=\"SilverPalaceClient-Win64-Shipping.exe\" pid={pid}\n<Everlight: Everlight finished.\nConfig loaded. folder=\"SilverPalaceMods\"\nHotReloadEngineLib-x64.asi loaded\n").as_bytes(),
        );
        assert_eq!(log_diagnostic(&bin, false, true).unwrap().0, "wrong-folder");
        put(
            &log,
            format!("<Proxy: loaded. host=\"SilverPalaceClient-Win64-Shipping.exe\" pid={pid}\n<Everlight: Everlight finished.\nConfig loaded. folder=\"AuroraMods\"\n").as_bytes(),
        );
        assert_eq!(log_diagnostic(&bin, false, true).unwrap().0, "missing-engine");
        put(
            &log,
            format!("<Proxy: loaded. host=\"SilverPalaceClient-Win64-Shipping.exe\" pid={pid}\n<Everlight: Everlight finished.\nConfig loaded. folder=\"AuroraMods\"\nHotReloadEngineLib-x64.asi loaded\n").as_bytes(),
        );
        assert!(log_diagnostic(&bin, false, true).is_none());
        fs::remove_dir_all(tmp).unwrap();
    }
    #[test]
    fn synthetic_link_guard() {
        let tmp = crate::testutil::unique_dir("loader-link");
        let link = tmp.join("link");
        let real = tmp.join("real");
        fs::create_dir(&real).unwrap();
        #[cfg(windows)]
        assert!(std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(&real)
            .output()
            .unwrap()
            .status
            .success());
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(
            guard(&link.join("missing")).unwrap_err()["issues"][0]["cause"],
            "unsafe"
        );
        fs::remove_dir_all(tmp).unwrap();
    }
}
