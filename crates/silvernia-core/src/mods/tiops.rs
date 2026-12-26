//! The tI write actions: enable (`b`), disable/delete (`iA`), move folder (`He`),
//! recover (`BS`), and the action dispatch. Translated from Electron 1.7.6.11.
//! Every mutation goes through one run_tx per user-visible action (a loadout-scale
//! multi-mod operation is one tx per mod in Electron too — its rollback is a
//! best-effort reverse loop; ours is stronger but ends in the same trees).
use super::ti::*;
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct TiEnv<'a> {
    pub game: TiGame,
    pub library: PathBuf,
    pub run: TxRun<'a>,
}

impl<'a> TiEnv<'a> {
    pub fn new(game_root: &Path, library: PathBuf, run: TxRun<'a>) -> ModsResult<Self> {
        Ok(TiEnv { game: TiGame::new(game_root), library, run })
    }

    pub fn hot(&self) -> bool {
        self.game.hot_reload().unwrap_or(false)
    }

    pub fn deployed_root(&self) -> PathBuf {
        self.game.deployed_root(self.hot())
    }

    /// `x(C, false)` minimal: item record for one name from the library scan.
    pub fn find_item(&self, name: &str) -> ModsResult<(String, PathBuf)> {
        // returns (folder, library item dir)
        for folder in self.enum_folders() {
            let dir = inside(&self.library, &folder, name)?;
            if is_real_dir(&dir) {
                return Ok((folder, dir));
            }
        }
        Err(ModsError::Invalid("Không tìm thấy tệp mod gốc.".into()))
    }

    fn enum_folders(&self) -> Vec<String> {
        let mut out = vec![String::new()];
        if let Ok(rd) = std::fs::read_dir(&self.library) {
            for ent in rd.flatten() {
                if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                    let n = ent.file_name().to_string_lossy().to_string();
                    if !n.starts_with('.') {
                        out.push(n);
                    }
                }
            }
        }
        out
    }

    /// `b(name, known)` — enable. `known` carries (stem, folder) when the caller
    /// already validated (used by the anti-dither autoinstall path).
    pub fn enable(&self, name: &str, known: Option<(&str, &str)>) -> ModsResult<()> {
        let (folder, lib_dir) = match known {
            Some((_, f)) => (f.to_string(), inside(&self.library, f, name)?),
            None => self.find_item(name)?,
        };
        let files = collect_set(&lib_dir)?;
        let stem = files[0].file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        if !vi_valid_set(&files) || (known.is_some() && known.unwrap().0 != stem) {
            return Err(ModsError::Invalid("Tệp mod đã thay đổi. Hãy làm mới danh sách.".into()));
        }
        let h = self.deployed_root();
        let dep_dir = inside(&h, &folder, name)?;
        if known.is_none() {
            // stem-clash guard: another enabled mod or unmanaged copy with same stem
            if self.stem_clash(&stem, name)? {
                return Err(ModsError::Invalid("Đã có một tệp PAK trùng tên đang bật. Hãy tắt mod xung đột trước.".into()));
            }
        }
        if lexists(&dep_dir) {
            // already-present dir: only valid when it's the disabled copy of the
            // same content — then enabling is just the .disabled rename back.
            let pak = files.iter().find(|f| f.extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("pak")).unwrap_or(false)).unwrap();
            let disabled = dep_dir.join(format!("{}.disabled", pak.file_name().unwrap().to_string_lossy()));
            if lexists(&dep_dir.join(pak.file_name().unwrap())) || !deployed_matches(&files, &dep_dir, true, true) {
                return Err(ModsError::Invalid("Thư mục game đã có thư mục trùng tên hoặc bản sao đã đổi. Hãy kiểm tra trước.".into()));
            }
            let target = dep_dir.join(pak.file_name().unwrap());
            let ops = vec![FsOp::Move { from: disabled, to: target }];
            run_tx(&self.run, &ops, json!({"enable-restore": name}), json!({"kind": "enable", "name": name}))?;
            return Ok(());
        }
        if is_pure_pak(&files) {
            // pure pak -> hardlink/copy into SpLocalContent
            if lexists(&dep_dir) && deployed_matches(&files, &dep_dir, true, false) {
                let _ = std::fs::remove_dir_all(&dep_dir);
            }
            self.sp_ensure_plugin()?;
            let dst = self.game.sp_local_paks().join(files[0].file_name().unwrap());
            if lexists(&dst) && !pure_match(&self.game, &files[0]) {
                let _ = std::fs::remove_file(&dst);
            }
            if !dst.exists() {
                let sha = sha256_file(&files[0]).ok_or_else(|| ModsError::Io("hash failed".into()))?;
                let ops = vec![FsOp::CopyVerified { from: files[0].clone(), to: dst, sha256: sha }];
                run_tx(&self.run, &ops, json!({"enable-pure": name}), json!({"kind": "enable", "name": name}))?;
            }
            return Ok(());
        }
        // normal: copy the pak set (incl. preview/sidecar files? NO — Electron
        // copies only the pak-set files `j` from We: pak/ucas/utoc) into a temp
        // dir inside the game root and atomically renames it to the deployed dir.
        let mut ops = Vec::new();
        let staging = self.game.root.join(format!(".sp-enable-{}-{}", std::process::id(), name));
        for f in &files {
            let sha = sha256_file(f).ok_or_else(|| ModsError::Io("hash failed".into()))?;
            ops.push(FsOp::CopyVerified { from: f.clone(), to: staging.join(f.file_name().unwrap()), sha256: sha });
        }
        ops.push(FsOp::Move { from: staging, to: dep_dir });
        run_tx(&self.run, &ops, json!({"enable": name}), json!({"kind": "enable", "name": name}))?;
        Ok(())
    }

    fn sp_ensure_plugin(&self) -> ModsResult<()> {
        let paks = self.game.sp_local_paks();
        std::fs::create_dir_all(&paks)?;
        let plugin = self.game.sp_local_plugin();
        if !plugin.exists() {
            std::fs::write(&plugin, SP_LOCAL_PLUGIN_JSON)?;
        }
        Ok(())
    }

    fn stem_clash(&self, stem: &str, enabling: &str) -> ModsResult<bool> {
        // Electron: unmanaged copies with the stem OR enabled library items with
        // the stem. The mod itself is not excluded: enabling an already-enabled
        // mod errors on its own stem. Enabled state includes purepak matches in
        // SpLocalContent, so use the full scan logic.
        let _ = enabling;
        let stem_low = stem.to_lowercase();
        let gl = crate::game::GameLayout {
            root: self.game.root.clone(),
            exe: self.game.root.join("SilverPalaceClient.exe"),
            bin_dir: self.game.bin_dir.clone(),
            launcher: None,
        };
        let ctx = crate::readers::Ctx {
            user_data: self.run.user_data.to_path_buf(),
            game: Some(gl),
        };
        let items = crate::mods_scan::scan_library(&ctx);
        if items.iter().any(|it| it.enabled && it.stem.to_lowercase() == stem_low) {
            return Ok(true);
        }
        let unmanaged = crate::mods_scan::scan_unmanaged(&ctx, &items);
        for u in unmanaged {
            let ust = u.get("stem").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
            if ust == stem_low {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn enum_deployed_folders(&self, h: &Path) -> Vec<String> {
        let mut out = vec![String::new()];
        if let Ok(rd) = std::fs::read_dir(h) {
            for ent in rd.flatten() {
                if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                    let n = ent.file_name().to_string_lossy().to_string();
                    if !n.starts_with('.') {
                        out.push(n);
                    }
                }
            }
        }
        out
    }

    /// `iA(name, delete)` — disable or delete.
    pub fn disable_or_delete(&self, name: &str, delete: bool) -> ModsResult<()> {
        let (folder, lib_dir) = self.find_item(name)?;
        let files = collect_set(&lib_dir)?;
        if delete {
            // library dir must contain only the pak set + preview files
            let extra: Vec<_> = std::fs::read_dir(&lib_dir)
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| {
                            let n = e.file_name().to_string_lossy().to_lowercase();
                            !is_preview_name(&n) && !files.iter().any(|f| f.file_name().map(|x| x.to_string_lossy().to_lowercase()) == Some(n.clone()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            if extra.len() != 0 {
                // Electron: count of non-preview entries must equal the pak files count
                let count = std::fs::read_dir(&lib_dir)
                    .map(|rd| rd.flatten().filter(|e| !is_preview_name(&e.file_name().to_string_lossy())).count())
                    .unwrap_or(0);
                if count != files.len() {
                    return Err(ModsError::Invalid("Thư mục mod trong kho đang chứa tệp lạ. Hãy dọn dẹp thủ công trước.".into()));
                }
            }
        }
        let h = self.deployed_root();
        let dep_dir = inside(&h, &folder, name)?;
        let dep_exists = lexists(&dep_dir);
        let sp_dst = if is_pure_pak(&files) {
            Some(self.game.sp_local_paks().join(files[0].file_name().unwrap()))
        } else {
            None
        };
        let sp_on = sp_dst.as_ref().map(|p| p.is_file()).unwrap_or(false);
        if dep_exists && !deployed_matches(&files, &dep_dir, !delete, false) && !(delete && deployed_matches(&files, &dep_dir, false, true)) {
            return Err(ModsError::Invalid("Bản sao trong game đã thay đổi nên đã hủy thao tác gỡ.".into()));
        }
        let stem = files[0].file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let hot = self.hot();
        if dep_exists && hot && !delete && !is_bili_startup(&stem) {
            // Everlight fast path: rename pak -> pak.disabled
            let pak = files.iter().find(|f| f.extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("pak")).unwrap_or(false)).unwrap();
            let pf = dep_dir.join(pak.file_name().unwrap());
            let dis = dep_dir.join(format!("{}.disabled", pak.file_name().unwrap().to_string_lossy()));
            if lexists(&dis) {
                return Err(ModsError::Invalid("Đã có tệp tạm tắt trùng tên nên thao tác đã dừng lại.".into()));
            }
            let mut ops = vec![FsOp::Move { from: pf, to: dis }];
            if let (true, Some(sd)) = (sp_on, &sp_dst) {
                ops.push(FsOp::RemoveFile { path: sd.clone() });
            }
            run_tx(&self.run, &ops, json!({"disable": name}), json!({"kind": "disable", "name": name}))?;
            return Ok(());
        }
        // full removal path
        let mut ops = Vec::new();
        if delete {
            // library copy to the recycle bin FIRST (Electron order), then deployed removal
            ops.push(FsOp::Trash { path: lib_dir.clone() });
        }
        if dep_exists {
            // RemoveFile on dirs is non-recursive/empty-only in the tx engine,
            // so remove every contained file first, then the dir tree bottom-up.
            let mut files = Vec::new();
            collect_all_files(&dep_dir, &mut files);
            for f in files {
                ops.push(FsOp::RemoveFile { path: f });
            }
            let mut dirs = Vec::new();
            collect_all_dirs(&dep_dir, &mut dirs);
            dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
            for d in dirs {
                ops.push(FsOp::RemoveFile { path: d });
            }
        }
        if sp_on {
            ops.push(FsOp::RemoveFile { path: sp_dst.unwrap() });
        }
        if ops.is_empty() {
            return Ok(());
        }
        run_tx(&self.run, &ops, json!({"disable-delete": name, "delete": delete}), json!({"kind": if delete { "delete" } else { "disable" }, "name": name}))?;
        Ok(())
    }

    /// `He(name, targetFolder)` — move mod between group folders (library and,
    /// when deployed, the deployed copy too, with the deployed-content check).
    pub fn move_folder(&self, name: &str, target_folder: &str) -> ModsResult<()> {
        if !valid_folder_name(target_folder) {
            return Err(ModsError::Invalid("Tên thư mục nhóm không hợp lệ.".into()));
        }
        let (folder, lib_dir) = self.find_item(name)?;
        if folder == target_folder {
            return Ok(());
        }
        let h = self.deployed_root();
        let lib_target = inside(&self.library, target_folder, name)?;
        let dep_from = inside(&h, &folder, name)?;
        let dep_target = inside(&h, target_folder, name)?;
        if lexists(&lib_target) || lexists(&dep_target) {
            return Err(ModsError::Invalid(format!("Trong \"{}\" đã có mod trùng tên. Hãy kiểm tra trước.", target_folder)));
        }
        let files = collect_set(&lib_dir)?;
        let dep_exists = lexists(&dep_from);
        if dep_exists {
            // enabled iff deployed matches without .disabled; Electron: yi(fA, X, !0, !$.enabled)
            let enabled = is_real_dir(&dep_from) && vi_valid_set(&collect_set(&dep_from).unwrap_or_default());
            if !deployed_matches(&files, &dep_from, true, !enabled) {
                return Err(ModsError::Invalid("Bản sao trong game đã thay đổi. Hãy kiểm tra trước.".into()));
            }
        }
        let mut ops = vec![FsOp::Move { from: lib_dir.clone(), to: lib_target }];
        if dep_exists {
            ops.push(FsOp::Move { from: dep_from, to: dep_target });
        }
        run_tx(&self.run, &ops, json!({"move": name, "folder": target_folder}), json!({"kind": "move", "name": name}))?;
        // cleanup: rmdir empty group folders (best-effort, matches V())
        if !folder.is_empty() {
            let _ = std::fs::remove_dir(self.library.join(&folder));
            let _ = std::fs::remove_dir(h.join(&folder));
        }
        Ok(())
    }
}

fn collect_all_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                collect_all_files(&ent.path(), out);
            } else {
                out.push(ent.path());
            }
        }
    }
}

fn collect_all_dirs(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            if ent.file_type().map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false) {
                collect_all_dirs(&ent.path(), out);
                out.push(ent.path());
            }
        }
    }
    out.push(dir.to_path_buf());
}

pub fn valid_folder_name(t: &str) -> bool {
    // gn: empty allowed (root); otherwise plain non-empty name without separators
    if t.is_empty() {
        return true;
    }
    crate::mods_scan::valid_folder_name(t)
}

#[cfg(test)]
#[path = "tiops_tests.rs"]
mod tiops_tests;
