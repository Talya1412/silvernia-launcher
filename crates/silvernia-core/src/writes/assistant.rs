//! Optional ok-sp integration. Pins and signed script format: Toolbox 1.7.7
//! main process (rp, _A, ut, ep, nI). Never run scripts or request elevation.
use super::engine::WriteEnv;
use crate::{host::SpawnRequest, mods::has_reparse_ancestor_or_target as unsafe_path};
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

const APP: &str = "data/apps/ok-sp";
const VERSION: &str = "0.0.35";
const MARK: &str = ".silver-toolbox-install";
const EXE: &str = "ok-sp.exe";
const SCRIPT: &str = "toolbox-scripts.spscripts";
const KEY: &str = "MCowBQYDK2VwAyEAMpD7cLsnkwC0O7iRwEv6Rc3zYoIfbl1WrtuN/NXDsKM=";
const FULL_MARK: &str = "b045729b55b9f0f9799b8de621b0a65512f0bcf059430a483ae86986600977cf";
const LITE_MARK: &str = "cd0c97fd5e67b39797271d4efcd9b910c98616e938eb0b39e0a2c0cd0b224f8b";
const LEGACY: &str = "33fe684c0c21721e4461b526a3c69a5e2a965b0f9e98dae3d24e28bcc5a9affc";
const FULL_ZIP: &str = "silver-assistant-full-v0.0.35.zip";
const SIZE: u64 = 211_498_808;
const SHA: &str = "f3f21a009a0464b53ce6e87ac9f926a7800ad42251951d89df617f6a9ac5eeeb";
const LAUNCHER_SHA: &str = "7a730afb22727497d01f881fcdb583963bbe588f5b91cff3daa4e1cace371f03";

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

fn signed_scripts(bytes: &[u8], key: &VerifyingKey) -> Option<Value> {
    let env: Value = serde_json::from_slice(bytes).ok()?;
    if env["schemaVersion"] != 2 || env.as_object()?.len() != 3 {
        return None;
    }
    let text = env["manifest"].as_str()?;
    let sig = STANDARD.decode(env["signature"].as_str()?).ok()?;
    key.verify_strict(text.as_bytes(), &Signature::from_slice(&sig).ok()?)
        .ok()?;
    let pack: Value = serde_json::from_str(text).ok()?;
    let api = pack["api"].as_u64()?;
    let version = pack["version"].as_str()?;
    if pack["schemaVersion"] != 1
        || pack["product"] != "silver-assistant-scripts"
        || !(1..=1000).contains(&api)
        || !regex::Regex::new(r"^[0-9]{1,6}\.[0-9]{1,6}\.[0-9]{1,6}$")
            .ok()?
            .is_match(version)
        || !pack["steps"].is_object()
        || ![
            "activities",
            "child_session",
            "window_combat",
            "window_mode",
            "window_touch",
            "window_vine",
        ]
        .iter()
        .all(|k| pack["files"][*k].as_str().is_some_and(|v| !v.is_empty()))
    {
        return None;
    }
    Some(
        json!({"state":if api == 1 {"compatible"} else {"unsupported"}, "version":version, "api":api}),
    )
}

fn scripts(dir: &Path) -> Value {
    let path = dir.join(SCRIPT);
    if !unsafe_path(&path) && matches!(path.try_exists(), Ok(false)) {
        return json!({"state":"missing"});
    }
    let key = VerifyingKey::from_public_key_der(&STANDARD.decode(KEY).unwrap()).unwrap();
    read(&path, 2 << 20)
        .and_then(|b| signed_scripts(&b, &key))
        .unwrap_or_else(|| json!({"state":"changed"}))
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
        Some(FULL_MARK) => ("full", VERSION),
        Some(LEGACY) => ("full", "0.0.34"),
        Some(LITE_MARK | "3411073ea64c5a1d4bd769c31b8b7e12c20a53efe376fbdd4d51ca735830e7dd") => {
            ("lite", VERSION)
        }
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

// Keep a pinned reference ZIP: the upstream manifest alone doesn't cover
// launcher configuration, DLL side-loading, or newly inserted Python files.
fn reference(path: &Path) -> io::Result<File> {
    use io::Seek;
    let mut f = file(path, SIZE).ok_or_else(invalid)?;
    let (size, sha) = digest((&mut f).take(SIZE + 1))?;
    if size != SIZE || sha != SHA {
        return Err(invalid());
    }
    f.rewind()?;
    Ok(f)
}

fn download(root: &Path, archive: &Path) -> Result<(), &'static str> {
    if unsafe_path(root) || unsafe_path(archive) {
        return Err("changed");
    }
    fs::create_dir_all(root).map_err(|_| "io")?;
    let agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .new_agent();
    let mut resp = agent
        .get(format!(
            "https://dl.modulus.top/releases/silverpalace-toolbox/assistants/{FULL_ZIP}"
        ))
        .call()
        .map_err(|_| "network")?;
    if resp.status().as_u16() != 200 {
        return Err("network");
    }
    let tmp = root.join(format!(".full-{}.part", std::process::id()));
    let mut out = File::create_new(&tmp).map_err(|_| "io")?;
    let res = io::copy(&mut resp.body_mut().as_reader().take(SIZE + 1), &mut out);
    drop(out);
    let result = match res {
        Ok(SIZE)
            if reference(&tmp).is_ok()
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

fn check_tree(dir: &Path, expected: &HashSet<PathBuf>, depth: usize) -> io::Result<()> {
    if depth > 64 || unsafe_path(dir) {
        return Err(invalid());
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if crate::mods::is_reparse_point(&path) {
            return Err(invalid());
        }
        if path.is_dir() {
            check_tree(&path, expected, depth + 1)?;
        } else if !expected.contains(&path)
            && !matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("log" | "txt" | "json")
            )
        {
            return Err(invalid());
        }
    }
    Ok(())
}

fn bundle(f: File, dir: &Path, extract: bool) -> io::Result<()> {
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
        } else {
            let local = file(&path, entry.size()).ok_or_else(invalid)?;
            if digest(local)? != digest(entry)? {
                return Err(invalid());
            }
        }
    }
    for path in [
        EXE,
        "data/apps/ok-sp/app.json",
        "data/apps/ok-sp/working/main.py",
        "data/apps/ok-sp/python/pythonw.exe",
    ] {
        if !expected.contains(&dir.join(path)) {
            return Err(invalid());
        }
    }
    if extract {
        use io::Write;
        File::create_new(dir.join(MARK))?.write_all(FULL_MARK.as_bytes())?;
    }
    check_tree(dir, &expected, 0)
}

fn install(root: &Path, dir: &Path, reference: File) -> io::Result<()> {
    let stage = root.join(format!(".install-full-{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = bundle(reference, &stage, true).and_then(|_| {
        if unsafe_path(dir) || dir.try_exists()? || status(&stage)["install"] != "present" {
            return Err(invalid());
        }
        fs::rename(&stage, dir)
    });
    if result.is_err() && !unsafe_path(&stage) {
        let _ = fs::remove_dir_all(stage);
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

fn run(env: &WriteEnv, req: &Value) -> Result<Value, &'static str> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.try_lock().map_err(|_| "busy")?;
    let action = req["action"].as_str().ok_or("request")?;
    if req.as_object().is_none_or(|o| o.len() != 1)
        || !matches!(action, "status" | "downloadFull" | "verify" | "configure")
    {
        return Err("request");
    }
    let root = env.user_data.join("modules/silver/assistants");
    let dir = root.join("ok-sp");
    let archive = root.join(FULL_ZIP);
    let mut state = status(&dir);
    let admin = elevated();
    if action != "status" {
        if admin {
            return Err("admin");
        }
        let missing = state["install"] == "missing";
        if !root.is_absolute()
            || unsafe_path(&root)
            || (!missing && (state["install"] != "present" || state["edition"] != "full"))
        {
            return Err("changed");
        }
        if action == "downloadFull" && matches!(archive.try_exists(), Ok(false)) {
            download(&root, &archive)?;
        }
        let reference = reference(&archive).map_err(|_| "changed")?;
        if action == "downloadFull" && missing {
            install(&root, &dir, reference).map_err(|_| "io")?;
            state = status(&dir);
        } else {
            bundle(reference, &dir, false).map_err(|_| "changed")?;
            if action == "configure" {
                let exe = dir.join(EXE);
                let mut launcher = file(&exe, 128 << 20).ok_or("changed")?;
                if digest(&mut launcher).map_err(|_| "changed")?.1 != LAUNCHER_SHA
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
    state["ok"] = json!(true);
    state["restricted"] = json!(admin);
    state["directory"] = json!(dir);
    state["reference"] = json!(file(&archive, SIZE).is_some());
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
                parse(&bytes).unwrap()["state"],
                if api == 1 {
                    "compatible"
                } else {
                    "unsupported"
                }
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
        let path = root.join("fixture.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for name in [
            EXE,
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
        assert!(reference(&path).is_err());
        let unpack = |extract| bundle(File::open(&path).unwrap(), &dir, extract);
        unpack(true).unwrap();
        unpack(false).unwrap();
        assert_eq!(status(&dir)["install"], "present");
        fs::write(dir.join(SCRIPT), "{}").unwrap();
        assert_eq!(status(&dir)["scripts"]["state"], "changed");
        assert!(unpack(false).is_err());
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
}
