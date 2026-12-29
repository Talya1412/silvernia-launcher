//! Port of the Electron `tI` mod-action engine (1.7.6.11) onto the
//! transactional engine. On-disk results match Electron exactly:
//!
//! - enable hardlinks/copies the pak set into Content/Paks/<AuroraMods|
//!   SilverPalaceMods>/<folder>/<name> via a temp dir + atomic rename;
//!   pure-pak mods instead hardlink into Mods/SpLocalContent.
//! - disable in hot-reload (Everlight) mode renames the .pak to .pak.disabled;
//!   otherwise the deployed copy is removed.
//! - delete moves the library copy to the recycle bin and removes deployed.
//!
//! All filesystem mutations go through run_tx. Inode identity hardlinks are
//! observably equivalent to verified copies for every check Electron performs
//! (sha256 fallback), so CopyVerified is used; declared difference.
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const PAKS_NORMAL: &str = "SilverPalaceMods";
pub const PAKS_AURORA: &str = "AuroraMods";
pub const PAKS_SILVERNIA: &str = "SilverniaMods";
pub const HOT_RELOAD_MARK: &str = ".sp-hot-reload";
pub const HOT_RELOAD_RECORD: &str = "Silver Palace Toolbox / Aurora 2.4.0";
pub const BILI_STARTUP_STEM: &str = "Z_LuaAppOld_21474835_P";
pub const PREVIEW_RE: &str = r"(?i)^preview_SP\.(png|jpe?g|webp|gif|bmp)$";
pub const PAK_EXTS: [&str; 3] = [".pak", ".ucas", ".utoc"];

pub fn is_preview_name(n: &str) -> bool {
    let low = n.to_lowercase();
    if !low.starts_with("preview_sp.") {
        return false;
    }
    matches!(
        low.rsplit('.').next().unwrap_or(""),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    )
}

pub fn is_bili_startup(stem: &str) -> bool {
    stem.eq_ignore_ascii_case(BILI_STARTUP_STEM)
}

/// `vi`: a valid pak set — 1..=3 files, unique extensions incl .pak,
/// all in one dir sharing one lowercase stem.
pub fn vi_valid_set(files: &[PathBuf]) -> bool {
    if files.is_empty() || files.len() > 3 {
        return false;
    }
    let mut exts = std::collections::HashSet::new();
    let mut stems = std::collections::HashSet::new();
    for f in files {
        let ext = format!(".{}", f.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default());
        if !PAK_EXTS.contains(&ext.as_str()) {
            return false;
        }
        if !exts.insert(ext) {
            return false;
        }
        let dir = f.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let stem = f.file_stem().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        stems.insert(format!("{}/{}", dir.to_string_lossy(), stem));
    }
    exts.contains(".pak") && stems.len() == 1
}

/// `We`: collect pak-set files directly inside a dir; symlinks are rejected.
pub fn collect_set(dir: &Path) -> ModsResult<Vec<PathBuf>> {
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return Ok(out),
    };
    for ent in rd.flatten() {
        let ft = ent.file_type().map_err(|e| ModsError::Io(e.to_string()))?;
        if ft.is_symlink() || is_reparse(&ent.path()) {
            return Err(ModsError::Invalid("Mod không được chứa liên kết tượng trưng (symlink).".into()));
        }
        if ft.is_file() {
            let name = ent.file_name().to_string_lossy().to_lowercase();
            let ext = format!(".{}", name.rsplit('.').next().unwrap_or(""));
            if PAK_EXTS.contains(&ext.as_str()) {
                out.push(ent.path());
            }
        }
    }
    out.sort();
    Ok(out)
}

pub fn sha256_file(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let md = f.metadata().ok()?;
    if !md.is_file() {
        return None;
    }
    let mut h = Sha256::new();
    if std::io::copy(&mut f, &mut h).is_err() {
        return None;
    }
    Some(h.finalize().iter().map(|b| format!("{:02x}", b)).collect())
}

/// `gA`: real directory (not symlink/junction)
pub fn is_real_dir(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Ok(m) => m.is_dir() && !m.file_type().is_symlink() && !is_reparse(p),
        Err(_) => false,
    }
}

// Oracle isSymbolicLink semantics — symlinks and junctions are NTFS name
// surrogates (Rust `is_symlink` reports both); cloud/dedup/WOF reparse points
// are not refused.
pub fn is_reparse(p: &Path) -> bool {
    std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// `AA`: exists (lstat)
pub fn lexists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// `yi(libfiles, deployed_dir, incl_sidecar_json, disabled_suffix)`:
/// deployed dir contents are exactly the library files — count matches and
/// every library file has a same-name deployed counterpart with equal sha256.
/// (Electron fast-paths on dev/ino hardlink identity then falls back to sha256;
/// the sha256 check alone is equivalent for content equality.)
pub fn deployed_matches(lib_files: &[PathBuf], deployed: &Path, incl_sidecar: bool, disabled_suffix: bool) -> bool {
    if lib_files.is_empty() || !is_real_dir(deployed) {
        return false;
    }
    let ents: Vec<_> = match std::fs::read_dir(deployed) {
        Ok(rd) => rd.flatten().collect(),
        Err(_) => return false,
    };
    if ents.iter().any(|e| !e.file_type().map(|t| t.is_file()).unwrap_or(false)) {
        return false;
    }
    let mut expect: Vec<(String, String)> = Vec::new(); // (deployed-file-name lowercase, sha)
    for f in lib_files {
        let sha = match sha256_file(f) {
            Some(s) => s,
            None => return false,
        };
        let base = f.file_name().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        let suffix = disabled_suffix && base.ends_with(".pak");
        expect.push((if suffix { format!("{}.disabled", base) } else { base }, sha));
    }
    if incl_sidecar {
        // tags.json / .qaqm-dx12-pak.json sidecars in the library dir join the set
        if let Some(libdir) = lib_files[0].parent() {
            for e in ents.iter() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n == ".qaqm-dx12-pak.json" || n == "tags.json" {
                    let side = libdir.join(&n);
                    match sha256_file(&side) {
                        Some(sha) => expect.push((n, sha)),
                        None => return false,
                    }
                }
            }
        }
    }
    if ents.len() != expect.len() {
        return false;
    }
    for (name, sha) in &expect {
        let fp = deployed.join(name);
        if !fp.is_file() {
            return false;
        }
        match sha256_file(&fp) {
            Some(s) if &s == sha => {}
            _ => return false,
        }
    }
    true
}

pub struct TiGame {
    pub root: PathBuf,
    pub bin_dir: PathBuf,
    pub project_dir: PathBuf,
}

impl TiGame {
    pub fn new(root: &Path) -> Self {
        let project_dir = root.join("SilverPalace");
        let bin_dir = project_dir.join("Binaries").join("Win64");
        TiGame { root: root.to_path_buf(), bin_dir, project_dir }
    }
    pub fn paks(&self) -> PathBuf {
        self.project_dir.join("Content").join("Paks")
    }
    /// `Ye`: hot-reload mode active — the marker file exists with the exact record content
    pub fn hot_reload(&self) -> ModsResult<bool> {
        let mark = self.root.join(HOT_RELOAD_MARK);
        if !lexists(&mark) {
            return Ok(false);
        }
        let content = std::fs::read(&mark).unwrap_or_default();
        if content != HOT_RELOAD_RECORD.as_bytes() {
            return Err(ModsError::Invalid(format!("Unrecognized hot reload record. Check {}", mark.display())));
        }
        Ok(true)
    }
    pub fn deployed_root(&self, hot: bool) -> PathBuf {
        let folder = if hot {
            PAKS_AURORA
        } else if crate::writes::separation::separated(&self.root) {
            PAKS_SILVERNIA
        } else {
            PAKS_NORMAL
        };
        self.paks().join(folder)
    }

    /// `_I`: AuroraMods is an external symlink (legacy migration state)
    pub fn aurora_is_link(&self) -> bool {
        let p = self.paks().join(PAKS_AURORA);
        std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink() || is_reparse(&p)).unwrap_or(false)
    }
    pub fn sp_local_paks(&self) -> PathBuf {
        self.project_dir.join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient")
    }
    pub fn sp_local_plugin(&self) -> PathBuf {
        self.project_dir.join("Mods").join("SpLocalContent").join("SpLocalContent.uplugin")
    }
}

pub const SP_LOCAL_PLUGIN_JSON: &str = "{\"FileVersion\":3,\"Version\":1,\"VersionName\":\"1.0\",\"FriendlyName\":\"SpLocalContent\",\"Category\":\"Mod\",\"CanContainContent\":true,\"EnabledByDefault\":true}";

/// mod path within library or deployed root: [folder/]name — port of Electron J()
pub fn inside(root: &Path, folder: &str, name: &str) -> ModsResult<PathBuf> {
    if super::sanitize_rel(name).is_err() {
        return Err(ModsError::Invalid("Tên tệp không được hỗ trợ.".into()));
    }
    if !folder.is_empty() && super::sanitize_rel(folder).is_err() {
        return Err(ModsError::Invalid("Tên tệp không được hỗ trợ.".into()));
    }
    let base = if folder.is_empty() { root.to_path_buf() } else { root.join(folder) };
    let joined = base.join(name);
    let rootlow = root.to_string_lossy().to_lowercase();
    let jlow = joined.to_string_lossy().to_lowercase();
    if !(jlow == rootlow || jlow.starts_with(&format!("{}{}", rootlow, std::path::MAIN_SEPARATOR))) {
        return Err(ModsError::Invalid("Đường dẫn tệp vượt ra ngoài thư mục được quản lý.".into()));
    }
    Ok(joined)
}

/// `_spIsPurePak`
pub fn is_pure_pak(files: &[PathBuf]) -> bool {
    files.len() == 1 && files[0].extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("pak")).unwrap_or(false)
}

/// `_spPureMatch`: the pure pak in SpLocalContent is the same content
pub fn pure_match(game: &TiGame, src: &Path) -> bool {
    let dst = game.sp_local_paks().join(src.file_name().map(|x| x.to_os_string()).unwrap_or_default());
    match (sha256_file(src), sha256_file(&dst)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// `lB(Q, h, C)` — mode-switch migration: when running in normal mode, copies
/// previously deployed into the AuroraMods tree whose content matches the
/// library exactly get moved into the active deployed root. Top-level entries
/// only, exactly as Electron. Moves go through run_tx.
pub fn lb_migrate(run: &TxRun, aurora: &Path, deployed: &Path, library: &Path) -> ModsResult<usize> {
    if !is_real_dir(aurora) {
        return Ok(0);
    }
    let mut moved = 0usize;
    let mut ops: Vec<FsOp> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(aurora) {
        for ent in rd.flatten() {
            let ft = ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) && !is_reparse(&ent.path());
            if !ft {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            let lib_dir = library.join(&name);
            if !is_real_dir(&lib_dir) {
                continue;
            }
            let lib_files = collect_set(&lib_dir).unwrap_or_default();
            if !vi_valid_set(&lib_files) {
                continue;
            }
            let legacy = aurora.join(&name);
            let target = deployed.join(&name);
            if lexists(&target) {
                continue;
            }
            // yi(s, a): legacy copy content matches the library exactly
            if !deployed_matches(&lib_files, &legacy, false, false) {
                continue;
            }
            ops.push(FsOp::Move { from: legacy, to: target });
            moved += 1;
        }
    }
    if !ops.is_empty() {
        let _ = std::fs::create_dir_all(deployed);
        run_tx(run, &ops, serde_json::json!({"lb-migrate": true}), serde_json::json!({"kind": "migrate"}))?;
    }
    // prune the aurora dir when empty (Electron rmdir catch-all)
    let _ = std::fs::remove_dir(aurora);
    Ok(moved)
}

/// bilibili platform hint — filesystem-level detection (PCGamePlatform.exe,
/// dir-name hints), the subset of Electron's `pa` relevant to the marker.
/// `xI` — bilibili launcher directory/exe name test.
pub fn xi_launcher_name(name: &str) -> bool {
    regex::Regex::new(r"(?i)^SilverPalaceLauncherBiliBili(?:[-_ ].*)?$").unwrap().is_match(name)
}

pub fn is_bili_platform(game_root: &Path) -> bool {
    let bin = game_root.join("SilverPalace").join("Binaries").join("Win64");
    if bin.join("BLPlatform64").join("PCGamePlatform.exe").is_file() {
        return true;
    }
    if game_root.file_name().map(|n| n.to_string_lossy().to_lowercase()) == Some(crate::game::BILI_DIR_NAME.to_lowercase()) {
        return true;
    }
    // xI: bilibili launchers install the game at <launcher>/Game/<game>; the
    // grandparent dir carries the launcher name.
    if let Some(gp) = game_root.parent().and_then(|p| p.parent()).and_then(|p| p.file_name()) {
        if xi_launcher_name(&gp.to_string_lossy()) {
            return true;
        }
    }
    false
}

pub const BILI_MANUAL_OFF_MARKER: &str = ".sp-bili-luaappold-disabled";


#[cfg(test)]
mod tests {
    use super::*;

    fn pb(dir: &Path, rel: &str) -> PathBuf {
        dir.join(rel)
    }

    #[test]
    fn preview_bili_and_pak_set_validators() {
        // is_preview_name
        assert!(is_preview_name("preview_SP.png"));
        assert!(is_preview_name("PREVIEW_SP.JPEG"));
        assert!(is_preview_name("preview_sp.webp"));
        assert!(!is_preview_name("preview_SP.txt"));
        assert!(!is_preview_name("other.png"));

        // is_bili_startup
        assert!(is_bili_startup("Z_LuaAppOld_21474835_P"));
        assert!(is_bili_startup("z_luaappold_21474835_p"));
        assert!(!is_bili_startup("other"));

        // vi_valid_set
        let a = Path::new("a");
        let b = Path::new("b");
        let mk = |d: &Path, n: &str| d.join(n);
        assert!(vi_valid_set(&[mk(a, "m.pak")]), "single pak");
        assert!(vi_valid_set(&[mk(a, "m.pak"), mk(a, "m.ucas"), mk(a, "m.utoc")]), "full trio");
        assert!(!vi_valid_set(&[]), "empty");
        assert!(!vi_valid_set(&[mk(a, "m.ucas")]), "no pak");
        assert!(!vi_valid_set(&[mk(a, "m.pak"), mk(a, "other.ucas")]), "differing stems");
        assert!(!vi_valid_set(&[mk(a, "m.pak"), mk(b, "m.ucas")]), "differing dirs");
        assert!(!vi_valid_set(&[mk(a, "m.pak"), mk(a, "m.txt")]), "non-pak ext");

        // is_pure_pak
        assert!(is_pure_pak(&[pb(a, "m.PAK")]), "single pak uppercase ext");
        assert!(!is_pure_pak(&[pb(a, "m.pak"), pb(a, "m.ucas")]), "two files");
        assert!(!is_pure_pak(&[pb(a, "m.utoc")]), "utoc not pak");
    }

    #[test]
    fn inside_rejects_traversal_and_resolves_valid_paths() {
        let root = Path::new("C:\\lib");
        // valid resolutions
        assert_eq!(inside(root, "", "ModA").unwrap(), root.join("ModA"));
        assert_eq!(inside(root, "Group", "ModA").unwrap(), root.join("Group").join("ModA"));

        // traversal / invalid segments rejected
        assert!(matches!(inside(root, "", ".."), Err(ModsError::Invalid(_))), "bare ..");
        assert!(matches!(inside(root, "", "a/../b"), Err(ModsError::Invalid(_))), ".. segment");
        assert!(matches!(inside(root, "../evil", "ModA"), Err(ModsError::Invalid(_))), "folder traversal");
        assert!(matches!(inside(root, "", "C:evil"), Err(ModsError::Invalid(_))), "colon");
        assert!(matches!(inside(root, "", ""), Err(ModsError::Invalid(_))), "empty name");
    }

    #[test]
    fn deployed_matches_hot_reload_and_bili_platform() {
        let dir = crate::testutil::unique_dir("ti-deployed");
        let lib = dir.join("lib");
        let dep = dir.join("dep");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::create_dir_all(&dep).unwrap();
        std::fs::write(lib.join("m.pak"), b"pakdata").unwrap();
        std::fs::write(lib.join("m.ucas"), b"ucasdata").unwrap();
        std::fs::write(dep.join("m.pak"), b"pakdata").unwrap();
        std::fs::write(dep.join("m.ucas"), b"ucasdata").unwrap();
        let lib_files = vec![lib.join("m.pak"), lib.join("m.ucas")];

        // exact content match
        assert!(deployed_matches(&lib_files, &dep, false, false), "matching content");

        // modifying deployed pak breaks the match
        std::fs::write(dep.join("m.pak"), b"tampered").unwrap();
        assert!(!deployed_matches(&lib_files, &dep, false, false), "tampered -> no match");

        // restore + rename to .disabled: matches only with disabled_suffix=true
        std::fs::write(dep.join("m.pak"), b"pakdata").unwrap();
        std::fs::rename(dep.join("m.pak"), dep.join("m.pak.disabled")).unwrap();
        assert!(deployed_matches(&lib_files, &dep, false, true), "disabled suffix match");
        assert!(!deployed_matches(&lib_files, &dep, false, false), "no suffix -> mismatch");

        // xi_launcher_name
        assert!(xi_launcher_name("SilverPalaceLauncherBiliBili"));
        assert!(xi_launcher_name("silverpalacelauncherbilibili-v2"));
        assert!(!xi_launcher_name("SilverPalaceLauncher"));

        // hot_reload marker: absent -> false, correct record -> true, wrong content -> Err
        let game_root = dir.join("game");
        std::fs::create_dir_all(&game_root).unwrap();
        let tg = TiGame::new(&game_root);
        assert!(matches!(tg.hot_reload(), Ok(false)), "absent marker -> false");
        std::fs::write(game_root.join(HOT_RELOAD_MARK), HOT_RELOAD_RECORD.as_bytes()).unwrap();
        assert!(matches!(tg.hot_reload(), Ok(true)), "correct record -> true");
        std::fs::write(game_root.join(HOT_RELOAD_MARK), b"bogus").unwrap();
        assert!(matches!(tg.hot_reload(), Err(ModsError::Invalid(_))), "bogus record -> Err");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_set_rejects_windows_junction_and_inside_rejects_reserved_names() {
        // inside: reserved device names and trailing dots rejected via sanitize_rel
        let root = Path::new("C:\\lib");
        assert!(matches!(inside(root, "", "CON"), Err(ModsError::Invalid(_))), "reserved CON");
        assert!(matches!(inside(root, "NUL", "ModA"), Err(ModsError::Invalid(_))), "reserved NUL folder");
        assert!(matches!(inside(root, "", "bad."), Err(ModsError::Invalid(_))), "trailing dot");
        assert!(matches!(inside(root, "", "bad name "), Err(ModsError::Invalid(_))), "trailing space");
        // legitimate names still pass
        assert!(inside(root, "My Group", "Mod (2)").is_ok(), "legit spaced names pass");

        // collect_set: junction entries rejected like symlinks
        let dir = crate::testutil::unique_dir("ti-collect-junc");
        let outside = dir.join("outside");
        let target = dir.join("moddir");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(outside.join("ext.pak"), b"ext").unwrap();
        let junc = target.join("junc.pak");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert!(matches!(collect_set(&target), Err(ModsError::Invalid(_))), "junction must be rejected");
        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
