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

#[derive(Default, PartialEq)]
struct Scan {
    root: PathBuf,
    profile: PathBuf,
    mode: &'static str,
    issues: Vec<Value>,
    files: Vec<(PathBuf, Option<String>)>,
    copies: Vec<(PathBuf, PathBuf, String)>,
    blocked: bool,
}

impl Scan {
    fn issue(&mut self, cause: &str, path: &Path) {
        self.blocked |= !matches!(cause, "missing" | "old");
        self.issues.push(json!({"cause":cause,"path":path}));
    }
    fn repairable(&self) -> bool {
        !self.blocked && !self.copies.is_empty()
    }
    fn report(&self) -> Value {
        json!({"ok":true,"root":self.root,"mode":self.mode,"issues":self.issues,
            "healthy":self.issues.is_empty(),"repairable":self.repairable()})
    }
}

fn failure(cause: &str, path: &Path) -> Value {
    json!({"ok":false,"repairable":false,"issues":[{"cause":cause,"path":path}]})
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
            Ok(m) if m.file_type().is_symlink() => return Err(failure("unsafe", p)),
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
) -> Result<Scan, Value> {
    let root = &layout.root;
    let bin = &layout.bin_dir;
    guard(bin)?;
    if *bin != ev::bin_dir(root) || !bin.is_dir() {
        return Err(failure("game", root));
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
        for name in ["embedded/AutoReload.dll", "embedded/main.lua"] {
            let src = res.root.join(name);
            if fingerprint(&src)?.as_deref() != Some(pin(name)) {
                s.issue("payload", &src);
            }
        }
        if !auto || !hot || ev::autoreload_state(bin, res) != "enabled" {
            s.issue("auto", &ar);
        }
    }
    if hot {
        for (_, target, _) in ev::RN {
            fingerprint(&bin.join(if auto { ev::zt(target) } else { target.into() }))?;
        }
        for rel in ev::hot_damaged_files(bin, auto) {
            s.issue("hot", &bin.join(rel));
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
        let state = if before.is_none() {
            "missing"
        } else {
            ev::classify(&rel, &target, res, auto).map_err(|_| failure("io", &target))?
        };
        s.files.push((target.clone(), before));
        if state != "current" {
            s.issue(state, &target);
            s.copies.push((src, target, hash));
        }
    }
    // Never migrate modes, touch UE4SS, remove files or swap Paks directories.
    if !s.copies.is_empty() && (auto || hot) {
        s.issue("hot", &dir);
    }
    Ok(s)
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
    let scan = || inspect(layout, run, res, pin);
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
        "{}-{}",
        run.clock.now_ms(),
        std::process::id()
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
    let ops: Vec<_> = s
        .copies
        .iter()
        .map(|(src, target, hash)| tx::FsOp::CopyVerified {
            from: src.clone(),
            to: target.clone(),
            sha256: hash.clone(),
        })
        .collect();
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
