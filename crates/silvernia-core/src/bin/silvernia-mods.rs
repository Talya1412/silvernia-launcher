use serde_json::{json, Value};
use silvernia_core::mods::apply::{default_clock, recover_pending, ApplyOutcome, Receipt, TxCtx};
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

/// Build an unpredictable temp sibling path for atomic single-entry extraction.
fn unique_extract_tmp(dest: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = dest.file_name().and_then(|s| s.to_str()).unwrap_or("extract");
    dest.with_file_name(format!(".{}.sp-ext-{}-{}.tmp", base, std::process::id(), nanos))
}

/// Atomically move an extracted temp file into `dest` after re-validating the
/// destination ancestor chain (TOCTOU reparse re-check).
fn swap_extracted_tmp(tmp: &Path, dest: &Path) -> ModsResult<()> {
    if silvernia_core::mods::has_reparse_ancestor_or_target(dest) {
        let _ = std::fs::remove_file(tmp);
        return Err(ModsError::Unsafe(format!("refusing to extract into symlink/reparse destination: {}", dest.display())));
    }
    if std::fs::symlink_metadata(dest).is_ok() {
        let _ = std::fs::remove_file(dest);
    }
    match std::fs::rename(tmp, dest) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(tmp);
            Err(ModsError::Io(e.to_string()))
        }
    }
}

/// Guard against 7z argument injection on a single archive entry:
/// - leading `@` triggers 7z listfile expansion (arbitrary local file read)
/// - leading `-` could be misparsed as an option
/// - `*` and `?` wildcards would extract multiple archive entries instead of one
fn validate_7z_entry_arg(rel_fwd: &str) -> ModsResult<()> {
    if rel_fwd.is_empty()
        || rel_fwd.starts_with('@')
        || rel_fwd.starts_with('-')
        || rel_fwd.contains('*')
        || rel_fwd.contains('?')
        || rel_fwd.chars().any(|c| c.is_control())
    {
        return Err(ModsError::Unsafe(format!("unsafe archive entry argument: {}", rel_fwd)));
    }
    Ok(())
}

/// Copy an extracted artifact into the game tree only when it is a plain
/// regular file within the global unpacked-size cap — 7z can materialize
/// symlink entries even when extracting a single named member.
fn copy_regular_bounded(src: &Path, dest: &Path) -> ModsResult<()> {
    let meta = std::fs::symlink_metadata(src)?;
    if meta.file_type().is_symlink() || silvernia_core::mods::is_reparse_point(src) || !meta.is_file() {
        return Err(ModsError::Invalid("extracted entry is not a regular file".into()));
    }
    if meta.len() > silvernia_core::mods::MAX_UNPACKED {
        return Err(ModsError::TooLarge(format!(
            "extracted entry {} bytes exceeds {}",
            meta.len(),
            silvernia_core::mods::MAX_UNPACKED
        )));
    }
    if silvernia_core::mods::has_reparse_ancestor_or_target(dest) {
        return Err(ModsError::Unsafe(format!("refusing to copy into reparse point: {}", dest.display())));
    }
    std::fs::copy(src, dest)?;
    Ok(())
}

pub fn extract_one(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    let safe_rel = silvernia_core::mods::sanitize_rel(rel)?;
    if silvernia_core::mods::has_reparse_ancestor_or_target(dest) {
        return Err(ModsError::Unsafe(format!("refusing to extract into reparse point: {}", dest.display())));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if source.is_dir() {
        let src = source.join(&safe_rel);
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
                let zf = zip.by_index(i).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
                let name = zf.name().replace('/', "\\");
                if name.eq_ignore_ascii_case(&rel.replace('/', "\\")) {
                    let max = silvernia_core::mods::MAX_UNPACKED;
                    if zf.size() > max {
                        return Err(ModsError::TooLarge(format!("zip entry {} exceeds limit", rel)));
                    }
                    use std::io::Read;
                    let tmp = unique_extract_tmp(dest);
                    let mut out_f = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&tmp)?;
                    let written = match std::io::copy(&mut zf.take(max.saturating_add(1)), &mut out_f) {
                        Ok(n) => n,
                        Err(e) => {
                            drop(out_f);
                            let _ = std::fs::remove_file(&tmp);
                            return Err(ModsError::Io(e.to_string()));
                        }
                    };
                    drop(out_f);
                    if written > max {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(ModsError::TooLarge(format!("zip entry {} decompressed past limit", rel)));
                    }
                    swap_extracted_tmp(&tmp, dest)?;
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
    let safe_rel = silvernia_core::mods::sanitize_rel(rel)?;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("sln-7zext-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    struct TmpClean(std::path::PathBuf);
    impl Drop for TmpClean {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _guard = TmpClean(tmp.clone());
    let res = silvernia_core::status::resources_dir().ok_or_else(|| ModsError::Unsupported("no resources dir".into()))?;
    let mut exe = None;
    for cand in [
        res.join("archiver").join("7z.exe"),
        res.join("silver").join("archiver").join("7z.exe"),
        res.join("silver").join("bin").join("7z.exe"),
        res.join("bin").join("7z.exe"),
    ] {
        let is_plain_file = std::fs::symlink_metadata(&cand)
            .map(|m| !m.file_type().is_symlink() && !silvernia_core::mods::is_reparse_point(&cand) && m.is_file())
            .unwrap_or(false);
        if is_plain_file {
            exe = Some(cand);
            break;
        }
    }
    let exe = exe.ok_or_else(|| ModsError::Unsupported("7z.exe not bundled".into()))?;
    let rel_fwd = safe_rel.to_string_lossy().replace('\\', "/");
    validate_7z_entry_arg(&rel_fwd)?;
    let out = std::process::Command::new(&exe)
        .args(["x", "-y", &format!("-o{}", tmp.display())])
        .arg("--")
        .arg(source)
        .arg(&rel_fwd)
        .output()
        .map_err(|e| ModsError::Io(e.to_string()))?;
    if !out.status.success() {
        return Err(ModsError::Invalid(format!("7z extract failed: {}", String::from_utf8_lossy(&out.stderr).chars().take(200).collect::<String>())));
    }
    let extracted = tmp.join(&safe_rel);
    if !extracted.exists() {
        let mut found = None;
        let rel_native = safe_rel.to_string_lossy().replace('/', "\\");
        find_file_case(&tmp, &rel_native, &mut found);
        match found {
            Some(f) => {
                copy_regular_bounded(&f, dest)?;
                return Ok(());
            }
            None => {
                return Err(ModsError::Invalid(format!("extracted entry missing: {}", rel)));
            }
        }
    }
    copy_regular_bounded(&extracted, dest)?;
    Ok(())
}

fn find_file_case(base: &Path, rel: &str, out: &mut Option<PathBuf>) {
    let target = rel.to_lowercase();
    let mut stack = vec![base.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
                if meta.file_type().is_symlink() || silvernia_core::mods::is_reparse_point(&p) {
                    continue;
                }
                if meta.is_dir() {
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


#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    // the lib's testutil is #[cfg(test)]-gated inside the library crate, so it
    // does not exist for the bin crate linking against the non-test build —
    // replicate the collision-proof temp dir inline.
    fn tdir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let d = std::env::temp_dir().join(format!("sln-{}-{}-{}", tag, std::process::id(), nanos));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn game_layout_requires_game_dir_and_builds_win64_bin_dir() {
        let no_dir = Args { cmd: "inspect".into(), sub: vec![], game_dir: None, allow_write: false, flags: BTreeMap::new() };
        let err = game_layout(&no_dir).unwrap_err();
        assert_eq!(err, "missing --game-dir".to_string());

        let with_dir = Args {
            cmd: "inspect".into(),
            sub: vec![],
            game_dir: Some(PathBuf::from("C:\\Games\\SP")),
            allow_write: false,
            flags: BTreeMap::new(),
        };
        let gl = game_layout(&with_dir).expect("layout builds");
        assert_eq!(gl.root, PathBuf::from("C:\\Games\\SP"));
        assert_eq!(gl.bin_dir, PathBuf::from("C:\\Games\\SP\\SilverPalace\\Binaries\\Win64"));
    }

    #[test]
    fn extract_one_copies_from_dir_and_extracts_case_insensitively_from_zip() {
        let base = tdir("smods_extract");

        // folder extraction
        let src_dir = base.join("src_dir");
        std::fs::create_dir_all(src_dir.join("sub")).unwrap();
        std::fs::write(src_dir.join("sub").join("a.txt"), b"dir-bytes").unwrap();
        let out1 = base.join("out1").join("a.txt");
        extract_one(&src_dir, "sub/a.txt", &out1).expect("dir extract ok");
        assert_eq!(std::fs::read(&out1).unwrap(), b"dir-bytes");

        // zip extraction
        let zip_path = base.join("mod.zip");
        let zf = std::fs::File::create(&zip_path).unwrap();
        let mut w = zip::ZipWriter::new(zf);
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("Sub/Data.pak", opts).unwrap();
        w.write_all(b"zip-bytes").unwrap();
        w.finish().unwrap();

        let out2 = base.join("out2").join("data.pak");
        extract_one(&zip_path, "sub/data.pak", &out2).expect("zip extract ok");
        assert_eq!(std::fs::read(&out2).unwrap(), b"zip-bytes");

        // missing entry -> Invalid
        let out3 = base.join("out3").join("m.pak");
        let missing = extract_one(&zip_path, "missing.pak", &out3);
        assert!(matches!(missing, Err(ModsError::Invalid(_))), "missing entry invalid");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn find_file_case_locates_nested_file_case_insensitively() {
        let base = tdir("smods_find");
        std::fs::create_dir_all(base.join("A").join("B")).unwrap();
        std::fs::write(base.join("A").join("B").join("TargetFile.PAK"), b"x").unwrap();

        let mut found = None;
        find_file_case(&base, "a\\b\\targetfile.pak", &mut found);
        assert_eq!(found.as_deref(), Some(base.join("A").join("B").join("TargetFile.PAK").as_path()));

        let mut missing = None;
        find_file_case(&base, "a\\b\\nope.pak", &mut missing);
        assert!(missing.is_none());

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn find_file_case_skips_windows_junction() {
        let base = tdir("smods_find_junc");
        let root = base.join("root");
        let outside = base.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("Secret.pak"), b"secret").unwrap();
        std::fs::write(root.join("Ok.pak"), b"ok").unwrap();
        let junc = root.join("link");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            let _ = std::fs::remove_dir_all(&base);
            return;
        }
        let mut found = None;
        find_file_case(&root, "link\\secret.pak", &mut found);
        assert!(found.is_none(), "junction must be skipped, not traversed");
        let mut ok = None;
        find_file_case(&root, "ok.pak", &mut ok);
        assert!(ok.is_some(), "real file still found");
        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&base);
    }


    #[test]
    fn extract_one_rejects_traversal_in_dir_and_zip() {
        let base = tdir("smods_trav");

        // dir extraction with ../ must be rejected before any copy happens
        let src_dir = base.join("src_dir");
        std::fs::create_dir_all(&src_dir).unwrap();
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        let out1 = base.join("out1.txt");
        let r1 = extract_one(&src_dir, "../outside/secret.txt", &out1);
        assert!(matches!(r1, Err(ModsError::Unsafe(_))), "dir traversal -> Unsafe, got: {:?}", r1);
        assert!(!out1.exists(), "no bytes written for traversal rel");

        // zip extraction with ../ entry must be rejected up front
        let zip_path = base.join("evil.zip");
        {
            let zf = std::fs::File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(zf);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("../evil.pak", opts).unwrap();
            w.write_all(b"payload").unwrap();
            w.finish().unwrap();
        }
        let out2 = base.join("out2.pak");
        let r2 = extract_one(&zip_path, "../evil.pak", &out2);
        assert!(matches!(r2, Err(ModsError::Unsafe(_))), "zip traversal -> Unsafe, got: {:?}", r2);
        assert!(!out2.exists(), "no bytes written for zip traversal rel");

        let _ = std::fs::remove_dir_all(&base);
    }
}
