pub mod apply;
pub mod archive;
pub mod bisect;
pub mod conflicts;
pub mod everlight;
#[cfg(test)]
pub mod everlight_tests;
pub mod inspect;
pub mod iostore;
pub mod library;
pub mod loadouts;
pub mod plan;
pub mod queue;
pub mod tx;
pub mod modpaths;
pub mod ti;
pub mod tiops;
pub mod relocate;
pub mod antidither;
pub mod spf;
pub mod tiimport;
pub mod units;
pub mod updates;

use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriState {
    Yes,
    No,
    Unknown,
}

impl TriState {
    pub fn to_json(&self) -> Value {
        match self {
            TriState::Yes => json!("yes"),
            TriState::No => json!("no"),
            TriState::Unknown => json!("unknown"),
        }
    }
}

#[derive(Clone, Debug)]
pub enum ModsError {
    Encrypted(String),
    Unsupported(String),
    Unsafe(String),
    TooLarge(String),
    Invalid(String),
    GameRunning,
    Io(String),
    NeedsConfirm { zh: String, en: String },
    Conflict { zh: String, en: String, name: String },
    /// Electron-coded bilingual error (state/conflict/integrity/missing-payload/io...).
    Coded { code: String, zh: String, en: String },
}

impl ModsError {
    pub fn to_json(&self) -> Value {
        match self {
            ModsError::Encrypted(m) => json!({"kind": "encrypted", "message": m}),
            ModsError::Unsupported(m) => json!({"kind": "unsupported", "message": m}),
            ModsError::Unsafe(m) => json!({"kind": "unsafe", "message": m}),
            ModsError::TooLarge(m) => json!({"kind": "too-large", "message": m}),
            ModsError::Invalid(m) => json!({"kind": "invalid", "message": m}),
            ModsError::GameRunning => json!({"kind": "game-running", "message": "game is running"}),
            ModsError::Io(m) => json!({"kind": "io", "message": m}),
            ModsError::NeedsConfirm { zh, en } => json!({"kind": "needs-confirm", "message": {"zh": zh, "en": en}}),
            ModsError::Conflict { zh, en, name } => json!({"kind": "conflict", "message": {"zh": zh, "en": en}, "existing": {"name": name}}),
            ModsError::Coded { code, zh, en } => json!({"kind": code, "message": {"zh": zh, "en": en}}),
        }
    }
}

impl std::fmt::Display for ModsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_json()["message"].as_str().unwrap_or("error"))
    }
}

impl std::error::Error for ModsError {}

impl From<std::io::Error> for ModsError {
    fn from(e: std::io::Error) -> Self {
        ModsError::Io(e.to_string())
    }
}

pub type ModsResult<T> = Result<T, ModsError>;

/// ExtraRegistry — the 1.7.6.11 extra-mods registry (`_wsInstallExtraFromPath`):
/// asi/lua/dll/ini units are installed, toggled, deleted and listed through it.
/// Implemented by writes::extra_install for the app; tests may fake it.
pub trait ExtraRegistry {
    /// A6: plan an install as journaled ops — store copies, deploy copies and
    /// the registry-file write all as FsOps; the result JSON is the entry.
    fn plan_install(
        &self,
        src: &std::path::Path,
        title: &str,
        auto_enable: bool,
    ) -> ModsResult<(Vec<crate::mods::tx::FsOp>, serde_json::Value)>;
    fn install(&self, src: &std::path::Path, title: &str, auto_enable: bool) -> ModsResult<serde_json::Value>;
    fn toggle(&self, id: &str, enabled: bool) -> ModsResult<()>;
    fn delete(&self, id: &str) -> ModsResult<()>;
    fn list(&self) -> Vec<serde_json::Value>;
}

pub trait GameRunning {
    fn running(&self) -> bool;
}

pub struct RealGameRunning;

impl GameRunning for RealGameRunning {
    fn running(&self) -> bool {
        crate::game::game_running()
    }
}

pub trait Clock {
    fn now_ms(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

pub trait FreeSpace {
    fn free_bytes(&self, path: &std::path::Path) -> Option<u64>;
}

pub struct RealFreeSpace;

impl FreeSpace for RealFreeSpace {
    fn free_bytes(&self, path: &std::path::Path) -> Option<u64> {
        free_space(path)
    }
}

#[cfg(target_os = "windows")]
pub fn free_space(path: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut free: u64 = 0;
    unsafe {
        GetDiskFreeSpaceExW(windows::core::PCWSTR(wide.as_ptr()), Some(&mut free as *mut u64 as *mut _), None, None).ok()?;
    }
    Some(free)
}

#[cfg(not(target_os = "windows"))]
pub fn free_space(_path: &std::path::Path) -> Option<u64> {
    None
}

pub const MAX_ENTRIES: usize = 20000;
pub const MAX_UNPACKED: u64 = 8 * 1024 * 1024 * 1024;
pub const MAX_RATIO: u64 = 100;
pub const MAX_PATH_LEN: usize = 240;

pub const RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

pub fn fold_confusables(s: &str) -> String {
    // superscript/subscript digits fold to ascii so COM¹ is caught like com1
    let mut out = String::new();
    for c in s.chars() {
        let folded = match c {
            '\u{2070}'..='\u{2079}' => char::from((c as u32 - 0x2070) as u8 + b'0'),
            '\u{2080}'..='\u{2089}' => char::from((c as u32 - 0x2080) as u8 + b'0'),
            '\u{00B9}' => '1',
            '\u{00B2}' => '2',
            '\u{00B3}' => '3',
            _ => c,
        };
        out.push(folded);
    }
    out
}

pub fn nfc_lower(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfc().collect::<String>().to_lowercase()
}

pub fn sanitize_rel(rel: &str) -> ModsResult<PathBuf> {
    if rel.starts_with('/') || rel.starts_with('\\') {
        return Err(ModsError::Unsafe(format!("absolute path rejected: {}", rel)));
    }
    let norm = rel.replace('/', "\\");
    let mut out = PathBuf::new();
    if norm.len() > MAX_PATH_LEN {
        return Err(ModsError::Unsafe(format!("path too long: {}", rel)));
    }
    for comp in norm.split('\\') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp == ".." {
            return Err(ModsError::Unsafe(format!("parent traversal: {}", rel)));
        }
        if comp.contains(':') {
            return Err(ModsError::Unsafe(format!("drive/stream component: {}", rel)));
        }
        if comp.chars().any(|c| ['<', '>', '"', '|', '?', '*'].contains(&c)) {
            return Err(ModsError::Unsafe(format!("forbidden character in path: {}", rel)));
        }
        let trimmed = comp.trim_end_matches(['.', ' ']);
        if trimmed.len() != comp.len() {
            return Err(ModsError::Unsafe(format!("trailing dot/space: {}", rel)));
        }
        let folded = fold_confusables(comp);
        let stem_owner = folded.split('.').next().map(|x| x.to_string()).unwrap_or_else(|| folded.clone());
        let stem = stem_owner.to_lowercase();
        if RESERVED_NAMES.contains(&stem.as_str()) {
            return Err(ModsError::Unsafe(format!("reserved device name: {}", rel)));
        }
        if comp.chars().any(|c| (c as u32) < 32) {
            return Err(ModsError::Unsafe(format!("control character in path: {}", rel)));
        }
        out.push(comp);
    }
    if out.as_os_str().is_empty() {
        return Err(ModsError::Unsafe(format!("empty path: {}", rel)));
    }
    Ok(out)
}

pub fn canonical_parent_check(base: &std::path::Path, rel: &std::path::Path) -> ModsResult<PathBuf> {
    let joined = base.join(rel);
    let canon_base = base.canonicalize().map_err(|e| ModsError::Io(e.to_string()))?;
    if let Some(parent) = joined.parent() {
        if parent.exists() {
            let canon_parent = parent.canonicalize().map_err(|e| ModsError::Io(e.to_string()))?;
            if !canon_parent.starts_with(&canon_base) {
                return Err(ModsError::Unsafe(format!("path escapes destination: {}", rel.display())));
            }
            let mut probe = base.to_path_buf();
            for comp in rel.components() {
                probe.push(comp);
                if is_reparse_point(&probe) {
                    return Err(ModsError::Unsafe(format!("reparse point on path: {}", probe.display())));
                }
                if probe == joined {
                    break;
                }
            }
        }
    }
    Ok(joined)
}

// Reparse-point detection follows the oracle's `lstat.isSymbolicLink()`
// semantics: symlinks and directory junctions (both are NTFS name surrogates,
// which Rust's `is_symlink` reports on Windows) — but NOT other reparse-point
// flavours like OneDrive/cloud placeholders, dedup or WOF-backed files, which
// a raw FILE_ATTRIBUTE_REPARSE_POINT (0x400) test would misclassify.
pub fn is_reparse_point(p: &std::path::Path) -> bool {
    std::fs::symlink_metadata(p)
        .map(|m| m.file_type().is_symlink())
        .unwrap_or(false)
}

// ---------- trusted roots ----------
// Electron imposed no reparse-chain restriction on launcher-owned locations
// (user_data incl. AZUR_USERDATA, %LOCALAPPDATA%, %APPDATA%, %TEMP%, Documents,
// the sfx cache), and users legitimately relocate AppData/Temp/Documents with
// junctions. The ancestor walk therefore stops AT a trusted root: the root and
// its own ancestors are never tested, everything below it is.

fn root_key(p: &std::path::Path) -> String {
    let mut s = p.to_string_lossy().replace('\\', "/");
    // strip extended-length prefixes so \\?\C:\x and C:\x compare equal
    if let Some(rest) = s.strip_prefix("//?/") {
        s = rest.to_string();
    }
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s.to_lowercase()
}

fn trusted_roots() -> &'static std::sync::Mutex<Vec<String>> {
    static ROOTS: std::sync::OnceLock<std::sync::Mutex<Vec<String>>> = std::sync::OnceLock::new();
    ROOTS.get_or_init(|| {
        let mut v = Vec::new();
        // system locations are ordinary env reads in every build; the
        // harness override variables must go through testenv so they compile
        // out of release (a release binary can never be redirected, and the
        // no-testenv gate rejects the strings).
        for var in ["LOCALAPPDATA", "APPDATA", "TEMP", "TMP"] {
            if let Ok(val) = std::env::var(var) {
                if !val.trim().is_empty() {
                    v.push(root_key(std::path::Path::new(&val)));
                }
            }
        }
        // cfg-gated rather than testenv::var-in-release: the string literals
        // inside a static array survive LLVM dead-string elimination, which
        // the release no-testenv gate rejects. In release the override vars
        // simply do not exist as trusted roots (register_trusted_root covers
        // the real user_data dir).
        #[cfg(any(test, debug_assertions, feature = "testing"))]
        for var in ["AZUR_USERDATA", "SILVERNIA_DOCUMENTS_DIR", "SP_DOCUMENTS_DIR"] {
            if let Some(val) = crate::testenv::var(var) {
                v.push(root_key(std::path::Path::new(&val)));
            }
        }
        if let Some(docs) = crate::presets::documents_dir() {
            v.push(root_key(&docs));
        }
        v.sort();
        v.dedup();
        std::sync::Mutex::new(v)
    })
}

/// Register an extra trusted root — primarily the resolved user_data dir,
/// which the app knows at startup and tests control per-case.
pub fn register_trusted_root(p: &std::path::Path) {
    if let Ok(mut v) = trusted_roots().lock() {
        let k = root_key(p);
        if !k.is_empty() && !v.contains(&k) {
            v.push(k);
        }
    }
}

fn is_trusted_root(p: &std::path::Path) -> bool {
    let k = root_key(p);
    trusted_roots().lock().map(|v| v.iter().any(|r| *r == k)).unwrap_or(false)
}

/// True when `p` itself or any ancestor in its chain is a symlink or Windows
/// junction. Walks the entire ancestor chain without stopping at the first
/// existing directory (which would miss a junctioned grandparent whose target
/// already contains the child directory), but stops AT a trusted root — the
/// root and its ancestors are launcher/user territory the oracle never tested.
pub fn has_reparse_ancestor_or_target(p: &std::path::Path) -> bool {
    let mut cur = Some(p);
    while let Some(c) = cur {
        if c.as_os_str().is_empty() {
            break;
        }
        if is_trusted_root(c) {
            break;
        }
        if is_reparse_point(c) {
            return true;
        }
        cur = c.parent();
    }
    false
}

#[cfg(test)]
pub mod tests;
#[cfg(test)]
mod conflict_tests;
