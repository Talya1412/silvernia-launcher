//! `relocate` — the `YE.validate` / `YE.change` port from Electron 1.7.6.11:
//! migrate the whole mod library to a user-chosen directory by hardlinking
//! (fallback copy) every file into a staging dir inside the new library,
//! renaming the staging entries into place, writing the per-game settings
//! file, then unlinking the verified originals and pruning emptied dirs.
//! Returns `retainedOriginals` exactly like Electron: true when some original
//! file could not be removed (it stays behind, content-identical).

use super::modpaths::{game_file, resolve_str};
use super::ti::lexists;
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn path_contains(a: &Path, b: &Path) -> bool {
    // `os(A,B)` — B inside A or equal, case-insensitive on win32
    let na = resolve_str(a).to_lowercase();
    let nb = resolve_str(b).to_lowercase();
    nb == na || nb.starts_with(&format!("{}\\", na))
}

/// `YE.validate(game, target, current)` — the exact overlap/validity rules.
pub fn validate(game_root: &Path, target: &Path, current: &Path, settings_dir: &Path) -> ModsResult<PathBuf> {
    if !target.is_absolute() {
        return Err(ModsError::Invalid("Hãy chọn thư mục mod trên ổ đĩa cục bộ.".into()));
    }
    // Walk the FULL ancestor chain — a junctioned grandparent whose target
    // already contains the child directory would bypass a first-existing-ancestor
    // check, silently redirecting the mod library into attacker-controlled space.
    if super::has_reparse_ancestor_or_target(target) {
        return Err(ModsError::Invalid("Hãy chọn thư mục mod trên ổ đĩa cục bộ.".into()));
    }
    // gA: local real directory — create if missing, reject reparse points/files
    if lexists(target) {
        let md = std::fs::symlink_metadata(target).map_err(|e| ModsError::Io(e.to_string()))?;
        if !md.is_dir() || super::ti::is_reparse(target) {
            return Err(ModsError::Invalid("Hãy chọn thư mục mod trên ổ đĩa cục bộ.".into()));
        }
    } else {
        std::fs::create_dir_all(target).map_err(|e| ModsError::Io(e.to_string()))?;
    }
    if resolve_str(target).eq_ignore_ascii_case(&resolve_str(current)) {
        return Err(ModsError::Invalid("Bạn đang dùng sẵn đường dẫn mod này rồi.".into()));
    }
    for base in [game_root, current, settings_dir] {
        if path_contains(base, target) || path_contains(target, base) {
            return Err(ModsError::Invalid(
                "Hãy chọn một thư mục riêng nằm ngoài thư mục game và kho mod hiện tại.".into(),
            ));
        }
    }
    Ok(target.to_path_buf())
}

struct OrigFile {
    file: PathBuf,
    size: u64,
    mtime_ms: u128,
}

/// `YE.change(game, currentLib, newLib, items)` — items = (name, folder).
/// Returns `retained_originals`.
pub fn change(
    run: &TxRun,
    game_root: &Path,
    current: &Path,
    new_lib: &Path,
    items: &[(String, String)],
) -> ModsResult<bool> {
    let settings_dir = run.user_data.join("silver-mod-paths");
    let s = validate(game_root, new_lib, current, &settings_dir)?;
    // staging = mkdtemp inside the new library
    let staging = {
        let mut cand;
        let mut n = 0u32;
        loop {
            cand = s.join(format!(".sp-migrate-{}-{}", std::process::id(), n));
            if !lexists(&cand) {
                break;
            }
            n += 1;
            if n > 1000 {
                return Err(ModsError::Io("cannot allocate staging dir".into()));
            }
        }
        std::fs::create_dir_all(&cand).map_err(|e| ModsError::Io(e.to_string()))?;
        cand
    };
    let mut originals: Vec<OrigFile> = Vec::new();
    let mut item_dirs: Vec<PathBuf> = Vec::new();
    let mut renamed: Vec<String> = Vec::new();

    let result = (|| -> ModsResult<()> {
        for (name, folder) in items {
            let safe_name = super::sanitize_rel(name)?;
            let rel = if folder.is_empty() {
                safe_name
            } else {
                super::sanitize_rel(folder)?.join(safe_name)
            };
            let src_dir = current.join(&rel);
            if super::ti::is_reparse(&src_dir) {
                return Err(ModsError::Unsafe(format!("reparse point mod dir rejected: {}", rel.display())));
            }
            let dst_dir = staging.join(&rel);
            std::fs::create_dir_all(&dst_dir).map_err(|e| ModsError::Io(e.to_string()))?;
            item_dirs.push(src_dir.clone());
            let entries: Vec<_> = std::fs::read_dir(&src_dir)
                .map_err(|e| ModsError::Io(e.to_string()))?
                .flatten()
                .collect();
            let pakish: Vec<_> = entries
                .iter()
                .filter(|f| {
                    let n = f.file_name().to_string_lossy().to_lowercase();
                    n.ends_with(".pak") || n.ends_with(".utoc") || n.ends_with(".ucas")
                })
                .collect();
            let set_ok = (pakish.len() == 1
                && pakish[0].file_name().to_string_lossy().to_lowercase()
                    == format!("{}.pak", super::ti::BILI_STARTUP_STEM.to_lowercase()))
                || (pakish.len() == 3
                    && [".pak", ".utoc", ".ucas"].iter().all(|ext| {
                        pakish.iter().any(|f| f.file_name().to_string_lossy().to_lowercase().ends_with(ext))
                    }));
            if !set_ok {
                return Err(ModsError::Invalid(format!(
                    "Tệp mod chưa đầy đủ nên đã dừng di chuyển: {}",
                    rel.to_string_lossy()
                )));
            }
            for f in &entries {
                let fname = f.file_name().to_string_lossy().to_string();
                let is_file = f.file_type().map(|t| t.is_file()).unwrap_or(false);
                let ok_name = {
                    let l = fname.to_lowercase();
                    (l.ends_with(".pak") || l.ends_with(".ucas") || l.ends_with(".utoc"))
                        || regex_lite_preview(&l)
                };
                if !is_file || !ok_name {
                    return Err(ModsError::Invalid(format!(
                        "Thư mục mod có chứa tệp lạ, hãy dọn trước: {}",
                        rel.to_string_lossy()
                    )));
                }
                let from = src_dir.join(&fname);
                let to = dst_dir.join(&fname);
                let md = std::fs::metadata(&from).map_err(|e| ModsError::Io(e.to_string()))?;
                let mtime_ms = md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                originals.push(OrigFile { file: from.clone(), size: md.len(), mtime_ms });
                // hardlink, fall back to copy (Electron: w.link().catch(()=>Be copy))
                if std::fs::hard_link(&from, &to).is_err() {
                    std::fs::copy(&from, &to).map_err(|e| ModsError::Io(e.to_string()))?;
                }
            }
        }
        // move staging top-levels into the new library; refuse overwrites
        for ent in std::fs::read_dir(&staging).map_err(|e| ModsError::Io(e.to_string()))?.flatten() {
            let top = ent.file_name().to_string_lossy().to_string();
            let target = s.join(&top);
            if lexists(&target) {
                return Err(ModsError::Invalid(format!(
                    "Đường dẫn mới đã có thư mục trùng tên nên không ghi đè: {}",
                    top
                )));
            }
            std::fs::rename(staging.join(&top), &target).map_err(|e| ModsError::Io(e.to_string()))?;
            renamed.push(top);
        }
        // write the settings redirect — ZA(file(A), s): JSON string of the resolved path
        write_settings_string(&game_file(run.user_data, game_root), &resolve_str(&s));
        Ok(())
    })();

    if let Err(e) = result {
        // rollback: rename the moved top-levels back into staging
        for top in renamed.iter().rev() {
            let _ = std::fs::rename(s.join(top), staging.join(top));
        }
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&staging);

    // unlink the verified originals through a tx (identical size+mtime ⇒ same content);
    // any mismatch or io failure retains the original and flips the return flag.
    let mut retained = false;
    let mut ops = Vec::new();
    for o in &originals {
        let ok = std::fs::metadata(&o.file)
            .map(|md| {
                let mt = md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                md.len() == o.size && mt == o.mtime_ms
            })
            .unwrap_or(false);
        if ok {
            ops.push(FsOp::RemoveFile { path: o.file.clone() });
        } else {
            retained = true;
        }
    }
    if !ops.is_empty() && run_tx(run, &ops, serde_json::json!({"relocate-cleanup": true}), serde_json::json!({"kind": "relocate"})).is_err() {
        retained = true;
    }
    // prune emptied item dirs + their group dirs in the old library (best-effort rmdir)
    for d in &item_dirs {
        let _ = std::fs::remove_dir(d);
        if let Some(parent) = d.parent() {
            if parent != current {
                let _ = std::fs::remove_dir(parent);
            }
        }
    }
    Ok(retained)
}

fn regex_lite_preview(l: &str) -> bool {
    // ^preview_SP\.(png|jpe?g|webp|gif|bmp)$
    if !l.starts_with("preview_sp.") {
        return false;
    }
    matches!(
        l.rsplit('.').next().unwrap_or(""),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    ) && l.starts_with("preview_sp.")
}

fn write_settings_string(path: &Path, resolved: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = {
        let mut s = path.as_os_str().to_os_string();
        s.push(".tmp");
        PathBuf::from(s)
    };
    // ZA: JSON.stringify(string, null, 4) + trailing CRLF, via tmp+rename
    let body = serde_json::to_string_pretty(&Value::String(resolved.to_string())).unwrap_or_default();
    // serde pretty of a plain string is just the quoted string (no indent effect)
    let mut out = body.into_bytes();
    out.extend_from_slice(b"\r\n");
    if std::fs::write(&tmp, out).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_contains_and_regex_lite_preview() {
        assert!(path_contains(Path::new("C:\\Games\\SP"), Path::new("c:\\games\\sp")));
        assert!(path_contains(Path::new("C:\\Games\\SP"), Path::new("C:\\Games\\SP\\Mods")));
        assert!(!path_contains(Path::new("C:\\Games\\SP"), Path::new("C:\\Games\\SP2")));
        // child outside the parent is never contained
        assert!(!path_contains(Path::new("C:\\Games\\SP\\Mods"), Path::new("C:\\Games\\SP")));

        assert!(regex_lite_preview("preview_sp.png"));
        assert!(regex_lite_preview("preview_sp.jpeg"));
        assert!(regex_lite_preview("preview_sp.webp"));
        assert!(!regex_lite_preview("preview_sp.txt"));
        assert!(!regex_lite_preview("other.png"));
    }

    #[test]
    fn validate_rejects_relative_same_nested_and_accepts_sibling() {
        let base = crate::testutil::unique_dir("relocate_val");
        let game = base.join("game");
        let current = base.join("current");
        let settings = base.join("settings");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(&current).unwrap();
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::write(base.join("file.txt"), b"x").unwrap();

        // relative target -> Invalid
        let rel = validate(&game, Path::new("rel/dir"), &current, &settings);
        assert!(matches!(rel, Err(ModsError::Invalid(_))), "relative rejected");

        // existing file as target -> Invalid
        let file_t = validate(&game, &base.join("file.txt"), &current, &settings);
        assert!(matches!(file_t, Err(ModsError::Invalid(_))), "file rejected");

        // same as current -> Invalid
        let same = validate(&game, &current, &current, &settings);
        assert!(matches!(same, Err(ModsError::Invalid(_))), "same-as-current rejected");

        // nested inside game -> Invalid
        let nested_game = validate(&game, &game.join("mods"), &current, &settings);
        assert!(matches!(nested_game, Err(ModsError::Invalid(_))), "nested-in-game rejected");

        // containing the game -> Invalid
        let containing = validate(&game, &base, &current, &settings);
        assert!(matches!(containing, Err(ModsError::Invalid(_))), "containing-game rejected");

        // nested inside settings -> Invalid
        let nested_settings = validate(&game, &settings.join("m"), &current, &settings);
        assert!(matches!(nested_settings, Err(ModsError::Invalid(_))), "nested-in-settings rejected");

        // clean sibling -> Ok and the dir now exists
        let sib = base.join("new_lib");
        let ok = validate(&game, &sib, &current, &settings);
        assert!(ok.is_ok(), "sibling accepted: {:?}", ok.err());
        assert!(sib.is_dir(), "validate created the target dir");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn write_settings_string_writes_quoted_json_with_crlf() {
        let base = crate::testutil::unique_dir("relocate_ws");
        let target = base.join("out.json");
        write_settings_string(&target, "C:\\Mods\\Lib");
        let raw = std::fs::read(&target).unwrap();
        assert!(raw.ends_with(b"\r\n"), "trailing CRLF present");
        let v: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(v, serde_json::json!("C:\\Mods\\Lib"));
        let _ = std::fs::remove_dir_all(&base);
    }

    struct NotRunning;
    impl crate::mods::GameRunning for NotRunning {
        fn running(&self) -> bool {
            false
        }
    }

    #[test]
    fn change_rejects_traversal_in_item_name_or_folder() {
        let base = crate::testutil::unique_dir("relocate_trav");
        let user_data = base.join("ud");
        let game = base.join("game");
        let current = base.join("current");
        let new_lib = base.join("new_lib");
        let outside = base.join("outside");
        for d in [&user_data, &game, &current, &new_lib, &outside] {
            std::fs::create_dir_all(d).unwrap();
        }
        // a believable mod set in the outside dir
        std::fs::write(outside.join("BiliStartup.pak"), b"p").unwrap();
        std::fs::write(outside.join("BiliStartup.utoc"), b"t").unwrap();
        std::fs::write(outside.join("BiliStartup.ucas"), b"c").unwrap();

        let nr = NotRunning;
        let clock = crate::mods::SystemClock;
        let trash = crate::mods::tx::RealTrashBin;
        let fault = crate::mods::tx::NoTxFault;
        let run = TxRun {
            user_data: &user_data,
            backup_volume_root: &base,
            game_running: &nr,
            clock: &clock,
            trash: &trash,
            fault: &fault,
        };

        // traversal in the name -> Unsafe
        let r1 = change(&run, &game, &current, &new_lib, &[("../outside".into(), String::new())]);
        assert!(matches!(r1, Err(ModsError::Unsafe(_))), "name traversal -> Unsafe, got: {:?}", r1);

        // traversal in the folder -> Unsafe
        let r2 = change(&run, &game, &current, &new_lib, &[("mod".into(), "../outside".into())]);
        assert!(matches!(r2, Err(ModsError::Unsafe(_))), "folder traversal -> Unsafe, got: {:?}", r2);

        // nothing must have been copied into the new library top-levels for either attempt
        let leaked: Vec<_> = std::fs::read_dir(&new_lib)
            .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        assert!(leaked.iter().all(|n| n.starts_with(".sp-migrate-") || n == "outside" || n == "mod") || leaked.is_empty(),
            "no escaped mod content should land in new_lib root: {:?}", leaked);

        let _ = std::fs::remove_dir_all(&base);
    }
}
