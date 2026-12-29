//! `exportFeedback` — 1:1 port of the Electron 1.7.6.11 feedback zip export.
//!
//! Collects game/ReShade logs, config snapshots, fgstats CSVs, saved-game
//! logs and archived toolbox logs into a single zip with strict byte caps
//! (64 MB per file, 150 MB total), head+tail truncation of oversized logs
//! with the exact Electron marker, and a `not-included.txt` manifest of
//! entries omitted for capacity or failed reads. The game and launcher executable paths in
//! toolbox-status.json are shortened. Raw logs and configuration snapshots
//! may still contain local paths: this is not anonymization.

use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::dlss5::{P, PR};

pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 150 * 1024 * 1024;
pub const SAVED_LOG_LIMIT: usize = 3;
pub const FGSTATS_LIMIT: usize = 5;
pub const ARCHIVED_LOG_LIMIT: usize = 24;
pub const LOG_HEAD_BYTES: usize = 512 * 1024;
pub const LOG_TAIL_BYTES: usize = 2 * 1024 * 1024;
pub const TRUNC_MARKER: &[u8] = b"\r\n\r\n[... middle of the file left out ...]\r\n\r\n";

#[derive(Debug)]
pub struct FeedbackResult {
    pub path: PathBuf,
    pub files: Vec<String>,
}

impl FeedbackResult {
    /// Electron's IPC returns an entry count; the member list stays internal.
    pub fn ipc_summary(&self) -> Value {
        json!({ "path": self.path.to_string_lossy(), "files": self.files.len() })
    }
}

fn io_err(ctx: &str, path: &Path, e: &std::io::Error) -> P {
    P::new(
        "io",
        format!("{} failed: {} ({})", ctx, path.display(), e),
        format!("{} failed: {} ({})", ctx, path.display(), e),
    )
}

fn path_exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// Sanitize `toolbox_status` for export: replace absolute game/launcher exe
/// paths with `<game>/<basename>` / `<launcher>/<basename>`.
pub fn sanitize_status_for_feedback(status: &Value) -> Value {
    let mut out = status.clone();
    let basename = |p: &str| -> String {
        p.rsplit(['\\', '/']).next().unwrap_or(p).to_string()
    };
    if let Some(game) = out.get("game").cloned() {
        if let Some(exe) = game.get("exe").and_then(|v| v.as_str()) {
            let mut g = serde_json::Map::new();
            g.insert("exe".into(), json!(format!("<game>/{}", basename(exe))));
            if let Some(src) = game.get("source").cloned() {
                g.insert("source".into(), src);
            }
            out["game"] = Value::Object(g);
        }
    }
    if let Some(launcher) = out.get("launcher").cloned() {
        if let Some(exe) = launcher.get("exe").and_then(|v| v.as_str()) {
            let mut l = serde_json::Map::new();
            l.insert("exe".into(), json!(format!("<launcher>/{}", basename(exe))));
            out["launcher"] = Value::Object(l);
        }
    }
    out
}

/// Make the two status documents collected by Electron's exportFeedback.
/// Deployment paths are the relative paths returned by the existing inspector.
/// Honor JSON.stringify's omission of known undefined fields; null scan times
/// and explicit absent component hashes have different meanings and are kept.
pub fn feedback_status_entries(game_root: &Path, status: &Value) -> PR<[(&'static str, Vec<u8>); 2]> {
    let toolbox = sanitize_status_for_feedback(status);
    let pak = match std::fs::metadata(game_root) {
        Ok(metadata) if metadata.is_dir() => {
            let mut scan = crate::deploy::deploy_scan(game_root);
            if let Some(fields) = scan.as_object_mut() {
                for key in ["resourceVersion", "engineLog", "lastAntiDither", "configuredFolder"] {
                    if fields.get(key).is_some_and(Value::is_null) { fields.remove(key); }
                }
                if let Some(components) = fields.get_mut("components").and_then(Value::as_array_mut) {
                    for component in components {
                        if let Some(object) = component.as_object_mut() {
                            object.entry("sha256").or_insert(Value::Null);
                        }
                    }
                }
            }
            scan
        }
        Ok(_) => json!({"inspectionError": "ENOTDIR"}),
        Err(e) => json!({"inspectionError": match e.kind() {
            std::io::ErrorKind::NotFound => "ENOENT",
            std::io::ErrorKind::PermissionDenied => "EACCES",
            _ => "unknown",
        }}),
    };
    let encode = |v: &Value| serde_json::to_vec_pretty(v)
        .map_err(|e| P::new("io", e.to_string(), e.to_string()));
    Ok([("toolbox-status.json", encode(&toolbox)?), ("pak-status.json", encode(&pak)?)])
}

fn redacted_loader_path(game_root: &Path, bin_dir: &Path, target: &Path) -> String {
    let bases: [(&Path, &str); 2] = [(bin_dir, "<game-bin>"), (game_root, "<game>")];
    for (base, prefix) in bases {
        if let Ok(rel) = target.strip_prefix(base) {
            let parts: Vec<String> = rel.components().filter_map(|c| match c {
                std::path::Component::Normal(part) => Some(part.to_string_lossy().to_string()),
                _ => None,
            }).collect();
            return if parts.is_empty() { prefix.to_string() } else { format!("{}/{}", prefix, parts.join("/")) };
        }
    }
    "<external>".to_string()
}

fn project_loader_file(game_root: &Path, bin_dir: &Path, target: &Path, state: &str, sha256: Option<&str>) -> Value {
    let state = match state {
        "current" | "old" | "foreign" | "missing" | "unsafe" | "unreadable" | "not-scanned" | "present-uncompared" => state,
        _ => "unknown",
    };
    let sha256 = sha256.filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
    json!({
        "file": redacted_loader_path(game_root, bin_dir, target),
        "state": state,
        "sha256": sha256,
    })
}

fn pinned_loader_hash(rel: &str) -> &'static str {
    include_str!("../../../../../tools/silver-manifest.sha256")
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find_map(|(hash, name)| (name == rel).then_some(hash))
        .unwrap_or("")
}

fn loader_reference_available(resources: &Path, rel: &str, auto_reload: bool) -> bool {
    if auto_reload && rel == crate::writes::loader::GE {
        return false;
    }
    let (path, key) = if auto_reload && !rel.ends_with(".cfg") {
        let embedded = match rel {
            "dbghelp.dll" => "dbghelp-wrapper.dll",
            "Everlight/Everlight.asi" => "everlight-hot.asi",
            _ => return false,
        };
        (resources.join("embedded").join(embedded), format!("embedded/{embedded}"))
    } else {
        (crate::writes::loader::kt(resources, rel), format!("mod-loader/{rel}"))
    };
    let pin = pinned_loader_hash(&key);
    !pin.is_empty() && path.is_file() && crate::status::sha256_file(&path) == pin
}

fn loader_target_state(target: &Path, rel: &str, resources: Option<&Path>, auto_reload: bool, scan_content: bool) -> (&'static str, Option<String>) {
    if crate::mods::has_reparse_ancestor_or_target(target) {
        return ("unsafe", None);
    }
    let metadata = match std::fs::symlink_metadata(target) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ("missing", None),
        Err(_) => return ("unreadable", None),
    };
    if !metadata.file_type().is_file() {
        return ("unsafe", None);
    }
    if !scan_content {
        return ("not-scanned", None);
    }
    let Some(hash) = crate::writes::loader::ai_hash(target) else {
        return ("unreadable", None);
    };
    let comparable = resources.is_some_and(|root| loader_reference_available(root, rel, auto_reload));
    let state = if comparable {
        crate::writes::loader::er(rel, target, resources.unwrap(), auto_reload)
    } else {
        "present-uncompared"
    };
    (state, Some(hash))
}

fn loader_resources_root() -> Option<PathBuf> {
    let base = crate::status::resources_dir()?;
    if base.join("silver").join("mod-loader").is_dir() { Some(base.join("silver")) } else { Some(base) }
}

/// Read-only, privacy-projected mod-loader facts for the feedback archive.
/// The interactive loader-health IPC is deliberately not reused here: its
/// non-repair preview records scan state for a later repair, so calling it
/// from export would mutate launcher state. This report therefore exposes
/// observations only and intentionally no overall healthy/repairable verdict.
pub fn mod_loader_report(game_root: &Path, bin_dir: &Path, status: &Value, running: bool) -> Value {
    let status_running = status.get("running").and_then(Value::as_bool);
    let running = running || status_running.unwrap_or(true);
    let expected_bin = crate::mods::everlight::bin_dir(game_root);
    let layout_valid = bin_dir == expected_bin.as_path();
    let junctioned = crate::mods::has_reparse_ancestor_or_target(game_root)
        || crate::mods::has_reparse_ancestor_or_target(bin_dir);
    let auto_reload = crate::writes::loader::ve(bin_dir);
    let hot_record = crate::deploy::ye_hot_reload(game_root);
    let scan_content = layout_valid && !junctioned && !running;
    let resources = loader_resources_root();
    let mut files = Vec::new();
    for (rel, target) in crate::writes::loader::ka(game_root, bin_dir, auto_reload) {
        let (state, hash) = loader_target_state(&target, &rel, resources.as_deref(), auto_reload, scan_content);
        files.push(project_loader_file(game_root, bin_dir, &target, state, hash.as_deref()));
    }
    let fixed_path = |rel: &str| {
        let mut path = bin_dir.to_path_buf();
        for part in rel.split('/') {
            path.push(part);
        }
        path
    };
    let hi_targets_safe = crate::writes::loader::RN.iter().all(|(_, target, _)| {
        let mapped = if auto_reload { crate::writes::loader::zt(target) } else { target.to_string() };
        !crate::mods::has_reparse_ancestor_or_target(&fixed_path(&mapped))
    });
    let verification_failures = if scan_content && hi_targets_safe {
        Value::Array(crate::writes::loader::hi_scan(bin_dir).iter()
            .map(|path| json!(redacted_loader_path(game_root, bin_dir, path)))
            .collect())
    } else {
        Value::Null
    };
    let marker_dir = bin_dir.join(if auto_reload { "ModLoader" } else { "Everlight" });
    let dlss5 = match status.get("dlss5").and_then(Value::as_str) {
        Some(state @ ("none" | "installed" | "uninstalling" | "broken" | "interrupted")) => json!(state),
        _ => Value::Null,
    };
    json!({
        "schemaVersion": 1,
        "reportType": "silvernia-mod-loader",
        "scanLimited": true,
        "limitations": [
            "interactive loader health is not used because its preview cache is mutable",
            "no overall healthy or repairable verdict is inferred",
            "absolute paths, file contents, tokens and login material are not included"
        ],
        "contentScan": if running {
            "skipped-running-game"
        } else if !layout_valid {
            "skipped-stale-layout"
        } else if junctioned {
            "skipped-junction-or-symlink"
        } else {
            "performed"
        },
        "running": running,
        "toolbox": {
            "running": status_running,
            "dlss5": dlss5
        },
        "loader": {
            "mode": if auto_reload { "AutoReload" } else if hot_record { "HotReload" } else { "Everlight" },
            "autoReloadMarker": auto_reload,
            "hotReloadRecord": hot_record,
            "installMarker": crate::writes::loader::za_marker_kind(&marker_dir),
            "payloadComparisonResources": if resources.is_some() { "located" } else { "unavailable" }
        },
        "files": files,
        "payloadVerification": if !scan_content {
            "skipped"
        } else if !hi_targets_safe {
            "skipped-unsafe-path"
        } else {
            "performed"
        },
        "payloadVerificationFailures": verification_failures
    })
}

pub fn mod_loader_report_entry(game_root: &Path, bin_dir: &Path, status: &Value, running: bool) -> PR<(&'static str, Vec<u8>)> {
    let report = mod_loader_report(game_root, bin_dir, status, running);
    serde_json::to_vec_pretty(&report)
        .map(|bytes| ("mod-loader-report.txt", bytes))
        .map_err(|e| P::new("io", e.to_string(), e.to_string()))
}

/// Only collect files after a successful Save As selection.
pub fn with_save_choice<T>(
    host: &dyn crate::host::Host,
    default_name: &str,
    collect: impl FnOnce(&Path) -> PR<T>,
) -> PR<Option<T>> {
    match host.save_feedback_zip(default_name) {
        Ok(Some(path)) => collect(&path).map(Some),
        Ok(None) | Err(crate::host::HostError::Cancelled) => Ok(None),
        Err(err) => Err(P::new("io", err.to_string(), err.to_string())),
    }
}

fn mtime_of(p: &Path) -> u128 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// newest-first file listing of `dir` filtered by `pred`, limited to `limit`.
fn newest_files(dir: &Path, limit: usize, pred: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut entries: Vec<(u128, PathBuf)> = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for ent in rd.flatten() {
            if ent.file_type().map(|t| t.is_file()).unwrap_or(false) {
                let name = ent.file_name().to_string_lossy().to_string();
                if pred(&name) {
                    entries.push((mtime_of(&ent.path()), ent.path()));
                }
            }
        }
    }
    // Preserve sub-millisecond order; break exact ties consistently.
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    entries.truncate(limit);
    entries.into_iter().map(|(_, p)| p).collect()
}

/// recursive file walk of `root` returning (mtime, path, rel-forward-slash).
/// Bounded and junction-safe: symlinks/junctions are never followed, so a
/// crafted logs tree cannot loop the walk or pull in files from outside it.
fn walk_files(root: &Path) -> Vec<(u128, PathBuf, String)> {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    if crate::mods::is_reparse_point(root) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), String::new(), 0usize)];
    let mut visited = 0usize;
    while let Some((dir, prefix, depth)) = stack.pop() {
        if visited >= MAX_ENTRIES {
            break;
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                visited += 1;
                if visited > MAX_ENTRIES {
                    break;
                }
                let ft = match ent.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let name = ent.file_name().to_string_lossy().to_string();
                let rel = if prefix.is_empty() { name.clone() } else { format!("{}/{}", prefix, name) };
                let p = ent.path();
                if ft.is_symlink() || crate::mods::is_reparse_point(&p) {
                    continue;
                }
                if ft.is_dir() {
                    if depth < MAX_DEPTH {
                        stack.push((p, rel, depth + 1));
                    }
                } else if ft.is_file() {
                    out.push((mtime_of(&p), p, rel));
                }
            }
        }
    }
    out
}

struct Candidate {
    archive_name: String,
    path: PathBuf,
    truncate_large_log: bool,
}

fn projected_entry_bytes(len: u64, truncate_large_log: bool) -> u64 {
    let edges = (LOG_HEAD_BYTES + LOG_TAIL_BYTES) as u64;
    if truncate_large_log && len > edges { edges + TRUNC_MARKER.len() as u64 } else { len }
}

fn over_budget(name: &str, source_len: u64, len: u64, total: u64) -> Option<String> {
    let cap = if len > MAX_FILE_BYTES {
        "per-file"
    } else if len > MAX_TOTAL_BYTES.saturating_sub(total) {
        "total"
    } else {
        return None;
    };
    Some(format!("{name}: {source_len} bytes, over the {cap} size cap"))
}

// Report a stable error code instead of the OS message, which can contain
// a private absolute filename or differ by locale. Node uses EBUSY for a
// Windows sharing violation.
fn unreadable_reason(name: &str, error: &std::io::Error) -> String {
    #[cfg(windows)]
    if matches!(error.raw_os_error(), Some(32 | 33)) {
        return format!("{name}: not readable (EBUSY)");
    }
    use std::io::ErrorKind::*;
    let code = match error.kind() {
        NotFound => "ENOENT",
        PermissionDenied => "EACCES",
        NotADirectory => "ENOTDIR",
        IsADirectory => "EISDIR",
        Interrupted => "EINTR",
        WouldBlock => "EAGAIN",
        InvalidInput => "EINVAL",
        OutOfMemory => "ENOMEM",
        _ => "error",
    };
    format!("{name}: not readable ({code})")
}

#[cfg(test)]
mod feedback_budget_tests {
    use super::*;
    #[test]
    fn limits_are_inclusive_and_account_for_uncompressed_payloads() {
        assert!(over_budget("sample", MAX_FILE_BYTES, MAX_FILE_BYTES, 0).is_none());
        assert!(over_budget("sample", MAX_FILE_BYTES + 1, MAX_FILE_BYTES + 1, 0).is_some());
        assert!(over_budget("sample", 17, 17, MAX_TOTAL_BYTES - 17).is_none());
        assert!(over_budget("sample", 18, 18, MAX_TOTAL_BYTES - 17).is_some());
        assert!(over_budget("sample", u64::MAX, u64::MAX, 0).is_some());
    }
    #[test]
    fn a_truncation_marker_is_charged_to_the_total_before_read() {
        let edge = (LOG_HEAD_BYTES + LOG_TAIL_BYTES) as u64;
        assert_eq!(projected_entry_bytes(edge, true), edge);
        let charge = projected_entry_bytes(edge + 1, true);
        assert_eq!(charge, edge + TRUNC_MARKER.len() as u64);
        assert!(over_budget("log", edge + 1, charge, MAX_TOTAL_BYTES - edge).is_some());
        assert_eq!(projected_entry_bytes(edge + 100, false), edge + 100);
    }
}

/// Read `path` fully, or head+marker+tail when it exceeds the log budget.
fn read_entry_bytes(path: &Path, len: u64, truncate_large_log: bool) -> std::io::Result<Vec<u8>> {
    if truncate_large_log && len > (LOG_HEAD_BYTES + LOG_TAIL_BYTES) as u64 {
        let mut f = std::fs::File::open(path)?;
        let mut out = vec![0u8; LOG_HEAD_BYTES];
        f.read_exact(&mut out)?;
        out.extend_from_slice(TRUNC_MARKER);
        f.seek(SeekFrom::End(-(LOG_TAIL_BYTES as i64)))?;
        let start = out.len();
        out.resize(start + LOG_TAIL_BYTES, 0);
        f.read_exact(&mut out[start..])?;
        Ok(out)
    } else {
        // An active log may grow after the caller checked its metadata.
        // Read at most the snapshotted length, not to the moving EOF.
        let mut out = Vec::new();
        std::fs::File::open(path)?.take(len).read_to_end(&mut out)?;
        Ok(out)
    }
}

/// Electron keeps the profile's one live log and the toolbox's archive tree
/// under distinct roots. Missing packaged location means no archive scan.
pub fn feedback_toolbox_root(data_dir: &Path, executable: Option<&Path>, packaged: bool) -> Option<PathBuf> {
    if packaged {
        executable.and_then(Path::parent).map(|parent| parent.join("silver"))
    } else {
        Some(data_dir.join("toolbox"))
    }
}

/// Collect + write the feedback zip. `extra_entries` are in-memory entries
/// (such as status JSON) added before file candidates.
pub fn export_feedback_zip(
    bin_dir: &Path,
    saved_dir: &Path,
    data_dir: &Path,
    local_app_data: Option<&Path>,
    out_zip: &Path,
    extra_entries: &[(&str, Vec<u8>)],
) -> PR<FeedbackResult> {
    // Core callers without an install location use the development layout.
    // Never interpret the entire live profile log directory as an archive.
    let toolbox = data_dir.join("toolbox");
    export_feedback_zip_in_layout(bin_dir, saved_dir, data_dir, Some(&toolbox), local_app_data, out_zip, extra_entries)
}

/// Collect + write the feedback zip. `extra_entries` are in-memory entries
/// (such as status JSON) added before file candidates.
pub fn export_feedback_zip_in_layout(
    bin_dir: &Path,
    saved_dir: &Path,
    data_dir: &Path,
    toolbox_root: Option<&Path>,
    local_app_data: Option<&Path>,
    out_zip: &Path,
    extra_entries: &[(&str, Vec<u8>)],
) -> PR<FeedbackResult> {
    // ---------- gather candidates ----------
    let mut candidates: Vec<Candidate> = Vec::new();
    let push_if = |archive_name: &str, path: PathBuf, trunc: bool, candidates: &mut Vec<Candidate>| {
        if path_exists(&path) {
            candidates.push(Candidate { archive_name: archive_name.to_string(), path, truncate_large_log: trunc });
        }
    };
    // Keep the live log's canonical name and position, but check the on-disk
    // size before reading it. Respect callers already supplying this entry.
    if !extra_entries.iter().any(|(name, _)| *name == "toolbox.log") {
        let live = data_dir.join("logs").join("toolbox.log");
        if live.is_file() {
            push_if("toolbox.log", live, false, &mut candidates);
        }
    }
    push_if("game/ReShade.log", bin_dir.join("ReShade.log"), true, &mut candidates);
    push_if("game/ReShade.ini", bin_dir.join("ReShade.ini"), false, &mut candidates);
    push_if("game/sp-dlss5-install.json", bin_dir.join("sp-dlss5-install.json"), false, &mut candidates);
    let first_crash = candidates.len();
    // The reference scans this directory only for DLSS crash reports; do
    // not include neighboring debug logs or rotated ReShade backups.
    if let Ok(rd) = std::fs::read_dir(bin_dir) {
        for ent in rd.flatten() {
            if !ent.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            let lower = name.to_lowercase();
            let is_crash = lower.starts_with("dlss5-nr-crash-") && lower.ends_with(".txt");
            if is_crash {
                candidates.push(Candidate {
                    archive_name: format!("game/{}", name),
                    path: ent.path(),
                    truncate_large_log: false,
                });
            }
        }
    }
    candidates[first_crash..].sort_by(|a, b| a.archive_name.cmp(&b.archive_name));
    push_if("game/sp-filters-deploy.json", bin_dir.join("DLSS5-XeFG-ReShade").join(".sp-filters.json"), false, &mut candidates);
    // fgstats csv (5 newest)
    for p in newest_files(&bin_dir.join("fgstats"), FGSTATS_LIMIT, |n| n.to_lowercase().ends_with(".csv")) {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        candidates.push(Candidate { archive_name: format!("fgstats/{}", name), path: p, truncate_large_log: false });
    }
    // saved config snapshots
    let cfg_dir = saved_dir.join("Config").join("WindowsClient");
    push_if("saved/GameUserSettings.ini", cfg_dir.join("GameUserSettings.ini"), false, &mut candidates);
    push_if("saved/Engine.ini", cfg_dir.join("Engine.ini"), false, &mut candidates);
    push_if(
        "saved/GraphicsQuality.json",
        saved_dir.join("LocalCache").join("GraphicsQuality.json"),
        false,
        &mut candidates,
    );
    // saved logs (3 newest)
    for p in newest_files(&saved_dir.join("Logs"), SAVED_LOG_LIMIT, |n| n.to_lowercase().ends_with(".log")) {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        candidates.push(Candidate { archive_name: format!("saved/logs/{}", name), path: p, truncate_large_log: true });
    }
    // local DLSS5-NR fault log
    if let Some(la) = local_app_data {
        push_if("nr-fault.log", la.join("DLSS5-NR").join("nr-fault.log"), true, &mut candidates);
    }
    // archived toolbox logs (24 newest, recursive; zips excluded)
    if let Some(logs_root) = toolbox_root.map(|dir| dir.join("logs")).filter(|dir| dir.is_dir()) {
        let mut all = walk_files(&logs_root);
        all.retain(|(_, p, _)| {
            let lower = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            !lower.ends_with(".zip")
        });
        all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
        all.truncate(ARCHIVED_LOG_LIMIT);
        for (_, p, rel) in all {
            candidates.push(Candidate { archive_name: format!("archived-logs/{}", rel), path: p, truncate_large_log: false });
        }
    }

    // ---------- build entry payload list with caps ----------
    // ZIP caps are on the uncompressed payloads, before the optional
    // omission manifest. Reject a known oversized candidate before reading it.
    let mut entries: Vec<(String, std::borrow::Cow<'_, [u8]>)> = Vec::new();
    let mut included: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    let mut total_bytes: u64 = 0;
    for (name, data) in extra_entries {
        let len = data.len() as u64;
        if let Some(reason) = over_budget(name, len, len, total_bytes) {
            skipped.push(reason);
        } else {
            total_bytes += len;
            entries.push((name.to_string(), std::borrow::Cow::Borrowed(data)));
            included.push(name.to_string());
        }
    }
    for cand in &candidates {
        let name = &cand.archive_name;
        let len = match std::fs::metadata(&cand.path) {
            Ok(m) => m.len(),
            Err(e) => {
                skipped.push(unreadable_reason(name, &e));
                continue;
            }
        };
        let planned = projected_entry_bytes(len, cand.truncate_large_log);
        if let Some(reason) = over_budget(name, len, planned, total_bytes) {
            skipped.push(reason);
            continue;
        }
        match read_entry_bytes(&cand.path, len, cand.truncate_large_log) {
            Ok(data) => {
                // Bounded reads cannot exceed the charged snapshot; a file
                // that shrank meanwhile can consume less of the budget.
                debug_assert!(data.len() as u64 <= planned);
                total_bytes += data.len() as u64;
                entries.push((name.clone(), std::borrow::Cow::Owned(data)));
                included.push(name.clone());
            }
            Err(e) => skipped.push(unreadable_reason(name, &e)),
        }
    }

    if included.is_empty() && skipped.is_empty() {
        return Err(P::new(
            "not-installed",
            "没有可导出的日志，请先玩一次游戏。",
            "Chưa có nhật ký nào để xuất. Hãy mở game chơi thử một lần trước.",
        ));
    }
    if !skipped.is_empty() {
        let mut text = skipped.join("\r\n");
        text.push_str("\r\n");
        entries.push(("not-included.txt".to_string(), std::borrow::Cow::Owned(text.into_bytes())));
        included.push("not-included.txt".to_string());
    }

    // ---------- write zip atomically ----------
    if let Some(parent) = out_zip.parent() {
        std::fs::create_dir_all(parent).map_err(|e| io_err("mkdir", parent, &e))?;
    }
    let tmp = out_zip.with_file_name(format!(
        ".sp-feedback-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
    ));
    let write_result = (|| -> PR<()> {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| io_err("create", &tmp, &e))?;
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in &entries {
            zw.start_file(name.as_str(), opts).map_err(|e| P::new("io", e.to_string(), e.to_string()))?;
            zw.write_all(data).map_err(|e| io_err("write", &tmp, &e))?;
        }
        zw.finish().map_err(|e| P::new("io", e.to_string(), e.to_string()))?;
        Ok(())
    })();
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if crate::mods::has_reparse_ancestor_or_target(out_zip) {
        let _ = std::fs::remove_file(&tmp);
        return Err(P::new(
            "io",
            format!("refusing to write feedback zip through symlink/reparse point: {}", out_zip.display()),
            format!("refusing to write feedback zip through symlink/reparse point: {}", out_zip.display()),
        ));
    }
    if let Err(e) = std::fs::rename(&tmp, out_zip) {
        let _ = std::fs::remove_file(&tmp);
        return Err(io_err("rename", out_zip, &e));
    }
    Ok(FeedbackResult { path: out_zip.to_path_buf(), files: included })
}

/// `collectArchivedLogs` — 24 newest files under `<toolboxRoot>/logs`, exposed
/// for tests and for channels that need the same ordering.
pub fn collect_archived_logs(toolbox_root: &Path) -> Vec<(PathBuf, String)> {
    let logs_root = toolbox_root.join("logs");
    if !logs_root.is_dir() {
        return Vec::new();
    }
    let mut all = walk_files(&logs_root);
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    all.truncate(ARCHIVED_LOG_LIMIT);
    all.into_iter().map(|(_, p, rel)| (p, format!("archived-logs/{}", rel))).collect()
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn sanitize_status_for_feedback_strips_absolute_game_and_launcher_paths() {
        let status = json!({
            "game": {"exe": "C:\\Users\\Alice\\Games\\SilverPalace\\SP.exe", "source": "manual", "extra": 1},
            "launcher": {"exe": "D:/TapTap/Launcher.exe"},
            "version": "1.7"
        });
        let out = sanitize_status_for_feedback(&status);
        assert_eq!(out["game"]["exe"], json!("<game>/SP.exe"));
        assert_eq!(out["game"]["source"], json!("manual"));
        assert!(out["game"].get("extra").is_none(), "extra fields stripped");
        assert_eq!(out["launcher"]["exe"], json!("<launcher>/Launcher.exe"));
        assert_eq!(out["version"], json!("1.7"), "unrelated keys preserved");
    }

    #[test]
    fn loader_file_projection_redacts_user_paths() {
        let root = Path::new(r"C:\Users\Alice\login-token\SilverPalace");
        let bin = root.join("SilverPalace").join("Binaries").join("Win64");
        let target = bin.join("Everlight").join("Everlight.asi");
        let projected = project_loader_file(root, &bin, &target, "current", Some("abc123"));
        let text = serde_json::to_string(&projected).unwrap();
        assert_eq!(projected["file"], json!("<game-bin>/Everlight/Everlight.asi"));
        assert!(!text.contains("Alice"));
        assert!(!text.contains("login-token"));
        assert!(!text.contains(r"C:\Users"));

        let outside = Path::new(r"D:\secret-login\Everlight.asi");
        let external = project_loader_file(root, &bin, outside, "foreign", None);
        assert_eq!(external["file"], json!("<external>"));
        assert!(!serde_json::to_string(&external).unwrap().contains("secret-login"));
    }

    #[test]
    fn read_entry_bytes_truncates_oversized_log_with_head_marker_and_tail() {
        let base = crate::testutil::unique_dir("fb_trunc");
        let big = base.join("big.log");
        let total = LOG_HEAD_BYTES + LOG_TAIL_BYTES + 1024;
        let mut buf = vec![b'H'; LOG_HEAD_BYTES];
        buf.extend_from_slice(&vec![b'M'; 1024]);
        buf.extend_from_slice(&vec![b'T'; LOG_TAIL_BYTES]);
        assert_eq!(buf.len(), total);
        std::fs::write(&big, &buf).unwrap();

        let len = std::fs::metadata(&big).unwrap().len();
        let data = read_entry_bytes(&big, len, true).unwrap();
        assert_eq!(data.len(), LOG_HEAD_BYTES + TRUNC_MARKER.len() + LOG_TAIL_BYTES);
        assert_eq!(&data[..4], b"HHHH");
        assert_eq!(&data[LOG_HEAD_BYTES..LOG_HEAD_BYTES + TRUNC_MARKER.len()], TRUNC_MARKER);
        assert_eq!(&data[data.len() - 4..], b"TTTT");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn export_feedback_zip_rejects_empty_and_collects_logs_excluding_archived_zips() {
        let base = crate::testutil::unique_dir("fb_zip");
        let bin = base.join("bin");
        let saved = base.join("saved");
        let data = base.join("data");
        let local = base.join("local");
        let out_zip = base.join("out.zip");

        // empty: nothing collectible -> not-installed
        let err = export_feedback_zip(&bin, &saved, &data, Some(&local), &out_zip, &[]).unwrap_err();
        assert_eq!(err.code, "not-installed");

        // populate sources
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("ReShade.log"), b"rslog").unwrap();
        std::fs::write(bin.join("dlss5-nr-crash-1.txt"), b"crash").unwrap();
        std::fs::create_dir_all(bin.join("fgstats")).unwrap();
        std::fs::write(bin.join("fgstats").join("s1.csv"), b"csv").unwrap();

        std::fs::create_dir_all(saved.join("Config").join("WindowsClient")).unwrap();
        std::fs::write(saved.join("Config").join("WindowsClient").join("Engine.ini"), b"ini").unwrap();
        std::fs::create_dir_all(saved.join("Logs")).unwrap();
        std::fs::write(saved.join("Logs").join("game.log"), b"glog").unwrap();

        std::fs::create_dir_all(local.join("DLSS5-NR")).unwrap();
        std::fs::write(local.join("DLSS5-NR").join("nr-fault.log"), b"fault").unwrap();

        std::fs::create_dir_all(data.join("toolbox").join("logs").join("sub")).unwrap();
        std::fs::write(data.join("toolbox").join("logs").join("sub").join("old.log"), b"old").unwrap();
        std::fs::write(data.join("toolbox").join("logs").join("skip.zip"), b"zip").unwrap();

        let res = export_feedback_zip(&bin, &saved, &data, Some(&local), &out_zip, &[("status.json", b"{}".to_vec())]).unwrap();
        assert!(out_zip.is_file(), "zip written");

        for expected in [
            "status.json",
            "game/ReShade.log",
            "game/dlss5-nr-crash-1.txt",
            "fgstats/s1.csv",
            "saved/Engine.ini",
            "saved/logs/game.log",
            "nr-fault.log",
            "archived-logs/sub/old.log",
        ] {
            assert!(res.files.iter().any(|f| f == expected), "missing {}", expected);
        }
        assert!(!res.files.iter().any(|f| f.ends_with("skip.zip")), "zips excluded");

        let archived = collect_archived_logs(&data.join("toolbox"));
        assert!(!archived.is_empty(), "archived logs collected");
        assert!(archived.iter().all(|(_, rel)| rel.starts_with("archived-logs/")), "archive prefix");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn walk_files_skips_windows_junction_cycles_and_external_targets() {
        let dir = crate::testutil::unique_dir("feedback-walk-junc");
        let root = dir.join("root");
        let outside = dir.join("outside");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(root.join("app.log"), b"app").unwrap();
        std::fs::write(outside.join("secret.log"), b"s").unwrap();

        let ext = root.join("ext");
        let loop_junc = root.join("loop_back");
        let mut made = true;
        for (link, target) in [(&ext, &outside), (&loop_junc, &root)] {
            let st = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .output()
                .expect("mklink spawn");
            if !link.exists() {
                eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
                made = false;
                break;
            }
        }
        if !made {
            let _ = std::fs::remove_dir(&ext);
            let _ = std::fs::remove_dir(&loop_junc);
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }

        let found = walk_files(&root);
        assert_eq!(found.len(), 1, "only real file found: {:?}", found);
        assert_eq!(found[0].2, "app.log");

        let _ = std::fs::remove_dir(&loop_junc);
        let _ = std::fs::remove_dir(&ext);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
