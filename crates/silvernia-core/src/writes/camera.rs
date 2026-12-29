//! Camera+ Aurora 6.19.0. Only Saved text files are writable. Navigation
//! lives in the PAK and is intentionally fixed to the stock bindings.
use super::engine::{atomic_write, effective_library, WriteEnv};
use crate::mods::has_reparse_ancestor_or_target as unsafe_path;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::Path,
    sync::Mutex,
};

const PAK: &str = "pakchunk0-CameraUnlock-WindowsClient_99_P.pak";
const ORIGINAL: &str = "2de5f57a180a31742658d582e55a2dab879e67d354e1c0e1e3fe57bb6dddc7e0";
const FILES: [(&str, u64); 2] = [
    ("DragoHorse_CameraPlusControls.txt", 64),
    ("DragoHorse_CameraPlusIndoor.txt", 32),
];
const FIELDS: [&str; 3] = ["menu", "shoulder", "indoor"];
const DEFAULT: [&str; 3] = ["Home", "None", "None"];
type Result<T> = std::result::Result<T, &'static str>;
type Raw = [Option<String>; 2];

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Action {
    Read {},
    Save {
        expected: String,
        field: String,
        key: String,
    },
    Reset {
        expected: String,
    },
}

fn read(path: &Path, limit: u64) -> Result<Option<Vec<u8>>> {
    if unsafe_path(path) {
        return Err("unsafe");
    }
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= limit => (),
        _ => return Err("invalid"),
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|_| "io")?;
    if bytes.len() as u64 > limit {
        return Err("invalid");
    }
    Ok(Some(bytes))
}

fn verify(path: &Path) -> Result<()> {
    let bytes = read(path, 460681)?.ok_or("unsupported")?;
    if bytes.len() != 460681 || format!("{:x}", Sha256::digest(&bytes)) != ORIGINAL {
        return Err("unsupported");
    }
    Ok(())
}

fn options(i: usize) -> Vec<String> {
    let mut out = vec![DEFAULT[i].to_owned()];
    // PageUp / PageDown are reserved for the unmodified package's tabs.
    for key in "Insert End Delete Pause F1 F2 F3 F4 F5 F7 F8 F9 F10 F11 F12 LeftBracket RightBracket Comma Period Semicolon Slash Backslash Hyphen Equals".split_whitespace() {
        if i != 2 || key != "Delete" { out.push(key.into()); }
    }
    out.extend("BCEFGHIJKLMNOPQRTUVXYZ".chars().map(|c| c.to_string()));
    out.extend((0..10).map(|n| format!("NumPad{n}")));
    out
}

struct Config<'a> {
    keys: [&'a str; 3],
    sensitivity: &'a str,
    extended: &'a str,
    enabled: &'a str,
}

impl<'a> Config<'a> {
    fn parse(raw: &'a Raw) -> Result<Self> {
        let main = raw[0]
            .as_deref()
            .unwrap_or("CP1 Home 0")
            .trim()
            .split(' ')
            .collect::<Vec<_>>();
        let zoom = raw[1]
            .as_deref()
            .unwrap_or("CI1 0 None")
            .trim()
            .split(' ')
            .collect::<Vec<_>>();
        let (menu, sensitivity, shoulder, extended) = match main.as_slice() {
            ["CP1", m, s] => (*m, *s, "None", "0"),
            ["CP2", m, s, k, e] => (*m, *s, *k, *e),
            _ => return Err("invalid"),
        };
        let ["CI1", enabled, indoor] = zoom.as_slice() else {
            return Err("invalid");
        };
        if !matches!(sensitivity, "0" | "1" | "2" | "3")
            || !matches!(extended, "0" | "1")
            || !matches!(*enabled, "0" | "1")
        {
            return Err("invalid");
        }
        let keys = [menu, shoulder, *indoor];
        for (i, k) in keys.iter().enumerate() {
            if !options(i).iter().any(|v| v == k) {
                return Err("invalid");
            }
        }
        if shoulder != "None" && shoulder == menu || *indoor != "None" && keys[..2].contains(indoor)
        {
            return Err("invalid");
        }
        Ok(Self {
            keys,
            sensitivity,
            extended,
            enabled,
        })
    }

    fn edit(&self, raw: &Raw, keys: [&str; 3]) -> Result<Raw> {
        let mut next = raw.clone();
        let [menu, shoulder, indoor] = keys;
        if self.keys[..2] != keys[..2] {
            next[0] = Some(if shoulder == "None" && self.extended == "0" {
                format!("CP1 {menu} {}", self.sensitivity)
            } else {
                format!(
                    "CP2 {menu} {} {shoulder} {}",
                    self.sensitivity, self.extended
                )
            });
        }
        if indoor != self.keys[2] {
            next[1] = Some(format!("CI1 {} {indoor}", self.enabled));
        }
        if Config::parse(&next)?.keys != keys {
            return Err("invalid");
        }
        Ok(next)
    }
}

fn load(saved: &Path) -> Result<Raw> {
    let mut raw = Raw::default();
    for (i, (name, limit)) in FILES.iter().enumerate() {
        raw[i] = read(&saved.join(name), *limit)?
            .map(String::from_utf8)
            .transpose()
            .map_err(|_| "invalid")?;
    }
    Ok(raw)
}

fn backup(path: &Path, original: &str, index: usize) -> Result<()> {
    if let Some(existing) = read(path, FILES[index].1)? {
        let mut raw = Raw::default();
        raw[index] = Some(String::from_utf8(existing).map_err(|_| "invalid")?);
        Config::parse(&raw)?;
        return Ok(());
    }
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|_| "io")?;
    f.write_all(original.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|_| "io")
}

fn commit(saved: &Path, before: &Raw, after: &Raw, guard: impl Fn() -> Result<()>) -> Result<()> {
    let mut current = before.clone();
    guard()?;
    if load(saved)? != current {
        return Err("stale");
    }
    for (i, (name, _)) in FILES.iter().enumerate() {
        if before[i] != after[i] {
            if let Some(old) = &before[i] {
                guard()?;
                backup(&saved.join(format!("{name}.silvernia.bak")), old, i)?;
            }
        }
    }
    let apply = (|| {
        for (i, (name, _)) in FILES.iter().enumerate() {
            if before[i] == after[i] {
                continue;
            }
            guard()?;
            if load(saved)? != current {
                return Err("stale");
            }
            atomic_write(
                &saved.join(name),
                after[i].as_ref().ok_or("invalid")?.as_bytes(),
            )
            .map_err(|_| "io")?;
            current[i] = after[i].clone();
        }
        if load(saved)? != current {
            return Err("stale");
        }
        Ok(())
    })();
    if apply.is_err() {
        for (i, (name, limit)) in FILES.iter().enumerate().rev() {
            if current[i] == before[i] {
                continue;
            }
            let path = saved.join(name);
            if guard().is_err()
                || read(&path, *limit).map_err(|_| "rollback")?.as_deref()
                    != current[i].as_deref().map(str::as_bytes)
            {
                return Err("rollback");
            }
            match &before[i] {
                Some(old) => atomic_write(&path, old.as_bytes()),
                None => fs::remove_file(path),
            }
            .map_err(|_| "rollback")?;
        }
    }
    apply
}

fn run(env: &WriteEnv, req: &Value) -> Result<Value> {
    let mut payload = req.clone();
    let obj = payload.as_object_mut().ok_or("invalid")?;
    let name = obj.remove("name").ok_or("invalid")?;
    let folder = obj.remove("folder").ok_or("invalid")?;
    let action: Action = serde_json::from_value(payload).map_err(|_| "invalid")?;
    let layout = env.layout().ok_or("unsupported")?;
    let lib = effective_library(env, &layout);
    if unsafe_path(&lib) {
        return Err("unsafe");
    }
    let (_, _, files) = crate::mods_scan::walk_library(&lib)
        .into_iter()
        .find(|(f, n, _)| folder == f.as_str() && name == n.as_str())
        .ok_or("unsupported")?;
    let pak = files
        .iter()
        .find(|p| p.file_name().is_some_and(|s| s.eq_ignore_ascii_case(PAK)))
        .ok_or("unsupported")?;
    verify(pak)?;
    let saved = layout.root.join("SilverPalace").join("Saved");
    let raw = load(&saved)?;
    let cfg = Config::parse(&raw)?;
    let token = |r: &Raw| format!("{:x}", Sha256::digest(json!([saved, pak, r]).to_string()));
    let snapshot = token(&raw);
    let mut keys = cfg.keys;
    match &action {
        Action::Read {} => (),
        Action::Save { expected, .. } | Action::Reset { expected } if *expected != snapshot => {
            return Err("stale")
        }
        Action::Reset { .. } => keys = DEFAULT,
        Action::Save { field, key, .. } => {
            let i = FIELDS.iter().position(|f| f == field).ok_or("invalid")?;
            if !options(i).contains(key) {
                return Err("invalid");
            }
            keys[i] = key;
        }
    }
    let next = cfg.edit(&raw, keys)?;
    if !matches!(action, Action::Read {}) {
        commit(&saved, &raw, &next, || {
            if env.game_running() {
                return Err("running");
            }
            verify(pak)
        })?;
    }
    Ok(
        json!({"ok":true,"expected":token(&next),"keys":keys,"options":[options(0),options(1),options(2)]}),
    )
}

pub fn camera(env: &WriteEnv, req: &Value) -> Value {
    static LOCK: Mutex<()> = Mutex::new(());
    let Ok(_lock) = LOCK.lock() else {
        return json!({"ok":false,"code":"io"});
    };
    run(env, req).unwrap_or_else(|code| json!({"ok":false,"code":code}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_and_keys_are_strict() {
        assert_eq!(Config::parse(&Raw::default()).unwrap().keys, DEFAULT);
        for bad in [
            "CP1 F6 0",
            "CP1 PageUp 2",
            "CP1 None 1",
            "CP2 F1 1 F1 0",
            "CP2 Home 0 B 2",
            "CP1 Home 4",
            "CP1 Home 0 extra",
        ] {
            assert!(Config::parse(&[Some(bad.into()), None]).is_err());
        }
        let raw = [Some("CP2 B 2 K 1".into()), Some("CI1 1 J".into())];
        let cfg = Config::parse(&raw).unwrap();
        for key in ["Delete", "Home", "B", "K", "F6", "J\n"] {
            assert!(cfg.edit(&raw, ["B", "K", key]).is_err());
        }
        assert_eq!(
            cfg.edit(&raw, DEFAULT).unwrap(),
            [Some("CP2 Home 2 None 1".into()), Some("CI1 1 None".into())]
        );
        assert!(serde_json::from_value::<Action>(json!({"action":"read","path":"evil"})).is_err());
    }

    #[test]
    fn guarded_config_roundtrip() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sn-camera-{}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let pak = dir.join(PAK);
        fs::write(&pak, vec![0; 460681]).unwrap();
        assert_eq!(verify(&pak), Err("unsupported"));
        let path = dir.join(FILES[0].0);
        let backup = dir.join(format!("{}.silvernia.bak", FILES[0].0));
        fs::write(&path, "CP1 Home 3\r\n").unwrap();
        let raw = load(&dir).unwrap();
        let next = Config::parse(&raw)
            .unwrap()
            .edit(&raw, ["Home", "F2", "NumPad3"])
            .unwrap();
        assert_eq!(commit(&dir, &raw, &next, || Err("running")), Err("running"));
        assert!(!backup.exists());
        assert_eq!(load(&dir).unwrap(), raw);
        // Fail just before the second replacement, then permit rollback.
        let failed = std::cell::Cell::new(false);
        let result = commit(&dir, &raw, &next, || {
            if load(&dir)?[0] == next[0] && !failed.replace(true) {
                return Err("io");
            }
            Ok(())
        });
        assert_eq!(result, Err("io"));
        assert_eq!(load(&dir).unwrap(), raw);
        commit(&dir, &raw, &next, || Ok(())).unwrap();
        assert_eq!(load(&dir).unwrap(), next);
        assert_eq!(commit(&dir, &raw, &next, || Ok(())), Err("stale"));
        let reset = Config::parse(&next).unwrap().edit(&next, DEFAULT).unwrap();
        commit(&dir, &next, &reset, || Ok(())).unwrap();
        assert_eq!(fs::read_to_string(backup).unwrap(), "CP1 Home 3\r\n");
        assert_eq!(fs::read_to_string(&path).unwrap(), "CP1 Home 3");
        fs::write(&path, [0; 65]).unwrap();
        assert!(load(&dir).is_err());
        let alias = dir.join("alias");
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(&dir, &alias);
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&dir, &alias);
        if linked.is_ok() {
            assert_eq!(load(&alias), Err("unsafe"));
            #[cfg(windows)]
            fs::remove_dir(alias).unwrap();
            #[cfg(unix)]
            fs::remove_file(alias).unwrap();
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
