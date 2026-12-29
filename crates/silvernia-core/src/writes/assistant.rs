//! Optional ok-sp integration. Pins and signed script format: Toolbox 1.7.7
//! main process (rp, _A, ut, ep, nI). Never run scripts or request elevation.
#[path = "assistant_assets.rs"]
mod assistant_assets;

use super::engine::WriteEnv;
use crate::{host::SpawnRequest, mods::has_reparse_ancestor_or_target as unsafe_path};
use assistant_assets as assets;
use assistant_assets::{Pin, APP, EXE, KEY, MARK, SCRIPT, VERSION};
use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{pkcs8::DecodePublicKey, Signature, VerifyingKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

fn file(path: &Path, limit: u64) -> Option<File> {
    if unsafe_path(path) {
        return None;
    }
    let md = fs::symlink_metadata(path).ok()?;
    if !md.is_file() || md.len() > limit {
        return None;
    }
    let mut opts = File::options();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ only. Keep the archive immutable through extraction,
        // and keep the pinned executable open until CreateProcess returns.
        opts.share_mode(1);
    }
    opts.open(path).ok()
}

fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    file(path, limit)?
        .take(limit + 1)
        .read_to_end(&mut data)
        .ok()?;
    (data.len() as u64 <= limit).then_some(data)
}

fn json_file(path: &Path) -> Option<Value> {
    serde_json::from_slice(&read(path, 65536)?).ok()
}

fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn key() -> VerifyingKey {
    VerifyingKey::from_public_key_der(&STANDARD.decode(KEY).unwrap()).unwrap()
}

fn signed_manifest(bytes: &[u8], key: &VerifyingKey) -> Option<String> {
    let env: Value = serde_json::from_slice(bytes).ok()?;
    if env["schemaVersion"] != 2 || env.as_object()?.len() != 3 {
        return None;
    }
    let text = env["manifest"].as_str()?;
    if text.len() > 2 * 1024 * 1024 {
        return None;
    }
    let sig = STANDARD.decode(env["signature"].as_str()?).ok()?;
    key.verify_strict(text.as_bytes(), &Signature::from_slice(&sig).ok()?)
        .ok()?;
    Some(text.to_string())
}

fn valid_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit())
        })
}

fn valid_script_pack(pack: &Value) -> Option<()> {
    let api = pack["api"].as_u64()?;
    let version = pack["version"].as_str()?;
    if pack["schemaVersion"] != 1
        || pack["product"] != "silver-assistant-scripts"
        || !(1..=1000).contains(&api)
        || !valid_version(version)
    {
        return None;
    }
    let files = pack["files"].as_object()?;
    if files.len() != 6 {
        return None;
    }
    let key_re = regex::Regex::new(r"^[a-z][a-z_]{0,39}$").ok()?;
    for (name, text) in files {
        let text = text.as_str()?;
        if !key_re.is_match(name) || text.is_empty() || text.len() > 2 * 1024 * 1024 {
            return None;
        }
    }
    for required in [
        "activities",
        "child_session",
        "window_combat",
        "window_mode",
        "window_touch",
        "window_vine",
    ] {
        if !files.contains_key(required) {
            return None;
        }
    }
    let steps = pack["steps"].as_object()?;
    let step_re = regex::Regex::new(r"^[a-zA-Z]{1,40}$").ok()?;
    for (name, pair) in steps {
        let pair = pair.as_array()?;
        if !step_re.is_match(name)
            || pair.len() != 2
            || !pair.iter().all(|v| v.as_str().is_some_and(|s| (1..=200).contains(&s.len())))
        {
            return None;
        }
    }
    Some(())
}

fn signed_scripts(bytes: &[u8], key: &VerifyingKey) -> Option<(Value, Vec<u8>)> {
    let text = signed_manifest(bytes, key)?;
    let pack: Value = serde_json::from_str(&text).ok()?;
    valid_script_pack(&pack)?;
    Some((pack, bytes.to_vec()))
}

fn valid_scripts(dir: &Path) -> Option<(Value, Vec<u8>)> {
    let path = dir.join(SCRIPT);
    let bytes = read(&path, 3 * 1024 * 1024)?;
    signed_scripts(&bytes, &key())
}

fn script_summary(pack: &Value) -> Value {
    let api = pack["api"].as_u64().unwrap_or(0);
    json!({
        "state": if api == 1 { "ready" } else if api < 1 { "old" } else { "new" },
        "version": pack["version"],
        "api": api,
    })
}

fn scripts(dir: &Path) -> Value {
    let path = dir.join(SCRIPT);
    if !unsafe_path(&path) && matches!(path.try_exists(), Ok(false)) {
        return json!({"state":"missing"});
    }
    valid_scripts(dir)
        .map(|(pack, _)| script_summary(&pack))
        .unwrap_or_else(|| json!({"state":"changed"}))
}

/// Return the signed API-1 script sources after validating the complete signed
/// script package. The value is inert data only; callers must never execute it.
pub(super) fn verified_files(dir: &Path) -> Result<Value, &'static str> {
    if unsafe_path(dir) {
        return Err("changed");
    }
    let Some((pack, _)) = valid_scripts(dir) else {
        return Err("changed");
    };
    if pack["api"].as_u64() != Some(1)
        || pack["version"].as_str().is_none_or(|v| {
            crate::catalog::semver_cmp(v, assets::MIN_SCRIPT_VERSION) < 0
        })
    {
        return Err("changed");
    }
    Ok(pack["files"].clone())
}

fn history(dir: &Path) -> Vec<Value> {
    if unsafe_path(dir) {
        return vec![];
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let pattern = regex::Regex::new(
        r"^[0-9]{8}-[0-9]{6}-(check|daily|coffee|vine|combat)-[a-z0-9]{6}\.json$",
    )
    .unwrap();
    let mut names: Vec<_> = entries
        .flatten()
        .take(512)
        .map(|e| e.file_name())
        .filter(|name| pattern.is_match(&name.to_string_lossy()))
        .collect();
    names.sort();
    names
        .into_iter()
        .rev()
        .take(15)
        .filter_map(|name| {
            let record = json_file(&dir.join(&name))?;
            let task = record["task"].as_str()?;
            let reason = record["reason"].as_str()?;
            let at = record["finishedAt"].as_i64()?;
            if !(1..=8_640_000_000_000_000).contains(&at)
                || name.to_str()?.split('-').nth(2)? != task
                || !(1..=48).contains(&reason.len())
                || !reason.bytes().all(|c| c.is_ascii_alphanumeric())
            {
                return None;
            }
            Some(json!({"finishedAt":at,"task":task,"reason":reason}))
        })
        .collect()
}

fn status(dir: &Path) -> Value {
    if unsafe_path(dir) {
        return json!({"install":"changed"});
    }
    if matches!(dir.try_exists(), Ok(false)) {
        return json!({"install":"missing"});
    }
    let marker = read(&dir.join(MARK), 64);
    let (edition, version) = match marker.as_deref().and_then(|m| std::str::from_utf8(m).ok()) {
        Some(assets::FULL_MARK) => ("full", VERSION),
        Some(assets::LEGACY_FULL_MARK) => ("full", "0.0.34"),
        Some(assets::LITE_MARK | assets::LITE_LEGACY_MARK) => ("lite", VERSION),
        _ => return json!({"install":"unmanaged"}),
    };
    let app = dir.join(APP);
    let cfg = json_file(&app.join("app.json")).unwrap_or_default();
    let present = cfg["name"] == "ok-sp"
        && cfg["current_profile"] == "Windows"
        && cfg["current_version"] == format!("v{version}")
        && file(&app.join("working/main.py"), 32 << 20).is_some()
        && file(&app.join("python/pythonw.exe"), 32 << 20).is_some()
        && file(
            &if edition == "lite" {
                app.join("toolbox-lite-manifest.json")
            } else {
                dir.join(EXE)
            },
            128 << 20,
        )
        .is_some();
    json!({"install": if !present {"changed"} else if version!=VERSION {"outdated"} else {"present"},
        "edition":edition, "version":version,"scripts":scripts(dir)})
}

fn digest(mut input: impl Read) -> io::Result<(u64, String)> {
    let mut hash = Sha256::new();
    let size = io::copy(&mut input, &mut hash)?;
    Ok((size, format!("{:x}", hash.finalize())))
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// Keep pinned reference ZIPs: a manifest alone doesn't cover launcher
// configuration, DLL side-loading, or newly inserted Python files.
fn reference_archive(path: &Path, pin: &Pin) -> io::Result<File> {
    use io::Seek;
    let mut f = file(path, pin.bytes).ok_or_else(invalid)?;
    let (size, sha) = digest((&mut f).take(pin.bytes + 1))?;
    if size != pin.bytes || sha != pin.archive {
        return Err(invalid());
    }
    f.rewind()?;
    Ok(f)
}

fn fetch_bytes(url: &str, limit: u64) -> Result<Vec<u8>, &'static str> {
    if crate::test_offline() {
        return Err("network");
    }
    let agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(60)))
        .build()
        .new_agent();
    let mut resp = agent.get(url).call().map_err(|_| "network")?;
    if resp.status().as_u16() != 200 {
        return Err("network");
    }
    let mut data = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|_| "network")?;
    if data.len() as u64 > limit {
        return Err("changed");
    }
    Ok(data)
}

fn download_archive(root: &Path, archive: &Path, pin: &Pin) -> Result<(), &'static str> {
    if unsafe_path(root) || unsafe_path(archive) {
        return Err("changed");
    }
    fs::create_dir_all(root).map_err(|_| "io")?;
    let url = format!("{}{}", assets::ASSISTANT_BASE, pin.zip);
    let agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .new_agent();
    let mut resp = agent.get(url).call().map_err(|_| "network")?;
    if resp.status().as_u16() != 200 {
        return Err("network");
    }
    let tmp = root.join(format!(".{}-{}.part", pin.edition, std::process::id()));
    let mut out = File::create_new(&tmp).map_err(|_| "io")?;
    let res = io::copy(&mut resp.body_mut().as_reader().take(pin.bytes + 1), &mut out);
    drop(out);
    let result = match res {
        Ok(size)
            if size == pin.bytes
                && reference_archive(&tmp, pin).is_ok()
                && !unsafe_path(archive)
                && matches!(archive.try_exists(), Ok(false)) =>
        {
            fs::rename(&tmp, archive).map_err(|_| "io")
        }
        Ok(_) => Err("changed"),
        Err(_) => Err("network"),
    };
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn check_tree(dir: &Path, root: &Path, expected: &HashSet<PathBuf>, depth: usize) -> io::Result<()> {
    if depth > 64 || unsafe_path(dir) {
        return Err(invalid());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if crate::mods::is_reparse_point(&path) {
            return Err(invalid());
        }
        if path.is_dir() {
            check_tree(&path, root, expected, depth + 1)?;
        } else if !expected.contains(&path)
            && !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("log" | "txt" | "json")
            )
            && !(path.parent() == Some(root) && path.file_name().and_then(|n| n.to_str()) == Some(SCRIPT))
        {
            return Err(invalid());
        }
    }
    Ok(())
}

fn bundle(f: File, dir: &Path, extract: bool, pin: &Pin) -> io::Result<()> {
    let mut archive = zip::ZipArchive::new(f)?;
    let mut expected = HashSet::from([dir.join(MARK)]);
    let mut remaining = 2u64 << 30;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.enclosed_name().ok_or_else(invalid)?;
        let rel = name.strip_prefix("ok-sp").map_err(|_| invalid())?;
        if entry.is_symlink()
            || entry.name().contains(':')
            || rel
                .components()
                .any(|p| !matches!(p, std::path::Component::Normal(_)))
        {
            return Err(invalid());
        }
        if entry.is_dir() {
            continue;
        }
        remaining = remaining.checked_sub(entry.size()).ok_or_else(invalid)?;
        let path = dir.join(rel);
        if unsafe_path(&path) || !expected.insert(path.clone()) {
            return Err(invalid());
        }
        if extract {
            fs::create_dir_all(path.parent().ok_or_else(invalid)?)?;
            let mut output = File::create_new(&path)?;
            let size = entry.size();
            if io::copy(&mut entry.by_ref().take(size + 1), &mut output)? != size {
                return Err(invalid());
            }
        } else if rel != Path::new(SCRIPT) {
            let local = file(&path, entry.size()).ok_or_else(invalid)?;
            if digest(local)? != digest(entry)? {
                return Err(invalid());
            }
        }
    }
    for &path in pin.required {
        if !expected.contains(&dir.join(path)) {
            return Err(invalid());
        }
    }
    if extract {
        use io::Write;
        File::create_new(dir.join(MARK))?.write_all(pin.mark.as_bytes())?;
    }
    check_tree(dir, dir, &expected, 0)
}

fn valid_member(rel: &str) -> bool {
    !rel.is_empty()
        && rel.len() <= 512
        && !rel.contains('\\')
        && !rel.contains(':')
        && Path::new(rel)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn verify_manifest(dir: &Path, pin: &Pin) -> io::Result<()> {
    let app = dir.join(APP);
    let manifest_name = if pin.edition == "lite" {
        "toolbox-lite-manifest.json"
    } else {
        "pyappify-package.json"
    };
    let bytes = read(&app.join(manifest_name), 2 * 1024 * 1024).ok_or_else(invalid)?;
    if sha256_bytes(&bytes) != pin.manifest {
        return Err(invalid());
    }
    let manifest: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    let files = manifest["files"].as_object().ok_or_else(invalid)?;
    if files.is_empty() || files.len() > 10_000 {
        return Err(invalid());
    }
    for (rel, meta) in files {
        if !valid_member(rel) {
            return Err(invalid());
        }
        let size = meta["size"].as_u64().ok_or_else(invalid)?;
        let sha = meta["sha256"].as_str().ok_or_else(invalid)?;
        if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) {
            return Err(invalid());
        }
        let path = app.join(rel);
        let local = file(&path, size).ok_or_else(invalid)?;
        if digest(local)? != (size, sha.to_string()) {
            return Err(invalid());
        }
    }
    if let Some(launcher) = pin.launcher {
        let exe = file(&dir.join(EXE), 128 << 20).ok_or_else(invalid)?;
        if digest(exe)?.1 != launcher {
            return Err(invalid());
        }
    }
    if let Some((size, sha, name)) = pin.activity {
        let activity = file(&dir.join(name), size).ok_or_else(invalid)?;
        if digest(activity)? != (size, sha.to_string()) {
            return Err(invalid());
        }
    }
    Ok(())
}

fn verify_installed(dir: &Path, pin: &Pin, archive: &Path) -> io::Result<()> {
    let reference = reference_archive(archive, pin)?;
    bundle(reference, dir, false, pin)?;
    verify_manifest(dir, pin)?;
    verified_files(dir).map_err(|_| invalid())?;
    Ok(())
}

fn install(root: &Path, dir: &Path, reference: File, pin: &Pin) -> io::Result<()> {
    let stage = root.join(format!(".install-{}-{}", pin.edition, std::process::id()));
    fs::create_dir(&stage)?;
    let result = bundle(reference, &stage, true, pin).and_then(|_| {
        if unsafe_path(dir)
            || dir.try_exists()?
            || status(&stage)["install"] != "present"
            || verified_files(&stage).is_err()
        {
            return Err(invalid());
        }
        fs::rename(&stage, dir)
    });
    if result.is_err() && !unsafe_path(&stage) {
        let _ = fs::remove_dir_all(stage);
    }
    result
}

fn replace_file(tmp: &Path, target: &Path) -> io::Result<()> {
    if unsafe_path(tmp) || unsafe_path(target) {
        return Err(invalid());
    }
    let unique = format!(
        ".{}.rollback-{}-{}",
        target.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    );
    let backup = target.with_file_name(unique);
    let existed = matches!(target.try_exists(), Ok(true));
    if existed {
        fs::rename(target, &backup)?;
    }
    match fs::rename(tmp, target) {
        Ok(()) => {
            if existed {
                let _ = fs::remove_file(backup);
            }
            Ok(())
        }
        Err(err) => {
            if existed {
                let _ = fs::rename(&backup, target);
            }
            Err(err)
        }
    }
}

fn script_offer() -> Result<assistant_assets::ScriptOffer, &'static str> {
    let public = key();
    let mut saw_network = false;
    for url in assets::SCRIPT_INDEXES {
        match fetch_bytes(url, 1024 * 1024) {
            Ok(bytes) => {
                let Some(manifest) = signed_manifest(&bytes, &public) else {
                    return Err("changed");
                };
                return assistant_assets::parse_script_offer(&manifest).ok_or("changed");
            }
            Err(_) => saw_network = true,
        }
    }
    Err(if saw_network { "network" } else { "changed" })
}

fn update_scripts(root: &Path, dir: &Path) -> Result<(), &'static str> {
    if unsafe_path(root) || unsafe_path(dir) {
        return Err("changed");
    }
    let offer = script_offer()?;
    if crate::catalog::semver_cmp(&offer.version, assets::MIN_SCRIPT_VERSION) < 0 {
        return Err("changed");
    }
    if let Some((pack, _)) = valid_scripts(dir) {
        if pack["version"].as_str().is_some_and(|v| {
            crate::catalog::semver_cmp(v, &offer.version) >= 0
        }) {
            return Ok(());
        }
    }
    let bytes = fetch_bytes(&offer.url, offer.size)?;
    if bytes.len() as u64 != offer.size || sha256_bytes(&bytes) != offer.sha256 {
        return Err("changed");
    }
    let Some((pack, _)) = signed_scripts(&bytes, &key()) else {
        return Err("changed");
    };
    if pack["api"].as_u64() != Some(1) {
        return Err("changed");
    }
    fs::create_dir_all(root).map_err(|_| "io")?;
    let tmp = root.join(format!(
        ".scripts-{}-{}.part",
        std::process::id(),
        chrono::Utc::now().timestamp_micros()
    ));
    {
        use io::Write;
        let mut out = File::create_new(&tmp).map_err(|_| "io")?;
        if let Err(_) = out.write_all(&bytes) {
            drop(out);
            let _ = fs::remove_file(&tmp);
            return Err("io");
        }
    }
    let target = dir.join(SCRIPT);
    let result = replace_file(&tmp, &target).map_err(|_| "io");
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

fn elevated() -> bool {
    #[cfg(windows)]
    // SAFETY: checks membership of the calling token; no pointers or handles.
    unsafe {
        windows::Win32::UI::Shell::IsUserAnAdmin().as_bool()
    }
    #[cfg(not(windows))]
    {
        true
    }
}

fn pin_for_edition(edition: &str) -> Option<&'static Pin> {
    match edition {
        "full" => Some(&assets::FULL),
        "lite" => Some(&assets::LITE),
        _ => None,
    }
}

/// Return the fixed installed assistant root only after the current pinned
/// reference ZIP, every installed code file, the official file manifest, and
/// the signed scripts validate. Intended for explicit user-started task runs;
/// it performs no download, replacement, elevation, or process launch.
pub fn verified_runtime(env: &WriteEnv) -> Result<PathBuf, &'static str> {
    if elevated() {
        return Err("admin");
    }
    let root = env.user_data.join("modules/silver/assistants");
    let dir = root.join("ok-sp");
    if !root.is_absolute() || unsafe_path(&root) || unsafe_path(&dir) {
        return Err("changed");
    }
    let state = status(&dir);
    if state["install"] != "present" || state["version"] != VERSION {
        return Err("changed");
    }
    let pin = pin_for_edition(state["edition"].as_str().ok_or("changed")?).ok_or("changed")?;
    let archive = root.join(pin.zip);
    verify_installed(&dir, pin, &archive).map_err(|_| "changed")?;
    Ok(dir)
}

fn ensure_archive(root: &Path, pin: &Pin) -> Result<File, &'static str> {
    let archive = root.join(pin.zip);
    if matches!(archive.try_exists(), Ok(false)) {
        download_archive(root, &archive, pin)?;
    }
    reference_archive(&archive, pin).map_err(|_| "changed")
}

fn run(env: &WriteEnv, req: &Value) -> Result<Value, &'static str> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.try_lock().map_err(|_| "busy")?;
    let action = req["action"].as_str().ok_or("request")?;
    if req.as_object().is_none_or(|o| o.len() != 1)
        || !matches!(
            action,
            "status" | "downloadFull" | "downloadLite" | "updateScripts" | "verify" | "configure"
        )
    {
        return Err("request");
    }
    let root = env.user_data.join("modules/silver/assistants");
    let dir = root.join("ok-sp");
    let mut state = status(&dir);
    let admin = elevated();
    if action != "status" {
        if admin {
            return Err("admin");
        }
        if env.game_running() {
            return Err("running");
        }
        if !root.is_absolute() || unsafe_path(&root) {
            return Err("changed");
        }
        let missing = state["install"] == "missing";
        let present = state["install"] == "present";
        let edition = state["edition"].as_str().unwrap_or("");
        match action {
            "downloadFull" if !missing && (!present || edition != "full") => return Err("changed"),
            "downloadLite" if !missing && (!present || edition != "lite") => return Err("changed"),
            "updateScripts" | "verify" if !present => return Err("changed"),
            "configure" if !present || edition != "full" => return Err("changed"),
            _ => {}
        }
        if action == "downloadFull" || action == "downloadLite" {
            let pin = if action == "downloadLite" { &assets::LITE } else { &assets::FULL };
            let reference = ensure_archive(&root, pin)?;
            if missing {
                install(&root, &dir, reference, pin).map_err(|_| "io")?;
            } else {
                verify_installed(&dir, pin, &root.join(pin.zip)).map_err(|_| "changed")?;
            }
            state = status(&dir);
        } else if action == "updateScripts" {
            update_scripts(&root, &dir)?;
            state = status(&dir);
        } else {
            let pin = pin_for_edition(edition).ok_or("changed")?;
            verify_installed(&dir, pin, &root.join(pin.zip)).map_err(|_| "changed")?;
            if action == "configure" {
                let exe = dir.join(EXE);
                let mut launcher = file(&exe, 128 << 20).ok_or("changed")?;
                if digest(&mut launcher).map_err(|_| "changed")?.1 != assets::FULL.launcher.ok_or("changed")?
                    || unsafe_path(&exe)
                {
                    return Err("changed");
                }
                env.host
                    .spawn(&SpawnRequest {
                        exe: exe.to_str().ok_or("io")?.into(),
                        args: vec![],
                        elevated: false,
                        wait: false,
                    })
                    .map_err(|_| "launch")?;
                drop(launcher);
            }
        }
    }
    let edition = state["edition"].as_str().unwrap_or("full");
    let reference_zip = if edition == "lite" { assets::LITE.zip } else { assets::FULL.zip };
    let reference_size = if edition == "lite" { assets::LITE.bytes } else { assets::FULL.bytes };
    state["ok"] = json!(true);
    state["restricted"] = json!(admin);
    state["directory"] = json!(dir);
    state["reference"] = json!(file(&root.join(reference_zip), reference_size).is_some());
    state["history"] = json!(history(&env.user_data.join("silver/assistant-logs")));
    Ok(state)
}

pub fn assistant(env: &WriteEnv, req: &Value) -> Value {
    run(env, req).unwrap_or_else(|code| json!({"ok":false,"error":{"code":code}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::io::Write;

    #[test]
    fn signed_api_and_tamper() {
        let key = SigningKey::from_bytes(&[8; 32]);
        for api in [1, 2] {
            let manifest=json!({"product":"silver-assistant-scripts","schemaVersion":1,"version":"1.2.3","steps":{},"api":api,
                "files":{"activities":"a","child_session":"b","window_combat":"c","window_mode":"d","window_touch":"e","window_vine":"f"}}).to_string();
            let signature = STANDARD.encode(key.sign(manifest.as_bytes()).to_bytes());
            let bytes =
                json!({"schemaVersion":2,"manifest":manifest,"signature":signature}).to_string();
            let parse = |s: &str| signed_scripts(s.as_bytes(), &key.verifying_key());
            assert_eq!(
                parse(&bytes).unwrap().0["api"],
                api
            );
            assert!(parse(&bytes.replace("1.2.3", "1.2.4")).is_none());
        }
    }

    #[test]
    fn temporary_package_and_host_guards() {
        let root = std::env::temp_dir().join(format!(
            "assistant-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir(&root).unwrap();
        let host = crate::host::RecordingHost::new();
        let env = WriteEnv::new(
            &crate::readers::Ctx {
                user_data: root.clone(),
                game: None,
            },
            &host,
        );
        let dir = root.join("modules/silver/assistants/ok-sp");
        assert_eq!(
            assistant(&env, &json!({"action":"status"}))["install"],
            "missing"
        );
        assert!(!dir.exists());
        assert!(verified_runtime(&env).is_err());
        let path = root.join("fixture.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for name in [
            EXE,
            SCRIPT,
            "data/apps/ok-sp/app.json",
            "data/apps/ok-sp/working/main.py",
            "data/apps/ok-sp/python/pythonw.exe",
        ] {
            zip.start_file(
                format!("ok-sp/{name}"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(
                br#"{"name":"ok-sp","current_profile":"Windows","current_version":"v0.0.35"}"#,
            )
            .unwrap();
        }
        drop(zip.finish().unwrap());
        assert!(reference_archive(&path, &assets::FULL).is_err());
        let unpack = |extract| bundle(File::open(&path).unwrap(), &dir, extract, &assets::FULL);
        unpack(true).unwrap();
        unpack(false).unwrap();
        assert_eq!(status(&dir)["install"], "present");
        fs::write(dir.join(SCRIPT), "{}").unwrap();
        assert_eq!(status(&dir)["scripts"]["state"], "changed");
        fs::remove_file(dir.join(SCRIPT)).unwrap();
        fs::write(dir.join(EXE), "tampered").unwrap();
        assert!(unpack(false).is_err());
        for req in [
            json!({"action":"configure","exe":"foo"}),
            json!({"action":"daily"}),
            json!({"action":"configure"}),
        ] {
            assert_eq!(assistant(&env, &req)["ok"], false);
        }
        assert!(host.recorded().is_empty());
        let logs = root.join("silver/assistant-logs");
        fs::create_dir_all(&logs).unwrap();
        let name = logs.join("20260101-080000-coffee-abc123.json");
        fs::write(
            &name,
            br#"{"finishedAt":1,"task":"coffee","reason":"settled","ignored":"secret"}"#,
        )
        .unwrap();
        assert_eq!(
            history(&logs),
            vec![json!({"finishedAt":1,"task":"coffee","reason":"settled"})]
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn temporary_script_replace_preserves_existing_on_failure() {
        let root = std::env::temp_dir().join(format!(
            "assistant-replace-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_micros()
        ));
        fs::create_dir(&root).unwrap();
        let target = root.join(SCRIPT);
        let tmp = root.join("incoming.part");
        fs::write(&target, b"old").unwrap();
        fs::write(&tmp, b"new").unwrap();
        replace_file(&tmp, &target).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert!(!tmp.exists());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    #[ignore]
    fn real_bundles() {
        let bundles = PathBuf::from(
            std::env::var_os("SILVERNIA_TEST_BUNDLES")
                .expect("SILVERNIA_TEST_BUNDLES must name an absolute directory"),
        );
        assert!(bundles.is_absolute() && !unsafe_path(&bundles));
        for (name, pin) in [("lite.zip", &assets::LITE), ("full.zip", &assets::FULL)] {
            let archive = bundles.join(name);
            let scratch = std::env::temp_dir().join(format!(
                "assistant-real-{}-{}-{}",
                pin.edition,
                std::process::id(),
                chrono::Utc::now().timestamp_micros()
            ));
            fs::create_dir(&scratch).unwrap();
            let dir = scratch.join("ok-sp");
            let result: io::Result<()> = (|| {
                let reference = reference_archive(&archive, pin)?;
                install(&scratch, &dir, reference, pin)?;
                assert_eq!(status(&dir)["install"], "present");
                assert_eq!(status(&dir)["version"], VERSION);
                verify_installed(&dir, pin, &archive)?;
                let files = verified_files(&dir).map_err(|_| invalid())?;
                assert_eq!(files.as_object().map(|o| o.len()), Some(6));
                Ok(())
            })();
            let _ = fs::remove_dir_all(&scratch);
            result.unwrap();
        }
    }
}
