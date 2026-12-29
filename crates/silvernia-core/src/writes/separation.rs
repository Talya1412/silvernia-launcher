//! Explicit, reversible migration of verified CLASSIC-loader deployments into
//! the separate `SilverniaMods` folder. No renderer-supplied filesystem path is
//! ever used; IPC supplies only an action, the client-visible game identity for
//! stale-state detection, and a preflight token. Hot/AutoReload installations
//! and binary patching are deliberately unsupported.

use super::engine::{err_envelope, mods_err, WriteEnv};
use crate::mods::tx::FsOp;
use crate::mods::{everlight as ev, Clock};
use crate::mods_scan;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

const TARGET_FOLDER: &str = "SilverniaMods";
const SOURCE: &str = "SilverPalaceMods";
const MAX_CONFIG: u64 = 262144;
const MAX_DIRS: usize = 2048;
const MAX_FILES: usize = 10000;
const MAX_DEPTH: usize = 24;

fn coded(code: &str, vi: &str) -> Value {
    err_envelope(code, vi, vi)
}

fn normalize_identity(p: &Path) -> String {
    p.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn identity_matches(env: &WriteEnv, req: &Value) -> bool {
    let Some(game) = env.game.as_ref() else {
        return false;
    };
    let Some(expected) = req.get("expectedRoot").and_then(|v| v.as_str()) else {
        return false;
    };
    normalize_identity(Path::new(expected)) == normalize_identity(&game.root)
}

// Strict ancestor/target guard: separation must never traverse a junction or
// symlink, including when the normally trusted game/library roots are involved.
fn guarded_metadata(path: &Path) -> Result<fs::Metadata, ()> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(());
    }
    let mut result = None;
    for p in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let m = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(()),
            Err(_) => return Err(()),
        };
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if m.file_attributes() & 0x400 != 0 {
                return Err(());
            }
        }
        if m.is_symlink() || (!m.is_file() && !m.is_dir()) {
            return Err(());
        }
        result = Some(m);
    }
    result.ok_or(())
}

fn sha256_file(path: &Path) -> Result<String, ()> {
    guarded_metadata(path)?.is_file().then_some(()).ok_or(())?;
    crate::status::sha256_file_strict(path).map_err(|_| ())
}

fn join_rel(base: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() {
        return Some(base.to_path_buf());
    }
    let mut out = base.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.contains('\\')
            || part.contains(':')
        {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

fn rel_string(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for c in path.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str()?.to_string()),
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

struct ConfigState {
    raw: Vec<u8>,
    folder: String,
    line_start: usize,
    line_end: usize,
    hash: String,
}

fn read_config(path: &Path) -> Result<ConfigState, &'static str> {
    let m = guarded_metadata(path).map_err(|_| "unsafePath")?;
    if !m.is_file() || m.len() > MAX_CONFIG {
        return Err("unsupportedConfig");
    }
    let raw = fs::read(path).map_err(|_| "unreadableConfig")?;
    let mut found: Option<(String, usize, usize)> = None;
    let mut pos = 0usize;
    while pos <= raw.len() {
        let end = raw[pos..]
            .iter()
            .position(|b| *b == b'\n')
            .map(|n| pos + n)
            .unwrap_or(raw.len());
        let logical_end = if end > pos && raw[end - 1] == b'\r' {
            end - 1
        } else {
            end
        };
        let line = &raw[pos..logical_end];
        if let Some(value) = line.strip_prefix(b"Folder = ") {
            if value.iter().any(|b| *b < 0x20 || *b > 0x7e) {
                return Err("unsupportedConfig");
            }
            let folder = String::from_utf8_lossy(value).to_string();
            if found.is_some() {
                return Err("unsupportedConfig");
            }
            found = Some((folder, pos, logical_end));
        }
        if end == raw.len() {
            break;
        }
        pos = end + 1;
    }
    let Some((folder, line_start, line_end)) = found else {
        return Err("unsupportedConfig");
    };
    if folder != TARGET_FOLDER && folder != SOURCE {
        return Err("unsupportedConfig");
    }
    Ok(ConfigState {
        hash: crate::status::sha256_bytes(&raw),
        raw,
        folder,
        line_start,
        line_end,
    })
}

fn replace_folder_line(state: &ConfigState, replacement: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(state.raw.len() + replacement.len());
    out.extend_from_slice(&state.raw[..state.line_start]);
    out.extend_from_slice(b"Folder = ");
    out.extend_from_slice(replacement.as_bytes());
    out.extend_from_slice(&state.raw[state.line_end..]);
    out
}

fn config_path(bin: &Path) -> PathBuf {
    bin.join(ev::SIG_TARGET)
}

pub fn separated(root: &Path) -> bool {
    let sig = config_path(&root.join("SilverPalace/Binaries/Win64"));
    read_config(&sig).is_ok_and(|c| c.folder == TARGET_FOLDER)
}

fn classic_loader_verified(root: &Path, bin: &Path, config: &ConfigState) -> bool {
    if ev::manifest_state(&bin.join("Everlight")) != Some("current")
        || ev::hot_enabled(root).unwrap_or(true)
        || ev::autoreload_present(bin)
        || bin.join("ModLoader").exists()
        || bin.join("ue4ss").exists()
    {
        return false;
    }
    ev::file_table(root, bin, false)
        .into_iter()
        .all(|(rel, path)| {
            let name = format!("mod-loader/{rel}");
            let Some(expected) = include_str!("../../../../tools/silver-manifest.sha256")
                .lines()
                .filter_map(|line| line.split_once("  "))
                .find_map(|(hash, file)| (file == name).then_some(hash))
            else {
                return false;
            };
            if rel == ev::SIG_TARGET {
                crate::status::sha256_bytes(&replace_folder_line(config, SOURCE)) == expected
            } else {
                sha256_file(&path).is_ok_and(|hash| hash == expected)
            }
        })
}

fn empty_or_absent(dir: &Path) -> bool {
    !crate::mods::has_reparse_ancestor_or_target(dir)
        && (matches!(dir.try_exists(), Ok(false))
            || fs::read_dir(dir).is_ok_and(|mut it| it.next().is_none()))
}

#[derive(Clone)]
struct Deployment {
    rel: String,
    files: BTreeMap<String, String>,
}

#[derive(Default)]
struct Scan {
    eligible: Vec<Deployment>,
    counts: BTreeMap<&'static str, usize>,
    truncated: bool,
}

impl Scan {
    fn bump(&mut self, key: &'static str) {
        *self.counts.entry(key).or_insert(0) += 1;
    }
}

fn strict_library_match(
    lib_dir: &Path,
    files: &BTreeMap<String, (PathBuf, String)>,
) -> Result<bool, ()> {
    if matches!(lib_dir.try_exists(), Ok(false)) {
        return Ok(false);
    }
    let m = guarded_metadata(lib_dir)?;
    if !m.is_dir() {
        return Ok(false);
    }
    let mut library_files = BTreeMap::new();
    for entry in fs::read_dir(lib_dir).map_err(|_| ())? {
        let path = entry.map_err(|_| ())?.path();
        let meta = guarded_metadata(&path)?;
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(())?
            .to_string();
        if meta.is_file()
            && matches!(
                name.as_str(),
                "preview_SP.jpg" | "preview_SP.png" | "preview_SP.webp"
            )
        {
            continue;
        }
        if !meta.is_file() {
            return Ok(false);
        }
        library_files.insert(name, sha256_file(&path)?);
    }
    if library_files.len() != files.len() {
        return Ok(false);
    }
    for (name, (_, hash)) in files {
        if library_files.get(name) != Some(hash) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn scan_deployed(source: &Path, library: &Path) -> Result<Scan, &'static str> {
    let mut scan = Scan::default();
    if guarded_metadata(source)
        .map(|m| !m.is_dir())
        .unwrap_or(true)
    {
        return Ok(scan);
    }
    if guarded_metadata(library)
        .map(|m| !m.is_dir())
        .unwrap_or(true)
    {
        return Err("library");
    }
    let mut stack = vec![(source.to_path_buf(), PathBuf::new(), 0usize)];
    let mut dirs = 0usize;
    let mut files_seen = 0usize;
    while let Some((dir, rel, depth)) = stack.pop() {
        dirs += 1;
        if dirs > MAX_DIRS || depth > MAX_DEPTH {
            scan.truncated = true;
            scan.bump("ambiguous");
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(_) => {
                scan.bump("unreadable");
                continue;
            }
        };
        let mut groups: BTreeMap<String, BTreeMap<String, (PathBuf, String)>> = BTreeMap::new();
        let mut children = Vec::new();
        let mut foreign = false;
        let mut unreadable = false;
        for entry in entries {
            let Ok(entry) = entry else {
                unreadable = true;
                continue;
            };
            let path = entry.path();
            let Ok(meta) = guarded_metadata(&path) else {
                unreadable = true;
                continue;
            };
            let Some(name) = path
                .file_name()
                .and_then(|s| s.to_str())
                .map(str::to_string)
            else {
                unreadable = true;
                continue;
            };
            if meta.is_dir() {
                children.push((path, name));
            } else if meta.is_file()
                && path.extension().and_then(|s| s.to_str()).is_some_and(|e| {
                    matches!(e.to_ascii_lowercase().as_str(), "pak" | "utoc" | "ucas")
                })
            {
                files_seen += 1;
                if files_seen > MAX_FILES {
                    scan.truncated = true;
                    foreign = true;
                    continue;
                }
                let Some(stem) = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(|s| s.to_lowercase())
                else {
                    unreadable = true;
                    continue;
                };
                let Ok(hash) = sha256_file(&path) else {
                    unreadable = true;
                    continue;
                };
                groups.entry(stem).or_default().insert(name, (path, hash));
            } else {
                foreign = true;
            }
        }
        if unreadable {
            scan.bump("unreadable");
            continue;
        }
        if groups.is_empty() {
            for (child, name) in children {
                let mut next = rel.clone();
                next.push(name);
                stack.push((child, next, depth + 1));
            }
            continue;
        }
        if groups.len() != 1 || foreign || !children.is_empty() || rel.as_os_str().is_empty() {
            scan.bump("invalid");
            continue;
        }
        let Some(rel_text) = rel_string(&rel) else {
            scan.bump("invalid");
            continue;
        };
        let files = groups.into_values().next().unwrap_or_default();
        let file_paths: Vec<PathBuf> = files.values().map(|(p, _)| p.clone()).collect();
        if file_paths.len() == 2 || !mods_scan::vi_valid(&file_paths) {
            scan.bump("invalid");
            continue;
        }
        let Some(lib_dir) = join_rel(library, &rel_text) else {
            scan.bump("invalid");
            continue;
        };
        match strict_library_match(&lib_dir, &files) {
            Ok(true) => {
                scan.eligible.push(Deployment {
                    rel: rel_text,
                    files: files.into_iter().map(|(n, (_, h))| (n, h)).collect(),
                });
                scan.bump("verified");
            }
            Ok(false) => scan.bump(if lib_dir.exists() {
                "changed"
            } else {
                "unmatched"
            }),
            Err(()) => scan.bump("unreadable"),
        }
    }
    scan.eligible.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(scan)
}

fn scan_token_material(scan: &Scan) -> String {
    let rows: Vec<Value> = scan
        .eligible
        .iter()
        .map(|d| json!({"rel":d.rel,"files":d.files}))
        .collect();
    serde_json::to_string(&rows).unwrap_or_default()
}

fn separation_key(root: &Path) -> String {
    crate::mods::modpaths::de_hash(&normalize_identity(root))
}

fn manifest_file(env: &WriteEnv, root: &Path) -> PathBuf {
    env.user_data
        .join("silvernia-separation")
        .join(format!("{}.json", separation_key(root)))
}

fn validate_manifest(value: &Value, key: &str) -> Result<Value, &'static str> {
    if value.get("schema").and_then(|v| v.as_u64()) != Some(1)
        || value.get("kind").and_then(|v| v.as_str()) != Some("silvernia-separation")
        || value.get("gameKey").and_then(|v| v.as_str()) != Some(key)
        || value.get("targetFolder").and_then(|v| v.as_str()) != Some(TARGET_FOLDER)
    {
        return Err("manifest");
    }
    let source = value
        .get("sourceFolder")
        .and_then(|v| v.as_str())
        .ok_or("manifest")?;
    if source != SOURCE {
        return Err("manifest");
    }
    let entries = value
        .get("entries")
        .and_then(|v| v.as_array())
        .ok_or("manifest")?;
    if entries.is_empty() || entries.len() > MAX_DIRS {
        return Err("manifest");
    }
    for entry in entries {
        let rel = entry
            .get("dir")
            .and_then(|v| v.as_str())
            .ok_or("manifest")?;
        if rel.is_empty() || join_rel(Path::new("/"), rel).is_none() {
            return Err("manifest");
        }
        let files = entry
            .get("files")
            .and_then(|v| v.as_object())
            .ok_or("manifest")?;
        if files.is_empty() || files.len() > 16 {
            return Err("manifest");
        }
    }
    Ok(value.clone())
}

fn read_manifest(path: &Path, key: &str) -> Result<(Vec<u8>, Value), &'static str> {
    let m = guarded_metadata(path).map_err(|_| "manifest")?;
    if !m.is_file() || m.len() > MAX_CONFIG {
        return Err("manifest");
    }
    let raw = fs::read(path).map_err(|_| "manifest")?;
    let value: Value = serde_json::from_slice(&raw).map_err(|_| "manifest")?;
    validate_manifest(&value, key).map(|v| (raw, v))
}

fn tree_fingerprint(
    dir: &Path,
    required: &serde_json::Map<String, Value>,
) -> Result<String, &'static str> {
    let base = guarded_metadata(dir).map_err(|_| "missing")?;
    if !base.is_dir() {
        return Err("missing");
    }
    let mut rows = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), PathBuf::new(), 0usize)];
    let mut count = 0usize;
    while let Some((d, rel, depth)) = stack.pop() {
        if depth > MAX_DEPTH || count > MAX_FILES {
            return Err("tooLarge");
        }
        for entry in fs::read_dir(&d).map_err(|_| "unreadable")? {
            let entry = entry.map_err(|_| "unreadable")?;
            let path = entry.path();
            let meta = guarded_metadata(&path).map_err(|_| "unsafePath")?;
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("unreadable")?;
            let mut next = rel.clone();
            next.push(name);
            if meta.is_dir() {
                return Err("changed");
            } else if meta.is_file() {
                count += 1;
                let rel_text = rel_string(&next).ok_or("unreadable")?;
                rows.push(format!(
                    "{}:{}",
                    rel_text,
                    sha256_file(&path).map_err(|_| "unreadable")?
                ));
            }
        }
    }
    rows.sort();
    if rows.len() != required.len()
        || required.iter().any(|(name, hash)| {
            !hash
                .as_str()
                .is_some_and(|h| rows.contains(&format!("{name}:{h}")))
        })
    {
        return Err("changed");
    }
    Ok(crate::status::sha256_bytes(rows.join("\n").as_bytes()))
}

fn token(parts: &[&str]) -> String {
    crate::status::sha256_bytes(parts.join("\u{1f}").as_bytes())
}

struct State {
    layout: crate::mods::plan::GameLayout2,

    library: PathBuf,
    bin_dir: PathBuf,
    config: ConfigState,
    source_root: PathBuf,
    target_root: PathBuf,
}

fn load_state(env: &WriteEnv) -> Result<State, &'static str> {
    let layout = env.layout().ok_or("noGame")?;
    let bin_dir = layout.bin_dir.clone();
    let config = read_config(&config_path(&bin_dir))?;
    if !classic_loader_verified(&layout.root, &bin_dir, &config) {
        return Err("unsupportedLoader");
    }
    let paks = layout.paks_dir();
    let library = super::engine::effective_library(env, &layout);
    if guarded_metadata(&paks).is_err() {
        return Err("unsafePath");
    }
    Ok(State {
        source_root: paks.join(SOURCE),
        target_root: paks.join(TARGET_FOLDER),
        layout,

        library,
        bin_dir,
        config,
    })
}

fn preview_state(env: &WriteEnv) -> Value {
    if env.game.is_none() {
        return json!({"ok":true,"supported":false,"reason":"noGame","canApply":false,"canRestore":false,"running":env.game_running()});
    }
    match load_state(env) {
        Err(reason) => {
            json!({"ok":true,"supported":reason != "unsupportedLoader","reason":reason,"canApply":false,"canRestore":false,"running":env.game_running()})
        }
        Ok(state) => {
            let key = separation_key(&state.layout.root);
            let manifest_path = manifest_file(env, &state.layout.root);
            if state.config.folder == TARGET_FOLDER {
                match read_manifest(&manifest_path, &key) {
                    Ok((raw, manifest)) => {
                        let mut fparts = Vec::new();
                        let mut valid = manifest["configAfter"] == state.config.hash
                            && manifest["configBefore"]
                                == crate::status::sha256_bytes(&replace_folder_line(
                                    &state.config,
                                    SOURCE,
                                ));
                        if let Some(entries) = manifest.get("entries").and_then(|v| v.as_array()) {
                            for entry in entries {
                                let rel = entry.get("dir").and_then(|v| v.as_str()).unwrap_or("");
                                let Some(dir) = join_rel(&state.target_root, rel) else {
                                    valid = false;
                                    break;
                                };
                                let required = entry
                                    .get("files")
                                    .and_then(|v| v.as_object())
                                    .cloned()
                                    .unwrap_or_default();
                                match tree_fingerprint(&dir, &required) {
                                    Ok(fp) => fparts.push(fp),
                                    Err(_) => {
                                        valid = false;
                                        break;
                                    }
                                }
                            }
                        }
                        let fp_refs: Vec<&str> = fparts.iter().map(String::as_str).collect();
                        let receipt_hash = crate::status::sha256_bytes(&raw);
                        let mut token_parts = vec![
                            "restore",
                            key.as_str(),
                            state.config.hash.as_str(),
                            receipt_hash.as_str(),
                        ];
                        token_parts.extend(fp_refs);
                        let restore_token = token(&token_parts);
                        json!({"ok":true,"supported":true,"separated":true,"reason":if valid {"ready"} else {"changed"},
                            "canApply":false,"canRestore":valid && !env.game_running(),"restoreToken":restore_token,
                            "running":env.game_running(),"configSupported":true})
                    }
                    Err(reason) => {
                        json!({"ok":true,"supported":true,"separated":true,"reason":reason,"canApply":false,"canRestore":false,"running":env.game_running(),"configSupported":true})
                    }
                }
            } else {
                let scan = scan_deployed(&state.source_root, &state.library);
                match scan {
                    Err(reason) => {
                        json!({"ok":true,"supported":true,"reason":reason,"canApply":false,"canRestore":false,"running":env.game_running(),"configSupported":true})
                    }
                    Ok(scan) => {
                        let target_absent = empty_or_absent(&state.target_root)
                            && matches!(manifest_path.try_exists(), Ok(false));
                        let can = !scan.eligible.is_empty()
                            && target_absent
                            && !scan.truncated
                            && !env.game_running();
                        let material = scan_token_material(&scan);
                        let apply_token = token(&["apply", &key, &state.config.hash, &material]);
                        json!({"ok":true,"supported":true,"separated":false,"reason":if scan.eligible.is_empty() {"noVerified"} else if !target_absent {"targetExists"} else {"ready"},
                            "counts":scan.counts,"verified":scan.eligible.len(),"truncated":scan.truncated,
                            "canApply":can,"canRestore":false,"applyToken":apply_token,"running":env.game_running(),"configSupported":true})
                    }
                }
            }
        }
    }
}

fn require_token(req: &Value, expected: &str) -> Result<(), Value> {
    let given = req.get("token").and_then(|v| v.as_str()).unwrap_or("");
    if given.len() != 64 || given != expected {
        return Err(coded(
            "stalePreflight",
            "Bản kiểm tra đã cũ. Hãy quét lại trước khi tiếp tục.",
        ));
    }
    Ok(())
}

fn apply(env: &WriteEnv, req: &Value) -> Value {
    if env.game_running() {
        return coded("gameRunning", "Hãy đóng game trước khi tách thư mục mod.");
    }
    let state = match load_state(env) {
        Ok(s) => s,
        Err(reason) => {
            return coded(
                reason,
                "Cấu hình loader CLASSIC được yêu cầu không khả dụng hoặc không được hỗ trợ.",
            )
        }
    };
    if state.config.folder == TARGET_FOLDER {
        return coded("alreadySeparated", "Thư mục mod riêng đã được bật.");
    }
    if !empty_or_absent(&state.target_root)
        || !matches!(
            manifest_file(env, &state.layout.root).try_exists(),
            Ok(false)
        )
    {
        return coded(
            "targetExists",
            "SilverniaMods đã tồn tại; không ghi đè dữ liệu ngoài.",
        );
    }
    let scan = match scan_deployed(&state.source_root, &state.library) {
        Ok(s) => s,
        Err(reason) => return coded(reason, "Không thể kiểm tra đầy đủ thư viện."),
    };
    if scan.eligible.is_empty() || scan.truncated {
        return coded(
            "noVerified",
            "Không có bản triển khai hoàn chỉnh khớp từng byte với thư viện.",
        );
    }
    let key = separation_key(&state.layout.root);
    let expected = token(&[
        "apply",
        &key,
        &state.config.hash,
        &scan_token_material(&scan),
    ]);
    if let Err(v) = require_token(req, &expected) {
        return v;
    }

    let mut ops = Vec::new();
    for deployment in &scan.eligible {
        let Some(from) = join_rel(&state.source_root, &deployment.rel) else {
            return coded("unsafePath", "Đường dẫn triển khai không an toàn.");
        };
        let Some(to) = join_rel(&state.target_root, &deployment.rel) else {
            return coded("unsafePath", "Đường dẫn đích không an toàn.");
        };
        if crate::mods::has_reparse_ancestor_or_target(&from)
            || crate::mods::has_reparse_ancestor_or_target(&to)
        {
            return coded(
                "unsafePath",
                "Phát hiện liên kết hoặc junction trong dữ liệu mod.",
            );
        }
        ops.push(FsOp::Move { from, to });
    }
    let new_config = replace_folder_line(&state.config, TARGET_FOLDER);
    let cfg = config_path(&state.bin_dir);
    ops.push(FsOp::WriteFile {
        path: cfg,
        data: new_config.clone(),
    });

    let entries: Vec<Value> = scan
        .eligible
        .iter()
        .map(|d| json!({"dir":d.rel,"files":d.files}))
        .collect();
    let manifest = json!({
        "schema":1,
        "kind":"silvernia-separation",
        "gameKey":key,
        "sourceFolder":state.config.folder,
        "targetFolder":TARGET_FOLDER,
        "createdMs":env.clock.now_ms(),
        "configBefore":state.config.hash,
        "configAfter":crate::status::sha256_bytes(&new_config),
        "entries":entries,
    });
    let manifest_path = manifest_file(env, &state.layout.root);
    let manifest_bytes = match serde_json::to_vec_pretty(&manifest) {
        Ok(v) => v,
        Err(_) => return coded("manifest", "Không thể tạo biên lai khôi phục."),
    };
    ops.push(FsOp::WriteFile {
        path: manifest_path,
        data: manifest_bytes,
    });

    let run = env.tx_run(&state.layout);
    match crate::mods::tx::run_tx(
        &run,
        &ops,
        json!({"kind":"separation-apply","verified":scan.eligible.len()}),
        json!({"channel":"silver:separation"}),
    ) {
        Ok(_) => json!({"ok":true,"applied":true,"moved":scan.eligible.len(),"separated":true}),
        Err(e) => mods_err(&e),
    }
}

fn restore(env: &WriteEnv, req: &Value) -> Value {
    if env.game_running() {
        return coded(
            "gameRunning",
            "Hãy đóng game trước khi khôi phục thư mục mod.",
        );
    }
    let state = match load_state(env) {
        Ok(s) => s,
        Err(reason) => return coded(reason, "Không thể xác minh cấu hình loader hiện tại."),
    };
    if state.config.folder != TARGET_FOLDER {
        return coded("notSeparated", "Thư mục mod riêng chưa được bật.");
    }
    let key = separation_key(&state.layout.root);
    let manifest_path = manifest_file(env, &state.layout.root);
    let (raw_manifest, manifest) = match read_manifest(&manifest_path, &key) {
        Ok(v) => v,
        Err(reason) => return coded(reason, "Biên lai khôi phục bị thiếu hoặc không hợp lệ."),
    };
    if manifest["configAfter"] != state.config.hash
        || manifest["configBefore"]
            != crate::status::sha256_bytes(&replace_folder_line(&state.config, SOURCE))
    {
        return coded("changed", "Cấu hình đã thay đổi.");
    }
    let original = manifest
        .get("sourceFolder")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let entries = manifest
        .get("entries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut ops = Vec::new();
    let mut fingerprints = Vec::new();
    for entry in &entries {
        let rel = entry.get("dir").and_then(|v| v.as_str()).unwrap_or("");
        let (Some(from), Some(to)) = (
            join_rel(&state.target_root, rel),
            join_rel(&state.source_root, rel),
        ) else {
            return coded(
                "manifest",
                "Biên lai khôi phục chứa đường dẫn không hợp lệ.",
            );
        };
        if to.exists() {
            return coded(
                "targetExists",
                "Thư mục gốc đã có dữ liệu; không ghi đè khi khôi phục.",
            );
        }
        if crate::mods::has_reparse_ancestor_or_target(&from)
            || crate::mods::has_reparse_ancestor_or_target(&to)
        {
            return coded(
                "unsafePath",
                "Phát hiện liên kết hoặc junction trong dữ liệu mod.",
            );
        }
        let required = entry
            .get("files")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        match tree_fingerprint(&from, &required) {
            Ok(fp) => fingerprints.push(fp),
            Err(_) => {
                return coded(
                    "incomplete",
                    "Một bản triển khai đã tách bị thiếu hoặc không đọc được.",
                )
            }
        }
        ops.push(FsOp::Move { from, to });
    }
    let mut token_parts = vec![
        "restore".to_string(),
        key.clone(),
        state.config.hash.clone(),
        crate::status::sha256_bytes(&raw_manifest),
    ];
    token_parts.extend(fingerprints);
    let refs: Vec<&str> = token_parts.iter().map(String::as_str).collect();
    let expected = token(&refs);
    if let Err(v) = require_token(req, &expected) {
        return v;
    }
    let restored_config = replace_folder_line(&state.config, original);
    ops.push(FsOp::WriteFile {
        path: config_path(&state.bin_dir),
        data: restored_config,
    });
    ops.push(FsOp::RemoveFile {
        path: manifest_path,
    });

    let run = env.tx_run(&state.layout);
    match crate::mods::tx::run_tx(
        &run,
        &ops,
        json!({"kind":"separation-restore","restored":entries.len()}),
        json!({"channel":"silver:separation"}),
    ) {
        Ok(_) => json!({"ok":true,"restored":true,"moved":entries.len(),"separated":false}),
        Err(e) => mods_err(&e),
    }
}

pub fn separation(env: &WriteEnv, req: &Value) -> Value {
    static LOCK: Mutex<()> = Mutex::new(());
    let Ok(_lock) = LOCK.lock() else {
        return coded("busy", "Một thao tác tách thư mục khác đang chạy.");
    };
    if !identity_matches(env, req) {
        return coded(
            "staleGame",
            "Thư mục game đã thay đổi. Hãy quét lại trước khi tiếp tục.",
        );
    }
    match req.get("action").and_then(|v| v.as_str()) {
        Some("preview") => preview_state(env),
        Some("apply") => apply(env, req),
        Some("restore") => restore(env, req),
        _ => coded("invalid", "Hành động không hợp lệ."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, rel: &str, bytes: &[u8]) {
        let file = root.join(rel);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }

    #[test]
    fn classic_roundtrip_rejects_changed_deployment() {
        struct Idle;
        impl crate::mods::GameRunning for Idle {
            fn running(&self) -> bool {
                false
            }
        }
        let scratch = crate::testutil::unique_dir("private-roundtrip");
        let root = scratch.join("game");
        let bin = root.join("SilverPalace/Binaries/Win64");
        let ctx = crate::readers::Ctx {
            user_data: scratch.join("profile"),
            game: Some(crate::game::GameLayout {
                root: root.clone(),
                bin_dir: bin.clone(),
                exe: root.join("game.exe"),
                launcher: None,
            }),
        };
        let host = crate::host::RecordingHost::new();
        let env = WriteEnv::with_running(&ctx, &host, &Idle);
        let resources =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/resources/silver/mod-loader");
        for (name, dest) in ev::file_table(&root, &bin, false) {
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::copy(resources.join(name), dest).unwrap();
        }
        put(
            &bin.join("Everlight"),
            ev::MANIFEST_CURRENT,
            ev::manifest_text().as_bytes(),
        );
        let original = fs::read(config_path(&bin)).unwrap();
        let layout = env.layout().unwrap();
        let lib = super::super::engine::effective_library(&env, &layout);
        let old = layout.paks_dir().join(SOURCE);
        let new = layout.paks_dir().join(TARGET_FOLDER);
        for name in ["A/a.pak", "A/a.ucas", "A/a.utoc"] {
            put(&lib, name, b"original");
            put(&old, name, b"original");
        }
        let call = |action: &str, token: &Value| {
            separation(
                &env,
                &json!({"expectedRoot":root,"action":action,"token":token}),
            )
        };
        let preview = call("preview", &Value::Null);
        assert_eq!(preview["canApply"], true, "{preview}");
        let applied = call("apply", &preview["applyToken"]);
        assert_eq!(applied["ok"], true, "{applied}");
        assert!(separated(&root) && !old.join("A").exists());
        let reverse = call("preview", &Value::Null);
        assert_eq!(reverse["canRestore"], true, "{reverse}");
        put(&new, "A/a.pak", b"changed");
        assert_ne!(call("restore", &reverse["restoreToken"])["ok"], true);
        assert_eq!(fs::read(new.join("A/a.pak")).unwrap(), b"changed");
        put(&new, "A/a.pak", b"original");
        let restored = call("restore", &reverse["restoreToken"]);
        assert_eq!(restored["ok"], true, "{restored}");
        assert_eq!(fs::read(config_path(&bin)).unwrap(), original);
        assert_eq!(fs::read(old.join("A/a.pak")).unwrap(), b"original");
        fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn config_rewrite_is_line_scoped_and_preserves_other_bytes() {
        let raw = b"; user edit\r\nFolder = SilverPalaceMods\r\nOther = keep\xff\n".to_vec();
        let scratch = crate::testutil::unique_dir("separation-config");
        let path = scratch.join("Everlight.sig");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &raw).unwrap();
        let state = read_config(&path).unwrap();
        assert_eq!(state.folder, "SilverPalaceMods");
        let out = replace_folder_line(&state, TARGET_FOLDER);
        assert!(out
            .windows(b"Folder = SilverniaMods".len())
            .any(|w| w == b"Folder = SilverniaMods"));
        assert!(out.ends_with(b"Other = keep\xff\n"));
        assert!(out
            .windows(b"; user edit".len())
            .any(|w| w == b"; user edit"));
        fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn scan_accepts_only_complete_byte_matched_directory_deployments() {
        let d = crate::testutil::unique_dir("separation-scan");
        let lib = d.join("lib");
        let src = d.join("src");
        put(&lib, "Group/A/foo.pak", b"pak");
        put(&lib, "Group/A/foo.ucas", b"ucas");
        put(&lib, "Group/A/foo.utoc", b"utoc");
        put(&src, "Group/A/foo.utoc", b"utoc");
        put(&src, "Group/A/foo.pak", b"pak");
        put(&src, "Group/A/foo.ucas", b"ucas");
        put(&src, "Group/B/bar.pak", b"pak");
        put(&lib, "Group/B/bar.pak", b"different");
        put(&src, "Loose/baz.pak", b"orphan");
        let scan = scan_deployed(&src, &lib).unwrap();
        assert_eq!(scan.eligible.len(), 1);
        assert_eq!(scan.eligible[0].rel, "Group/A");
        assert_eq!(scan.counts.get("verified"), Some(&1));
        assert_eq!(scan.counts.get("changed"), Some(&1));
        assert_eq!(scan.counts.get("unmatched"), Some(&1));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn manifest_validation_rejects_foreign_game_and_bad_paths() {
        let key = separation_key(Path::new("C:/Game"));
        let good = json!({"schema":1,"kind":"silvernia-separation","gameKey":key,"sourceFolder":"SilverPalaceMods","targetFolder":"SilverniaMods","entries":[{"dir":"Group/A","files":{"foo.pak":"aa"}}]});
        assert!(validate_manifest(&good, &key).is_ok());
        let mut wrong = good.clone();
        wrong["gameKey"] = json!("other");
        assert!(validate_manifest(&wrong, &key).is_err());
        let mut bad = good.clone();
        bad["entries"] = json!([{"dir":"../A","files":{"foo.pak":"aa"}}]);
        assert!(validate_manifest(&bad, &key).is_err());
    }
}
