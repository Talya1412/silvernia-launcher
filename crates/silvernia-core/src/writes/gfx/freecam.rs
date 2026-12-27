//! FreeCamDither deployment based on the Electron
//! 1.7.6.11 UE4SS freecam-dither deployment engine.
//!
//! Deploys the bundled `freecam-dither/` resources (dwmapi + UE4SS + the
//! `FreeCamDither` mod) into the game bin dir with a `.sp-toolbox-freecam.json`
//! record of which base files WE added, so removal never deletes foreign or
//! user-owned copies. File formats are byte-compatible with Electron:
//! `mods.txt` lines end CRLF, freecam.ini updates preserve comments/spacing,
//! the record file is ZA-formatted (4-space indent + trailing CRLF).

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

use super::dlss5::{j, ma, ta, za, P, PR};
use super::orch::{game_running_err, GameLock, MsConfig};

pub const RES_DIR: &str = "freecam-dither";
pub const MOD_NAME: &str = "FreeCamDither";
pub const RECORD_FILE: &str = ".sp-toolbox-freecam.json";

/// `Mt` — UE4SS base files shipped inside resources and tracked in the record.
pub const BASE_FILES: [&str; 5] = [
    "dwmapi.dll",
    "ue4ss/UE4SS.dll",
    "ue4ss/UE4SS-settings.ini",
    "ue4ss/UE4SS_SDK_Backends/UE4SS.json",
    "ue4ss/LICENSE",
];

/// `iB` — mod payload files inside `ue4ss/Mods/FreeCamDither/`.
pub const MOD_FILES: [&str; 2] = ["spfc.dll", "Scripts/main.lua"];

const SPECIAL_KEYS: [&str; 23] = [
    "SPACE", "TAB", "ENTER", "ESC", "CTRL", "LCTRL", "RCTRL", "SHIFT", "LSHIFT", "RSHIFT", "ALT", "LALT", "RALT",
    "INSERT", "DELETE", "HOME", "END", "PGUP", "PGDN", "UP", "DOWN", "LEFT", "RIGHT",
];

const KEY_FIELDS: [&str; 10] = [
    "key_toggle", "key_dither", "key_lock", "key_forward", "key_back", "key_left", "key_right", "key_up",
    "key_down", "key_fast",
];

fn path_exists(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok()
}

/// Electron `w.readFile(p,"utf8").catch(()=>{})` — lossy utf8, None on io error.
fn read_lossy(p: &Path) -> Option<String> {
    let bytes = std::fs::read(p).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn ga_dir(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Ok(m) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if m.file_attributes() & 0x400 != 0 {
                    return false;
                }
            }
            m.file_type().is_dir() && !m.file_type().is_symlink()
        }
        Err(_) => false,
    }
}

fn invalid_path_err() -> P {
    P::new(
        "invalid-path",
        "请先选择有效的《白银之城》游戏目录。",
        "Hãy chọn thư mục cài Silver Palace hợp lệ trước.",
    )
}

fn require_game_root(root: &Path) -> PR<PathBuf> {
    let bin_dir = root.join("SilverPalace").join("Binaries").join("Win64");
    if ga_dir(&bin_dir) {
        Ok(bin_dir)
    } else {
        Err(invalid_path_err())
    }
}

fn res_at(resources_dir: &Path, rel: &str) -> PathBuf {
    let mut p = resources_dir.join(RES_DIR);
    for seg in rel.split('/') {
        p.push(seg);
    }
    p
}

fn clear_readonly(p: &Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(m) = std::fs::symlink_metadata(p) {
            if m.file_attributes() & 1 != 0 {
                let mut perm = m.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perm.set_readonly(false);
                let _ = std::fs::set_permissions(p, perm);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = p;
}

// ---------- key validation (gM / wg / je) ----------

pub fn is_valid_key(s: &str) -> bool {
    if s.len() == 1 {
        let c = s.chars().next().unwrap();
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return true;
        }
    }
    if let Some(rest) = s.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=12).contains(&n) && rest.len() <= 2 && !rest.starts_with('0') {
                return true;
            }
        }
    }
    if let Some(rest) = s.strip_prefix("NUMPAD") {
        if rest.len() == 1 && rest.chars().next().unwrap().is_ascii_digit() {
            return true;
        }
    }
    if SPECIAL_KEYS.contains(&s) {
        return true;
    }
    if let Ok(n) = s.parse::<u32>() {
        if (1..=254).contains(&n) && s.len() <= 3 && !s.starts_with('0') {
            return true;
        }
    }
    false
}

// ---------- values (lM / jI) ----------

#[derive(Clone, Debug, PartialEq)]
pub struct FreeCamValues {
    pub key_toggle: String,
    pub key_dither: String,
    pub key_lock: String,
    pub key_forward: String,
    pub key_back: String,
    pub key_left: String,
    pub key_right: String,
    pub key_up: String,
    pub key_down: String,
    pub key_fast: String,
    pub sensitivity: f64,
    pub speed: i64,
    pub fast: f64,
    pub anti_dither: bool,
    pub keyboard_hook: bool,
}

impl Default for FreeCamValues {
    fn default() -> Self {
        FreeCamValues {
            key_toggle: "F9".into(),
            key_dither: "F8".into(),
            key_lock: "F11".into(),
            key_forward: "UP".into(),
            key_back: "DOWN".into(),
            key_left: "LEFT".into(),
            key_right: "RIGHT".into(),
            key_up: "SPACE".into(),
            key_down: "LCTRL".into(),
            key_fast: "SHIFT".into(),
            sensitivity: 0.1,
            speed: 600,
            fast: 4.0,
            anti_dither: true,
            keyboard_hook: true,
        }
    }
}

impl FreeCamValues {
    pub fn key_of(&self, name: &str) -> Option<&str> {
        match name {
            "key_toggle" => Some(&self.key_toggle),
            "key_dither" => Some(&self.key_dither),
            "key_lock" => Some(&self.key_lock),
            "key_forward" => Some(&self.key_forward),
            "key_back" => Some(&self.key_back),
            "key_left" => Some(&self.key_left),
            "key_right" => Some(&self.key_right),
            "key_up" => Some(&self.key_up),
            "key_down" => Some(&self.key_down),
            "key_fast" => Some(&self.key_fast),
            _ => None,
        }
    }

    fn set_key(&mut self, name: &str, v: String) {
        match name {
            "key_toggle" => self.key_toggle = v,
            "key_dither" => self.key_dither = v,
            "key_lock" => self.key_lock = v,
            "key_forward" => self.key_forward = v,
            "key_back" => self.key_back = v,
            "key_left" => self.key_left = v,
            "key_right" => self.key_right = v,
            "key_up" => self.key_up = v,
            "key_down" => self.key_down = v,
            "key_fast" => self.key_fast = v,
            _ => {}
        }
    }

    /// Serialize to the `values` object returned in the config payload.
    pub fn to_json(&self) -> Value {
        json!({
            "key_toggle": self.key_toggle,
            "key_dither": self.key_dither,
            "key_lock": self.key_lock,
            "key_forward": self.key_forward,
            "key_back": self.key_back,
            "key_left": self.key_left,
            "key_right": self.key_right,
            "key_up": self.key_up,
            "key_down": self.key_down,
            "key_fast": self.key_fast,
            "sensitivity": self.sensitivity,
            "speed": self.speed,
            "fast": self.fast,
            "anti_dither": self.anti_dither,
            "keyboard_hook": self.keyboard_hook,
        })
    }

    fn entries_str(&self) -> Vec<(&'static str, String)> {
        let mut out: Vec<(&'static str, String)> = KEY_FIELDS
            .iter()
            .map(|k| (*k, self.key_of(k).unwrap().to_string()))
            .collect();
        out.push(("sensitivity", fmt_num(self.sensitivity)));
        out.push(("speed", fmt_num(self.speed as f64)));
        out.push(("fast", fmt_num(self.fast)));
        out.push(("anti_dither", if self.anti_dither { "1".into() } else { "0".into() }));
        out.push(("keyboard_hook", if self.keyboard_hook { "1".into() } else { "0".into() }));
        out
    }
}

/// JS `String(number)` — shortest round-trip-ish: integers without fraction,
/// everything else the natural representation.
fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{}", v)
    }
}

fn js_typename(v: Option<&Value>) -> &'static str {
    match v {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

fn zissue_invalid_type(expected: &str, key: &str, recv: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("expected".into(), json!(expected));
    if expected == "int" {
        m.insert("format".into(), json!("safeint"));
    }
    m.insert("code".into(), json!("invalid_type"));
    m.insert("path".into(), if key.is_empty() { json!([]) } else { json!([key]) });
    m.insert("message".into(), json!(format!("Invalid input: expected {}, received {}", expected, recv)));
    m
}

fn zissue_range(small: bool, limit: f64, key: &str) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("origin".into(), json!("number"));
    m.insert("code".into(), json!(if small { "too_small" } else { "too_big" }));
    let limv = if limit.fract() == 0.0 { json!(limit as i64) } else { json!(limit) };
    m.insert(if small { "minimum" } else { "maximum" }.into(), limv);
    m.insert("inclusive".into(), json!(true));
    m.insert("path".into(), json!([key]));
    let lim = if limit.fract() == 0.0 { format!("{}", limit as i64) } else { format!("{}", limit) };
    m.insert(
        "message".into(),
        json!(format!("Too {}: expected number to be {}{}", if small { "small" } else { "big" }, if small { ">=" } else { "<=" }, lim)),
    );
    m
}

/// `jI` strict zod object, exact v4 issue serialization.
fn validate_values(v: &Value) -> Result<FreeCamValues, Vec<Map<String, Value>>> {
    let mut issues: Vec<Map<String, Value>> = vec![];
    let obj = match v.as_object() {
        Some(o) => o.clone(),
        None => {
            return Err(vec![zissue_invalid_type("object", "", js_typename(Some(v)))]);
        }
    };
    let mut out = FreeCamValues::default();
    for k in KEY_FIELDS {
        let val = obj.get(k);
        match val {
            Some(Value::String(st)) => {
                let up = st.trim().to_uppercase();
                if is_valid_key(&up) {
                    out.set_key(k, up);
                } else {
                    let mut m = Map::new();
                    m.insert("code".into(), json!("custom"));
                    m.insert("path".into(), json!([k]));
                    m.insert("message".into(), json!("Unsupported key name"));
                    issues.push(m);
                }
            }
            other => issues.push(zissue_invalid_type("string", k, js_typename(other))),
        }
    }
    {
        let k = "sensitivity";
        match obj.get(k) {
            Some(Value::Number(n)) => {
                let f = n.as_f64().unwrap_or(f64::NAN);
                if !f.is_finite() {
                    issues.push(zissue_invalid_type("number", k, "number"));
                } else if f < 0.01 {
                    issues.push(zissue_range(true, 0.01, k));
                } else if f > 1.0 {
                    issues.push(zissue_range(false, 1.0, k));
                } else {
                    out.sensitivity = f;
                }
            }
            other => issues.push(zissue_invalid_type("number", k, js_typename(other))),
        }
    }
    {
        let k = "speed";
        match obj.get(k) {
            Some(Value::Number(n)) => {
                let f = n.as_f64().unwrap_or(f64::NAN);
                if f.fract() != 0.0 || !f.is_finite() {
                    issues.push(zissue_invalid_type("int", k, "number"));
                } else if f < 50.0 {
                    issues.push(zissue_range(true, 50.0, k));
                } else if f > 10000.0 {
                    issues.push(zissue_range(false, 10000.0, k));
                } else {
                    out.speed = f as i64;
                }
            }
            other => issues.push(zissue_invalid_type("number", k, js_typename(other))),
        }
    }
    {
        let k = "fast";
        match obj.get(k) {
            Some(Value::Number(n)) => {
                let f = n.as_f64().unwrap_or(f64::NAN);
                if !f.is_finite() {
                    issues.push(zissue_invalid_type("number", k, "number"));
                } else if f < 1.0 {
                    issues.push(zissue_range(true, 1.0, k));
                } else if f > 20.0 {
                    issues.push(zissue_range(false, 20.0, k));
                } else {
                    out.fast = f;
                }
            }
            other => issues.push(zissue_invalid_type("number", k, js_typename(other))),
        }
    }
    for k in ["anti_dither", "keyboard_hook"] {
        match obj.get(k) {
            Some(Value::Bool(b)) => {
                if k == "anti_dither" {
                    out.anti_dither = *b;
                } else {
                    out.keyboard_hook = *b;
                }
            }
            other => issues.push(zissue_invalid_type("boolean", k, js_typename(other))),
        }
    }
    let allowed: &[&str] = &[
        "key_toggle", "key_dither", "key_lock", "key_forward", "key_back", "key_left", "key_right", "key_up", "key_down", "key_fast", "sensitivity", "speed",
        "fast", "anti_dither", "keyboard_hook",
    ];
    let extra: Vec<String> = obj.keys().filter(|k| !allowed.contains(&k.as_str())).cloned().collect();
    if !extra.is_empty() {
        let mut m = Map::new();
        m.insert("code".into(), json!("unrecognized_keys"));
        m.insert("keys".into(), json!(extra));
        m.insert("path".into(), Value::Array(vec![]));
        let quoted: Vec<String> = extra.iter().map(|k| format!("\"{}\"", k)).collect();
        let msg = if extra.len() == 1 {
            format!("Unrecognized key: {}", quoted.join(", "))
        } else {
            format!("Unrecognized keys: {}", quoted.join(", "))
        };
        m.insert("message".into(), json!(msg));
        issues.push(m);
    }
    if issues.is_empty() {
        Ok(out)
    } else {
        Err(issues)
    }
}

fn zod_envelope(issues: &[Map<String, Value>]) -> P {
    // JSON.stringify(issues, null, 2) — both languages identical, code "io"
    let arr = Value::Array(issues.iter().cloned().map(Value::Object).collect());
    let txt = serde_json::to_string_pretty(&arr).unwrap_or_default();
    P::new("io", txt.clone(), txt)
}

/// `jI.parse` — strict Zod validation of the renderer-sent config object.
pub fn parse_input_values(val: &Value) -> PR<FreeCamValues> {
    validate_values(val).map_err(|issues| zod_envelope(&issues))
}

// ---------- ini parse/serialize ($o / QM) ----------

struct IniEntry {
    indent: String,
    key: String,
    eq: String,
    value: String,
    suffix: String,
}

fn parse_ini_line(line: &str) -> Option<IniEntry> {
    // lg: /^(\s*)([A-Za-z_]+)(\s*=\s*)([^#;\r\n]*?)(\s*(?:[#;].*)?)$/
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut indent_len = 0;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        indent_len += 1;
        i += 1;
    }
    let key_start = i;
    while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'_') {
        i += 1;
    }
    if i == key_start {
        return None;
    }
    let key_end = i;
    let eq_start = i;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'=' {
        return None;
    }
    i += 1;
    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }
    let eq_end = i;
    // value = non-greedy up to inline comment or end, then trailing whitespace goes to suffix
    let rest = &line[i..];
    let (value_end_rel, suffix_start_rel): (usize, usize) = match rest.find(['#', ';']) {
        Some(pos) => {
            let before = &rest[..pos];
            let trimmed_len = before.trim_end().len();
            (trimmed_len, trimmed_len)
        }
        None => {
            let trimmed_len = rest.trim_end().len();
            (trimmed_len, trimmed_len)
        }
    };
    let value = rest[..value_end_rel].to_string();
    let suffix = rest[suffix_start_rel..].to_string();
    Some(IniEntry {
        indent: line[..indent_len].to_string(),
        key: line[key_start..key_end].to_string(),
        eq: line[eq_start..eq_end].to_string(),
        value,
        suffix,
    })
}

fn ini_lines(text: Option<&str>) -> Vec<String> {
    let raw = text.unwrap_or("").trim_start_matches('\u{FEFF}');
    let mut lines = split_crlf(raw);
    while let Some(last) = lines.last() {
        if last.is_empty() {
            lines.pop();
        } else {
            break;
        }
    }
    lines
}

fn split_crlf(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let bytes: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == '\r' && i + 1 < bytes.len() && bytes[i + 1] == '\n' {
            out.push(cur.clone());
            cur.clear();
            i += 2;
        } else if c == '\n' {
            out.push(cur.clone());
            cur.clear();
            i += 1;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    out.push(cur);
    out
}

/// `$o` — parse ini text into typed values with defaults.
pub fn parse_freecam_ini(text: Option<&str>) -> FreeCamValues {
    let mut a: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let raw = text.unwrap_or("").trim_start_matches('\u{FEFF}');
    for line in split_crlf(raw) {
        let t = line.trim_start();
        if t.starts_with('#') || t.starts_with(';') {
            continue;
        }
        if let Some(e) = parse_ini_line(&line) {
            a.insert(e.key.to_lowercase(), e.value.trim().to_string());
        }
    }
    let mut out = FreeCamValues::default();
    for k in KEY_FIELDS {
        if let Some(v) = a.get(k) {
            let up = v.to_uppercase();
            if is_valid_key(&up) {
                out.set_key(k, up);
            }
        }
    }
    if let Some(v) = a.get("sensitivity") {
        if let Ok(f) = v.parse::<f64>() {
            if f.is_finite() && (0.01..=1.0).contains(&f) {
                out.sensitivity = f;
            }
        }
    }
    if let Some(v) = a.get("speed") {
        if let Ok(f) = v.parse::<f64>() {
            if f.fract() == 0.0 && (50.0..=10_000.0).contains(&f) {
                out.speed = f as i64;
            }
        }
    }
    if let Some(v) = a.get("fast") {
        if let Ok(f) = v.parse::<f64>() {
            if f.is_finite() && (1.0..=20.0).contains(&f) {
                out.fast = f;
            }
        }
    }
    for k in ["anti_dither", "keyboard_hook"] {
        if let Some(v) = a.get(k) {
            if v == "0" || v == "1" {
                let b = v == "1";
                if k == "anti_dither" {
                    out.anti_dither = b;
                } else {
                    out.keyboard_hook = b;
                }
            }
        }
    }
    out
}

/// `QM` — rewrite ini text with new values, preserving untouched lines,
/// spacing, comments and CRLF; missing keys appended deterministically at the bottom.
pub fn update_freecam_ini(text: Option<&str>, vals: &FreeCamValues) -> String {
    let lines = ini_lines(text);
    let ordered = vals.entries_str();
    let mut remaining: std::collections::HashMap<&str, String> = ordered.iter().cloned().collect();
    let mut out: Vec<String> = Vec::new();
    for line in &lines {
        let t = line.trim_start();
        if t.starts_with('#') || t.starts_with(';') {
            out.push(line.clone());
            continue;
        }
        if let Some(e) = parse_ini_line(line) {
            let lk = e.key.to_lowercase();
            if let Some(v) = remaining.remove(lk.as_str()) {
                out.push(format!("{}{}{}{}{}", e.indent, e.key, e.eq, v, e.suffix));
                continue;
            }
        }
        out.push(line.clone());
    }
    for (k, v) in ordered {
        if remaining.contains_key(k) {
            out.push(format!("{}={}", k, v));
        }
    }
    let mut res = out.join("\r\n");
    res.push_str("\r\n");
    res
}

// ---------- mods.txt helpers (SM / tB / DM / fM / ZI) ----------

fn zi_lines(text: &str) -> Vec<String> {
    let mut lines = split_crlf(text.trim_start_matches('\u{FEFF}'));
    while let Some(last) = lines.last() {
        if last.is_empty() {
            lines.pop();
        } else {
            break;
        }
    }
    lines
}

/// `SM` — whether mods.txt currently enables FreeCamDither (last match wins).
pub fn mods_txt_has_enabled(text: &str) -> bool {
    let mut enabled = false;
    for line in zi_lines(text) {
        let t = line.trim();
        // MM: /^\s*FreeCamDither\s*:\s*([01])\s*(?:[;#].*)?$/i
        let low = t.to_lowercase();
        if low.starts_with("freecamdither") {
            let rest = &t["FreeCamDither".len()..];
            let rest = rest.trim_start();
            if let Some(rest2) = rest.strip_prefix(':') {
                let rest2 = rest2.trim_start();
                let mut chars = rest2.chars();
                if let Some(c) = chars.next() {
                    if c == '0' || c == '1' {
                        let after = chars.as_str().trim();
                        if after.is_empty() || after.starts_with(';') || after.starts_with('#') {
                            enabled = c == '1';
                        }
                    }
                }
            }
        }
    }
    enabled
}

fn is_freecam_line(line: &str) -> bool {
    // dg: /^\s*FreeCamDither\s*:/i
    let t = line.trim_start().to_lowercase();
    if !t.starts_with("freecamdither") {
        return false;
    }
    let rest = &t["freecamdither".len()..];
    rest.trim_start().starts_with(':')
}

/// `tB` — rewrite mods.txt enabling/disabling FreeCamDither.
/// Enable: drop existing lines, append `FreeCamDither : 1` once at end.
/// Disable: drop existing lines; join CRLF with trailing CRLF when any lines
/// remain, empty string otherwise.
pub fn mods_txt_set(text: &str, enable: bool) -> String {
    let lines = if text.is_empty() { Vec::new() } else { zi_lines(text) };
    let mut out: Vec<String> = Vec::new();
    let mut written = false;
    for line in &lines {
        if is_freecam_line(line) {
            if enable && !written {
                out.push(format!("{} : 1", MOD_NAME));
                written = true;
            }
            continue;
        }
        out.push(line.clone());
    }
    if enable && !written {
        out.push(format!("{} : 1", MOD_NAME));
    }
    if out.is_empty() {
        String::new()
    } else {
        let mut res = out.join("\r\n");
        res.push_str("\r\n");
        res
    }
}

/// `DM` — whether mods.txt has any active (non-comment) entry besides FreeCamDither.
pub fn mods_txt_has_other_mods(text: &str) -> bool {
    for line in zi_lines(text) {
        let t = line.trim();
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if is_freecam_line(&line) {
            continue;
        }
        return true;
    }
    false
}

/// `fM` — any other real mod dir besides hidden `.sp-` staging and FreeCamDither.
pub fn has_other_mod_dirs(mods_dir: &Path) -> bool {
    if !ga_dir(mods_dir) {
        return false;
    }
    if let Ok(rd) = std::fs::read_dir(mods_dir) {
        for ent in rd.flatten() {
            if ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let name = ent.file_name().to_string_lossy().to_string();
                if !name.starts_with(".sp-") && !name.eq_ignore_ascii_case(MOD_NAME) {
                    return true;
                }
            }
        }
    }
    false
}

// ---------- record (nB / ZA shape) ----------

struct Record {
    added_base: Vec<String>,
}

fn read_record(ue4ss_dir: &Path) -> Option<Record> {
    let p = ue4ss_dir.join(RECORD_FILE);
    if !path_exists(&p) {
        return None;
    }
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
    let arr = v.get("addedBase")?.as_array()?;
    Some(Record {
        added_base: arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(),
    })
}

fn write_record(ue4ss_dir: &Path, added: &[String]) -> PR<()> {
    za(&ue4ss_dir.join(RECORD_FILE), &json!({"schemaVersion": 1, "addedBase": added}))
}

// ---------- detection (Qg / Sg) ----------

/// `Qg` — installed iff all key files exist and mods.txt enables the mod.
pub fn is_installed(game_root: &Path) -> bool {
    let Ok(bin) = require_game_root(game_root) else {
        return false;
    };
    is_installed_from_bin(&bin)
}

/// `Sg` — read the live anti-dither state file written by the in-game mod.
pub fn read_dither_state(bin_dir: &Path) -> Option<bool> {
    let p = bin_dir.join("ue4ss").join("Mods").join(MOD_NAME).join("dither_state.txt");
    let md = std::fs::metadata(&p).ok()?;
    if !md.is_file() || md.len() > 3 {
        return None;
    }
    let text = std::fs::read_to_string(&p).ok()?;
    let body = text.trim_end_matches('\n').trim_end_matches('\r');
    // /^[01](?:\r?\n)?$/ — a single 0/1 with at most one trailing newline
    if text.len() > body.len() + 2 {
        return None;
    }
    match body {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

// ---------- the deployment engine (CM) ----------

#[derive(Debug)]
pub struct SetFreeCamResult {
    pub enabled: bool,
    pub saved_ini: Option<String>,
}

/// Freecam payload completeness check: everything CM requires before copying.
fn verify_payload(resources_dir: &Path) -> PR<()> {
    let mut required: Vec<String> = BASE_FILES.iter().map(|s| s.to_string()).collect();
    for f in MOD_FILES {
        required.push(format!("ue4ss/Mods/{}/{}", MOD_NAME, f));
    }
    required.push(format!("ue4ss/Mods/{}/freecam.ini", MOD_NAME));
    for rel in &required {
        if !path_exists(&res_at(resources_dir, rel)) {
            return Err(P::new(
                "missing-payload",
                format!("缺少内置虚化自由视角文件：{}", rel),
                format!("Thiếu tệp FreeCamDither đi kèm: {}", rel),
            ));
        }
    }
    Ok(())
}

fn copy_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(src, dst)?;
    Ok(())
}

/// `CM` — enable/disable the freecam-dither deployment.
/// `game_running` is the pre-computed process check result (deps injection).
pub fn set_freecam_dither(
    game_root: &Path,
    resources_dir: &Path,
    enable: bool,
    saved_ini: Option<&str>,
    game_running: bool,
) -> PR<SetFreeCamResult> {
    // Without a durable profile writer only discard a reproducible INI.
    set_freecam_with_backup(game_root, resources_dir, enable, saved_ini, game_running, |ini| {
        if Some(ini) == saved_ini || Some(ini) == bundled_ini_text(Some(resources_dir)).as_deref() {
            return Ok(());
        }
        Err(P::new("backup", "请先保存自由视角配置。", "Hãy lưu cấu hình FreeCam trước khi tắt."))
    })
}

/// Persist the deployed INI while the game lock is held, before deleting it.
pub fn set_freecam_with_backup(
    game_root: &Path,
    resources_dir: &Path,
    enable: bool,
    saved_ini: Option<&str>,
    game_running: bool,
    backup: impl FnOnce(&str) -> PR<()>,
) -> PR<SetFreeCamResult> {
    let bin = require_game_root(game_root)?;
    if game_running {
        return Err(game_running_err());
    }
    locked(&bin, || run_freecam(&bin, resources_dir, enable, saved_ini, backup))
}

fn locked<T>(bin: &Path, action: impl FnOnce() -> PR<T>) -> PR<T> {
    let lock = GameLock::acquire(bin)?;
    struct Guard(Option<GameLock>);
    impl Drop for Guard {
        fn drop(&mut self) {
            if let Some(lock) = self.0.take() {
                lock.release();
            }
        }
    }
    let _guard = Guard(Some(lock));
    action()
}

// Keep the profile read and write inside the same critical section as the
// deployed INI. A concurrent save must never race a disable or re-enable.
fn with_profile<T>(
    root: &Path,
    data: &Path,
    action: impl FnOnce(&Path, Option<&str>, &mut dyn FnMut(&str) -> PR<()>) -> PR<T>,
) -> PR<T> {
    let bin = require_game_root(root)?;
    locked(&bin, || {
        // Different game roots still share one profile. Serialize the complete
        // FreeCam read/modify/write sequence, including callback persistence.
        static PROFILE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _profile = PROFILE.lock().unwrap_or_else(|e| e.into_inner());
        let key = root.to_string_lossy();
        // Read strictly here: a malformed profile must not be replaced with
        // defaults when FreeCam saves its one setting.
        let path = data.join("config.json");
        let corrupt = || P::new("config", "配置文件损坏。", "Tệp cấu hình không hợp lệ.");
        let mut cfg = match read_optional(&path)? {
            None => MsConfig::load(data),
            Some(text) => {
                let data: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| corrupt())?;
                if !data.is_object() || data.get("games").is_some_and(|v| !v.is_object())
                    || data.get("games").and_then(|v| v.get(MsConfig::memo_key(&key))).is_some_and(|v| !v.is_object())
                {
                    return Err(corrupt());
                }
                MsConfig { path, data }
            }
        };
        let saved = cfg.memo_get(&key, "freeCamIni");
        let mut save = |ini: &str| {
            let patch = serde_json::Map::from_iter([("freeCamIni".into(), json!(ini))]);
            cfg.set_memo(&key, &patch)
        };
        action(&bin, saved.as_ref().and_then(Value::as_str), &mut save)
    })
}

pub fn toggle_for_profile(
    root: &Path, resources: &Path, data: &Path, enable: bool, running: bool,
) -> PR<SetFreeCamResult> {
    if running {
        return Err(game_running_err());
    }
    with_profile(root, data, |bin, saved, save| {
        run_freecam(bin, resources, enable, saved, save)
    })
}

fn read_optional(path: &Path) -> PR<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_err("无法读取自由视角配置。", "Không đọc được cấu hình FreeCam.", e)),
    }
}

fn matches_payload(file: &Path, source: &Path) -> bool {
    matches!((ta(file), ta(source)), (Some(a), Some(b)) if a == b)
}

const RUNTIME_STATE_FILES: [&str; 4] = ["dither_state.txt", "pcm_addr.txt", "state.txt", "status.txt"];

// Only remove files we can reproduce (plus mod-owned runtime state files).
// An old tree with extra user files or modified scripts stays on disk as a
// sibling, outside the active mod folder.
fn retire_mod(old: &Path, resources: &Path, saved: Option<&str>) {
    if !ga_dir(old) {
        return;
    }
    for rel in MOD_FILES {
        let file = old.join(rel);
        let src = res_at(resources, &format!("ue4ss/Mods/{MOD_NAME}/{rel}"));
        let is_bundled_lua = rel == "Scripts/main.lua"
            && std::fs::read_to_string(&file)
                .ok()
                .is_some_and(|s| s.starts_with("-- SPFreeCamCustom - private UE4SS Lua mod for Silver Palace"));
        if ga_dir(file.parent().unwrap()) && (matches_payload(&file, &src) || is_bundled_lua) {
            clear_readonly(&file);
            let _ = std::fs::remove_file(file);
        }
    }
    for rel in RUNTIME_STATE_FILES {
        let file = old.join(rel);
        if path_exists(&file) {
            clear_readonly(&file);
            let _ = std::fs::remove_file(file);
        }
    }
    let ini = old.join("freecam.ini");
    if saved.is_some() && std::fs::read_to_string(&ini).ok().as_deref() == saved {
        clear_readonly(&ini);
        let _ = std::fs::remove_file(ini);
    }
    let _ = std::fs::remove_dir(old.join("Scripts"));
    let _ = std::fs::remove_dir(old);
}

fn restore_previous(backup: &Path, active: &Path) -> PR<()> {
    std::fs::rename(backup, active).map_err(|e| {
        P::new(
            "rollback",
            format!("无法恢复原目录，请保留 {}：{e}", backup.display()),
            format!("Không thể khôi phục thư mục cũ. Giữ bản sao tại {}: {e}", backup.display()),
        )
    })
}

fn run_freecam(bin: &Path, resources_dir: &Path, enable: bool, saved_ini: Option<&str>, persist: impl FnOnce(&str) -> PR<()>) -> PR<SetFreeCamResult> {
    let ue4ss = bin.join("ue4ss");
    let mods_dir = ue4ss.join("Mods");
    let mod_dir = mods_dir.join(MOD_NAME);
    let mods_txt = mods_dir.join("mods.txt");

    for dir in [&ue4ss, &mods_dir, &mod_dir, &mod_dir.join("Scripts"), &ue4ss.join("UE4SS_SDK_Backends")] {
        if path_exists(dir) && !ga_dir(dir) {
            return Err(invalid_path_err());
        }
    }
    let existing = read_optional(&mods_txt)?.unwrap_or_default();
    let ini_path = mod_dir.join("freecam.ini");
    let ini_text = read_optional(&ini_path)?.or_else(|| saved_ini.map(str::to_owned));
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let backup = mods_dir.join(format!(".sp-freecam-old-{}-{}", std::process::id(), nanos));

    if !enable {
        if let Some(text) = ini_text.as_deref() {
            persist(text)?;
        }
        let had_mod = path_exists(&mod_dir);
        if had_mod {
            std::fs::rename(&mod_dir, &backup)
                .map_err(|e| io_err("无法关闭自由视角。", "Không tắt được FreeCam.", e))?;
        }
        let updated = mods_txt_set(&existing, false);
        let shared = has_other_mod_dirs(&mods_dir) || mods_txt_has_other_mods(&updated);
        if path_exists(&mods_txt) {
            let write = if shared || !updated.is_empty() {
                ma(&mods_txt, &updated)
            } else {
                clear_readonly(&mods_txt);
                if crate::mods::has_reparse_ancestor_or_target(&mods_txt) {
                    Err(io_err("无法更新 mods.txt。", "Không cập nhật được mods.txt.", std::io::Error::new(std::io::ErrorKind::PermissionDenied, "reparse point")))
                } else {
                    std::fs::remove_file(&mods_txt)
                        .map_err(|e| io_err("无法更新 mods.txt。", "Không cập nhật được mods.txt.", e))
                }
            };
            if let Err(e) = write {
                if had_mod {
                    restore_previous(&backup, &mod_dir)?;
                }
                return Err(e);
            }
        }
        if had_mod {
            retire_mod(&backup, resources_dir, ini_text.as_deref());
        }
        if !shared {
            let rec = read_record(&ue4ss);
            let added: std::collections::HashSet<String> = rec
                .as_ref()
                .map(|r| r.added_base.iter().cloned().collect())
                .unwrap_or_default();
            let mut removed_ue4ss_dll = false;
            for rel in BASE_FILES {
                let target = j(bin, rel)?;
                if !path_exists(&target) {
                    continue;
                }
                if added.contains(rel) && matches_payload(&target, &res_at(resources_dir, rel)) {
                    clear_readonly(&target);
                    if !crate::mods::has_reparse_ancestor_or_target(&target)
                        && std::fs::remove_file(&target).is_ok()
                        && rel == "ue4ss/UE4SS.dll"
                    {
                        removed_ue4ss_dll = true;
                    }
                }
            }
            if rec.is_some() {
                let rec_path = ue4ss.join(RECORD_FILE);
                clear_readonly(&rec_path);
                if !crate::mods::has_reparse_ancestor_or_target(&rec_path) {
                    let _ = std::fs::remove_file(rec_path);
                }
            }
            if removed_ue4ss_dll {
                let log_path = ue4ss.join("UE4SS.log");
                clear_readonly(&log_path);
                if !crate::mods::has_reparse_ancestor_or_target(&log_path) {
                    let _ = std::fs::remove_file(log_path);
                }
            }
            // prune empty dirs (best-effort, empty-only)
            for d in [
                mods_dir.clone(),
                ue4ss.join("UE4SS_SDK_Backends"),
                ue4ss.clone(),
            ] {
                if !crate::mods::has_reparse_ancestor_or_target(&d) {
                    let _ = std::fs::remove_dir(&d);
                }
            }
        }
        return Ok(SetFreeCamResult { enabled: false, saved_ini: ini_text });
    }

    // ---- enable path ----
    verify_payload(resources_dir)?;
    std::fs::create_dir_all(&mods_dir).map_err(|e| io_err("无法创建 Mods 目录。", "Không tạo được thư mục Mods.", e))?;

    // base files: copy missing only, tracked in the record
    let existing_rec = read_record(&ue4ss);
    let original_record = read_optional(&ue4ss.join(RECORD_FILE))?;
    if original_record.is_some() && existing_rec.is_none() {
        return Err(P::new("config", "安装记录损坏。", "Bản ghi cài đặt FreeCam không hợp lệ."));
    }
    let had_record = existing_rec.is_some();
    let mut added: Vec<String> = existing_rec
        .map(|r| r.added_base)
        .unwrap_or_default();
    let mut record_dirty = !had_record;
    let mut rollback: Vec<PathBuf> = Vec::new();
    let undo_base = |files: &[PathBuf]| {
        for file in files.iter().rev() {
            clear_readonly(file);
            let _ = std::fs::remove_file(file);
        }
        let path = ue4ss.join(RECORD_FILE);
        if let Some(text) = &original_record {
            let _ = ma(&path, text);
        } else {
            let _ = std::fs::remove_file(path);
        }
    };
    let base_result: PR<()> = (|| {
        for rel in BASE_FILES {
            let target = j(bin, rel)?;
            if path_exists(&target) {
                continue;
            }
            let src = res_at(resources_dir, rel);
            copy_file(&src, &target)
                .map_err(|e| io_err("无法复制虚化自由视角文件。", "Không sao chép được tệp FreeCamDither.", e))?;
            if !added.iter().any(|x| x == rel) {
                added.push(rel.to_string());
                record_dirty = true;
            }
            rollback.push(target);
        }
        if record_dirty {
            write_record(&ue4ss, &added)?;
        }
        Ok(())
    })();
    if let Err(e) = base_result {
        undo_base(&rollback);
        return Err(e);
    }

    let staging = mods_dir.join(format!(".sp-freecam-{}-{}", std::process::id(), nanos));
    let stage_result: PR<()> = (|| {
        for f in MOD_FILES {
            let src = res_at(resources_dir, &format!("ue4ss/Mods/{}/{}", MOD_NAME, f));
            let dst = j(&staging, f)?;
            copy_file(&src, &dst)
                .map_err(|e| io_err("无法复制虚化自由视角文件。", "Không sao chép được tệp FreeCamDither.", e))?;
            match (ta(&src), ta(&dst)) {
                (Some(a), Some(b)) if a == b => {}
                _ => {
                    return Err(P::new(
                        "integrity",
                        format!("虚化自由视角文件校验失败：{}", f),
                        format!("Kiểm tra tệp FreeCamDither thất bại: {}", f),
                    ))
                }
            }
        }
        let ini_dst = j(&staging, "freecam.ini")?;
        if let Some(text) = &ini_text {
            ma(&ini_dst, text)?;
        } else {
            let src = res_at(resources_dir, &format!("ue4ss/Mods/{}/freecam.ini", MOD_NAME));
            copy_file(&src, &ini_dst)
                .map_err(|e| io_err("无法复制虚化自由视角文件。", "Không sao chép được tệp FreeCamDither.", e))?;
        }
        Ok(())
    })();
    if let Err(e) = stage_result {
        let _ = std::fs::remove_dir_all(&staging);
        undo_base(&rollback);
        return Err(e);
    }

    // swap in
    let mut swapped_out = false;
    if path_exists(&mod_dir) {
        match std::fs::rename(&mod_dir, &backup) {
            Ok(()) => swapped_out = true,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&staging);
                undo_base(&rollback);
                return Err(io_err("无法启用虚化自由视角。", "Không bật được FreeCamDither.", e));
            }
        }
    }
    if let Err(e) = std::fs::rename(&staging, &mod_dir) {
        let _ = std::fs::remove_dir_all(&staging);
        if swapped_out {
            restore_previous(&backup, &mod_dir)?;
        }
        undo_base(&rollback);
        return Err(io_err("无法启用虚化自由视角。", "Không bật được FreeCamDither.", e));
    }
    if let Err(e) = ma(&mods_txt, &mods_txt_set(&existing, true)) {
        // If rollback fails, retain both trees and the base record for recovery.
        std::fs::rename(&mod_dir, &staging)
            .map_err(|err| io_err("无法回滚自由视角。", "Không hoàn tác được FreeCam.", err))?;
        if swapped_out {
            restore_previous(&backup, &mod_dir)?;
        }
        let _ = std::fs::remove_dir_all(&staging);
        undo_base(&rollback);
        return Err(e);
    }
    if swapped_out {
        retire_mod(&backup, resources_dir, ini_text.as_deref());
    }
    Ok(SetFreeCamResult { enabled: true, saved_ini: None })
}

fn io_err(zh: &str, en: &str, e: std::io::Error) -> P {
    P::new("io", format!("{}{}", zh, e), format!("{}{}", en, e))
}

// ---------- config (Mg / uM / pM) ----------

fn bundled_ini_text(resources_dir: Option<&Path>) -> Option<String> {
    let rd = resources_dir?;
    let p = res_at(rd, &format!("ue4ss/Mods/{}/freecam.ini", MOD_NAME));
    if path_exists(&p) {
        read_lossy(&p)
    } else {
        None
    }
}

/// `Mg` — resolve the effective ini text: installed file > memo > bundled default.
fn resolve_ini_text(bin: &Path, resources_dir: Option<&Path>, saved_ini: Option<&str>) -> (Option<String>, bool) {
    let mod_dir = bin.join("ue4ss").join("Mods").join(MOD_NAME);
    let ini_path = mod_dir.join("freecam.ini");
    let installed = is_installed_from_bin(bin);
    if path_exists(&ini_path) {
        if let Some(t) = read_lossy(&ini_path) {
            return (Some(t), installed);
        }
    }
    if let Some(s) = saved_ini {
        return (Some(s.to_string()), installed);
    }
    (bundled_ini_text(resources_dir), installed)
}

fn is_installed_from_bin(bin: &Path) -> bool {
    let ue4ss = bin.join("ue4ss");
    let mod_dir = ue4ss.join("Mods").join(MOD_NAME);
    let mods_txt = ue4ss.join("Mods").join("mods.txt");
    let checks = [
        path_exists(&bin.join("dwmapi.dll")),
        path_exists(&ue4ss.join("UE4SS.dll")),
        path_exists(&mod_dir.join("spfc.dll")),
        path_exists(&mod_dir.join("Scripts").join("main.lua")) || path_exists(&mod_dir.join("main.lua")),
        path_exists(&mods_txt),
    ];
    if checks.iter().any(|c| !c) {
        return false;
    }
    let text = read_lossy(&mods_txt).unwrap_or_default();
    mods_txt_has_enabled(&text)
}

#[derive(Debug)]
pub struct SaveFreeCamResult {
    pub config: Value,
    pub saved_ini: Option<String>,
}

/// `pM` — validate input, rewrite ini in place when installed, otherwise
/// return the would-be ini text for the memo.
pub fn save_freecam_config(
    game_root: &Path,
    resources_dir: Option<&Path>,
    input: &Value,
    saved_ini: Option<&str>,
) -> PR<SaveFreeCamResult> {
    let bin = require_game_root(game_root)?;
    locked(&bin, || save_locked(&bin, resources_dir, input, saved_ini))
}

pub fn save_for_profile(
    root: &Path, resources: Option<&Path>, data: &Path, input: &Value,
) -> PR<SaveFreeCamResult> {
    with_profile(root, data, |bin, saved, save| {
        let result = save_locked(bin, resources, input, saved)?;
        if let Some(ini) = result.saved_ini.as_deref() {
            save(ini)?;
        }
        Ok(result)
    })
}

fn save_locked(
    bin: &Path, resources_dir: Option<&Path>, input: &Value, saved_ini: Option<&str>,
) -> PR<SaveFreeCamResult> {
    let vals = parse_input_values(input)?;
    let ini_path = bin.join("ue4ss").join("Mods").join(MOD_NAME).join("freecam.ini");
    for dir in [bin.join("ue4ss"), bin.join("ue4ss/Mods"), bin.join("ue4ss/Mods").join(MOD_NAME)] {
        if path_exists(&dir) && !ga_dir(&dir) {
            return Err(invalid_path_err());
        }
    }
    let existing = read_optional(&ini_path)?;
    let installed = is_installed_from_bin(bin);
    let base_text = existing.clone().or_else(|| saved_ini.map(str::to_owned))
        .or_else(|| bundled_ini_text(resources_dir));
    let updated = update_freecam_ini(base_text.as_deref(), &vals);
    let config = json!({"installed": installed, "values": parse_freecam_ini(Some(&updated)).to_json()});
    if existing.is_some() {
        ma(&ini_path, &updated)?;
        return Ok(SaveFreeCamResult { config, saved_ini: None });
    }
    Ok(SaveFreeCamResult { config, saved_ini: Some(updated) })
}

/// `uM` — read-only config channel payload, shared by the IPC reader and tests.
pub fn freecam_config_values(game_root: &Path, resources_dir: Option<&Path>, saved_ini: Option<&str>) -> Value {
    let Ok(bin) = require_game_root(game_root) else {
        return json!({"installed": false, "values": FreeCamValues::default().to_json()});
    };
    let (text, installed) = resolve_ini_text(&bin, resources_dir, saved_ini);
    let values = parse_freecam_ini(text.as_deref());
    let last = read_dither_state(&bin);
    let mut out = json!({"installed": installed, "values": values.to_json()});
    if installed {
        if let Some(l) = last {
            out.as_object_mut().unwrap().insert("lastAntiDither".into(), json!(l));
        }
    }
    out
}
