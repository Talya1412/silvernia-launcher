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

// windows junctions are reparse points but not symlinks: test the attribute
pub fn is_reparse_point(p: &std::path::Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        if let Ok(meta) = std::fs::symlink_metadata(p) {
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            return meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::fs::symlink_metadata(p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
    }
}

/// True when `p` itself or any ancestor in its chain is a symlink or Windows
/// junction/reparse point. Walks the entire ancestor chain without stopping
/// at the first existing directory (which would miss a junctioned grandparent
/// whose target already contains the child directory).
pub fn has_reparse_ancestor_or_target(p: &std::path::Path) -> bool {
    let mut cur = Some(p);
    while let Some(c) = cur {
        if c.as_os_str().is_empty() {
            break;
        }
        if std::fs::symlink_metadata(c).map(|m| m.file_type().is_symlink()).unwrap_or(false)
            || is_reparse_point(c)
        {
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
