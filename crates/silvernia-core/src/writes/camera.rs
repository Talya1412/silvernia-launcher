//! Camera+ Aurora 6.19.0. Only the documented text fields and the bounded,
//! plain Lua configuration slice are writable; unknown bytes always fail closed.
use super::engine::{atomic_write, effective_library, WriteEnv};
use crate::mods::has_reparse_ancestor_or_target as unsafe_path;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const PAK: &str = "pakchunk0-CameraUnlock-WindowsClient_99_P.pak";
const ORIGINAL: &str = "2de5f57a180a31742658d582e55a2dab879e67d354e1c0e1e3fe57bb6dddc7e0";
const PAK_SIZE: u64 = 460681;
const PAK_LEN: usize = 460681;
const ND: usize = 99;
const QR: usize = ND + 53;
const OB: usize = QR + 432992;
const FILES: [(&str, u64); 2] = [
    ("DragoHorse_CameraPlusControls.txt", 64),
    ("DragoHorse_CameraPlusIndoor.txt", 32),
];
const FIELDS: [&str; 3] = ["menu", "shoulder", "indoor"];
const DEFAULT: [&str; 3] = ["Home", "None", "None"];
const NAV_FIELDS: [&str; 6] = ["prevRow", "nextRow", "decrease", "increase", "prevTab", "nextTab"];
const NAV_DEFAULT: [&str; 6] = ["Up", "Down", "Left", "Right", "PageUp", "PageDown"];
type Result<T> = std::result::Result<T, &'static str>;
type Raw = [Option<String>; 2];
type Nav = [String; 6];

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
        scope: Option<String>,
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

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn pinned(bytes: &[u8]) -> bool {
    bytes.len() == PAK_LEN && sha256_hex(bytes) == ORIGINAL
}

fn verify(path: &Path) -> Result<()> {
    let bytes = read(path, PAK_SIZE)?.ok_or("unsupported")?;
    if !pinned(&bytes) {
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

fn nav_options() -> Vec<String> {
    let mut out: Vec<String> = NAV_DEFAULT.iter().map(|s| s.to_string()).collect();
    for key in options(0) {
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

fn default_nav() -> Nav {
    NAV_DEFAULT.map(str::to_owned)
}

fn valid_nav(nav: &Nav) -> bool {
    let allowed = nav_options();
    nav.iter().all(|k| allowed.contains(k))
}

fn nav_json(nav: &Nav) -> Value {
    json!({
        "prevRow": nav[0].as_str(), "nextRow": nav[1].as_str(), "decrease": nav[2].as_str(),
        "increase": nav[3].as_str(), "prevTab": nav[4].as_str(), "nextTab": nav[5].as_str()
    })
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
    if unsafe_path(path) {
        return Err("unsafe");
    }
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

#[derive(Clone)]
struct FileEdit {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
    limit: u64,
}

fn write_after(path: &Path, after: &Option<Vec<u8>>) -> Result<()> {
    match after {
        Some(bytes) => atomic_write(path, bytes).map_err(|_| "io"),
        None => fs::remove_file(path).map_err(|_| "io"),
    }
}

fn commit_edits(edits: &[FileEdit], guard: impl Fn() -> Result<()>) -> Result<()> {
    let mut done: Vec<&FileEdit> = vec![];
    let apply = (|| {
        guard()?;
        for edit in edits {
            if read(&edit.path, edit.limit)? != edit.before {
                return Err("stale");
            }
            guard()?;
            write_after(&edit.path, &edit.after)?;
            if read(&edit.path, edit.limit)? != edit.after {
                return Err("stale");
            }
            done.push(edit);
        }
        Ok(())
    })();
    if apply.is_err() {
        for edit in done.iter().rev() {
            if guard().is_err() || read(&edit.path, edit.limit).map_err(|_| "rollback")? != edit.after {
                return Err("rollback");
            }
            write_after(&edit.path, &edit.before).map_err(|_| "rollback")?;
            if read(&edit.path, edit.limit).map_err(|_| "rollback")? != edit.before {
                return Err("rollback");
            }
        }
    }
    apply
}

fn commit_all(
    saved: &Path,
    before: &Raw,
    after: &Raw,
    extra: Vec<FileEdit>,
    guard: impl Fn() -> Result<()>,
) -> Result<()> {
    guard()?;
    for (i, (name, _)) in FILES.iter().enumerate() {
        if before[i] != after[i] {
            if let Some(old) = &before[i] {
                backup(&saved.join(format!("{name}.silvernia.bak")), old, i)?;
            }
        }
    }
    let mut edits = vec![];
    for (i, (name, limit)) in FILES.iter().enumerate() {
        if before[i] != after[i] {
            edits.push(FileEdit {
                path: saved.join(name),
                before: before[i].as_ref().map(|s| s.as_bytes().to_vec()),
                after: Some(after[i].as_ref().ok_or("invalid")?.as_bytes().to_vec()),
                limit: *limit,
            });
        }
    }
    edits.extend(extra);
    commit_edits(&edits, guard)
}

fn commit(saved: &Path, before: &Raw, after: &Raw, guard: impl Fn() -> Result<()>) -> Result<()> {
    commit_all(saved, before, after, vec![], guard)
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h = [0x67452301u32, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a827999),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = next;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, v) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn find(bytes: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    bytes
        .get(start..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + start)
}

fn replace_region(
    pak: &mut [u8],
    start_anchor: &[u8],
    end_anchor: &[u8],
    replacement: impl FnOnce(&[u8]) -> Result<Vec<u8>>,
) -> Result<()> {
    if pak.len() != PAK_LEN {
        return Err("integrity");
    }
    let region = &pak[QR..OB];
    let d = QR + find(region, start_anchor, 0).ok_or("integrity")?;
    let q = QR + find(region, end_anchor, d - QR).ok_or("integrity")?;
    if q <= d {
        return Err("integrity");
    }
    let next = replacement(&pak[d..q])?;
    if next.len() > q - d {
        return Err("integrity");
    }
    pak[d..q].fill(b' ');
    pak[d..d + next.len()].copy_from_slice(&next);
    Ok(())
}

fn strip_indent(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut line_start = true;
    for &b in bytes {
        if line_start && b == b' ' {
            continue;
        }
        out.push(b);
        line_start = b == b'\n';
    }
    out
}

fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn short_key(key: &str) -> String {
    match key {
        "PageUp" => "PgUp".into(),
        "PageDown" => "PgDn".into(),
        "Delete" => "Del".into(),
        "Insert" => "Ins".into(),
        "Pause" => "Pau".into(),
        "Up" => "Up".into(),
        "Down" => "Dn".into(),
        "Left" => "Lt".into(),
        "Right" => "Rt".into(),
        _ => {
            let compact = if let Some(n) = key.strip_prefix("NumPad") {
                format!("Num{n}")
            } else {
                key.to_owned()
            };
            compact.replacen("Num", "N", 1)
        }
    }
}

fn navigation_lua(nav: &Nav) -> Vec<u8> {
    let keys = nav
        .iter()
        .map(|k| format!("\"{k}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "local cpKeys={{{keys}}}\nlocal actions={{\"Up\",\"Down\",\"Left\",\"Right\",\"PageUp\",\"PageDown\"}}\nlocal function navigate(pc)\nlocal a\nfor i,k in ipairs(cpKeys) do\nif k~=controls.key and k~=controls.shoulder and k~=controls.indoorKey and edge(pc,k) then a=a or actions[i] end\nend\nreturn a\nend\n"
    )
    .into_bytes()
}

fn footer_lua(old: &[u8], nav: &Nav) -> Result<Vec<u8>> {
    let text = String::from_utf8(strip_indent(old)).map_err(|_| "integrity")?;
    let tabs = format!("{}/{}   Tabs    Hold Alt to click or drag", short_key(&nav[4]), short_key(&nav[5]));
    let rows = format!("{}/{}", short_key(&nav[0]), short_key(&nav[1]));
    let text = text.replacen(
        "\"PgUp/PgDn   Tabs      Hold Alt to click or drag\"",
        &json_string(&tabs),
        1,
    );
    let text = text.replacen("\"Up/Down\"", &json_string(&rows), 1);
    let text = text.replacen("\"Right\"", &json_string(&short_key(&nav[3])), 1);
    Ok(text.into_bytes())
}

fn patch_pak(out: &mut Vec<u8>, nav: &Nav) -> Result<()> {
    let lua = navigation_lua(nav);
    replace_region(
        out,
        b"    local navigation={",
        b"    local function poll(pc,now,cursor)",
        |_| Ok(lua),
    )?;
    replace_region(
        out,
        b"        text(18,footer+31,",
        b"        mouse=pointer.bind(",
        |old| footer_lua(old, nav),
    )?;
    let digest = sha1(&out[QR..OB]);
    out[ND + 28..ND + 48].copy_from_slice(&digest);
    Ok(())
}

fn transform(original: &[u8], nav: &Nav) -> Result<Vec<u8>> {
    if !pinned(original) {
        return Err("integrity");
    }
    if !valid_nav(nav) {
        return Err("invalid");
    }
    if nav.iter().zip(NAV_DEFAULT).all(|(a, b)| a.as_str() == b) {
        return Ok(original.to_vec());
    }
    let mut out = original.to_vec();
    patch_pak(&mut out, nav)?;
    Ok(out)
}

fn parse_generated_nav(bytes: &[u8]) -> Option<Nav> {
    if bytes.len() != PAK_LEN {
        return None;
    }
    let region = &bytes[QR..OB];
    let at = find(region, b"local cpKeys={", 0)?;
    let s = &region[at..];
    let mut pos = b"local cpKeys={".len();
    let mut keys = vec![];
    for i in 0..6 {
        if i > 0 {
            if s.get(pos) != Some(&b',') {
                return None;
            }
            pos += 1;
        }
        if s.get(pos) != Some(&b'\"') {
            return None;
        }
        pos += 1;
        let start = pos;
        while s.get(pos).is_some_and(|b| b.is_ascii_alphanumeric()) {
            pos += 1;
        }
        if pos == start || pos - start > 32 || s.get(pos) != Some(&b'\"') {
            return None;
        }
        keys.push(String::from_utf8(s[start..pos].to_vec()).ok()?);
        pos += 1;
    }
    if s.get(pos) != Some(&b'}') {
        return None;
    }
    let nav: Nav = keys.try_into().ok()?;
    valid_nav(&nav).then_some(nav)
}

fn backup_path(saved: &Path) -> PathBuf {
    saved
        .join("SilverPalaceToolbox")
        .join("CameraPlus-6.19.0.pak.bak")
}

fn read_original_backup(saved: &Path) -> Result<Vec<u8>> {
    let bytes = read(&backup_path(saved), PAK_SIZE)?.ok_or("unsupported")?;
    if !pinned(&bytes) {
        return Err("integrity");
    }
    Ok(bytes)
}

fn ensure_pak_backup(saved: &Path, original: &[u8]) -> Result<()> {
    let path = backup_path(saved);
    if read(&path, PAK_SIZE)?.is_none() {
        if unsafe_path(&path) {
            return Err("unsafe");
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|_| "io")?;
        }
        match fs::OpenOptions::new().create_new(true).write(true).open(&path) {
            Ok(mut f) => f
                .write_all(original)
                .and_then(|_| f.sync_all())
                .map_err(|_| "io")?,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(_) => return Err("io"),
        }
    }
    if read(&path, PAK_SIZE)?.is_some_and(|b| pinned(&b) && b == original) {
        Ok(())
    } else {
        Err("integrity")
    }
}

struct Archive {
    original: Vec<u8>,
    current: Vec<u8>,
    navigation: Nav,
}

fn archive_state(pak: &Path, saved: &Path) -> Result<Archive> {
    let current = read(pak, PAK_SIZE)?.ok_or("unsupported")?;
    if current.len() != PAK_LEN {
        return Err("unsupported");
    }
    if pinned(&current) {
        return Ok(Archive {
            original: current.clone(),
            current,
            navigation: default_nav(),
        });
    }
    let navigation = parse_generated_nav(&current).ok_or("unsupported")?;
    let original = read_original_backup(saved)?;
    let expected = transform(&original, &navigation).map_err(|_| "unsupported")?;
    if expected != current {
        return Err("unsupported");
    }
    Ok(Archive {
        original,
        current,
        navigation,
    })
}

fn matching_deployment(layout: &crate::mods::plan::GameLayout2, pak: &Path, current: &[u8]) -> Result<Option<PathBuf>> {
    let name = pak.file_name().ok_or("unsupported")?;
    let target = layout
        .root
        .join("SilverPalace")
        .join("Mods")
        .join("SpLocalContent")
        .join("Content")
        .join("Paks")
        .join("WindowsClient")
        .join(name);
    match read(&target, PAK_SIZE) {
        Ok(Some(bytes)) if bytes == current => Ok(Some(target)),
        Ok(_) => Ok(None),
        Err("invalid") => Ok(None),
        Err(e) => Err(e),
    }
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
    let saved = layout.root.join("SilverPalace").join("Saved");
    if unsafe_path(&saved) {
        return Err("unsafe");
    }
    let raw = load(&saved)?;
    let cfg = Config::parse(&raw)?;
    let archive = archive_state(pak, &saved)?;
    let token = |r: &Raw, n: &Nav, pak_hash: &str| {
        format!("{:x}", Sha256::digest(json!([&saved, pak, r, n, pak_hash]).to_string()))
    };
    let snapshot = token(&raw, &archive.navigation, &sha256_hex(&archive.current));
    let mut keys = cfg.keys.map(str::to_owned);
    let mut nav = archive.navigation.clone();
    match &action {
        Action::Read {} => (),
        Action::Save { expected, .. } | Action::Reset { expected, .. } if *expected != snapshot => {
            return Err("stale")
        }
        Action::Reset { scope, .. } => match scope.as_deref() {
            None | Some("keys") => keys = DEFAULT.map(str::to_owned),
            Some("navigation") => nav = default_nav(),
            Some("all") => {
                keys = DEFAULT.map(str::to_owned);
                nav = default_nav();
            }
            _ => return Err("invalid"),
        },
        Action::Save { field, key, .. } => {
            if let Some(i) = FIELDS.iter().position(|f| f == field) {
                if !options(i).contains(key) {
                    return Err("invalid");
                }
                keys[i] = key.clone();
            } else if let Some(i) = NAV_FIELDS.iter().position(|f| f == field) {
                if !nav_options().contains(key) {
                    return Err("invalid");
                }
                nav[i] = key.clone();
            } else {
                return Err("invalid");
            }
        }
    }
    let key_refs = [keys[0].as_str(), keys[1].as_str(), keys[2].as_str()];
    let next = cfg.edit(&raw, key_refs)?;
    let mut extra = vec![];
    let mut next_pak = archive.current.clone();
    if !matches!(action, Action::Read {}) && nav != archive.navigation {
        ensure_pak_backup(&saved, &archive.original)?;
        let after = transform(&archive.original, &nav)?;
        if let Some(deployed) = matching_deployment(&layout, pak, &archive.current)? {
            extra.push(FileEdit {
                path: pak.to_path_buf(),
                before: Some(archive.current.clone()),
                after: Some(after.clone()),
                limit: PAK_SIZE,
            });
            extra.push(FileEdit {
                path: deployed,
                before: Some(archive.current.clone()),
                after: Some(after.clone()),
                limit: PAK_SIZE,
            });
        } else {
            extra.push(FileEdit {
                path: pak.to_path_buf(),
                before: Some(archive.current.clone()),
                after: Some(after.clone()),
                limit: PAK_SIZE,
            });
        }
        next_pak = after;
    }
    if !matches!(action, Action::Read {}) {
        commit_all(&saved, &raw, &next, extra, || {
            if env.game_running() {
                return Err("running");
            }
            Ok(())
        })?;
    }
    let expected = token(&next, &nav, &sha256_hex(&next_pak));
    Ok(json!({
        "ok": true,
        "expected": expected,
        "keys": keys,
        "navigation": nav_json(&nav),
        "options": [options(0), options(1), options(2)],
        "navigationOptions": nav_options()
    }))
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
        assert!(nav_options().contains(&"PageUp".to_owned()));
        assert!(!nav_options().contains(&"None".to_owned()));
    }

    #[test]
    fn sha1_and_navigation_patch_are_bounded() {
        assert_eq!(sha1(b"abc").iter().map(|b| format!("{b:02x}")).collect::<String>(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let mut bytes = vec![b' '; PAK_LEN];
        let put = |bytes: &mut [u8], at: usize, s: &[u8]| bytes[at..at + s.len()].copy_from_slice(s);
        put(&mut bytes, QR, b"    local navigation={");
        put(&mut bytes, QR + 900, b"    local function poll(pc,now,cursor)");
        put(&mut bytes, QR + 1200, b"        text(18,footer+31,");
        put(&mut bytes, QR + 1230, b"\"PgUp/PgDn   Tabs      Hold Alt to click or drag\" \"Up/Down\" \"Right\"");
        put(&mut bytes, QR + 1800, b"        mouse=pointer.bind(");
        let nav = ["K", "J", "H", "L", "F1", "F2"].map(str::to_owned);
        patch_pak(&mut bytes, &nav).unwrap();
        assert_eq!(parse_generated_nav(&bytes).unwrap(), nav);
        assert_eq!(&bytes[ND + 28..ND + 48], sha1(&bytes[QR..OB]).as_slice());
        bytes[QR + 20] = 0;
        assert!(parse_generated_nav(&bytes).is_none());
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
