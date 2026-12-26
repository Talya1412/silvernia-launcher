use serde_json::{json, Value};
use silvernia_core::mods::apply::{apply, default_clock, recover_pending, ApplyOutcome, Receipt, TxCtx};
use silvernia_core::mods::inspect::inspect_path;
use silvernia_core::mods::library::{adopt, compare_deployed, disable_tx, enable_tx, library_scan, refresh_receipts_enabled, remove_mod_tx, rename_mod_tx, set_priority_tx};
use silvernia_core::mods::plan::PlanCtx;
use silvernia_core::mods::tx::{NoTxFault, RealTrashBin, TxRun};
use silvernia_core::mods::plan::{plan, GameLayout2};
use silvernia_core::mods::updates::check_updates;
use silvernia_core::mods::{bisect, conflicts, loadouts, queue, FreeSpace, GameRunning, ModsError, ModsResult};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct RealGameRunning;

impl GameRunning for RealGameRunning {
    fn running(&self) -> bool {
        silvernia_core::process::find_process("SilverPalaceClient-Win64-Shipping.exe")
    }
}

struct RealFreeSpace;

impl FreeSpace for RealFreeSpace {
    fn free_bytes(&self, path: &Path) -> Option<u64> {
        free_space_impl(path)
    }
}

#[cfg(windows)]
fn free_space_impl(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut total_free: u64 = 0;
    unsafe {
        let ok = windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            windows::core::PCWSTR(wide.as_ptr()),
            Some(&mut free_avail),
            Some(&mut total),
            Some(&mut total_free),
        );
        if ok.is_ok() { Some(free_avail) } else { None }
    }
}

#[cfg(not(windows))]
fn free_space_impl(_path: &Path) -> Option<u64> {
    None
}

fn make_tx_run<'a>(ud: &'a Path, root: &'a Path, gr: &'a dyn GameRunning, clock: &'a dyn silvernia_core::mods::Clock) -> TxRun<'a> {
    TxRun {
        user_data: ud,
        backup_volume_root: root,
        game_running: gr,
        clock,
        trash: &RealTrashBin,
        fault: &NoTxFault,
    }
}

fn emit(v: Value) {
    println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
}

fn err_out(e: &ModsError) -> ! {
    emit(json!({"error": e.to_json()}));
    std::process::exit(2)
}

struct Args {
    cmd: String,
    sub: Vec<String>,
    game_dir: Option<PathBuf>,
    allow_write: bool,
    flags: BTreeMap<String, String>,
}

fn parse_args() -> Result<Args, String> {
    let mut cmd = String::new();
    let mut sub = vec![];
    let mut game_dir = None;
    let mut allow_write = false;
    let mut flags = BTreeMap::new();
    let mut it = std::env::args().skip(1).peekable();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--game-dir" => {
                game_dir = it.next().map(PathBuf::from);
            }
            "--allow-write" => allow_write = true,
            _ if a.starts_with("--") => {
                let key = a.trim_start_matches("--").to_string();
                if let Some(next) = it.peek() {
                    if !next.starts_with("--") {
                        flags.insert(key, it.next().unwrap());
                    } else {
                        flags.insert(key, "true".into());
                    }
                } else {
                    flags.insert(key, "true".into());
                }
            }
            _ => {
                if cmd.is_empty() {
                    cmd = a;
                } else {
                    sub.push(a);
                }
            }
        }
    }
    if cmd.is_empty() {
        return Err("usage: silvernia-mods <command> [args] --game-dir <path> [--allow-write]".into());
    }
    Ok(Args { cmd, sub, game_dir, allow_write, flags })
}

fn game_layout(args: &Args) -> Result<GameLayout2, String> {
    let gd = args.game_dir.clone().ok_or("missing --game-dir")?;
    Ok(GameLayout2 {
        bin_dir: gd.join("SilverPalace").join("Binaries").join("Win64"),
        root: gd,
    })
}

fn user_data() -> PathBuf {
    silvernia_core::misc::user_data_dir()
}

fn make_extractor(source: &Path) -> impl Fn(&str, &Path) -> ModsResult<()> + '_ {
    move |rel: &str, dest: &Path| silvernia_core::mods::archive::extract_one(source, rel, dest)
}

pub fn extract_one(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if source.is_dir() {
        let src = source.join(rel.replace('/', "\\"));
        std::fs::copy(&src, dest)?;
        return Ok(());
    }
    let ext = source.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "7z" | "rar" => extract_with_7z(source, rel, dest),
        _ => {
            let f = std::fs::File::open(source)?;
            let mut zip = zip::ZipArchive::new(f).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
            let mut found = false;
            for i in 0..zip.len() {
                let mut zf = zip.by_index(i).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
                let name = zf.name().replace('/', "\\");
                if name.eq_ignore_ascii_case(&rel.replace('/', "\\")) {
                    use std::io::Read;
                    let mut buf = Vec::with_capacity(zf.size() as usize);
                    zf.read_to_end(&mut buf).map_err(|e| ModsError::Io(e.to_string()))?;
                    std::fs::write(dest, &buf)?;
                    found = true;
                    break;
                }
            }
            if !found {
                return Err(ModsError::Invalid(format!("entry not in archive: {}", rel)));
            }
            Ok(())
        }
    }
}

fn extract_with_7z(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    let tmp = std::env::temp_dir().join(format!("sln-7zext-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let res = silvernia_core::status::resources_dir().ok_or_else(|| ModsError::Unsupported("no resources dir".into()))?;
    let mut exe = None;
    for cand in [
        res.join("archiver").join("7z.exe"),
        res.join("silver").join("archiver").join("7z.exe"),
        res.join("silver").join("bin").join("7z.exe"),
        res.join("bin").join("7z.exe"),
    ] {
        if cand.is_file() {
            exe = Some(cand);
            break;
        }
    }
    let exe = exe.ok_or_else(|| ModsError::Unsupported("7z.exe not bundled".into()))?;
    let out = std::process::Command::new(&exe)
        .args(["x", "-y", &format!("-o{}", tmp.display())])
        .arg(source)
        .arg(rel.replace('\\', "/"))
        .output()
        .map_err(|e| ModsError::Io(e.to_string()))?;
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(ModsError::Invalid(format!("7z extract failed: {}", String::from_utf8_lossy(&out.stderr).chars().take(200).collect::<String>())));
    }
    let extracted = tmp.join(rel.replace('/', "\\"));
    if !extracted.exists() {
        let mut found = None;
        find_file_case(&tmp, &rel.replace('/', "\\"), &mut found);
        match found {
            Some(f) => {
                std::fs::copy(&f, dest)?;
                let _ = std::fs::remove_dir_all(&tmp);
                return Ok(());
            }
            None => {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(ModsError::Invalid(format!("extracted entry missing: {}", rel)));
            }
        }
    }
    std::fs::copy(&extracted, dest)?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

fn find_file_case(base: &Path, rel: &str, out: &mut Option<PathBuf>) {
    let target = rel.to_lowercase();
    let mut stack = vec![base.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(r) = p.strip_prefix(base) {
                    if r.to_string_lossy().replace('/', "\\").to_lowercase() == target {
                        *out = Some(p);
                        return;
                    }
                }
            }
        }
    }
}


fn install_from_source(args: &Args, source: &Path, name: &str, enable_now: bool) -> ModsResult<Value> {
    let package = inspect_path(source)?;
    let game = game_layout(args).map_err(ModsError::Invalid)?;
    let choices: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let ud0 = user_data();
    let allow: Vec<PathBuf> = vec![];
    let proxy_owner = |_p: &Path| -> Option<String> { None };
    let pctx = PlanCtx { user_data: &ud0, allow_replace: &allow, proxy_owner: &proxy_owner, extra_registry: None };
    let pl = plan(&package, &choices, &game, name, &pctx)?;
    if pl.needs.contains(&"spf".to_string()) {
        emit(json!({"status": "needs", "needs": pl.needs, "plan": pl.to_json()}));
        std::process::exit(3);
    }
    if pl.blocking.iter().any(|b| b == "needs-choice") {
        emit(json!({"status": "needs-choice", "choices": pl.choices, "plan": pl.to_json()}));
        std::process::exit(3);
    }
    let gr = RealGameRunning;
    let clock = default_clock();
    let fs = RealFreeSpace;
    let ud = user_data();
    let tx = TxCtx { user_data: Box::leak(Box::new(ud.clone())), game_running: &gr, clock: &clock, free_space: &fs, fault: None };
    let lib = game.library();
    std::fs::create_dir_all(&lib)?;
    let extractor = make_extractor(source);
    let mut pl = pl;
    silvernia_core::mods::plan::finalize_plan_conflicts_with_package(&mut pl, &extractor, &game, tx.user_data, Some(&package))?;
    if pl.blocking.iter().any(|b| b == "needs-choice") {
        emit(json!({"status": "needs-choice", "choices": pl.choices, "plan": pl.to_json()}));
        std::process::exit(3);
    }
    let reg = silvernia_core::writes::extra_install::WritesExtraRegistry { user_data: tx.user_data, bin_dir: &game.bin_dir };
    let outcome = silvernia_core::mods::apply::apply_with_registry(&pl, &lib, &extractor, &tx, json!({"source": source.to_string_lossy(), "origin": "manual"}), Some(&reg))?;
    match outcome {
        ApplyOutcome::Queued(v) => {
            let _ = queue::enqueue(&ud, json!({"kind": "install", "source": source.to_string_lossy(), "name": name}));
            Ok(json!({"status": "queued", "detail": v}))
        }
        ApplyOutcome::Applied(receipt) => {
            let mut out = json!({"status": "installed", "receipt": receipt.to_json()});
            if enable_now {
                let entries = library_scan(&game);
                if let Some(e) = entries.iter().find(|e| e.name == name) {
                    let gr2 = RealGameRunning;
                    let clock2 = default_clock();
                    let run = make_tx_run(tx.user_data, &game.root, &gr2, &clock2);
                    out["enable"] = enable_tx(e, &game, &run)?;
                }
            }
            Ok(out)
        }
    }
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            emit(json!({"error": {"code": "usage", "message": e}}));
            std::process::exit(2);
        }
    };
    let ud = user_data();
    let game = args.game_dir.clone().map(|gd| GameLayout2 {
        bin_dir: gd.join("SilverPalace").join("Binaries").join("Win64"),
        root: gd,
    });
    let need_write = matches!(args.cmd.as_str(), "install" | "uninstall" | "enable" | "disable" | "rename" | "priority" | "remove" | "adopt" | "apply" | "undo" | "bisect" | "loadout-capture" | "loadout-apply" | "recover") || (args.cmd == "spf" && args.sub.first().map(|x| x.as_str()) != Some("status"));
    if need_write && !args.allow_write {
        emit(json!({"error": {"code": "needs-allow-write", "message": format!("{} requires --allow-write", args.cmd)}}));
        std::process::exit(2);
    }
    let result: ModsResult<Value> = (|| {
        match args.cmd.as_str() {
            "inspect" => {
                let src = args.sub.first().ok_or_else(|| ModsError::Invalid("inspect needs a path".into()))?;
                let package = inspect_path(Path::new(src))?;
                Ok(package.to_json())
            }
            "plan" => {
                let src = args.sub.first().ok_or_else(|| ModsError::Invalid("plan needs a path".into()))?;
                let package = inspect_path(Path::new(src))?;
                let g = game.clone().ok_or_else(|| ModsError::Invalid("plan needs --game-dir".into()))?;
                let name = args.flags.get("name").cloned().unwrap_or_else(|| {
                    Path::new(src).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "mod".into())
                });
                let choices: BTreeMap<String, Vec<String>> = BTreeMap::new();
                let allow: Vec<PathBuf> = vec![];
                let proxy_owner = |_p: &Path| -> Option<String> { None };
                let pctx = PlanCtx { user_data: &ud, allow_replace: &allow, proxy_owner: &proxy_owner, extra_registry: None };
                let pl = plan(&package, &choices, &g, &name, &pctx)?;
                Ok(pl.to_json())
            }
            "install" => {
                let src = args.sub.first().ok_or_else(|| ModsError::Invalid("install needs a path".into()))?;
                let name = args.flags.get("name").cloned().unwrap_or_else(|| {
                    Path::new(src).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "mod".into())
                });
                let enable_now = args.flags.get("enable").map(|v| v == "true").unwrap_or(true);
                install_from_source(&args, Path::new(src), &name, enable_now)
            }
            "enable" | "disable" | "remove" | "rename" | "priority" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let name = args.sub.first().ok_or_else(|| ModsError::Invalid("needs mod name".into()))?;
                let entries = library_scan(&g);
                let entry = entries.iter().find(|e| &e.name == name).cloned().ok_or_else(|| ModsError::Invalid(format!("mod not in library: {}", name)))?;
                let gr = RealGameRunning;
                let clock = default_clock();
                let run = make_tx_run(&ud, &g.root, &gr, &clock);
                let force = args.flags.get("force").map(|v| v == "true").unwrap_or(false);
                match args.cmd.as_str() {
                    "enable" => enable_tx(&entry, &g, &run),
                    "disable" => disable_tx(&entry, &g, &run, force),
                    "remove" => remove_mod_tx(&entry, &g, &run, force),
                    "rename" => {
                        let nn = args.sub.get(1).ok_or_else(|| ModsError::Invalid("rename needs new name".into()))?;
                        rename_mod_tx(&entry, &g, &run, nn)
                    }
                    _ => {
                        let p: i64 = args.sub.get(1).and_then(|s| s.parse().ok()).ok_or_else(|| ModsError::Invalid("priority needs number".into()))?;
                        set_priority_tx(&entry, &g, &run, p)
                    }
                }
            }
            "spf" => {
                use silvernia_core::mods::spf as spfc;
                let g = game.clone().ok_or_else(|| ModsError::Invalid("spf needs --game-dir".into()))?;
                let subcmd = args.sub.first().map(|x| x.as_str()).unwrap_or("status");
                let gr = RealGameRunning;
                let clock = default_clock();
                let run = make_tx_run(&ud, &g.root, &gr, &clock);
                match subcmd {
                    "status" => {
                        let st = spfc::detect_with_root(&g.bin_dir, Some(&g.root));
                        Ok(json!({
                            "installed": st.installed,
                            "enabled": st.enabled,
                            "version": st.version,
                            "userDataDir": st.user_dir,
                        }))
                    }
                    "install" => {
                        let src = args.sub.get(1).ok_or_else(|| ModsError::Invalid("spf install needs a path".into()))?;
                        let st = spfc::install(&run, &g.bin_dir, &g.root, Path::new(src))?;
                        Ok(json!({"installed": st.installed, "enabled": st.enabled, "version": st.version}))
                    }
                    "enable" | "disable" => {
                        let st = spfc::set_enabled(&run, &g.bin_dir, subcmd == "enable")?;
                        Ok(json!({"installed": st.installed, "enabled": st.enabled}))
                    }
                    "remove" => {
                        spfc::remove(&run, &g.bin_dir, &g.root)?;
                        Ok(json!({"removed": true}))
                    }
                    other => Err(ModsError::Invalid(format!("unknown spf subcommand: {}", other))),
                }
            }
            "list" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let mut entries = library_scan(&g);
                for e in entries.iter_mut() {
                    e.deployed_matches = compare_deployed(e, &g);
                }
                refresh_receipts_enabled(&ud, &entries);
                Ok(json!({
                    "library": entries.iter().map(|e| e.to_json()).collect::<Vec<_>>(),
                    "libraryPath": g.library().to_string_lossy(),
                    "auroraMods": g.aurora_mods().to_string_lossy(),
                }))
            }
            "adopt" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                Ok(adopt(&g, &ud))
            }
            "conflicts" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let enabled_only = args.flags.get("enabled-only").map(|v| v == "true").unwrap_or(false);
                Ok(conflicts::compute_conflicts(&g.root, &ud, enabled_only))
            }
            "undo" => {
                let key = args.sub.first().ok_or_else(|| ModsError::Invalid("undo needs modKey".into()))?;
                let receipt = Receipt::load(&ud, key).ok_or_else(|| ModsError::Invalid(format!("no receipt for {}", key)))?;
                let gr = RealGameRunning;
                let clock = default_clock();
                let fs = RealFreeSpace;
                let tx = TxCtx { user_data: Box::leak(Box::new(ud.clone())), game_running: &gr, clock: &clock, free_space: &fs, fault: None };
                let dep = game.as_ref().map(|g| g.aurora_mods().join(&receipt.name));
                silvernia_core::mods::apply::undo_with_deployed(&receipt, &tx, dep.as_deref())
            }
            "recover" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let vol = g.library().parent().map(|p| p.to_path_buf()).unwrap_or_else(|| g.library());
                Ok(json!({"recovered": recover_pending(&ud, &vol, &RealTrashBin)}))
            }
            "bisect" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let gr = RealGameRunning;
                let clock = default_clock();
                let run = make_tx_run(&ud, &g.root, &gr, &clock);
                match args.sub.first().map(|s| s.as_str()) {
                    Some("start") => bisect::start(&ud, &g, &run),
                    Some("next") => bisect::next(&ud, &g, &run),
                    Some("bad") => bisect::feedback(&ud, &g, true, &run),
                    Some("good") => bisect::feedback(&ud, &g, false, &run),
                    Some("restore") => bisect::restore(&ud, &g, &run),
                    _ => Err(ModsError::Invalid("bisect start|next|bad|good|restore".into())),
                }
            }
            "loadout-capture" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let name = args.sub.first().ok_or_else(|| ModsError::Invalid("needs loadout name".into()))?;
                loadouts::capture(&ud, &g, name)
            }
            "loadout-apply" => {
                let g = game.clone().ok_or_else(|| ModsError::Invalid("needs --game-dir".into()))?;
                let name = args.sub.first().ok_or_else(|| ModsError::Invalid("needs loadout name".into()))?;
                let gr = RealGameRunning;
                let clock = default_clock();
                let run = make_tx_run(&ud, &g.root, &gr, &clock);
                let force = args.flags.get("force").map(|v| v == "true").unwrap_or(false);
                loadouts::apply_loadout(&ud, &g, name, &run, force)
            }
            "loadouts" => Ok(loadouts::list(&ud)),
            "updates" => Ok(check_updates(&ud)),
            "queue" => Ok(queue::list(&ud)),
            _ => Err(ModsError::Invalid(format!("unknown command: {}", args.cmd))),
        }
    })();
    match result {
        Ok(v) => {
            emit(json!({"ok": true, "result": v}));
        }
        Err(e) => err_out(&e),
    }
}
