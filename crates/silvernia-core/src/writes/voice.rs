//! Explicit voice package actions. Neither URLs nor paths come from IPC.
use super::{engine::WriteEnv, gfx::orch::GameLock};
use crate::mods::has_reparse_ancestor_or_target;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};

const MANIFEST: &str = "https://assets.silverpalacetools.com/vi-tools/manifest.json";
const BASE: &str = "https://assets.silverpalacetools.com/vi-tools/voice";
const PAK: &str = "pakchunk99999-ViVoice-WindowsClient_99_P.pak";
const LIMIT: u64 = 4 * 1024 * 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize, Serialize)]
struct Remote {
    version: String,
    game_version: String,
    #[serde(skip_serializing)]
    url: String,
    sha256: String,
    size_bytes: u64,
    part_bytes: u64,
    #[serde(default)]
    notes: String,
}

fn parse_manifest(bytes: &[u8]) -> Result<Remote> {
    #[derive(Deserialize)]
    struct Manifest {
        voice: Remote,
    }
    let mut v = serde_json::from_slice::<Manifest>(bytes)
        .map_err(|_| "manifest")?
        .voice;
    let version = |s: &str| {
        !s.is_empty()
            && s.len() <= 80
            && !s.starts_with('.')
            && !s.contains("..")
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    };
    if !version(&v.version)
        || !version(&v.game_version)
        || v.url != format!("{BASE}/{}/{PAK}", v.version)
        || v.sha256.len() != 64
        || !v.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || !(1..=LIMIT).contains(&v.size_bytes)
        || !(1..=LIMIT).contains(&v.part_bytes)
        || v.notes.len() > 8192
    {
        return Err("manifest");
    }
    v.sha256.make_ascii_lowercase();
    Ok(v)
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .into()
}

fn manifest() -> Result<Remote> {
    let response = agent(20).get(MANIFEST).call().map_err(|_| "network")?;
    if response.status() != 200 {
        return Err("network");
    }
    let mut data = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(262145)
        .read_to_end(&mut data)
        .map_err(|_| "network")?;
    if data.len() > 262144 {
        return Err("manifest");
    }
    parse_manifest(&data)
}

fn copy_exact(input: impl Read, out: &mut File, expected: u64) -> Result<()> {
    let n = io::copy(&mut input.take(expected + 1), out).map_err(|_| "io")?;
    if n != expected {
        return Err("integrity");
    }
    Ok(())
}

fn download(remote: &Remote, out: &mut File) -> Result<()> {
    let client = agent(600);
    let mut start = 0;
    let size = remote.size_bytes;
    while start < size {
        let end = (start + remote.part_bytes.max(1024 * 1024)).min(size) - 1;
        let response = client
            .get(&remote.url)
            .header("Accept-Encoding", "identity")
            .header("Range", format!("bytes={start}-{end}"))
            .call()
            .map_err(|_| "network")?;
        // A server that ignores Range may send the entire package once.
        if start == 0 && response.status() == 200 {
            return copy_exact(response.into_body().into_reader(), out, size);
        }
        let range = format!("bytes {start}-{end}/{size}");
        if response.status() != 206
            || response
                .headers()
                .get("Content-Range")
                .and_then(|h| h.to_str().ok())
                != Some(range.as_str())
        {
            return Err("network");
        }
        copy_exact(response.into_body().into_reader(), out, end - start + 1)?;
        start = end + 1;
    }
    Ok(())
}

fn safe(path: &Path) -> Result<()> {
    if has_reparse_ancestor_or_target(path) {
        return Err("unsafe");
    }
    Ok(())
}

fn size(path: &Path) -> Result<Option<u64>> {
    safe(path)?;
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(Some(m.len())),
        Ok(_) => Err("unsafe"),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err("io"),
    }
}

#[derive(Serialize, PartialEq, Debug)]
struct Fingerprint {
    size_bytes: u64,
    sha256: String,
}

fn fingerprint(path: &Path) -> Result<Option<Fingerprint>> {
    let Some(len) = size(path)? else {
        return Ok(None);
    };
    if len > LIMIT {
        return Err("integrity");
    }
    let mut hash = Sha256::new();
    let input = File::open(path).map_err(|_| "io")?;
    if io::copy(&mut input.take(len + 1), &mut hash).map_err(|_| "io")? != len {
        return Err("changed");
    }
    Ok(Some(Fingerprint {
        size_bytes: len,
        sha256: format!("{:x}", hash.finalize()),
    }))
}

// A single atomic backup contains [length LE][SHA256 hex][original bytes].
// No sidecar that can drift out of sync, and no network needed to restore.
fn backup_header(input: &mut File) -> Result<Fingerprint> {
    let mut len = [0; 8];
    let mut hash = [0; 64];
    input
        .read_exact(&mut len)
        .and_then(|_| input.read_exact(&mut hash))
        .map_err(|_| "integrity")?;
    let size_bytes = u64::from_le_bytes(len);
    if size_bytes > LIMIT
        || !hash.iter().all(u8::is_ascii_hexdigit)
        || input.metadata().map_err(|_| "io")?.len() != size_bytes + 72
    {
        return Err("integrity");
    }
    Ok(Fingerprint {
        size_bytes,
        sha256: String::from_utf8(hash.to_vec()).map_err(|_| "integrity")?,
    })
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() && safe(&self.0).is_ok() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

impl Stage {
    fn write(dst: &Path, fill: impl FnOnce(&mut File) -> Result<()>) -> Result<Self> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "io")?
            .as_nanos();
        let path = dst.with_extension(format!("{}.{nonce}.tmp", std::process::id()));
        safe(&path)?;
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|_| "io")?;
        let stage = Stage(path);
        let result = fill(&mut file).and_then(|_| file.sync_all().map_err(|_| "io"));
        drop(file);
        result?;
        Ok(stage)
    }

    fn commit(mut self, dst: &Path) -> Result<()> {
        safe(&self.0)?;
        safe(dst)?;
        fs::rename(&self.0, dst).map_err(|_| "io")?;
        self.0.clear();
        Ok(())
    }
}

fn replace(
    pak: &Path,
    backup: &Path,
    expected: &Fingerprint,
    save_old: bool,
    running: impl Fn() -> bool,
    fill: impl FnOnce(&mut File) -> Result<()>,
) -> Result<()> {
    if running() {
        return Err("running");
    }
    let original = fingerprint(pak)?;
    if original.as_ref() == Some(expected) {
        return Ok(());
    }
    let stage = Stage::write(pak, fill)?;
    if fingerprint(&stage.0)?.as_ref() != Some(expected) {
        return Err("integrity");
    }
    if fingerprint(pak)? != original {
        return Err("changed");
    }
    if let Some(old) = original.filter(|_| save_old) {
        let copy = Stage::write(backup, |out| {
            out.write_all(&old.size_bytes.to_le_bytes())
                .and_then(|_| out.write_all(old.sha256.as_bytes()))
                .map_err(|_| "io")?;
            safe(pak)?;
            copy_exact(File::open(pak).map_err(|_| "io")?, out, old.size_bytes)
        })?;
        safe(&copy.0)?;
        let mut file = File::open(&copy.0).map_err(|_| "io")?;
        let header = backup_header(&mut file)?;
        let mut hash = Sha256::new();
        io::copy(&mut file, &mut hash).map_err(|_| "io")?;
        if header != old || format!("{:x}", hash.finalize()) != old.sha256 {
            return Err("integrity");
        }
        drop(file);
        if running() {
            return Err("running");
        }
        copy.commit(backup)?;
    }
    if running() {
        return Err("running");
    }
    stage.commit(pak)
}

fn restore(pak: &Path, backup: &Path, running: impl Fn() -> bool) -> Result<()> {
    size(backup)?.ok_or("backup")?;
    let mut input = File::open(backup).map_err(|_| "io")?;
    let expected = backup_header(&mut input)?;
    replace(pak, backup, &expected, false, running, |out| {
        copy_exact(input, out, expected.size_bytes)
    })
}

fn report(pak: &Path, backup: &Path, remote: Option<Remote>) -> Result<Value> {
    let local = fingerprint(pak)?;
    let status = match (&local, &remote) {
        (None, _) => "missing",
        (_, None) => "unknown",
        (Some(l), Some(r)) if l.size_bytes == r.size_bytes && l.sha256 == r.sha256 => "current",
        _ => "stale",
    };
    Ok(
        json!({"ok":true, "local":local, "remote":remote, "status":status, "backup":size(backup)?.is_some()}),
    )
}

fn run(env: &WriteEnv, action: &str) -> Result<Value> {
    if !matches!(action, "check" | "install" | "restore") {
        return Err("action");
    }
    let game = env.game.as_ref().ok_or("game")?;
    let bin = game
        .root
        .join("SilverPalace")
        .join("Binaries")
        .join("Win64");
    if !game.root.is_absolute()
        || game.root.components().any(|c| c == Component::ParentDir)
        || bin != game.bin_dir
        || !bin.is_dir()
    {
        return Err("game");
    }
    safe(&bin)?;
    let pak = bin.join(PAK);
    let backup = pak.with_extension("pak.voice-backup");
    size(&pak)?;
    size(&backup)?;
    let _lock = if action != "check" {
        if env.game_running() {
            return Err("running");
        }
        Some(GameLock::acquire(&bin).map_err(|_| "locked")?)
    } else {
        None
    };
    let remote = match action {
        "install" => {
            let v = manifest()?;
            let expected = Fingerprint {
                size_bytes: v.size_bytes,
                sha256: v.sha256.clone(),
            };
            replace(
                &pak,
                &backup,
                &expected,
                true,
                || env.game_running(),
                |out| download(&v, out),
            )?;
            Some(v)
        }
        "restore" => {
            restore(&pak, &backup, || env.game_running())?;
            None
        }
        _ => manifest().ok(),
    };
    report(&pak, &backup, remote)
}

pub fn voice(env: &super::engine::WriteEnv, action: &str) -> Value {
    run(env, action).unwrap_or_else(|code| json!({"ok":false,"error":code}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(test: impl FnOnce(&Path, &Path)) {
        let root = std::env::temp_dir().join(format!(
            "voice-{}-{:?}-{}",
            std::process::id(),
            std::thread::current().id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let pak = root.join(PAK);
        test(&pak, &pak.with_extension("pak.voice-backup"));
        fs::remove_dir_all(root).unwrap();
    }

    fn fixture() -> Value {
        json!({"voice":{
            "version":"2026.12.29-v1","game_version":"1.0.1.21",
            "url":format!("{BASE}/2026.12.29-v1/{PAK}"),
            "sha256":format!("{:x}", Sha256::digest(b"new")),
            "size_bytes":3,"part_bytes":67108864,"notes":"synthetic"
        }})
    }

    #[test]
    fn rejects_noncanonical_release() {
        for url in [
            format!("https://assets.silverpalacetools.com@evil.invalid/vi-tools/voice/2026.12.29-v1/{PAK}"),
            format!("{BASE}/2026.12.29-v1/{PAK}?extra"),
            format!("{BASE}/2026.12.29-v1/../{PAK}"),
        ] {
            let mut value = fixture();
            value["voice"]["url"] = json!(url);
            assert!(parse_manifest(value.to_string().as_bytes()).is_err());
        }
        for (k, value) in [
            ("sha256", json!("x")),
            ("size_bytes", json!(LIMIT + 1)),
            ("part_bytes", json!(0)),
        ] {
            let mut bad = fixture();
            bad["voice"][k] = value;
            assert!(parse_manifest(bad.to_string().as_bytes()).is_err());
        }
    }

    #[test]
    fn verified_update_and_offline_restore() {
        temp(|pak, backup| {
            let remote = || parse_manifest(fixture().to_string().as_bytes()).unwrap();
            let status = || report(pak, backup, Some(remote())).unwrap();
            assert_eq!(status()["status"], "missing");
            fs::write(pak, b"old").unwrap();
            assert_eq!(status()["status"], "stale");
            let expected = Fingerprint {
                size_bytes: 3,
                sha256: remote().sha256,
            };
            let install = |bytes: &[u8]| {
                replace(
                    pak,
                    backup,
                    &expected,
                    true,
                    || false,
                    |out| copy_exact(bytes, out, 3),
                )
            };
            for data in [&b"no"[..], b"bad", b"long"] {
                assert_eq!(install(data), Err("integrity"));
                assert_eq!(fs::read(pak).unwrap(), b"old");
                assert!(!backup.exists());
            }
            install(b"new").unwrap();
            assert_eq!(status()["status"], "current");
            assert!(status()["remote"].get("url").is_none());
            assert_eq!(restore(pak, backup, || true), Err("running"));
            restore(pak, backup, || false).unwrap();
            assert_eq!(fs::read(pak).unwrap(), b"old");
            assert_eq!(report(pak, backup, None).unwrap()["status"], "unknown");
            fs::write(pak, b"new").unwrap();
            let mut corrupt = fs::read(backup).unwrap();
            corrupt[72] ^= 1;
            fs::write(backup, corrupt).unwrap();
            assert_eq!(restore(pak, backup, || false), Err("integrity"));
            assert_eq!(fs::read(pak).unwrap(), b"new");
            assert_eq!(fs::read_dir(pak.parent().unwrap()).unwrap().count(), 2);
        });
    }

    #[test]
    fn rejects_concurrent_lock_and_mid_transfer_launch() {
        temp(|pak, backup| {
            let bin = pak.parent().unwrap();
            let _lock = GameLock::acquire(bin).unwrap();
            assert!(GameLock::acquire(bin).is_err());
            let running = std::cell::Cell::new(false);
            let expected = Fingerprint {
                size_bytes: 3,
                sha256: format!("{:x}", Sha256::digest(b"new")),
            };
            fs::write(pak, b"old").unwrap();
            let result = replace(
                pak,
                backup,
                &expected,
                true,
                || running.get(),
                |out| {
                    running.set(true);
                    copy_exact(&b"new"[..], out, 3)
                },
            );
            assert_eq!(result, Err("running"));
            assert_eq!(fs::read(pak).unwrap(), b"old");
            assert!(!backup.exists());
        });
    }

    #[test]
    fn refuses_links() {
        temp(|pak, backup| {
            fs::write(backup, b"not a pak").unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(backup, pak).unwrap();
            #[cfg(windows)]
            if let Err(e) = std::os::windows::fs::symlink_file(backup, pak) {
                if e.raw_os_error() == Some(1314) {
                    return;
                }
                panic!("{e}");
            }
            assert_eq!(fingerprint(pak), Err("unsafe"));
        });
    }
}
