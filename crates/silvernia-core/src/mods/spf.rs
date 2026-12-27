//! SPF detection and management (V2_STAGE2 spec — no Electron source; spf is a
//! community ASI the toolbox manages from a user-supplied file).
//!
//! Layout in the game: `<binDir>/SPF.asi` (enabled) or `SPF.asi.disabled`
//! (disabled), plus `<binDir>/_SPF/` for its data. User files inside `_SPF` —
//! `spf.ini`, `state.ini`, `game_profile.user.ini` — are never deleted, not on
//! removal, not on update. Everything mutating goes through run_tx.

use super::ti::{is_reparse, lexists, sha256_file};
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::json;
use std::path::{Path, PathBuf};

pub const SPF_ASI: &str = "SPF.asi";
pub const SPF_DIR: &str = "_SPF";
/// user-owned files that survive removal and update, lowercase.
pub const USER_FILES: [&str; 3] = ["spf.ini", "state.ini", "game_profile.user.ini"];

#[derive(Debug, Clone, PartialEq)]
pub struct SpfStatus {
    pub installed: bool,
    pub enabled: bool,
    pub version: String,
    pub user_dir: bool,
}

/// where the asi is deployed: like every user asi in 1.7.6.11, through the
/// extra registry into the Everlight plugins dir.
pub fn asi_deploy_path(bin_dir: &Path) -> PathBuf {
    bin_dir.join("Everlight").join("Plugins").join(SPF_ASI)
}

/// `_SPF/` lives in the AuroraMods pak tree (created by SPF.asi itself on
/// first start; portable mode uses `SPF/` next to the asi).
pub fn spf_data_dir(game_root: &Path) -> PathBuf {
    game_root
        .join("SilverPalace")
        .join("Content")
        .join("Paks")
        .join("AuroraMods")
        .join(SPF_DIR)
}

pub fn detect(bin_dir: &Path) -> SpfStatus {
    detect_with_root(bin_dir, None)
}

pub fn detect_with_root(bin_dir: &Path, game_root: Option<&Path>) -> SpfStatus {
    let asi = asi_deploy_path(bin_dir);
    let dis = asi.with_file_name(format!("{}.disabled", SPF_ASI));
    let enabled = lexists(&asi);
    let disabled = lexists(&dis);
    let present = if enabled { asi.clone() } else { dis.clone() };
    let version = if enabled || disabled {
        pe_version_string(&present).unwrap_or_else(|| "unknown".into())
    } else {
        "unknown".into()
    };
    let user_dir = game_root.map(|g| spf_data_dir(g).is_dir()).unwrap_or(false);
    SpfStatus {
        installed: enabled || disabled,
        enabled,
        version,
        user_dir,
    }
}

/// minimal PE version-resource reader: scans the `.rsrc` section for the
/// VS_VERSION_INFO root and returns FileVersion as `a.b.c.d`; None when the
/// binary has no usable version resource.
pub fn pe_version_string(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 0x400 || data[0] != b'M' || data[1] != b'Z' {
        return None;
    }
    let pe_off = u32::from_le_bytes(data[0x3C..0x40].try_into().ok()?) as usize;
    if pe_off + 0x18 > data.len() || &data[pe_off..pe_off + 4] != b"PE\0\0" {
        return None;
    }
    let num_sections = u16::from_le_bytes(data[pe_off + 6..pe_off + 8].try_into().ok()?) as usize;
    let opt_size = u16::from_le_bytes(data[pe_off + 0x14..pe_off + 0x16].try_into().ok()?) as usize;
    let sec_table = pe_off + 0x18 + opt_size;
    // find .rsrc
    for i in 0..num_sections {
        let s = sec_table + i * 40;
        if s + 40 > data.len() {
            break;
        }
        let name = &data[s..s + 5.min(data.len() - s)];
        if !name.starts_with(b".rsrc") {
            continue;
        }
        let raw_size = u32::from_le_bytes(data[s + 16..s + 20].try_into().ok()?) as usize;
        let raw_off = u32::from_le_bytes(data[s + 20..s + 24].try_into().ok()?) as usize;
        if raw_off + raw_size > data.len() {
            return None;
        }
        let rsrc = &data[raw_off..raw_off + raw_size];
        return scan_version_info(rsrc);
    }
    None
}

fn scan_version_info(rsrc: &[u8]) -> Option<String> {
    // VS_VERSION_INFO starts with the unicode string "VS_VERSION_INFO" after a
    // length/type/key-length header; the fixed file info carries the version
    // dword pair at a fixed offset inside the struct. Scanning for the key
    // string is the robust minimal approach.
    let key: Vec<u8> = "VS_VERSION_INFO\0".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let pos = rsrc.windows(key.len()).position(|w| w == key)?;
    // the struct begins 32 bytes before the key end... standard layout:
    // [wLength:u16][wValueLength:u16][wType:u16][key utf16 + nul][padding][VS_FIXEDFILEINFO]
    // VS_FIXEDFILEINFO starts after the key padded to a 4-byte boundary.
    let key_end = pos + key.len();
    let ffi = (key_end + 3) & !3;
    if ffi + 0x34 > rsrc.len() {
        return None;
    }
    // dwSignature must be 0xFEEF04BD
    let sig = u32::from_le_bytes(rsrc[ffi..ffi + 4].try_into().ok()?);
    if sig != 0xFEEF04BD {
        return None;
    }
    let ms = u32::from_le_bytes(rsrc[ffi + 8..ffi + 12].try_into().ok()?);
    let ls = u32::from_le_bytes(rsrc[ffi + 12..ffi + 16].try_into().ok()?);
    Some(format!("{}.{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16, ls & 0xffff))
}

pub fn is_user_file_pub(name: &str) -> bool {
    is_user_file(name)
}

fn is_user_file(name: &str) -> bool {
    USER_FILES.contains(&name.to_lowercase().as_str())
}

/// install or update from a user-supplied .asi or .zip:
/// - asi: copy to `<bin>/SPF.asi` (replacing enabled/disabled variants)
/// - zip: `SPF.asi` (any depth) goes to bin; `_SPF/**` content merges into
///   `<bin>/_SPF/` but never overwrites the user files.
pub fn install(run: &TxRun, bin_dir: &Path, game_root: &Path, source: &Path) -> ModsResult<SpfStatus> {
    let mut ops = Vec::new();
    let ext = source.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "asi" {
        let sha = sha256_file(source).ok_or_else(|| ModsError::Io("hash failed".into()))?;
        // remove any stale variant first, then place the new one enabled
        let target = asi_deploy_path(bin_dir);
        for cand in [target.clone(), target.with_file_name(format!("{}.disabled", SPF_ASI))] {
            if lexists(&cand) {
                ops.push(FsOp::RemoveFile { path: cand });
            }
        }
        ops.push(FsOp::CopyVerified { from: source.to_path_buf(), to: target, sha256: sha });
    } else if ext == "zip" {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let tmp = std::env::temp_dir().join(format!(
            "sln-spf-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&tmp).map_err(|e| ModsError::Io(e.to_string()))?;
        // RAII: any early `?` return below still removes the extraction dir.
        struct TmpClean(PathBuf);
        impl Drop for TmpClean {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _tmp_guard = TmpClean(tmp.clone());
        let listing = super::archive::list_archive(source)?;
        for ent in &listing.entries {
            if ent.dir {
                continue;
            }
            let low = ent.rel.replace('/', "\\").to_lowercase();
            let base = low.rsplit('\\').next().unwrap_or("");
            if base == "spf.asi" || low.contains("\\_spf\\") || low.starts_with("_spf\\") {
                // reject archive entries whose rel path would escape the temp dir
                let safe_rel = super::sanitize_rel(&ent.rel)?;
                let dest = tmp.join(&safe_rel);
                if let Some(par) = dest.parent() {
                    let _ = std::fs::create_dir_all(par);
                }
                super::archive::extract_one(source, &ent.rel, &dest)?;
            }
        }
        // locate SPF.asi + _SPF dir at any depth
        let mut asi: Option<PathBuf> = None;
        let mut spf_root: Option<PathBuf> = None;
        const MAX_DEPTH: usize = 32;
        let mut stack = vec![(tmp.clone(), 0usize)];
        while let Some((d, depth)) = stack.pop() {
            if let Ok(rd) = std::fs::read_dir(&d) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    let n = ent.file_name().to_string_lossy().to_lowercase();
                    if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) && !is_reparse(&p) {
                        if n == "_spf" && spf_root.is_none() {
                            spf_root = Some(p.clone());
                        }
                        if depth < MAX_DEPTH {
                            stack.push((p, depth + 1));
                        }
                    } else if n == "spf.asi" && asi.is_none() {
                        asi = Some(p);
                    }
                }
            }
        }
        let mut staged: Vec<(PathBuf, PathBuf, String)> = Vec::new();
        if let Some(a) = &asi {
            let target = asi_deploy_path(bin_dir);
            for cand in [target.clone(), target.with_file_name(format!("{}.disabled", SPF_ASI))] {
                if lexists(&cand) {
                    ops.push(FsOp::RemoveFile { path: cand });
                }
            }
            let sha = sha256_file(a).ok_or_else(|| ModsError::Io("hash failed".into()))?;
            staged.push((a.clone(), target, sha));
        }
        if let Some(sr) = &spf_root {
            let dst_root = spf_data_dir(game_root);
            const MAX_DEPTH: usize = 32;
            let mut stack = vec![(sr.clone(), 0usize)];
            while let Some((d, depth)) = stack.pop() {
                if let Ok(rd) = std::fs::read_dir(&d) {
                    for ent in rd.flatten() {
                        let p = ent.path();
                        let Ok(rel) = p.strip_prefix(sr) else { continue };
                        let ft_dir = ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false);
                        if ft_dir && !is_reparse(&p) {
                            if depth < MAX_DEPTH {
                                stack.push((p, depth + 1));
                            }
                            continue;
                        }
                        if ft_dir {
                            continue;
                        }
                        if ent.file_type().map(|t| t.is_symlink()).unwrap_or(false) || is_reparse(&p) {
                            continue;
                        }
                        let fname = ent.file_name().to_string_lossy().to_string();
                        let target = dst_root.join(rel);
                        // never overwrite the user files
                        if is_user_file(&fname) && lexists(&target) {
                            continue;
                        }
                        if lexists(&target) {
                            ops.push(FsOp::RemoveFile { path: target.clone() });
                        }
                        let sha = sha256_file(&p).ok_or_else(|| ModsError::Io("hash failed".into()))?;
                        staged.push((p, target, sha));
                    }
                }
            }
        }
        if staged.is_empty() {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(ModsError::Invalid("Tệp nén không chứa SPF.asi hoặc thư mục _SPF.".into()));
        }
        for (from, to, sha) in staged {
            ops.push(FsOp::CopyVerified { from, to, sha256: sha });
        }
        let tmp2 = tmp.clone();
        let r = run_tx(run, &ops, json!({"spf-install": true}), json!({"kind": "spf-install"}));
        let _ = std::fs::remove_dir_all(&tmp2);
        r?;
        return Ok(detect(bin_dir));
    } else {
        return Err(ModsError::Invalid("Hãy chọn tệp SPF.asi hoặc gói zip SPF.".into()));
    }
    run_tx(run, &ops, json!({"spf-install": true}), json!({"kind": "spf-install"}))?;
    Ok(detect(bin_dir))
}

pub fn set_enabled(run: &TxRun, bin_dir: &Path, enabled: bool) -> ModsResult<SpfStatus> {
    let asi = asi_deploy_path(bin_dir);
    let dis = asi.with_file_name(format!("{}.disabled", SPF_ASI));
    let (from, to) = if enabled { (dis, asi) } else { (asi, dis) };
    if !lexists(&from) {
        return Ok(detect(bin_dir));
    }
    if lexists(&to) {
        return Err(ModsError::Invalid("Đã có tệp SPF trùng tên nên thao tác đã dừng lại.".into()));
    }
    run_tx(run, &[FsOp::Move { from, to }], json!({"spf-toggle": enabled}), json!({"kind": "spf-toggle"}))?;
    Ok(detect(bin_dir))
}

/// removal: deletes SPF.asi(+disabled) and the non-user content of `_SPF`,
/// always keeping spf.ini / state.ini / game_profile.user.ini.
pub fn remove(run: &TxRun, bin_dir: &Path, game_root: &Path) -> ModsResult<()> {
    let mut ops = Vec::new();
    let target = asi_deploy_path(bin_dir);
    for cand in [target.clone(), target.with_file_name(format!("{}.disabled", SPF_ASI))] {
        if lexists(&cand) {
            ops.push(FsOp::RemoveFile { path: cand });
        }
    }
    let root = spf_data_dir(game_root);
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect(&root, &mut files, &mut dirs);
    for f in files {
        let fname = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        if !is_user_file(&fname) {
            ops.push(FsOp::RemoveFile { path: f });
        }
    }
    // empty dirs bottom-up (remove is non-recursive); dirs that still hold user
    // files simply fail no-op-ish in the tx engine's empty-only remove — but we
    // only enqueue dirs that contain no surviving files.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        if dir_has_only_user_files(&d) {
            continue;
        }
        ops.push(FsOp::RemoveFile { path: d });
    }
    if ops.is_empty() {
        return Ok(());
    }
    run_tx(run, &ops, json!({"spf-remove": true}), json!({"kind": "spf-remove"}))?;
    Ok(())
}

/// remove only the `_SPF` data dir's non-user content (the registry delete
/// already undeployed the asi).
pub fn remove_data_dir(run: &TxRun, game_root: &Path) -> ModsResult<()> {
    let mut ops = Vec::new();
    let root = spf_data_dir(game_root);
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect(&root, &mut files, &mut dirs);
    for f in files {
        let fname = f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        if !is_user_file(&fname) {
            ops.push(FsOp::RemoveFile { path: f });
        }
    }
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        if dir_has_only_user_files(&d) {
            continue;
        }
        ops.push(FsOp::RemoveFile { path: d });
    }
    if ops.is_empty() {
        return Ok(());
    }
    run_tx(run, &ops, serde_json::json!({"spf-remove-data": true}), serde_json::json!({"kind": "spf-remove"}))?;
    Ok(())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>, dirs: &mut Vec<PathBuf>) {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    if is_reparse(dir) {
        return;
    }
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((d, depth)) = stack.pop() {
        if visited >= MAX_ENTRIES {
            break;
        }
        if let Ok(rd) = std::fs::read_dir(&d) {
            for ent in rd.flatten() {
                visited += 1;
                if visited > MAX_ENTRIES {
                    break;
                }
                let p = ent.path();
                let ft = match ent.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                // never follow a junction/symlink and never enqueue one (or the
                // files beneath it) for deletion: a crafted _SPF tree must not
                // redirect remove_dir_all outside the game directory.
                if ft.is_symlink() || is_reparse(&p) {
                    continue;
                }
                if ft.is_dir() {
                    dirs.push(p.clone());
                    if depth < MAX_DEPTH {
                        stack.push((p, depth + 1));
                    }
                } else if ft.is_file() {
                    files.push(p);
                }
            }
        }
    }
}

fn dir_has_only_user_files(dir: &Path) -> bool {
    // conservative: if any file remains anywhere below that is a user file, or
    // any non-user file remains, keep the dir out of the removal list unless empty.
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    collect(dir, &mut files, &mut dirs);
    files.iter().any(|f| is_user_file(&f.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::tx::NoTxFault;
    use crate::mods::{Clock, GameRunning};

    struct FR;
    impl GameRunning for FR {
        fn running(&self) -> bool {
            false
        }
    }
    struct FC;
    impl Clock for FC {
        fn now_ms(&self) -> u64 {
            1
        }
    }
    struct FT;
    impl crate::mods::tx::TrashBin for FT {
        fn trash(&self, _p: &Path) -> ModsResult<()> {
            Ok(())
        }
    }

    fn setup(tag: &str) -> (PathBuf, PathBuf, TxRun<'static>, FR, FC, FT) {
        let base = std::env::temp_dir().join(format!(
            "sln-spf-test-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()
        ));
        let bin = base.join("bin");
        let ud = base.join("ud");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&ud).unwrap();
        // leak the fixture paths — tests are short-lived processes
        let ud2: &'static Path = Box::leak(ud.clone().into_boxed_path());
        let base2: &'static Path = Box::leak(base.clone().into_boxed_path());
        let run = TxRun {
            user_data: ud2,
            backup_volume_root: base2,
            game_running: Box::leak(Box::new(FR)),
            clock: Box::leak(Box::new(FC)),
            trash: Box::leak(Box::new(FT)),
            fault: &NoTxFault,
        };
        (base, bin, run, FR, FC, FT)
    }

    #[test]
    fn install_asi_toggle_remove_keeps_user_files() {
        let (base, bin, run, _, _, _) = setup("roundtrip");
        let game = base.join("game");
        let src = base.join("user-spf.asi");
        std::fs::write(&src, b"MZ-fake-asi-bytes").unwrap();
        let st = install(&run, &bin, &game, &src).unwrap();
        assert!(st.installed && st.enabled);
        assert_eq!(st.version, "unknown");
        let dep = asi_deploy_path(&bin);
        assert!(dep.is_file(), "deployed into Everlight/Plugins: {}", dep.display());
        // user files in the AuroraMods data dir
        let data = spf_data_dir(&game);
        let uf = data.join("spf.ini");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(&uf, b"[user]").unwrap();
        std::fs::write(data.join("logic.lua"), b"x").unwrap();
        // disable/enable roundtrip
        let st = set_enabled(&run, &bin, false).unwrap();
        assert!(st.installed && !st.enabled);
        assert!(dep.with_file_name("SPF.asi.disabled").is_file());
        let st = set_enabled(&run, &bin, true).unwrap();
        assert!(st.enabled);
        // remove keeps user file, drops logic.lua
        remove(&run, &bin, &game).unwrap();
        assert!(!dep.exists());
        assert!(uf.is_file(), "user file survives removal");
        assert!(!data.join("logic.lua").exists(), "non-user file removed");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn detect_absent() {
        let (base, bin, _r, _, _, _) = setup("absent");
        let st = detect(&bin);
        assert!(!st.installed && !st.enabled && !st.user_dir);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn install_zip_rejects_traversal_entry() {
        let (base, bin, run, _, _, _) = setup("zip-slip");
        let game = base.join("game");
        let zp = base.join("evil-spf.zip");
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opt = zip::write::SimpleFileOptions::default();
            zw.start_file("../SPF.asi", opt).unwrap();
            std::io::Write::write_all(&mut zw, b"evil").unwrap();
            zw.finish().unwrap();
        }
        let r = install(&run, &bin, &game, &zp);
        assert!(matches!(r, Err(ModsError::Unsafe(_))), "zip-slip rel must be rejected: {:?}", r);
        assert!(!asi_deploy_path(&bin).exists(), "nothing deployed on rejection");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn remove_does_not_traverse_windows_junction_in_spf_data_dir() {
        let (base, bin, run, _, _, _) = setup("junc-rm");
        let game = base.join("game");
        let outside = base.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("keep.txt"), b"keep").unwrap();
        let data = spf_data_dir(&game);
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("spf.ini"), b"[user]").unwrap();
        std::fs::write(data.join("logic.lua"), b"x").unwrap();
        let junc = data.join("ext_junc");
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

        remove(&run, &bin, &game).unwrap();

        assert!(outside.join("keep.txt").is_file(), "junction target content must be untouched");
        assert!(data.join("spf.ini").is_file(), "user file survives removal");
        assert!(!data.join("logic.lua").exists(), "non-user file removed");

        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&base);
    }
}
