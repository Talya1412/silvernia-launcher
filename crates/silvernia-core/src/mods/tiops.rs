//! The tI write actions: enable (`b`), disable/delete (`iA`), move folder (`He`),
//! recover (`BS`), and the action dispatch. Translated from Electron 1.7.6.11.
//! Every mutation goes through one run_tx per user-visible action (a loadout-scale
//! multi-mod operation is one tx per mod in Electron too — its rollback is a
//! best-effort reverse loop; ours is stronger but ends in the same trees).
use super::ti::*;
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use serde_json::json;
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

    pub fn game_root(&self) -> &Path {
        &self.game.root
    }

    pub fn library_path(&self) -> &Path {
        &self.library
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
            // pure pak -> hardlink/copy into SpLocalContent; the stale-copy
            // removals are ops inside the same journaled tx.
            self.sp_ensure_plugin()?;
            let dst = self.game.sp_local_paks().join(files[0].file_name().unwrap());
            let mut ops: Vec<FsOp> = Vec::new();
            if lexists(&dep_dir) && deployed_matches(&files, &dep_dir, true, false) {
                let mut df = Vec::new();
                collect_all_files(&dep_dir, &mut df);
                for f in df {
                    ops.push(FsOp::RemoveFile { path: f });
                }
                let mut dd = Vec::new();
                collect_all_dirs(&dep_dir, &mut dd);
                dd.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
                for d in dd {
                    ops.push(FsOp::RemoveFile { path: d });
                }
            }
            if lexists(&dst) && !pure_match(&self.game, &files[0]) {
                ops.push(FsOp::RemoveFile { path: dst.clone() });
            }
            if (!dst.exists() || !ops.is_empty()) && !pure_match(&self.game, &files[0]) {
                let sha = sha256_file(&files[0]).ok_or_else(|| ModsError::Io("hash failed".into()))?;
                ops.push(FsOp::CopyVerified { from: files[0].clone(), to: dst, sha256: sha });
            }
            if !ops.is_empty() {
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

    pub fn stem_clash(&self, stem: &str, enabling: &str) -> ModsResult<bool> {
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

    #[allow(dead_code)] // kept for parity with Electron's folder enumerator; unused in the Rust port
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
            if !extra.is_empty() {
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


    // ---------- preset / exclusive-toggle (`Fr` resolution + rollback journal) ----------

    /// scan the current items + unmanaged exactly as the dispatch's x() does.
    fn scan_state(&self) -> (Vec<serde_json::Value>, Vec<serde_json::Value>) {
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
        let items: Vec<serde_json::Value> = crate::mods_scan::scan_library(&ctx)
            .into_iter()
            .map(|it| {
                json!({
                    "name": it.name,
                    "stem": it.stem,
                    "folder": it.folder,
                    "enabled": it.enabled,
                })
            })
            .collect();
        let unmanaged = crate::mods_scan::scan_unmanaged(&ctx, &crate::mods_scan::scan_library(&ctx));
        (items, unmanaged)
    }

    /// `Fr` — resolve the desired enabled set into on/off/missing/conflicts.
    fn fr_resolve(
        desired: &[String],
        items: &[serde_json::Value],
        unmanaged: &[serde_json::Value],
    ) -> (Vec<String>, Vec<String>, Vec<serde_json::Value>, Vec<serde_json::Value>) {
        let mut missing = Vec::new();
        let mut conflicts = Vec::new();
        let mut unmanaged_stems: std::collections::HashSet<String> = unmanaged
            .iter()
            .filter_map(|u| u.get("stem").and_then(|x| x.as_str()).map(|s| s.to_lowercase()))
            .collect();
        let desired_set: std::collections::HashSet<&str> = desired.iter().map(|s| s.as_str()).collect();
        for name in desired {
            let item = items.iter().find(|it| it.get("name").and_then(|x| x.as_str()) == Some(name));
            match item {
                None => missing.push(name.clone()),
                Some(it) => {
                    let stem = it.get("stem").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                    if unmanaged_stems.contains(&stem) {
                        conflicts.push(name.clone());
                    }
                    unmanaged_stems.insert(stem);
                }
            }
        }
        let on: Vec<serde_json::Value> = items
            .iter()
            .filter(|it| {
                !it.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false)
                    && desired_set.contains(it.get("name").and_then(|x| x.as_str()).unwrap_or(""))
            })
            .cloned()
            .collect();
        let off: Vec<serde_json::Value> = items
            .iter()
            .filter(|it| {
                it.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false)
                    && !desired_set.contains(it.get("name").and_then(|x| x.as_str()).unwrap_or(""))
            })
            .cloned()
            .collect();
        (missing, conflicts, on, off)
    }

    /// preset/exclusive apply: validation + verification + apply with compensating rollback.
    /// `desired` = the exact enabled-set wanted afterwards.
    pub fn apply_preset(&self, desired: &[String]) -> ModsResult<Vec<String>> {
        let (items, unmanaged) = self.scan_state();
        let (missing, conflicts, on, off) = Self::fr_resolve(desired, &items, &unmanaged);
        if !missing.is_empty() {
            return Err(ModsError::Invalid(format!("Thiếu mod: {}", missing.join(", "))));
        }
        if !conflicts.is_empty() {
            return Err(ModsError::Invalid(format!("Xung đột tệp PAK trùng tên: {}", conflicts.join(", "))));
        }
        // every off-candidate's deployed copy must be unchanged (or a purepak match)
        for it in &off {
            let name = it.get("name").and_then(|x| x.as_str()).unwrap_or("");
            let (_f, lib_dir) = self.find_item(name)?;
            let files = collect_set(&lib_dir)?;
            let dep = inside(&self.deployed_root(), it.get("folder").and_then(|x| x.as_str()).unwrap_or(""), name)?;
            let pure_ok = is_pure_pak(&files) && pure_match(&self.game, &files[0]);
            if !deployed_matches(&files, &dep, true, false) && !pure_ok {
                return Err(ModsError::Invalid(format!("Bản sao trong game đã thay đổi: {}", name)));
            }
        }
        // apply with a compensating journal (Electron's oA closure stack, reversed)
        let mut undo: Vec<(String, bool, String)> = Vec::new(); // (name, re-enable?, folder)
        let result = (|| -> ModsResult<()> {
            for it in &off {
                let name = it.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let folder = it.get("folder").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let _stem = it.get("stem").and_then(|x| x.as_str()).unwrap_or("").to_string();
                self.disable_or_delete(&name, false)?;
                undo.push((name, true, folder));
            }
            for it in &on {
                let name = it.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let folder = it.get("folder").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let stem = it.get("stem").and_then(|x| x.as_str()).unwrap_or("").to_string();
                self.enable(&name, Some((&stem, &folder)))
                    .or_else(|e| {
                        // fall back to the unhinted path when the stem hint mismatches a renamed set
                        if matches!(e, ModsError::Invalid(_)) {
                            self.enable(&name, None)
                        } else {
                            Err(e)
                        }
                    })?;
                undo.push((name, false, folder));
            }
            Ok(())
        })();
        if let Err(e) = result {
            let mut failures = Vec::new();
            for (name, reenable, _folder) in undo.iter().rev() {
                let r = if *reenable {
                    self.enable(name, None)
                } else {
                    self.disable_or_delete(name, false)
                };
                if let Err(x) = r {
                    failures.push(format!("{}", x));
                }
            }
            if !failures.is_empty() {
                return Err(ModsError::Invalid(format!(
                    "Một số mod chưa hoàn nguyên được, hãy kiểm tra mục Mod: {}",
                    failures.join(", ")
                )));
            }
            return Err(e);
        }
        // final verification: the enabled set must equal the desired set exactly
        let (items2, unmanaged2) = self.scan_state();
        let (m2, c2, on2, off2) = Self::fr_resolve(desired, &items2, &unmanaged2);
        if !m2.is_empty() || !c2.is_empty() || !on2.is_empty() || !off2.is_empty() {
            return Err(ModsError::Invalid("Danh sách mod sau khi áp dụng không khớp.".into()));
        }
        // bilibili manual-off marker: write when a startup script got disabled,
        // remove when one got enabled (k && he(stem) in Electron)
        if crate::mods::ti::is_bili_platform(&self.game.root) {
            let marker = self.game.root.join(crate::mods::ti::BILI_MANUAL_OFF_MARKER);
            let off_has_startup = off.iter().any(|it| crate::mods::ti::is_bili_startup(it.get("stem").and_then(|x| x.as_str()).unwrap_or("")));
            let on_has_startup = on.iter().any(|it| crate::mods::ti::is_bili_startup(it.get("stem").and_then(|x| x.as_str()).unwrap_or("")));
            if off_has_startup {
                let _ = crate::writes::engine::atomic_write(&marker, b"manual-off");
            }
            if on_has_startup && !super::has_reparse_ancestor_or_target(&marker) {
                let _ = std::fs::remove_file(&marker);
            }
        }
        Ok(off.iter().filter_map(|it| it.get("name").and_then(|x| x.as_str()).map(String::from)).collect())
    }

    /// `BS` — recover: re-import the deployed copy back into the library through
    /// the standard import pipeline (single pak-set enforced, as in Electron).
    pub fn recover(&self, folder: &str, name: &str) -> ModsResult<()> {
        let h = self.deployed_root();
        let dep = inside(&h, folder, name)?;
        if !lexists(&dep) {
            return Err(ModsError::Invalid(
                "Bản sao trong game đã đổi hoặc kho đã có tệp trùng tên. Hãy làm mới để kiểm tra.".into(),
            ));
        }
        let files = collect_set(&dep)?;
        if !vi_valid_set(&files) {
            return Err(ModsError::Invalid(
                "Thư mục này chứa nhiều bộ mod khác nhau. Hãy tách riêng rồi nhập từng bộ.".into(),
            ));
        }
        // target must be free in both library and deployed tree (library side checked here)
        let lib_target = inside(&self.library, folder, name)?;
        if lexists(&lib_target) {
            return Err(ModsError::Invalid(
                "Bản sao trong game đã đổi hoặc kho đã có tệp trùng tên. Hãy làm mới để kiểm tra.".into(),
            ));
        }
        // copy the pak-set files (+preview handled by import pipeline semantics: strip .disabled)
        let mut ops = Vec::new();
        for f in &files {
            let base = f.file_name().unwrap().to_string_lossy().replace(".disabled", "");
            let sha = sha256_file(f).ok_or_else(|| ModsError::Io("hash failed".into()))?;
            ops.push(FsOp::CopyVerified {
                from: f.clone(),
                to: lib_target.join(&base),
                sha256: sha,
            });
        }
        run_tx(&self.run, &ops, json!({"recover": name}), json!({"kind": "recover", "name": name}))?;
        Ok(())
    }

}

fn collect_all_files(dir: &Path, out: &mut Vec<PathBuf>) {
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
                let ft = match ent.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let p = ent.path();
                // never follow a junction/symlink: a crafted library/deployed tree
                // must not loop the walk or escape outside it.
                if ft.is_symlink() || is_reparse(&p) {
                    continue;
                }
                if ft.is_dir() {
                    if depth < MAX_DEPTH {
                        stack.push((p, depth + 1));
                    }
                } else if ft.is_file() {
                    out.push(p);
                }
            }
        }
    }
}

fn collect_all_dirs(dir: &Path, out: &mut Vec<PathBuf>) {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    if is_reparse(dir) {
        return;
    }
    let mut subdirs: Vec<PathBuf> = Vec::new();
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
                let ft = match ent.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let p = ent.path();
                // never descend into or enqueue a junction/symlink for deletion
                if ft.is_symlink() || is_reparse(&p) {
                    continue;
                }
                if ft.is_dir() {
                    subdirs.push(p.clone());
                    if depth < MAX_DEPTH {
                        stack.push((p, depth + 1));
                    }
                }
            }
        }
    }
    // post-order contract preserved: deepest children before parents, root last.
    subdirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    out.extend(subdirs);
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
