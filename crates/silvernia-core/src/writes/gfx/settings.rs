//! save-settings + shared ini/lock infra — exact port of `is`/`Yd`/`ie`/`SE`/
//! `HA`/`xd`/`Nt`/`xe`/`Ha`/`mt`/`Go`/`LA`/`RI`/`Ie` from the 1.7.6.11 core.
use crate::writes::engine::{err_envelope, WriteEnv};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

// ---------- ini line engine ----------

fn is_section(line: &str) -> Option<String> {
    let t = line.trim();
    if t.starts_with('[') && t.ends_with(']') && t.len() > 2 {
        Some(t[1..t.len() - 1].to_string())
    } else {
        None
    }
}

fn kv_split(line: &str) -> Option<(String, String)> {
    // /^\s*([^=;#]+?)\s*=(.*)$/
    let trimmed = line.trim_start();
    if trimmed.starts_with(';') || trimmed.starts_with('#') || trimmed.starts_with('[') {
        return None;
    }
    let eq = trimmed.find('=')?;
    let key = trimmed[..eq].trim();
    if key.is_empty() {
        return None;
    }
    Some((key.to_string(), trimmed[eq + 1..].to_string()))
}

/// `HA` — last matching key value inside a section, case-insensitive.
pub fn ha(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    let mut out = None;
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(sec) = is_section(line) {
            inside = sec.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !inside {
            continue;
        }
        if let Some((k, v)) = kv_split(line) {
            if k.trim().eq_ignore_ascii_case(key) {
                out = Some(v.trim().to_string());
            }
        }
    }
    out
}

/// `ie` — set keys in a section, preserving layout exactly as Electron.
pub fn ie(text: &str, section: &str, entries: &[(String, String)]) -> String {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
    for (key, val) in entries {
        let mut sec_start: i64 = -1;
        let mut sec_end = lines.len();
        let mut found: Vec<usize> = vec![];
        for (c, line) in lines.iter().enumerate() {
            if let Some(sec) = is_section(line) {
                if sec_start >= 0 {
                    sec_end = c;
                    break;
                }
                if sec.trim().eq_ignore_ascii_case(section) {
                    sec_start = c as i64;
                }
            } else if sec_start >= 0 {
                if let Some((k, _)) = kv_split(line) {
                    if k.trim().eq_ignore_ascii_case(key) {
                        found.push(c);
                    }
                }
            }
        }
        let new_line = format!("{}={}", key, val);
        if !found.is_empty() {
            lines[found[0]] = new_line;
            for c in (1..found.len()).rev() {
                lines.remove(found[c]);
            }
        } else if sec_start < 0 {
            while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
                lines.pop();
            }
            lines.push(format!("[{}]", section));
            lines.push(new_line);
        } else {
            let mut c = sec_end;
            while c as i64 > sec_start + 1 && lines[c - 1].trim().is_empty() {
                c -= 1;
            }
            lines.insert(c, new_line);
        }
    }
    let joined = lines.join(eol);
    let trimmed = joined.trim_end_matches(['\r', '\n']);
    format!("{}{}", trimmed, eol)
}

/// `Td` preprocessor defaults.
const TD: [(&str, &str); 3] = [
    ("RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN", "0"),
    ("RESHADE_DEPTH_INPUT_IS_REVERSED", "1"),
    ("RESHADE_DEPTH_INPUT_IS_LOGARITHMIC", "0"),
];

/// `SE` — ensure the three depth preprocessor definitions in GENERAL.
pub fn se(text: &str) -> String {
    let existing: Vec<String> = ha(text, "GENERAL", "PreprocessorDefinitions")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let have: std::collections::HashSet<String> =
        existing.iter().map(|s| s.split('=').next().unwrap_or("").trim().to_uppercase()).collect();
    let missing: Vec<String> = TD.iter().filter(|(k, _)| !have.contains(*k)).map(|(k, v)| format!("{}={}", k, v)).collect();
    if missing.is_empty() {
        return text.to_string();
    }
    let mut all = existing.clone();
    all.extend(missing);
    ie(text, "GENERAL", &[("PreprocessorDefinitions".into(), all.join(","))])
}

// ---------- keys ----------

pub struct KeyDef {
    pub vk: u32,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// `Nt` — parse "vk,ctrl,shift,alt" (trailing parts optional).
pub fn nt(t: &str) -> Option<KeyDef> {
    let parts: Vec<&str> = t.split(',').map(|p| p.trim()).collect();
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let vk: u32 = parts[0].parse().ok()?;
    if vk > 255 || parts[0].len() > 3 || parts[0].is_empty() || !parts[0].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let flag = |i: usize| -> Option<bool> {
        if parts.len() > i {
            match parts[i] {
                "0" => Some(false),
                "1" => Some(true),
                _ => None,
            }
        } else {
            Some(false)
        }
    };
    // Wl: vk then optional ,[01] x3 — extra non-matching parts invalidate
    if parts.len() > 1 && !matches!(parts[1], "0" | "1") {
        return None;
    }
    if parts.len() > 2 && !matches!(parts[2], "0" | "1") {
        return None;
    }
    if parts.len() > 3 && !matches!(parts[3], "0" | "1") {
        return None;
    }
    Some(KeyDef { vk, ctrl: flag(1)?, shift: flag(2)?, alt: flag(3)? })
}

pub fn ie_key(k: &KeyDef) -> String {
    format!("{},{},{},{}", k.vk, k.ctrl as u32, k.shift as u32, k.alt as u32)
}

/// `xe` — canonicalize or None.
pub fn xe(t: &str) -> Option<String> {
    nt(t).map(|k| ie_key(&k))
}

/// `Ha` — vk as string, 0 when invalid.
pub fn ha_key(t: &str) -> String {
    nt(t).filter(|k| k.vk > 0).map(|k| k.vk.to_string()).unwrap_or_else(|| "0".into())
}

fn kl_name(vk: u32) -> Option<String> {
    let named = match vk {
        8 => "Backspace", 9 => "Tab", 13 => "Enter", 19 => "Pause", 20 => "CapsLock", 27 => "Esc",
        32 => "Space", 33 => "PageUp", 34 => "PageDown", 35 => "End", 36 => "Home", 37 => "←",
        38 => "↑", 39 => "→", 40 => "↓", 44 => "PrintScreen", 45 => "Insert", 46 => "Delete",
        144 => "NumLock", 145 => "ScrollLock", 186 => ";", 187 => "=", 188 => ",", 189 => "-",
        190 => ".", 191 => "/", 192 => "`", 219 => "[", 220 => "\\", 221 => "]", 222 => "'",
        _ => "",
    };
    if !named.is_empty() {
        return Some(named.to_string());
    }
    if (65..=90).contains(&vk) || (48..=57).contains(&vk) {
        return Some((vk as u8 as char).to_string());
    }
    None
}

/// `mt` — human key label for error texts.
pub fn mt(k: &KeyDef) -> String {
    if k.vk == 0 {
        return "—".into();
    }
    // simplified port of the display rule: name + modifiers
    let base = kl_name(k.vk).unwrap_or_else(|| "—".into());
    let mut out = String::new();
    if k.ctrl {
        out.push_str("Ctrl+");
    }
    if k.shift {
        out.push_str("Shift+");
    }
    if k.alt {
        out.push_str("Alt+");
    }
    out.push_str(&base);
    out
}

// ---------- validation (xd) ----------

pub const VD: [&str; 8] =
    ["panelKey", "reshadeMenuKey", "nrToggleKey", "fgToggleKey", "osdKey", "menuKey", "presetNextKey", "presetPrevKey"];

pub struct XdError {
    pub code: &'static str,
    pub zh: String,
    pub en: String,
}

pub fn xd(settings: &serde_json::Map<String, Value>, defaults: &serde_json::Map<String, Value>) -> Result<(), XdError> {
    let mut seen = std::collections::HashSet::new();
    for e in VD {
        let i = settings
            .get(e)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| defaults.get(e).and_then(|v| v.as_str()).map(|s| s.to_string()));
        let Some(i) = i else { continue };
        if i.is_empty() {
            continue;
        }
        let Some(n) = nt(&i) else {
            return Err(XdError { code: "unsupported", zh: format!("快捷键格式无效：{}", e), en: format!("Phím tắt không hợp lệ: {}", e) });
        };
        if e == "panelKey" && n.vk == 0 {
            return Err(XdError {
                code: "unsupported",
                zh: "游戏内面板快捷键不能为空。".into(),
                en: "Phím mở bảng trong game không được để trống.".into(),
            });
        }
        if n.vk == 0 {
            continue;
        }
        let s = ie_key(&n);
        if seen.contains(&s) {
            return Err(XdError {
                code: "conflict",
                zh: format!("快捷键冲突：{} 被设置了两次。", mt(&n)),
                en: format!("Trùng phím tắt: {} đang bị gán 2 lần.", mt(&n)),
            });
        }
        seen.insert(s);
    }
    Ok(())
}

// ---------- profile / writer ----------

pub struct Profile {
    pub engine: Option<&'static str>,
    pub max_multiplier: i64,
    pub nr_defaults: Vec<(&'static str, &'static str)>,
}

/// `Pt` — quality-pack profile.
pub fn pt(tier: Option<&str>) -> Profile {
    match tier {
        Some("rtx50") => Profile { engine: Some("dlssg"), max_multiplier: 4, nr_defaults: vec![] },
        Some("rtx2040") => Profile {
            engine: Some("dlssg"),
            max_multiplier: 2,
            nr_defaults: vec![("NRPasses", "1"), ("NRResolutionScale", "0.667")],
        },
        _ => Profile { engine: None, max_multiplier: 2, nr_defaults: vec![] },
    }
}

fn ui(engine: &str) -> &'static str {
    if engine == "dlssg" {
        "0"
    } else {
        "1"
    }
}

fn rr(b: bool) -> &'static str {
    if b {
        "1"
    } else {
        "0"
    }
}

fn bool_of(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

fn num_of(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

/// `Yd` — write the full DLSS5 settings object into ReShade.ini text.
pub fn yd(text: &str, a: &serde_json::Map<String, Value>, lang: &str, latin_font: Option<&str>, profile: &Profile) -> String {
    let s = bool_of(a.get("frameGen").unwrap_or(&Value::Null));
    let key_or_def = |name: &str, def: &str| a.get(name).and_then(|v| v.as_str()).unwrap_or(def).to_string();
    let reshade_menu = key_or_def("reshadeMenuKey", "0,0,0,0");
    let nr_toggle = key_or_def("nrToggleKey", "35,0,0,0");
    let fg_toggle = key_or_def("fgToggleKey", "0,0,0,0");
    let fg_mult = num_of(a.get("fgMultiplier").unwrap_or(&json!(2)));
    let clamped = fg_mult;
    let clamped = clamped.max(2).min(profile.max_multiplier);
    let mut r: Vec<(String, String)> = vec![
        ("NRFrameGen".into(), if s { "1".into() } else { "0".into() }),
        ("NRXeFg".into(), "1".into()),
    ];
    if let Some(engine) = profile.engine {
        r.push(("NRFrameGenEngine".into(), ui(engine).into()));
    }
    r.push(("NRFrameGenMultiplier".into(), (clamped - 2).to_string()));
    r.push(("NRUiRenderer".into(), if bool_of(a.get("compatPanel").unwrap_or(&Value::Null)) { "0".into() } else { "1".into() }));
    let nr = bool_of(a.get("nr").unwrap_or(&Value::Null));
    r.push(("NeuralUplift".into(), if s || nr { "1".into() } else { "0".into() }));
    r.push(("NRReShadeMenuKey".into(), ha_key(&reshade_menu)));
    r.push(("NRToggleKey".into(), ha_key(&nr_toggle)));
    r.push(("NRFrameGenKey".into(), ha_key(&fg_toggle)));
    if !s {
        r.push(("NRFrameGenHost".into(), "0".into()));
    }
    let mut c = ie(text, "RenoDX.DLSS5", &r);
    if let Some(font) = latin_font {
        c = ie(&c, "STYLE", &[("LatinFont".into(), font.to_string())]);
    }
    let key_str = |name: &str| -> String {
        a.get(name).and_then(|v| v.as_str()).and_then(xe).unwrap_or_default()
    };
    c = ie(
        &c,
        "INPUT",
        &[
            ("KeyOverlay".into(), key_str("panelKey")),
            ("KeyNextPreset".into(), key_str("presetNextKey")),
            ("KeyPreviousPreset".into(), key_str("presetPrevKey")),
        ],
    );
    c = ie(
        &c,
        "FGStats",
        &[
            ("Show".into(), rr(bool_of(a.get("osdShow").unwrap_or(&Value::Null))).into()),
            ("Style".into(), num_of(a.get("osdStyle").unwrap_or(&json!(0))).to_string()),
            ("Corner".into(), num_of(a.get("osdCorner").unwrap_or(&json!(0))).to_string()),
            ("Size".into(), num_of(a.get("osdSize").unwrap_or(&json!(0))).to_string()),
            ("Csv".into(), rr(bool_of(a.get("csv").unwrap_or(&Value::Null))).into()),
            ("OsdKey".into(), key_str("osdKey")),
            ("MenuKey".into(), key_str("menuKey")),
            ("Language".into(), if lang == "en" { "1".into() } else { "0".into() }),
        ],
    );
    c = ie(&c, "OVERLAY", &[("Language".into(), if lang == "en" { "en-US".into() } else { "zh-CN".into() })]);
    let mfg_unlock = a.get("mfgUnlock");
    if mfg_unlock.is_some() && (c.to_lowercase().contains("[renodx.mfgunlock]") || mfg_unlock.and_then(|v| v.as_bool()).unwrap_or(false)) {
        let mult = num_of(a.get("mfgMultiplier").unwrap_or(&json!(6))).clamp(2, 6);
        let mut entries: Vec<(String, String)> = vec![
            ("Enabled".into(), rr(mfg_unlock.and_then(|v| v.as_bool()).unwrap_or(false)).into()),
            ("ForceMultiplier".into(), mult.to_string()),
            ("MaxCount".into(), mult.to_string()),
            ("DynamicMaxMultiplier".into(), mult.to_string()),
            ("DynamicMFG".into(), rr(a.get("mfgDynamic").and_then(|v| v.as_bool()).unwrap_or(true)).into()),
        ];
        if ha(&c, "RenoDX.MFGUnlock", "BlackwellFrameworkKernels").is_none() {
            for (k, v) in [
                ("BlackwellFrameworkKernels", "1"),
                ("TemporalFix", "1"),
                ("BoundaryArtifactMitigationMode", "1"),
                ("AdaptiveQualityProfile", "3"),
                ("ExperimentalAdaptiveQuality", "1"),
                ("LatencyGuardMode", "2"),
                ("DlssFrameGenerationPreset", "2"),
                ("DynamicTargetFPS", "0"),
                ("RuntimeSelectionMode", "1"),
            ] {
                entries.push((k.into(), v.into()));
            }
        }
        c = ie(&c, "RenoDX.MFGUnlock", &entries);
    }
    se(&c)
}

// ---------- path-safe join (J) ----------

/// `J` — child join that refuses traversal/invalid names.
pub fn j_join(base: &Path, rel: &str) -> Result<PathBuf, (&'static str, &'static str, &'static str)> {
    if rel.is_empty() || rel.contains(':') || rel.starts_with('/') || rel.starts_with('\\') {
        return Err(("invalid-path", "无效的相对文件名。", "Tên tệp tương đối không hợp lệ."));
    }
    for seg in rel.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(("invalid-path", "不支持的文件名。", "Tên tệp không được hỗ trợ."));
        }
    }
    let safe = crate::mods::sanitize_rel(rel)
        .map_err(|_| ("invalid-path", "不支持的文件名。", "Tên tệp không được hỗ trợ."))?;
    Ok(base.join(safe))
}

// ---------- operation lock (Go/LA) ----------

pub const LOCK_FILE: &str = ".sp-toolbox-operation.lock";

pub struct OpLock {
    pub path: PathBuf,
}

impl Drop for OpLock {
    fn drop(&mut self) {
        if !crate::mods::has_reparse_ancestor_or_target(&self.path) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// `Go.acquire` — create the lock with wx semantics; one unlink-retry on EEXIST.
pub fn lock_acquire(dir: &Path) -> Result<OpLock, Value> {
    let path = dir.join(LOCK_FILE);
    let lower = path.to_string_lossy().to_lowercase();
    if lock_held().contains(&lower) {
        return Err(err_envelope("locked", "正在修改游戏文件，请稍后重试。", "Tệp game đang được cập nhật. Vui lòng thử lại sau."));
    }
    if crate::mods::has_reparse_ancestor_or_target(&path) {
        // Oracle lA: a symlink/junctioned game dir is invalid-path, not a
        // permission problem — telling the user to run as admin would be wrong.
        let a = dir.to_string_lossy().to_string();
        return Err(err_envelope(
            "invalid-path",
            &format!("「{}」是符号链接或目录联接。请使用它指向的本机实际路径，或选择普通文件夹。", a),
            &format!("“{}” là liên kết tượng trưng (symlink/junction). Hãy chọn đường dẫn thư mục thật trên máy.", a),
        ));
    }
    let mut err_code = "";
    for attempt in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                use std::io::Write;
                let _ = write!(f, "{}\r\n", std::process::id());
                lock_held().insert(lower);
                return Ok(OpLock { path });
            }
            Err(e) => {
                err_code = match e.kind() {
                    std::io::ErrorKind::AlreadyExists => "EEXIST",
                    std::io::ErrorKind::PermissionDenied => "EPERM",
                    std::io::ErrorKind::NotFound => "ENOENT",
                    _ => "EEXIST",
                };
                if err_code != "EEXIST" || attempt > 0 {
                    break;
                }
                if std::fs::remove_file(&path).is_err() {
                    break;
                }
            }
        }
    }
    let a = dir.to_string_lossy().to_string();
    Err(match err_code {
        "EPERM" | "EACCES" => err_envelope(
            "needs-admin",
            &format!("没有写入游戏目录的权限：{}。游戏装在 Program Files 等受保护目录时，请右键工具箱“以管理员身份运行”；杀毒软件开启了“受控文件夹访问”时，请放行工具箱。", a),
            &format!("Không có quyền ghi vào thư mục game: {}. Nếu game nằm trong Program Files, hãy mở launcher bằng quyền Quản trị viên hoặc cấp phép trong Controlled Folder Access.", a),
        ),
        "ENOENT" => err_envelope(
            "locked",
            &format!("找不到游戏目录：{}。请重新选择游戏根目录。", a),
            &format!("Không tìm thấy thư mục game: {}. Hãy chọn lại đường dẫn game.", a),
        ),
        other => err_envelope(
            "locked",
            &format!("无法锁定游戏目录（{}）。请关闭其他安装窗口并检查写入权限：{}", other, a),
            &format!("Không khóa được thư mục game ({}). Hãy đóng các trình cài đặt khác và kiểm tra quyền ghi: {}", other, a),
        ),
    })
}

fn lock_held() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static HELD: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> = std::sync::OnceLock::new();
    HELD.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()))
}

// trait convenience so OpLock can release the held set
impl OpLock {
    pub fn release(self) {
        let lower = self.path.to_string_lossy().to_lowercase();
        lock_held().remove(&lower);
        // drop removes the file
    }
}

trait HeldExt {
    fn contains(&self, key: &str) -> bool;
    fn insert(&self, key: String);
    fn remove(&self, key: &str);
}

impl HeldExt for &'static std::sync::Mutex<std::collections::HashSet<String>> {
    fn contains(&self, key: &str) -> bool {
        self.lock().map(|s| s.contains(key)).unwrap_or(false)
    }
    fn insert(&self, key: String) {
        if let Ok(mut s) = self.lock() {
            s.insert(key);
        }
    }
    fn remove(&self, key: &str) {
        if let Ok(mut s) = self.lock() {
            s.remove(key);
        }
    }
}

// ---------- atomic write (MA) ----------

pub fn ma_write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Routed through the shared atomic writer: the previous `.sp-<nanos>.tmp`
    // sibling walked no ancestor chain and used no create_new guard.
    crate::writes::engine::atomic_write(path, bytes)
}

pub fn ma_write(path: &Path, content: &str) -> std::io::Result<()> {
    crate::writes::engine::atomic_write(path, content.as_bytes())
}

/// reindent serde 2-space pretty json to 4-space (Electron stringify style).
pub fn reindent4(two: &str) -> String {
    let mut out = String::with_capacity(two.len() * 2);
    for line in two.lines() {
        let lead = line.len() - line.trim_start().len();
        let depth = lead / 2;
        for _ in 0..depth * 4 {
            out.push(' ');
        }
        out.push_str(line.trim_start());
        out.push(10u8 as char);
    }
    out.pop();
    out
}

/// te - read file text, strip BOM.
pub fn te_read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim_start_matches(char::from_u32(0xfeff).unwrap()).to_string()
}

/// Read-modify-write safe text read: missing -> Ok(None); unreadable or
/// undecodable -> Err (caller must abort the write, never write defaults over
/// it). Write back with encode_for_write to preserve the original encoding.
pub fn te_read_edit(path: &Path) -> Result<Option<crate::edittext::EditText>, crate::edittext::EditReadError> {
    crate::edittext::read_text_for_edit(path).map(|o| {
        o.map(|mut et| {
            et.text = et.text.trim_start_matches('\u{feff}').to_string();
            et
        })
    })
}

/// Encode `text` for write-back: original encoding when the file existed,
/// UTF-8 otherwise.
pub fn encode_for_write(et: Option<&crate::edittext::EditText>, text: &str) -> Vec<u8> {
    match et {
        Some(et) => et.encode(text),
        None => text.as_bytes().to_vec(),
    }
}

/// io/undecodable error envelope for a failed read.
pub fn read_err_envelope(e: &crate::edittext::EditReadError) -> Value {
    crate::writes::engine::err_envelope("io", &format!("读取文件失败：{}", e), &format!("Không đọc được tệp: {}", e))
}

// ---------- dlss5 install status (wh.status) ----------

pub const DLSS5_RECORD: &str = "sp-dlss5-install.json";
pub const DLSS5_STATE_DIR: &str = ".sp-dlss5";

/// `wh.status` — installed/uninstalling/broken/interrupted/none.
pub fn dlss5_status(bin_dir: &Path) -> &'static str {
    let record = bin_dir.join(DLSS5_RECORD);
    if record.is_file() {
        if let Ok(text) = std::fs::read_to_string(&record) {
            if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                if v.get("schemaVersion").and_then(|x| x.as_i64()) != Some(3) {
                    return "broken";
                }
                return if v.get("status").and_then(|x| x.as_str()) == Some("installed") { "installed" } else { "uninstalling" };
            }
        }
        return "broken";
    }
    if bin_dir.join(DLSS5_STATE_DIR).join("journal.json").is_file() {
        return "interrupted";
    }
    "none"
}

// ---------- save-settings channel ----------

pub fn require_game(env: &WriteEnv) -> Result<crate::game::GameLayout, Value> {
    env.game.clone().ok_or_else(|| err_envelope("invalid-path", "请先选择《白银之城》的游戏位置。", "Hãy chọn thư mục Silver Palace trước."))
}

fn is_game_running() -> bool {
    crate::process::find_process("SilverPalaceClient-Win64-Shipping.exe") || crate::process::find_process("SilverPalaceClient.exe")
}

fn lang_of(env: &WriteEnv) -> String {
    crate::config::Config::load(&env.user_data.join("silver")).lang()
}

pub fn save_settings(env: &WriteEnv, args: &Value) -> Value {
    let game = match require_game(env) {
        Ok(g) => g,
        Err(e) => return e,
    };
    if dlss5_status(&game.bin_dir) != "installed" {
        return err_envelope(
            "not-installed",
            "请先安装 ReShade DLSS5，再修改游戏内设置。",
            "Hãy cài ReShade DLSS5 trước khi chỉnh thiết lập trong game.",
        );
    }
    if is_game_running() {
        return err_envelope(
            "game-running",
            "游戏正在运行。请退出游戏后再修改，否则退出时会被覆盖。",
            "Game đang chạy — hãy thoát game trước kẻo khi tắt game sẽ ghi đè lại thiết lập.",
        );
    }
    // is(): validate, merge, write
    let obj = match args.as_object() {
        Some(o) => o.clone(),
        None => return err_envelope("unsupported", "快捷键格式无效：settings", "Phím tắt không hợp lệ: settings"),
    };
    let defaults = le_defaults();
    if let Err(e) = xd(&obj, &defaults) {
        return err_envelope(e.code, &e.zh, &e.en);
    }
    let ini_path = game.bin_dir.join("ReShade.ini");
    if !ini_path.is_file() {
        return err_envelope("not-installed", "找不到 ReShade.ini，请重新安装 ReShade DLSS5。", "Không tìm thấy ReShade.ini. Hãy cài lại ReShade DLSS5.");
    }
    let ini_et = match te_read_edit(&ini_path) {
        Ok(Some(et)) => et,
        Ok(None) => return err_envelope("not-installed", "找不到 ReShade.ini，请重新安装 ReShade DLSS5。", "Không tìm thấy ReShade.ini. Hãy cài lại ReShade DLSS5."),
        Err(e) => return read_err_envelope(&e),
    };
    let text = ini_et.text.clone();
    // LatinFont fallback: use the configured font when present and not
    // proggyclean, else segoeui.ttf from the Windows fonts dir when it exists.
    let mut latin: Option<String> = None;
    let existing = ha(&text, "STYLE", "LatinFont");
    let resolved_existing = existing.as_ref().map(|o| {
        if o.len() >= 2 && o.as_bytes()[1] == b':' {
            PathBuf::from(o)
        } else {
            game.bin_dir.join(o)
        }
    });
    let use_existing = existing
        .as_ref()
        .map(|o| !o.is_empty() && !o.eq_ignore_ascii_case("proggyclean.ttf") && resolved_existing.as_ref().map(|p| p.is_file()).unwrap_or(false))
        .unwrap_or(false);
    if !use_existing {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let seg = PathBuf::from(windir).join("Fonts").join("segoeui.ttf");
        if seg.is_file() {
            latin = Some(seg.to_string_lossy().to_string());
        }
    }
    let profile = pt(active_tier(env).as_deref());
    let merged = yd(&text, &obj, &lang_of(env), latin.as_deref(), &profile);
    if merged != text {
        let bytes = ini_et.encode(&merged);
        if ma_write_bytes(&ini_path, &bytes).is_err() {
            return err_envelope("io", "写入 ReShade.ini 失败。", "Không ghi được ReShade.ini.");
        }
    }
    crate::status::toolbox_status(
        &crate::readers::Ctx { user_data: env.user_data.clone(), game: crate::game::resolve(&env.user_data) },
        true,
    )
}

/// `Le` defaults as a json map.
pub fn le_defaults() -> serde_json::Map<String, Value> {
    serde_json::Map::from_iter([
        ("panelKey".into(), json!("36,0,0,0")),
        ("reshadeMenuKey".into(), json!("0,0,0,0")),
        ("nrToggleKey".into(), json!("35,0,0,0")),
        ("fgToggleKey".into(), json!("0,0,0,0")),
        ("osdKey".into(), json!("121,1,0,0")),
        ("menuKey".into(), json!("122,1,0,0")),
        ("presetNextKey".into(), json!("221,1,0,0")),
        ("presetPrevKey".into(), json!("219,1,0,0")),
    ])
}

/// `activeTier` — quality-pack tier from config/gpu/modules; the modules
/// store is not yet ported so this resolves to None (default profile) in
/// fixtures without a quality pack, matching Electron with no downloads.
pub fn active_tier(env: &WriteEnv) -> Option<String> {
    let cfg = crate::config::Config::load(&env.user_data.join("silver"));
    let tiers = module_tiers(env);
    let gpu_pack = cfg.get("gpuPack").and_then(|v| v.as_str()).map(|s| s.to_string());
    if let Some(gp) = gpu_pack {
        if tiers.contains(&gp) {
            return Some(gp);
        }
    }
    let gpu_tier = crate::writes::gfx::settings::gpu_tier();
    if let Some(gt) = gpu_tier {
        if tiers.contains(&gt) {
            return Some(gt);
        }
    }
    tiers.into_iter().next()
}

/// module store quality tiers present (modules subsystem pending — empty).
pub fn module_tiers(_env: &WriteEnv) -> Vec<String> {
    vec![]
}

/// GPU tier detection (nvidia rtx50 vs rtx2040 heuristic); the GPU probe is
/// not yet ported — None means "unknown", which Electron maps to rtx2040
/// fallback only inside the download flow, not the profile default.
pub fn gpu_tier() -> Option<String> {
    None
}

// ---------- Nd / is — the launch-gate reconciliation pair ----------

/// `Le` defaults, complete (Electron Le incl. the non-key fields).
pub fn le_full_defaults() -> serde_json::Map<String, Value> {
    let mut m = le_defaults();
    m.insert("frameGen".into(), json!(false));
    m.insert("nr".into(), json!(true));
    m.insert("fgEngine".into(), json!("xess"));
    m.insert("fgMultiplier".into(), json!(2));
    m.insert("fgDynamic".into(), json!(false));
    m.insert("mfgUnlock".into(), json!(false));
    m.insert("mfgMultiplier".into(), json!(6));
    m.insert("mfgDynamic".into(), json!(true));
    m.insert("osdShow".into(), json!(false));
    m.insert("osdStyle".into(), json!(0));
    m.insert("osdCorner".into(), json!(0));
    m.insert("osdSize".into(), json!(0));
    m.insert("csv".into(), json!(false));
    m.insert("compatPanel".into(), json!(false));
    m
}

/// `va` — NR key values are either plain digits ("112") or the tuple form.
fn va_key(t: Option<String>) -> Option<String> {
    let t = t?;
    let trimmed = t.trim();
    if !trimmed.is_empty() && trimmed.len() <= 3 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        if let Ok(n) = trimmed.parse::<u32>() {
            if n <= 255 {
                return Some(format!("{},0,0,0", n));
            }
        }
        return None;
    }
    xe(trimmed)
}

/// `Nd` — read the in-game settings object out of ReShade.ini text, verbatim.
/// Missing keys keep the Le defaults; `t === undefined` returns pure defaults.
pub fn nd_read(text: Option<&str>) -> serde_json::Map<String, Value> {
    let mut a = serde_json::Map::from_iter(le_full_defaults());
    let Some(text) = text else { return a };
    let e = |section: &str, key: &str| ha(text, section, key);

    if let Some(i) = e("RenoDX.DLSS5", "NRFrameGen") {
        a.insert("frameGen".into(), json!(i == "1" || i == "2"));
    }
    if let Some(n) = e("RenoDX.DLSS5", "NeuralUplift") {
        a.insert("nr".into(), json!(n == "1"));
    }
    if let Some(s) = e("RenoDX.DLSS5", "NRFrameGenEngine") {
        a.insert("fgEngine".into(), json!(if s == "0" { "dlssg" } else { "xess" }));
    }
    if let Some(m) = e("RenoDX.DLSS5", "NRFrameGenMultiplier") {
        if m.len() == 1 && m.chars().next().map(|c| c.is_ascii_digit() && c <= '4').unwrap_or(false) {
            let v = (m.parse::<u64>().unwrap_or(0) + 2).min(4);
            a.insert("fgMultiplier".into(), json!(v));
        }
    }
    a.insert("fgDynamic".into(), json!(false));
    if let Some(o) = e("FGStats", "Show") {
        a.insert("osdShow".into(), json!(o == "1"));
    }
    for (key, field, cap) in [("Style", "osdStyle", 2u64), ("Corner", "osdCorner", 3), ("Size", "osdSize", 4)] {
        if let Some(l) = e("FGStats", key) {
            if !l.is_empty() && l.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(v) = l.parse::<u64>() {
                    a.insert(field.into(), json!(v.min(cap)));
                }
            }
        }
    }
    if let Some(mu) = e("RenoDX.MFGUnlock", "Enabled") {
        a.insert("mfgUnlock".into(), json!(mu == "1"));
    }
    let mm = e("RenoDX.MFGUnlock", "ForceMultiplier").or_else(|| e("RenoDX.MFGUnlock", "MaxCount"));
    if let Some(mm) = mm {
        if mm.len() == 1 && matches!(mm.chars().next(), Some('2'..='6')) {
            a.insert("mfgMultiplier".into(), json!(mm.parse::<u64>().unwrap_or(6)));
        }
    }
    if let Some(md) = e("RenoDX.MFGUnlock", "DynamicMFG") {
        a.insert("mfgDynamic".into(), json!(md == "1"));
    }
    if let Some(i) = e("FGStats", "Csv") {
        a.insert("csv".into(), json!(i == "1"));
    }
    if let Some(v) = e("INPUT", "KeyOverlay").and_then(|x| xe(&x)) {
        a.insert("panelKey".into(), json!(v));
    }
    if let Some(v) = va_key(e("RenoDX.DLSS5", "NRReShadeMenuKey")) {
        a.insert("reshadeMenuKey".into(), json!(v));
    }
    if let Some(v) = va_key(e("RenoDX.DLSS5", "NRToggleKey")) {
        a.insert("nrToggleKey".into(), json!(v));
    }
    if let Some(v) = va_key(e("RenoDX.DLSS5", "NRFrameGenKey")) {
        a.insert("fgToggleKey".into(), json!(v));
    }
    if let Some(v) = e("FGStats", "OsdKey").and_then(|x| xe(&x)) {
        a.insert("osdKey".into(), json!(v));
    }
    if let Some(v) = e("FGStats", "MenuKey").and_then(|x| xe(&x)) {
        a.insert("menuKey".into(), json!(v));
    }
    if let Some(v) = e("INPUT", "KeyNextPreset").and_then(|x| xe(&x)) {
        a.insert("presetNextKey".into(), json!(v));
    }
    if let Some(v) = e("INPUT", "KeyPreviousPreset").and_then(|x| xe(&x)) {
        a.insert("presetPrevKey".into(), json!(v));
    }
    a.insert("compatPanel".into(), json!(e("RenoDX.DLSS5", "NRUiRenderer").as_deref() == Some("0")));
    a
}

/// `nt` — read the settings object from <bin>/ReShade.ini when present.
pub fn nt_read(bin_dir: &Path) -> serde_json::Map<String, Value> {
    let ini = bin_dir.join("ReShade.ini");
    let text = if ini.is_file() { te_read_edit(&ini).ok().flatten().map(|et| et.text) } else { None };
    nd_read(text.as_deref())
}

/// `is` — validate + merge + write the settings object into ReShade.ini,
/// exactly the write portion electron's is() performs (xd validation included).
/// Returns the P error on failure; the caller maps it into launch log lines.
pub fn is_write(bin_dir: &Path, obj: &serde_json::Map<String, Value>, lang: &str, profile: &Profile) -> Result<(), super::dlss5::P> {
    let defaults = le_defaults();
    if let Err(e) = xd(obj, &defaults) {
        return Err(super::dlss5::P::new(e.code, e.zh, e.en));
    }
    let ini_path = bin_dir.join("ReShade.ini");
    if !ini_path.is_file() {
        return Err(super::dlss5::P::new("not-installed", "找不到 ReShade.ini，请重新安装 ReShade DLSS5。", "Không tìm thấy ReShade.ini. Hãy cài lại ReShade DLSS5."));
    }
    let ini_et = match te_read_edit(&ini_path) {
        Ok(Some(et)) => et,
        Ok(None) => {
            return Err(super::dlss5::P::new("not-installed", "找不到 ReShade.ini，请重新安装 ReShade DLSS5。", "Không tìm thấy ReShade.ini. Hãy cài lại ReShade DLSS5."));
        }
        Err(e) => {
            return Err(super::dlss5::P::new("io", format!("{:?}", e), format!("{:?}", e)));
        }
    };
    let text = ini_et.text.clone();
    // LatinFont fallback — verbatim: keep the configured font when it exists and
    // is not proggyclean; else segoeui.ttf from the windows fonts dir.
    let mut latin: Option<String> = None;
    let existing = ha(&text, "STYLE", "LatinFont");
    let resolved_existing = existing.as_ref().map(|o| {
        if o.len() >= 2 && o.as_bytes()[1] == b':' {
            PathBuf::from(o)
        } else {
            bin_dir.join(o)
        }
    });
    let use_existing = existing
        .as_ref()
        .map(|o| !o.is_empty() && !o.eq_ignore_ascii_case("proggyclean.ttf") && resolved_existing.as_ref().map(|p| p.is_file()).unwrap_or(false))
        .unwrap_or(false);
    if !use_existing {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let seg = PathBuf::from(windir).join("Fonts").join("segoeui.ttf");
        if seg.is_file() {
            latin = Some(seg.to_string_lossy().to_string());
        }
    }
    let merged = yd(&text, obj, lang, latin.as_deref(), profile);
    if merged != text {
        let bytes = ini_et.encode(&merged);
        if ma_write_bytes(&ini_path, &bytes).is_err() {
            return Err(super::dlss5::P::new("io", "写入 ReShade.ini 失败。", "Không ghi được ReShade.ini."));
        }
    }
    Ok(())
}

// ---------- tests: ini engine / key validation / dlss5 status / save-settings ----------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::RecordingHost;
    use crate::readers::Ctx;

    fn mkenv(dir: &Path, game_root: Option<PathBuf>) -> WriteEnv<'static> {
        let host: &'static RecordingHost = Box::leak(Box::new(RecordingHost::new()));
        let game = game_root.map(|root| crate::game::GameLayout {
            bin_dir: root.join("SilverPalace").join("Binaries").join("Win64"),
            exe: root.join("SilverPalaceClient.exe"),
            root,
            launcher: None,
        });
        let ctx = Ctx { user_data: dir.join("ud"), game };
        std::fs::create_dir_all(&ctx.user_data).unwrap();
        WriteEnv::new(&ctx, host)
    }

    fn fake_game(dir: &Path) -> PathBuf {
        let root = dir.join("game");
        let w64 = root.join("SilverPalace").join("Binaries").join("Win64");
        std::fs::create_dir_all(&w64).unwrap();
        std::fs::write(root.join("SilverPalaceClient.exe"), b"fake").unwrap();
        root
    }

    fn install_record(bin_dir: &Path) {
        std::fs::write(
            bin_dir.join(DLSS5_RECORD),
            serde_json::to_string_pretty(&json!({"schemaVersion": 3, "status": "installed", "files": []})).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn ha_ie_and_se_preserve_eol_deduplicate_and_add_depth_defs() {
        // ha: case-insensitive on section and key, last match wins
        let text = "[S]\r\nKey=1\r\nkey=2\r\n[T]\r\nKey=3\r\n";
        assert_eq!(ha(text, "s", "KEY").as_deref(), Some("2"));
        assert_eq!(ha(text, "T", "key").as_deref(), Some("3"));
        assert_eq!(ha(text, "missing", "key"), None);
        assert_eq!(ha("[S]\r\nNoValue\r\n", "s", "novalue"), None, "no '=' means not a kv");

        // ie: replaces first occurrence, removes duplicate keys, keeps CRLF
        let out = ie("[A]\r\nKey=1\r\nkey=2\r\nOther=x\r\n", "A", &[("Key".into(), "9".into())]);
        assert!(out.contains("\r\nKey=9\r\n"), "first occurrence replaced: {:?}", out);
        assert!(!out.contains("key=2"), "duplicate removed: {:?}", out);
        assert!(out.contains("Other=x"), "unrelated keys preserved: {:?}", out);
        assert!(out.ends_with("\r\n"), "exactly one trailing eol: {:?}", out);
        assert!(!out.ends_with("\r\n\r\n"), "no double trailing eol: {:?}", out);

        // ie: inserts a new key inside the section before trailing blank lines
        let out2 = ie("[A]\r\nK1=1\r\n\r\n\r\n[B]\r\nZ=0\r\n", "A", &[("New".into(), "v".into())]);
        let pos_k1 = out2.find("K1=1").unwrap();
        let pos_new = out2.find("New=v").unwrap();
        let pos_b = out2.find("[B]").unwrap();
        assert!(pos_k1 < pos_new && pos_new < pos_b, "inserted inside section A: {:?}", out2);
        assert!(out2.contains("Z=0"), "other sections untouched: {:?}", out2);

        // ie: LF-only input keeps LF endings
        let out3 = ie("[A]\nK=1\n", "A", &[("N".into(), "2".into())]);
        assert!(!out3.contains("\r"), "no crlf introduced: {:?}", out3);
        assert!(out3.ends_with("\n"), "lf trailing eol: {:?}", out3);

        // ie: missing section is appended after stripping trailing blank lines
        let out4 = ie("[A]\r\nK=1\r\n\r\n\r\n", "B", &[("X".into(), "1".into())]);
        assert!(out4.contains("[B]\r\nX=1"), "new section appended: {:?}", out4);
        assert!(!out4.contains("[A]\r\nK=1\r\n\r\n\r\n["), "blank tail stripped: {:?}", out4);

        // se: adds the three depth defs, preserving existing custom defs, no dupes
        let input = "[GENERAL]\r\nPreprocessorDefinitions=RESHADE_DEPTH_INPUT_IS_REVERSED=1,CUSTOM=1\r\n";
        let out5 = se(input);
        assert!(out5.contains("CUSTOM=1"), "custom defs preserved: {:?}", out5);
        assert!(out5.contains("RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN=0"), "upside down added: {:?}", out5);
        assert!(out5.contains("RESHADE_DEPTH_INPUT_IS_LOGARITHMIC=0"), "logarithmic added: {:?}", out5);
        assert_eq!(out5.matches("RESHADE_DEPTH_INPUT_IS_REVERSED=1").count(), 1, "no duplicate: {:?}", out5);

        // se: creates GENERAL section when absent
        let out6 = se("[OTHER]\r\nK=1\r\n");
        assert!(out6.contains("[GENERAL]"), "general section created: {:?}", out6);
        assert!(out6.contains("RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN=0"), "defs added: {:?}", out6);

        // se: no-op when all three defs already present (exact same string back)
        let present = "[GENERAL]\r\nPreprocessorDefinitions=RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN=0,RESHADE_DEPTH_INPUT_IS_REVERSED=1,RESHADE_DEPTH_INPUT_IS_LOGARITHMIC=0\r\n";
        assert_eq!(se(present), present, "no-op returns input verbatim");
    }

    #[test]
    fn nt_xe_ha_key_and_xd_conflict_validation() {
        // nt parse: full and partial forms
        let k = nt("36,0,0,0").expect("full form parses");
        assert_eq!(k.vk, 36);
        assert!(!k.ctrl && !k.shift && !k.alt);
        let k2 = nt("45,1,0,1").expect("flags parse");
        assert!(k2.ctrl && !k2.shift && k2.alt);
        let k3 = nt("45").expect("vk-only parses with default flags");
        assert_eq!(k3.vk, 45);
        assert!(!k3.ctrl && !k3.shift && !k3.alt);

        // nt rejects invalid forms
        for bad in ["", "abc", "256", "0036", "36,2,0,0", "36,0,x,0", "1,0,0,0,0", "-1"] {
            assert!(nt(bad).is_none(), "nt rejects {:?}", bad);
        }

        // xe canonicalizes to the full four-part form
        assert_eq!(xe("45").as_deref(), Some("45,0,0,0"));
        assert_eq!(xe("45,1,0,1").as_deref(), Some("45,1,0,1"));
        assert_eq!(xe("bad"), None);

        // ha_key: vk as string, "0" for invalid or zero vk
        assert_eq!(ha_key("45,1,0,0"), "45");
        assert_eq!(ha_key("bad"), "0");
        assert_eq!(ha_key("0,0,0,0"), "0");

        // xd: defaults alone are consistent
        let empty = serde_json::Map::new();
        assert!(xd(&empty, &le_defaults()).is_ok(), "defaults pass validation");

        // xd: invalid key format -> unsupported
        let mut bad_fmt = serde_json::Map::new();
        bad_fmt.insert("panelKey".into(), json!("abc"));
        let e = xd(&bad_fmt, &le_defaults()).unwrap_err();
        assert_eq!(e.code, "unsupported");
        assert!(e.zh.contains("panelKey"), "zh names the key: {}", e.zh);

        // xd: zero-vk panel key is forbidden
        let mut zero_panel = serde_json::Map::new();
        zero_panel.insert("panelKey".into(), json!("0,0,0,0"));
        let e2 = xd(&zero_panel, &le_defaults()).unwrap_err();
        assert_eq!(e2.code, "unsupported");

        // xd: duplicate non-zero binding across different slots -> conflict
        let mut dup = serde_json::Map::new();
        dup.insert("panelKey".into(), json!("45,0,0,0"));
        dup.insert("nrToggleKey".into(), json!("45,0,0,0"));
        let e3 = xd(&dup, &le_defaults()).unwrap_err();
        assert_eq!(e3.code, "conflict");
        assert!(e3.zh.contains("Insert"), "conflict names the key label: {}", e3.zh);

        // xd: vk-0 bindings never conflict with each other
        let mut zeros = serde_json::Map::new();
        zeros.insert("reshadeMenuKey".into(), json!("0,0,0,0"));
        zeros.insert("fgToggleKey".into(), json!("0,0,0,0"));
        assert!(xd(&zeros, &le_defaults()).is_ok(), "unbound slots do not conflict");

        // mt label sanity for the conflict text
        assert_eq!(mt(&nt("45,0,0,0").unwrap()), "Insert");
        assert_eq!(mt(&nt("65,1,1,0").unwrap()), "Ctrl+Shift+A");
        assert_eq!(mt(&nt("0,0,0,0").unwrap()), "—");
    }

    #[test]
    fn dlss5_status_reports_all_five_states() {
        let dir = crate::testutil::unique_dir("dlss5-status");
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();

        // none: no record, no journal
        assert_eq!(dlss5_status(&bin), "none");

        // interrupted: journal exists without a record
        let state = bin.join(DLSS5_STATE_DIR);
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("journal.json"), b"{}").unwrap();
        assert_eq!(dlss5_status(&bin), "interrupted");

        // broken: record present but not valid json (record takes precedence over journal)
        std::fs::write(bin.join(DLSS5_RECORD), b"{ not json").unwrap();
        assert_eq!(dlss5_status(&bin), "broken");

        // broken: schema version mismatch
        std::fs::write(bin.join(DLSS5_RECORD), serde_json::to_string(&json!({"schemaVersion": 2, "status": "installed"})).unwrap()).unwrap();
        assert_eq!(dlss5_status(&bin), "broken");

        // uninstalling: schema 3 with non-installed status
        std::fs::write(bin.join(DLSS5_RECORD), serde_json::to_string(&json!({"schemaVersion": 3, "status": "partial"})).unwrap()).unwrap();
        assert_eq!(dlss5_status(&bin), "uninstalling");

        // installed: schema 3 + installed
        std::fs::write(bin.join(DLSS5_RECORD), serde_json::to_string(&json!({"schemaVersion": 3, "status": "installed"})).unwrap()).unwrap();
        assert_eq!(dlss5_status(&bin), "installed");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_settings_guards_and_writes_reshade_ini() {
        let dir = crate::testutil::unique_dir("save-settings");
        let root = fake_game(&dir);
        let bin = root.join("SilverPalace").join("Binaries").join("Win64");

        // no game selected -> invalid-path
        let env_none = mkenv(&dir, None);
        let r = save_settings(&env_none, &json!({}));
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"]["code"], "invalid-path");

        let env = mkenv(&dir, Some(root.clone()));

        // dlss5 not installed -> not-installed
        let r2 = save_settings(&env, &json!({}));
        assert_eq!(r2["ok"], false);
        assert_eq!(r2["error"]["code"], "not-installed");

        // installed record but ReShade.ini missing -> not-installed
        install_record(&bin);
        assert_eq!(dlss5_status(&bin), "installed");
        let r3 = save_settings(&env, &json!({}));
        assert_eq!(r3["ok"], false);
        assert_eq!(r3["error"]["code"], "not-installed");
        assert!(r3["error"]["message"]["en"].as_str().unwrap().contains("ReShade.ini"));

        // non-object args -> unsupported
        let r4 = save_settings(&env, &json!(42));
        assert_eq!(r4["ok"], false);
        assert_eq!(r4["error"]["code"], "unsupported");

        // conflicting keys -> conflict before any write
        let r5 = save_settings(&env, &json!({"panelKey": "45,0,0,0", "nrToggleKey": "45,0,0,0"}));
        assert_eq!(r5["ok"], false);
        assert_eq!(r5["error"]["code"], "conflict");

        // valid patch -> success and the ini carries the merged bindings
        let ini_path = bin.join("ReShade.ini");
        std::fs::write(&ini_path, "[INPUT]\r\nKeyOverlay=0,0,0,0\r\nKeepThis=1\r\n").unwrap();
        let r6 = save_settings(&env, &json!({"panelKey": "45,0,0,0"}));
        assert!(r6.get("error").is_none(), "save errored: {}", r6);
        let ini = std::fs::read_to_string(&ini_path).unwrap();
        assert!(ini.contains("KeyOverlay=45,0,0,0"), "panel key written: {}", ini);
        assert!(ini.contains("KeepThis=1"), "unrelated ini keys preserved: {}", ini);
        assert!(ini.contains("[RenoDX.DLSS5]"), "dlss5 section written: {}", ini);
        assert!(ini.contains("NRFrameGen=0"), "frame gen off by default: {}", ini);
        assert!(ini.contains("NRToggleKey=35"), "nr toggle default vk: {}", ini);
        assert!(ini.contains("RESHADE_DEPTH_INPUT_IS_UPSIDE_DOWN=0"), "depth defs ensured: {}", ini);
        assert_eq!(ini.matches("KeyOverlay=").count(), 1, "no duplicate key lines: {}", ini);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn j_join_rejects_traversal_reserved_names_and_bad_chars() {
        let base = Path::new("C:\\base");
        assert!(j_join(base, "sub/ReShade.ini").is_ok(), "valid rel joins");
        for bad in [
            "",
            "/abs",
            "\\abs",
            "C:drive",
            "../escape",
            "sub/../x",
            "CON",
            "nul",
            "COM1",
            "foo.",
            "foo ",
            "a*b",
            "bad\u{0}name",
        ] {
            assert!(j_join(base, bad).is_err(), "bad rel {:?} rejected", bad);
        }
    }
}
