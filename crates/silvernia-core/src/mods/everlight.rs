//! Everlight mod-loader / Aurora hot-reload deployment — translated from
//! Electron 1.7.6.11 bundle functions `Ue` (loader deploy/remove), `sa`
//! (verify), `za`/`er`/`AI` (state/classify), `Aa` (hot-reload toggle),
//! `AB` (mode migration), `Ye`/`Tn`/`Xh`/`HI` (hot state/payload),
//! `zt`/`ka` (name mapping / file table).
//!
//! Payload files are copied byte-for-byte from `resources/silver/`
//! (mod-loader, HotReload, freecam-dither) plus the hot-mode binaries that
//! Electron embeds base64 in its bundle (`resources/silver/embedded/`,
//! extracted byte-exact). Every copy is sha256-verified and all mutations go
//! through `run_tx`.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::apply::sha256_file;
use super::tx::{run_tx, FsOp, TxRun};
use super::{ModsError, ModsResult};
use crate::status::sha256_bytes;

fn coded(code: &str, zh: impl Into<String>, en: impl Into<String>) -> ModsError {
    ModsError::Coded {
        code: code.to_string(),
        zh: zh.into(),
        en: en.into(),
    }
}

// ---------------------------------------------------------------------------
// Constants (exact tables from the bundle)

/// Zo/Rn — hot reload payload table: (source in HotReload dir, target under binDir, sha256).
pub const RN: [(&str, &str, &str); 3] = [
    (
        "EverlightEngineLib-x64.asi",
        "Everlight/EverlightEngineLib-x64.asi",
        "c9839a373ed6cf8abf8052966c7d719445a0aaa93ffca1255049c8d1f0ef7d48",
    ),
    (
        "Plugins/ipc.asi",
        "Everlight/Plugins/ipc.asi",
        "0c9f54e5767aac95f17fd68d2173afcdbb4b7091dedddc2be666211ccb3d8100",
    ),
    (
        "Configurations/Everlight.sig",
        "Everlight/Configuration/Everlight.sig",
        "3463785fb9ee0fc5c4901686613e33fd5c49deee9fd978691bfe6180b548d73a",
    ),
];

pub const PAKS_NORMAL: &str = "SilverPalaceMods";
pub const PAKS_AURORA: &str = "AuroraMods";
pub const SIG_TARGET: &str = "Everlight/Configuration/Everlight.sig"; // Ge
pub const HOT_RECORD: &str = ".sp-hot-reload"; // Ig
pub const HOT_RECORD_TEXT: &str = "Silver Palace Toolbox / Aurora 2.4.0"; // rg
pub const MANIFEST_CURRENT: &str = "installed-by-silverpalace-toolbox.txt"; // Un
pub const MANIFEST_LEGACY: &str = "installed-by-aurora-chain.txt"; // ma
pub const MANIFEST_CURRENT_FIRST_LINE: &str = "silverpalace toolbox mod loader"; // Tg
pub const MANIFEST_LEGACY_FIRST_LINE: &str = "aurora silver palace pak chain"; // AS
pub const IPC_TARGET: &str = "Everlight/Plugins/ipc.asi"; // Hh
pub const AUTORELOAD_DIR: &str = "ue4ss/Mods/AutoReload"; // fe
pub const AUTORELOAD_RECORD: &str = "installed-by-toolbox.json"; // $s
pub const KEYS_FILE: &str = "keys.txt"; // ia

/// sha256 of the deployed dbghelp.dll (normal mode) — hardcoded in `AB`.
pub const DBGHELP_SHA256: &str = "e89d0b88b085df15967a4ba4fb8c870b9b200901b3c9e697eb1d486e2cbae333";
/// sha256 of the deployed Everlight.asi (normal mode) — hardcoded in `AB`.
pub const EVERLIGHT_ASI_SHA256: &str = "334263494b4794cc7af6dbc7fc93df325dc75361e9925a21d9bb71b949ba2f1d";
/// sha256 of the ipc.asi that `Ue` removes on undeploy.
pub const IPC_REMOVABLE_SHA256: &str = "9de734966999a60c7862c699bce46eddd5af986dcd6201ef04540ae942bcc370";

/// eS — old-version hashes classified as "old" (repairable) rather than foreign.
pub const OLD_HASHES: [(&str, &[&str]); 3] = [
    (
        "Everlight/Everlight.asi",
        &["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"],
    ),
    (
        "Everlight/Configuration/Everlight.sig",
        &["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"],
    ),
    (
        "Everlight/Modules/sp_pak_mount.asi",
        &[
            "d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51",
            "7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05",
            "b3570b9b701048599c32c13667ca8a910e160bd256b1f25816714106d2d22115",
        ],
    ),
];

/// Mt — UE4SS files copied from resources `freecam-dither/` when enabling AutoReload.
pub const UE4SS_FILES: [&str; 5] = [
    "dwmapi.dll",
    "ue4ss/UE4SS.dll",
    "ue4ss/UE4SS-settings.ini",
    "ue4ss/UE4SS_SDK_Backends/UE4SS.json",
    "ue4ss/LICENSE",
];

/// Manifest body written by `Ue` (Ng) — exact Electron text.
/// mg - historical AutoReload versions accepted for in-place update (Fg).
pub const AUTORELOAD_OLD_VERSIONS: [(&str, &str); 7] = [
    ("4b1f1c717fe7c58361a0174e3108b03b88138ba45116b2bbe21c1e2624843b65", "31d043df59b8486f37654785d887423f0a069bae7da5ca313ef46380bc8282ec"),
    ("3c1110c16645a3a34b94ea71a65fdf4b489420aecefe852315fb1697c404f38a", "e93daa59c0bdd44351e75fecaad32f03a24d3668254a06bec9f52e7cc655c07d"),
    ("3c1110c16645a3a34b94ea71a65fdf4b489420aecefe852315fb1697c404f38a", "6dd27d1c95936675aed1637843659fec35bde9683035947ef88f5c5fd6852eb3"),
    ("e04521e354f43394b4ee8fdb4235b71d7ae531753fc81fbd55a09c2c0e57fc2c", "d873f641c27ce956cea9f2e640b3ad7591dd8ee764ec417cd59a007696937fec"),
    ("68d6dae15b0eaf2559b17846fd4a4486d6f067c0afe11429c833c103de8eaa97", "7ee7d82a2ed725fc411c1f67221629b1087b523c915560a3c3dc5110900cb3fd"),
    ("68d6dae15b0eaf2559b17846fd4a4486d6f067c0afe11429c833c103de8eaa97", "6ed57be1b40a9f9e538b79b94bf382fdb99d530943a8a99e9696d3d1a8ca22e9"),
    ("68d6dae15b0eaf2559b17846fd4a4486d6f067c0afe11429c833c103de8eaa97", "dd75bc8bbff80dfde06862641ee4b836ef1d66aedb2394b44447d7a8e831570a"),
];

pub fn manifest_text() -> String {
    [
        MANIFEST_CURRENT_FIRST_LINE,
        "",
        "这个文件夹是「白银之城画面工具箱」安装的 Mod 加载器（Everlight）。可从「Mod 启动与设置」打开当前游戏 Mod 目录。",
        "要卸载，请在工具箱的 Mod 页关闭加载器，不要手动删除这里的文件。",
        "",
        "This folder is the Mod loader (Everlight) installed by the Silver Palace Graphics Toolbox. It lets the game load the",
        "PAK Mods. Open the active folder in Launch & settings. To remove it, turn the loader off in the toolbox.",
        "",
    ]
    .join("\r\n")
}

// ---------------------------------------------------------------------------
// Path helpers

/// `zt` — target name mapping in hot-reload (AutoReload) mode.
pub fn zt(target: &str) -> String {
    if target == IPC_TARGET {
        return "ModLoader/Plugins/ModNotices.disabled".to_string();
    }
    target
        .replace("EverlightEngineLib-x64.asi", "HotReloadEngineLib-x64.asi")
        .replace("Everlight", "ModLoader")
}

/// binDir layout: `<root>/SilverPalace/Binaries/Win64` (Ch/KE chain in the bundle).
pub fn bin_dir(root: &Path) -> PathBuf {
    root.join("SilverPalace").join("Binaries").join("Win64")
}

pub fn project_dir(root: &Path) -> PathBuf {
    root.join("SilverPalace")
}

/// `Ar` — loader folder name by AutoReload state.
pub fn loader_folder(autoreload: bool) -> &'static str {
    if autoreload {
        "ModLoader"
    } else {
        "Everlight"
    }
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split('/') {
        p = p.join(part);
    }
    p
}

/// `ka` — loader file table: (resource-relative, deployed absolute) pairs.
pub fn file_table(root: &Path, bin: &Path, hot: bool) -> Vec<(String, PathBuf)> {
    let map = |n: &str| {
        if hot {
            join_rel(bin, &zt(n))
        } else {
            join_rel(bin, n)
        }
    };
    let mut v = vec![
        ("dbghelp.dll".to_string(), root.join("dbghelp.dll")),
        ("dbghelp.dll".to_string(), bin.join("dbghelp.dll")),
        ("Everlight/Everlight.asi".to_string(), map("Everlight/Everlight.asi")),
        (
            "Everlight/Configuration/Everlight.cfg".to_string(),
            map("Everlight/Configuration/Everlight.cfg"),
        ),
        (SIG_TARGET.to_string(), map(SIG_TARGET)),
    ];
    if !hot {
        v.push((
            "Everlight/Modules/sp_pak_mount.asi".to_string(),
            map("Everlight/Modules/sp_pak_mount.asi"),
        ));
    }
    v
}

// ---------------------------------------------------------------------------
// Hash helpers — `AI` normalized hash for cfg/sig (CRLF-stripped latin1 bytes),
// plain sha256 otherwise.

fn strip_cr(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            out.push(b'\n'); // CRLF collapses to LF, as in the bundle's latin1 replace
            i += 2;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

pub fn sha256_text_normalized(path: &Path) -> ModsResult<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(path).map_err(|e| ModsError::Io(format!("read {}: {}", path.display(), e)))?;
    Ok(Some(sha256_bytes(&strip_cr(&bytes))))
}

/// `AI` — normalized hash for .cfg/.sig, plain file hash otherwise; None when unreadable/missing.
pub fn hash_possibly_normalized(path: &Path) -> ModsResult<Option<String>> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    if name.ends_with(".cfg") || name.ends_with(".sig") {
        sha256_text_normalized(path)
    } else if !path.is_file() {
        Ok(None)
    } else {
        sha256_file(path).map(Some)
    }
}

// ---------------------------------------------------------------------------
// Resource access — `kt`: resources root may carry `ModLoader` or `mod-loader`.

#[derive(Clone)]
pub struct Resources {
    pub root: PathBuf,
}

impl Resources {
    /// `kt` — mod-loader resource path; prefers `ModLoader` when present.
    pub fn loader_res(&self, rel: &str) -> PathBuf {
        let base = if self.root.join("ModLoader").exists() {
            self.root.join("ModLoader")
        } else {
            self.root.join("mod-loader")
        };
        join_rel(&base, rel)
    }

    /// `vI` — hot reload payload dir (`HotReload` or `hot-reload`).
    pub fn hot_payload_dir(&self) -> Option<PathBuf> {
        for n in ["HotReload", "hot-reload"] {
            let p = self.root.join(n);
            if p.is_dir() {
                return Some(p);
            }
        }
        None
    }

    /// `r()` in `kg` — UE4SS files ship under `freecam-dither/`.
    pub fn freecam_res(&self, rel: &str) -> PathBuf {
        join_rel(&self.root.join("freecam-dither"), rel)
    }

    /// Embedded hot-mode binaries (Electron `_r` table, extracted byte-exact).
    pub fn embedded_wrapper(&self) -> PathBuf {
        self.root.join("embedded").join("dbghelp-wrapper.dll")
    }
    pub fn embedded_loader(&self) -> PathBuf {
        self.root.join("embedded").join("everlight-hot.asi")
    }
    pub fn embedded_autoreload_dll(&self) -> PathBuf {
        self.root.join("embedded").join("AutoReload.dll")
    }
    pub fn embedded_autoreload_lua(&self) -> PathBuf {
        self.root.join("embedded").join("main.lua")
    }
}

// ---------------------------------------------------------------------------
// State probes

/// `ve` — AutoReload marker exists.
pub fn autoreload_present(bin: &Path) -> bool {
    join_rel(bin, AUTORELOAD_DIR)
        .join(AUTORELOAD_RECORD)
        .is_file()
}

/// `za` — manifest state: "current" | "legacy" | none.
pub fn manifest_state(loader_dir: &Path) -> Option<&'static str> {
    let first = |name: &str| -> Option<String> {
        let p = loader_dir.join(name);
        let text = fs::read_to_string(p).ok()?;
        Some(
            text.split(['\r', '\n'])
                .next()
                .unwrap_or("")
                .trim()
                .to_string(),
        )
    };
    if first(MANIFEST_CURRENT).as_deref() == Some(MANIFEST_CURRENT_FIRST_LINE) {
        return Some("current");
    }
    if first(MANIFEST_LEGACY).as_deref() == Some(MANIFEST_LEGACY_FIRST_LINE) {
        return Some("legacy");
    }
    None
}

/// `Ye` — hot reload record present and recognized. Err(state) when garbled.
pub fn hot_enabled(root: &Path) -> ModsResult<bool> {
    let p = root.join(HOT_RECORD);
    if !p.is_file() {
        return Ok(false);
    }
    let bytes = fs::read(&p).map_err(|e| ModsError::Io(format!("read {}: {}", p.display(), e)))?;
    if bytes.len() > 1024 * 1024 || bytes != HOT_RECORD_TEXT.as_bytes() {
        return Err(coded(
            "state",
            format!("热加载记录无法识别，已停止操作。请检查 {}", p.display()),
            format!("Unrecognized hot reload record. Check {}", p.display()),
        ));
    }
    Ok(true)
}

pub fn silvernia_config_from_classic(classic: &[u8]) -> Option<Vec<u8>> {
    let normalized = strip_cr(classic);
    let old = format!("Folder = {}", PAKS_NORMAL).into_bytes();
    let new = format!("Folder = {}", crate::mods::ti::PAKS_SILVERNIA).into_bytes();
    let mut replacements = 0usize;
    let mut out = Vec::with_capacity(normalized.len() + new.len());
    for (index, line) in normalized.split(|b| *b == b'\n').enumerate() {
        if index > 0 {
            out.push(b'\n');
        }
        if line == old.as_slice() {
            replacements += 1;
            out.extend_from_slice(&new);
        } else {
            out.extend_from_slice(line);
        }
    }
    if replacements == 1 { Some(out) } else { None }
}

pub fn silvernia_sig_matches(classic: &[u8], candidate: &[u8]) -> bool {
    silvernia_config_from_classic(classic)
        .map(|expected| expected == strip_cr(candidate))
        .unwrap_or(false)
}

pub fn separated_verified(root: &Path, bin: &Path) -> bool {
    crate::writes::separation::separated(root)
        && manifest_state(&bin.join(loader_folder(false))).is_some()
        && !autoreload_present(bin)
        && !hot_enabled(root).unwrap_or(true)
}

pub fn separated_sig_current(root: &Path, bin: &Path, res: &Resources, deployed: &Path) -> bool {
    if !separated_verified(root, bin) {
        return false;
    }
    let Ok(classic) = fs::read(res.loader_res(SIG_TARGET)) else { return false };
    let Ok(candidate) = fs::read(deployed) else { return false };
    silvernia_sig_matches(&classic, &candidate)
}

pub fn separated_incompatible_error() -> ModsError {
    coded(
        "separated-loader",
        "正在使用独立 Mod 文件夹。请先在 Silvernia 中恢复默认 Mod 文件夹，再更改 Mod 加载器。",
        "The separate mod folder is active. Restore the default mod folder in Silvernia before changing the mod loader.",
    )
}

fn separated_guard(root: &Path) -> ModsResult<()> {
    if crate::writes::separation::separated(root) {
        Err(separated_incompatible_error())
    } else {
        Ok(())
    }
}

pub fn classic_root_bin_for_sig(deployed: &Path) -> Option<(PathBuf, PathBuf)> {
    if deployed.file_name()? != "Everlight.sig" {
        return None;
    }
    let configuration = deployed.parent()?;
    if configuration.file_name()? != "Configuration" {
        return None;
    }
    let everlight = configuration.parent()?;
    if everlight.file_name()? != "Everlight" {
        return None;
    }
    let win64 = everlight.parent()?;
    if win64.file_name()? != "Win64" {
        return None;
    }
    let binaries = win64.parent()?;
    if binaries.file_name()? != "Binaries" {
        return None;
    }
    let project = binaries.parent()?;
    if project.file_name()? != "SilverPalace" {
        return None;
    }
    let root = project.parent()?;
    Some((root.to_path_buf(), win64.to_path_buf()))
}

/// `er` — deployed-file classification: current | old | foreign.
pub fn classify(rel: &str, deployed: &Path, res: &Resources, hot: bool) -> ModsResult<&'static str> {
    let actual = match hash_possibly_normalized(deployed)? {
        Some(h) => h,
        None => return Ok("foreign"),
    };
    if rel == SIG_TARGET && !hot {
        if let Some((root, bin)) = classic_root_bin_for_sig(deployed) {
            if separated_sig_current(&root, &bin, res, deployed) {
                return Ok("current");
            }
            if crate::writes::separation::separated(&root) {
                return Ok("foreign");
            }
        }
    }
    if rel == SIG_TARGET && hot {
        let expected = RN
            .iter()
            .find(|(_, t, _)| *t == SIG_TARGET)
            .map(|(_, _, s)| *s)
            .unwrap_or("");
        return Ok(if actual == expected { "current" } else { "foreign" });
    }
    if hot && !rel.ends_with(".cfg") {
        // compare against embedded hot-mode binaries (Oo's wrapper/loader)
        let embedded = match rel {
            "dbghelp.dll" => Some(res.embedded_wrapper()),
            "Everlight/Everlight.asi" => Some(res.embedded_loader()),
            _ => None,
        };
        if let Some(path) = embedded {
            let expect = sha256_file(&path)
                .map_err(|e| ModsError::Io(format!("embedded {}: {}", path.display(), e)))?;
            return Ok(if actual == expect { "current" } else { "foreign" });
        }
    }
    let res_path = res.loader_res(rel);
    let expect = hash_possibly_normalized(&res_path)?;
    if Some(actual.as_str()) == expect.as_deref() {
        return Ok("current");
    }
    for (name, hashes) in OLD_HASHES {
        if name == rel && hashes.contains(&actual.as_str()) {
            return Ok("old");
        }
    }
    Ok("foreign")
}

/// `sa` — all loader files present and current.
pub fn verify_loader(root: &Path, bin: &Path, res: &Resources) -> bool {
    let hot = autoreload_present(bin);
    let separated = separated_verified(root, bin);
    for (rel, target) in file_table(root, bin, hot) {
        if !target.is_file() {
            return false;
        }
        if rel == SIG_TARGET && hot {
            let expected = RN
                .iter()
                .find(|(_, t, _)| *t == SIG_TARGET)
                .map(|(_, _, s)| *s)
                .unwrap_or("");
            let actual = sha256_text_normalized(&target).ok().flatten();
            if actual.as_deref() == Some(expected) {
                continue;
            }
            return false;
        }
        if rel == SIG_TARGET && separated_sig_current(root, bin, res, &target) {
            continue;
        }
        if rel == SIG_TARGET && separated {
            return false;
        }
        if !matches!(classify(&rel, &target, res, hot), Ok(c) if c == "current") {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod silvernia_sig_tests {
    use super::*;

    #[test]
    fn silvernia_transform_is_exact_and_eol_normalized() {
        let classic = b"Before\r\nFolder = SilverPalaceMods\r\nAfter\r\n";
        let expected = b"Before\nFolder = SilverniaMods\nAfter\n";
        assert_eq!(silvernia_config_from_classic(classic).as_deref(), Some(&expected[..]));
        assert!(silvernia_sig_matches(classic, expected));
        assert!(silvernia_sig_matches(classic, b"Before\r\nFolder = SilverniaMods\r\nAfter\r\n"));
        assert!(!silvernia_sig_matches(classic, b"Before\nFolder = SilverniaMods\nAfter changed\n"));
    }

    #[test]
    fn silvernia_transform_rejects_missing_spaced_or_duplicate_folder_lines() {
        assert!(silvernia_config_from_classic(b"Folder = AuroraMods\n").is_none());
        assert!(silvernia_config_from_classic(b"Folder =  SilverPalaceMods\n").is_none());
        assert!(silvernia_config_from_classic(
            b"Folder = SilverPalaceMods\nFolder = SilverPalaceMods\n"
        ).is_none());
    }

    #[test]
    fn classic_sig_path_requires_the_exact_loader_layout() {
        let root = Path::new("root");
        let bin = root.join("SilverPalace").join("Binaries").join("Win64");
        let sig = bin.join("Everlight").join("Configuration").join("Everlight.sig");
        assert_eq!(classic_root_bin_for_sig(&sig), Some((root.to_path_buf(), bin)));
        let hot_sig = root
            .join("SilverPalace")
            .join("Binaries")
            .join("Win64")
            .join("ModLoader")
            .join("Configuration")
            .join("Everlight.sig");
        assert!(classic_root_bin_for_sig(&hot_sig).is_none());
    }

    #[test]
    fn separated_error_is_coded_for_localized_display() {
        match separated_incompatible_error() {
            ModsError::Coded { code, zh, en } => {
                assert_eq!(code, "separated-loader");
                assert!(zh.contains("独立 Mod 文件夹"));
                assert!(en.contains("separate mod folder"));
            }
            other => panic!("unexpected error kind: {}", other),
        }
    }
}

// ---------------------------------------------------------------------------
// Deploy / remove — `Ue` through run_tx.

/// Returns true = loader present after the call (Electron's boolean).
pub fn loader_deploy(run: &TxRun, root: &Path, res: &Resources, enable: bool) -> ModsResult<bool> {
    let bin = bin_dir(root);
    separated_guard(root)?;
    let hot = autoreload_present(&bin);
    let loader_dir = bin.join(loader_folder(hot));
    let state = manifest_state(&loader_dir);
    let present = state.is_some();
    if present == enable {
        return Ok(present);
    }
    if hot {
        return Err(coded(
            "state",
            "请先关闭 AutoReload。",
            "Hãy tắt AutoReload trước.",
        ));
    }
    let table = file_table(root, &bin, false);
    let ipc = loader_dir.join("Plugins").join("ipc.asi");
    if enable && ipc.exists() {
        return Err(coded(
            "conflict",
            format!(
                "Phát hiện plugin thông báo Everlight (ipc.asi), hãy kiểm tra trước: {}",
                ipc.display()
            ),
            format!(
                "Phát hiện plugin thông báo Everlight (ipc.asi), hãy kiểm tra trước: {}",
                ipc.display()
            ),
        ));
    }
    if enable {
        for (_, target) in &table {
            if target.exists() {
                return Err(coded(
                    "conflict",
                    format!(
                        "Phát hiện tệp sẵn có hoặc đã chỉnh sửa nên đã dừng thao tác: {}",
                        target.display()
                    ),
                    format!(
                        "Phát hiện tệp sẵn có hoặc đã chỉnh sửa nên đã dừng thao tác: {}",
                        target.display()
                    ),
                ));
            }
        }
        let cur = loader_dir.join(MANIFEST_CURRENT);
        let leg = loader_dir.join(MANIFEST_LEGACY);
        if cur.exists() || leg.exists() {
            return Err(coded(
                "conflict",
                "Phát hiện dấu vết cài đặt Everlight khác. Hãy kiểm tra trước.",
                "Phát hiện dấu vết cài đặt Everlight khác. Hãy kiểm tra trước.",
            ));
        }
        // Copy in reverse table order, each sha256-verified against the resource copy.
        let mut ops = Vec::new();
        for (rel, target) in table.iter().rev() {
            let from = res.loader_res(rel);
            let sha = sha256_file(&from).map_err(|e| {
                coded(
                    "missing-payload",
                    format!("loader payload {} unreadable: {}", from.display(), e),
                    format!("loader payload {} unreadable: {}", from.display(), e),
                )
            })?;
            ops.push(FsOp::CopyVerified {
                from,
                to: target.clone(),
                sha256: sha,
            });
        }
        ops.push(FsOp::WriteFile {
            path: cur,
            data: manifest_text().into_bytes(),
        });
        run_tx(run, &ops, json!({"kind": "loader-deploy"}), json!({"op": "loader-deploy"}))?;
        Ok(true)
    } else {
        let mut ops: Vec<FsOp> = Vec::new();
        if ipc.is_file() {
            if let Ok(h) = sha256_file(&ipc) {
                if h == IPC_REMOVABLE_SHA256 {
                    ops.push(FsOp::RemoveFile { path: ipc.clone() });
                }
            }
        }
        for (_, target) in &table {
            if target.exists() {
                ops.push(FsOp::RemoveFile { path: target.clone() });
            }
        }
        let manifest = if state == Some("current") {
            loader_dir.join(MANIFEST_CURRENT)
        } else {
            loader_dir.join(MANIFEST_LEGACY)
        };
        if manifest.exists() {
            ops.push(FsOp::RemoveFile { path: manifest });
        }
        run_tx(run, &ops, json!({"kind": "loader-remove"}), json!({"op": "loader-remove"}))?;
        // Best-effort empty-dir cleanup (Electron swallows errors); empty-only, non-destructive.
        for d in [
            loader_dir.join("Configuration"),
            loader_dir.join("Plugins"),
            loader_dir.join("Modules"),
            loader_dir.clone(),
        ] {
            let _ = fs::remove_dir(&d);
        }
        Ok(false)
    }
}

// ---------------------------------------------------------------------------
// Hot reload payload — `Tn`/`Xh`/`HI`.

/// `Tn` — read a payload file with the 1 MiB integrity cap.
fn read_payload(path: &Path) -> ModsResult<Vec<u8>> {
    let meta = fs::metadata(path).map_err(|_| {
        coded(
            "integrity",
            format!("无法验证热加载组件。请检查文件 {}", path.display()),
            format!("Cannot verify hot reload file {}", path.display()),
        )
    })?;
    if meta.len() > 1024 * 1024 {
        return Err(coded(
            "integrity",
            format!("无法验证热加载组件。请检查文件 {}", path.display()),
            format!("Cannot verify hot reload file {}", path.display()),
        ));
    }
    fs::read(path).map_err(|e| ModsError::Io(format!("read {}: {}", path.display(), e)))
}

/// `_s` — sha256 of bytes, CRLF-normalized latin1 for the .sig target.
fn payload_hash(target: &str, bytes: &[u8]) -> String {
    if target == SIG_TARGET {
        sha256_bytes(&strip_cr(bytes))
    } else {
        sha256_bytes(bytes)
    }
}

/// `Xh` — load and verify the hot-reload payload; error on missing/mismatch.
pub fn load_hot_payload(res: &Resources) -> ModsResult<Vec<(String, Vec<u8>)>> {
    let dir = res.hot_payload_dir().ok_or_else(|| {
        coded(
            "missing-payload",
            "未找到热重载组件，请重新安装工具箱。",
            "Thiếu thành phần nạp nóng. Hãy tải lại launcher.",
        )
    })?;
    let mut out = Vec::new();
    for (source, target, sha) in RN {
        let p = join_rel(&dir, source);
        if !p.is_file() {
            return Err(coded(
                "missing-payload",
                format!("热重载组件缺失，请重新安装工具箱。缺少 {}", source),
                format!(
                    "Reinstall the toolbox to restore the missing hot reload component {}",
                    source
                ),
            ));
        }
        let bytes = read_payload(&p)?;
        if payload_hash(target, &bytes) != sha {
            return Err(coded(
                "integrity",
                format!("热重载组件版本不匹配，未安装。请检查 {}", source),
                format!(
                    "Hot reload component version mismatch. Nothing installed. Check {}",
                    source
                ),
            ));
        }
        out.push((target.to_string(), bytes));
    }
    Ok(out)
}

/// `HI` — damaged/missing hot-reload deployed files (relative targets, hot-aware names).
pub fn hot_damaged_files(bin: &Path, hot: bool) -> Vec<String> {
    let mut bad = Vec::new();
    for (_, target, sha) in RN {
        let rel = if hot { zt(target) } else { target.to_string() };
        let p = join_rel(bin, &rel);
        let actual = if p.is_file() {
            fs::read(&p).ok().map(|b| payload_hash(target, &b))
        } else {
            None
        };
        if actual.as_deref() != Some(sha) {
            bad.push(rel);
        }
    }
    bad
}

// ---------------------------------------------------------------------------
// `Aa` — hot reload toggle: swap the deployed pak dir (SilverPalaceMods <->
// AuroraMods), write/remove the three RN payload files, restore the normal
// .sig on disable, write/remove the `.sp-hot-reload` record. All pre-checks
// exactly as Electron; mutations through run_tx.

pub fn hot_toggle(run: &TxRun, root: &Path, res: &Resources, enable: bool) -> ModsResult<()> {
    let bin = bin_dir(root);
    separated_guard(root)?;
    let project = project_dir(root);
    let record = root.join(HOT_RECORD);
    if hot_enabled(root)? == enable {
        return Ok(());
    }
    if autoreload_present(&bin) {
        return Err(coded(
            "state",
            "请先在 Mod 启动与设置中关闭「使用 Mod」。",
            "Hãy tắt mục Dùng mod trong Khởi chạy & cài đặt trước.",
        ));
    }
    let paks = project.join("Content").join("Paks");
    let (from_dir, to_dir) = if enable {
        (paks.join(PAKS_NORMAL), paks.join(PAKS_AURORA))
    } else {
        (paks.join(PAKS_AURORA), paks.join(PAKS_NORMAL))
    };
    // r must not exist as a non-empty or non-dir entry
    if to_dir.exists() {
        let is_empty_dir = to_dir.is_dir()
            && fs::read_dir(&to_dir).map(|mut d| d.next().is_none()).unwrap_or(false);
        if !is_empty_dir {
            return Err(coded(
                "conflict",
                format!("目标目录已有文件，未合并或覆盖。请先检查并备份 {}", to_dir.display()),
                format!(
                    "The destination is not empty. No files were merged or overwritten. Check and back up {}",
                    to_dir.display()
                ),
            ));
        }
    }
    // payload bytes: enable -> verified hot payload; disable -> only the normal .sig is restored
    let normal_sig = res.loader_res(SIG_TARGET);
    let normal_sig_bytes = read_payload(&normal_sig)?;
    let payload: Vec<(String, Option<Vec<u8>>)> = if enable {
        load_hot_payload(res)?
            .into_iter()
            .map(|(t, b)| (t, Some(b)))
            .collect()
    } else {
        RN.iter()
            .map(|(_, t, _)| {
                (
                    t.to_string(),
                    if *t == SIG_TARGET {
                        Some(normal_sig_bytes.clone())
                    } else {
                        None
                    },
                )
            })
            .collect()
    };
    // conflict pre-checks per target
    struct FileOp {
        #[allow(dead_code)] // target retained for diagnostic parity; only path/after/existed are consumed
        target: String,
        path: PathBuf,
        after: Option<Vec<u8>>,
        existed: bool,
    }
    let mut files: Vec<FileOp> = Vec::new();
    for (target, _sha) in RN.iter().map(|(_, t, s)| (t.to_string(), s)) {
        let path = join_rel(&bin, &target);
        let before = if path.is_file() {
            Some(fs::read(&path).map_err(|e| ModsError::Io(format!("read {}: {}", path.display(), e)))?)
        } else {
            None
        };
        // u: enable -> Ge expects the NORMAL sig hash, others must be absent;
        //    disable -> existing must match the HOT table hash
        let expect: Option<String> = if enable {
            if target == SIG_TARGET {
                Some(payload_hash(&target, &normal_sig_bytes))
            } else {
                None
            }
        } else {
            Some(
                RN.iter()
                    .find(|(_, t, _)| *t == target)
                    .map(|(_, _, s)| s.to_string())
                    .unwrap(),
            )
        };
        match (&before, &expect) {
            (Some(bytes), Some(u)) => {
                if payload_hash(&target, bytes) != *u {
                    return Err(changed_conflict(&path));
                }
            }
            (Some(_), None) => {
                // exists but must not
                return Err(changed_conflict(&path));
            }
            (None, Some(_)) => {
                if enable {
                    // sig missing when enabling means the loader files were tampered with
                    return Err(changed_conflict(&path));
                }
                // disable: already gone — fine
            }
            (None, None) => {}
        }
        let after = payload.iter().find(|(t, _)| *t == target).and_then(|(_, b)| b.clone());
        files.push(FileOp {
            target,
            path,
            after,
            existed: before.is_some(),
        });
    }
    // build tx ops: dir swap first, then files, then the record
    let mut ops: Vec<FsOp> = Vec::new();
    if to_dir.exists() {
        // empty dir — remove so the rename target is free (or stays free for mkdir)
        ops.push(FsOp::RemoveFile { path: to_dir.clone() });
    }
    if from_dir.is_dir() {
        ops.push(FsOp::Move {
            from: from_dir.clone(),
            to: to_dir.clone(),
        });
    } else {
        ops.push(FsOp::MkDir { path: to_dir.clone() });
    }
    for f in &files {
        match (&f.after, f.existed) {
            (Some(bytes), _) => ops.push(FsOp::WriteFile {
                path: f.path.clone(),
                data: bytes.clone(),
            }),
            (None, true) => ops.push(FsOp::RemoveFile { path: f.path.clone() }),
            (None, false) => {}
        }
    }
    if enable {
        ops.push(FsOp::WriteFile {
            path: record,
            data: HOT_RECORD_TEXT.as_bytes().to_vec(),
        });
    } else if root.join(HOT_RECORD).exists() {
        ops.push(FsOp::RemoveFile {
            path: root.join(HOT_RECORD),
        });
    }
    run_tx(
        run,
        &ops,
        json!({"kind": "hot-toggle", "enable": enable}),
        json!({"op": "hot-toggle", "enable": enable}),
    )?;
    Ok(())
}

fn changed_conflict(path: &Path) -> ModsError {
    coded(
        "conflict",
        format!("发现其他管理器的文件或组件已更改，未覆盖。请检查 {}", path.display()),
        format!(
            "A file belongs to another manager or has changed. Nothing overwritten. Check {}",
            path.display()
        ),
    )
}

// ---------------------------------------------------------------------------
// `AB` — migrate the loader tree between normal mode (Everlight/) and hot
// mode (ModLoader/): renames every file through `zt`, swaps dbghelp.dll and
// Everlight.asi for their hot/normal binary variants, every byte verified
// before anything is touched. `to_hot` = e in the bundle.

pub fn migrate_mode(run: &TxRun, root: &Path, res: &Resources, to_hot: bool) -> ModsResult<()> {
    let bin = bin_dir(root);
    separated_guard(root)?;
    let name_in = |h: &str| if to_hot { h.to_string() } else { zt(h) };
    let name_out = |h: &str| if to_hot { zt(h) } else { h.to_string() };

    // s: the migrating file set — loader asi/cfg, the three RN hot files, the manifest
    let mut s: Vec<String> = vec![
        "Everlight/Everlight.asi".to_string(),
        "Everlight/Configuration/Everlight.cfg".to_string(),
    ];
    for (_, t, _) in RN {
        s.push(t.to_string());
    }
    let manifest = {
        let cur = join_rel(&bin, &name_in(&format!("Everlight/{}", MANIFEST_CURRENT)));
        if cur.is_file() {
            MANIFEST_CURRENT
        } else {
            MANIFEST_LEGACY
        }
    };
    s.push(format!("Everlight/{}", manifest));

    let ti_err = |p: &Path| {
        coded(
            "conflict",
            format!("加载组件有冲突，已保留已有文件。请检查 {}", p.display()),
            format!("Loader conflict. Existing files preserved. Check {}", p.display()),
        )
    };

    // resource binaries, hash-pinned exactly as `r()` in the bundle
    let read_pinned = |rel: &str, expect: &str| -> ModsResult<Vec<u8>> {
        let p = res.loader_res(rel);
        let bytes = fs::read(&p).map_err(|_| ti_err(&p))?;
        if sha256_bytes(&bytes) != expect {
            return Err(ti_err(&p));
        }
        Ok(bytes)
    };
    let dbghelp_normal = read_pinned("dbghelp.dll", DBGHELP_SHA256)?;
    let dbghelp_wrapper = fs::read(res.embedded_wrapper())
        .map_err(|e| ModsError::Io(format!("embedded wrapper: {}", e)))?;
    let everlight_normal = read_pinned("Everlight/Everlight.asi", EVERLIGHT_ASI_SHA256)?;
    let everlight_hot = fs::read(res.embedded_loader())
        .map_err(|e| ModsError::Io(format!("embedded loader: {}", e)))?;

    // both dbghelp copies must currently be the pre-migration variant
    let dbghelp_pre = if to_hot { &dbghelp_normal } else { &dbghelp_wrapper };
    let dbghelp_post = if to_hot { &dbghelp_wrapper } else { &dbghelp_normal };
    for d in [root.join("dbghelp.dll"), bin.join("dbghelp.dll")] {
        let actual = if d.is_file() {
            sha256_file(&d).ok()
        } else {
            None
        };
        if actual.as_deref() != Some(sha256_bytes(dbghelp_pre).as_str()) {
            return Err(ti_err(&d));
        }
    }

    struct Migration {
        from: PathBuf,
        to: PathBuf,
        after: Vec<u8>,
        content_swap: bool,
    }
    let mut migrations: Vec<Migration> = Vec::new();
    for h in &s {
        let from = join_rel(&bin, &name_in(h));
        let to = join_rel(&bin, &name_out(h));
        if to.exists() {
            return Err(ti_err(&to));
        }
        let meta = fs::metadata(&from).map_err(|_| ti_err(&from))?;
        if meta.len() > 1024 * 1024 {
            return Err(ti_err(&from));
        }
        let f = fs::read(&from).map_err(|_| ti_err(&from))?;
        let mut after = f.clone();
        let mut swap = false;
        if let Some((_, _, sha)) = RN.iter().find(|(_, t, _)| t == h) {
            // hot payload file: must be the pristine table bytes
            if payload_hash(h, &f) != *sha {
                return Err(ti_err(&from));
            }
        } else if h.ends_with(".asi") {
            // Everlight.asi: must be the exact pre-mode binary; becomes the post-mode binary
            let (pre, post) = if to_hot {
                (&everlight_normal, &everlight_hot)
            } else {
                (&everlight_hot, &everlight_normal)
            };
            if f != *pre {
                return Err(ti_err(&from));
            }
            after = post.clone();
            swap = true;
        } else if h.ends_with(".cfg") {
            let res_cfg = fs::read(res.loader_res(h)).map_err(|_| ti_err(&from))?;
            if strip_cr(&f) != strip_cr(&res_cfg) {
                return Err(ti_err(&from));
            }
        } else {
            // manifest: first line must be one of the two known markers
            let first = f
                .split(|b| *b == b'\r' || *b == b'\n')
                .next()
                .unwrap_or(&[]);
            let first = String::from_utf8_lossy(first).trim().to_string();
            if first != MANIFEST_CURRENT_FIRST_LINE && first != MANIFEST_LEGACY_FIRST_LINE {
                return Err(ti_err(&from));
            }
        }
        migrations.push(Migration {
            from,
            to,
            after,
            content_swap: swap,
        });
    }

    // ops: migrate files (content-swapped asi = move + overwrite), then dbghelp pair
    let mut ops: Vec<FsOp> = Vec::new();
    for m in &migrations {
        ops.push(FsOp::Move {
            from: m.from.clone(),
            to: m.to.clone(),
        });
        if m.content_swap {
            ops.push(FsOp::WriteFile {
                path: m.to.clone(),
                data: m.after.clone(),
            });
        }
    }
    for d in [root.join("dbghelp.dll"), bin.join("dbghelp.dll")] {
        ops.push(FsOp::WriteFile {
            path: d,
            data: dbghelp_post.clone(),
        });
    }
    run_tx(
        run,
        &ops,
        json!({"kind": "mode-migration", "toHot": to_hot}),
        json!({"op": "mode-migration", "toHot": to_hot}),
    )?;
    // best-effort empty-dir cleanup of the vacated tree (Electron: rmdir ignore-errors)
    let old_root = bin.join(if to_hot { "Everlight" } else { "ModLoader" });
    for d in [
        old_root.join("Configuration"),
        old_root.join("Plugins"),
        old_root.clone(),
    ] {
        let _ = fs::remove_dir(&d);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// AutoReload (`Ai` state, `Pg` record validation, `ta`/`OM` keys, `kg` live sync)

pub const AUTORELOAD_RECORD_NAME: &str = "AutoReload v1"; // pg
pub const DEFAULT_TOGGLE: &str = "F12";
pub const DEFAULT_RELOAD: &str = "F10";

fn valid_fkey(s: &str) -> bool {
    matches!(
        s,
        "F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8" | "F9" | "F10" | "F11" | "F12"
    )
}

fn fi_err() -> ModsError {
    coded(
        "conflict",
        "自动重载目录中有未知或改动过的文件，已停止操作。请检查 ue4ss/Mods/AutoReload。",
        "Phát hiện tệp lạ hoặc đã bị sửa. Hãy kiểm tra ue4ss/Mods/AutoReload.",
    )
}

fn autoreload_dir(bin: &Path) -> PathBuf {
    join_rel(bin, AUTORELOAD_DIR)
}

/// `$I` — keys.txt serialization.
pub fn format_keys(toggle: &str, reload: &str, ashley_return: Option<&str>) -> String {
    let suffix = match ashley_return {
        Some("local") => " local",
        Some(_) => " ashley",
        None => "",
    };
    format!("{} {}{}", toggle, reload, suffix)
}

/// `Pg` — parse and validate the AutoReload installation record.
fn read_ar_record(dir: &Path) -> ModsResult<(Vec<String>, Option<String>)> {
    let p = dir.join(AUTORELOAD_RECORD);
    let text = fs::read_to_string(&p).map_err(|_| ModsError::Io(format!("read {}", p.display())))?;
    if text.len() > 2048 {
        return Err(ModsError::Io("record too large".into()));
    }
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|_| ModsError::Io("Unrecognized AutoReload installation".into()))?;
    if v.get("name").and_then(|x| x.as_str()) != Some(AUTORELOAD_RECORD_NAME) {
        return Err(ModsError::Io("Unrecognized AutoReload installation".into()));
    }
    let added: Vec<String> = v
        .get("added")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default();
    if !added.iter().all(|x| UE4SS_FILES.contains(&x.as_str())) {
        return Err(ModsError::Io("Unrecognized AutoReload installation".into()));
    }
    let guide = v.get("guide").and_then(|x| x.as_str()).map(String::from);
    Ok((added, guide))
}

/// `ta` — read keys.txt; defaults when absent; error when garbled.
pub fn live_keys_read(bin: &Path) -> ModsResult<(String, String, Option<String>)> {
    let p = autoreload_dir(bin).join(KEYS_FILE);
    if !p.exists() {
        return Ok((DEFAULT_TOGGLE.into(), DEFAULT_RELOAD.into(), None));
    }
    let meta = fs::metadata(&p).map_err(|e| ModsError::Io(e.to_string()))?;
    if meta.len() > 16 {
        return Err(fi_err());
    }
    let text = fs::read_to_string(&p).map_err(|e| ModsError::Io(e.to_string()))?;
    let mut parts = text.split_whitespace();
    let toggle = parts.next().unwrap_or("");
    let reload = parts.next().unwrap_or("");
    let third = parts.next();
    let ashley = match third {
        Some("ashley") => Some("ashley".to_string()),
        Some("local") => Some("local".to_string()),
        _ => None,
    };
    let valid = valid_fkey(toggle)
        && valid_fkey(reload)
        && toggle != reload
        && text == format_keys(toggle, reload, ashley.as_deref());
    if !valid {
        return Err(fi_err());
    }
    Ok((toggle.into(), reload.into(), ashley))
}

/// `Ai` — AutoReload state: available | enabled | update | damaged.
pub fn autoreload_state(bin: &Path, res: &Resources) -> &'static str {
    let dir = autoreload_dir(bin);
    if !dir.exists() {
        return "available";
    }
    if read_ar_record(&dir).is_err() {
        return "damaged";
    }
    let dll_res = res.embedded_autoreload_dll();
    let lua_res = res.embedded_autoreload_lua();
    let cur_hash = |rel: &str| sha256_file(&join_rel(&dir, rel)).unwrap_or_default();
    let dll_h = cur_hash("AutoReload.dll");
    let lua_h = cur_hash("Scripts/main.lua");
    let en_h = cur_hash("enabled.txt");
    if en_h != sha256_bytes(b"") {
        return "damaged";
    }
    // every ue4ss file must still exist
    for rel in UE4SS_FILES {
        if !join_rel(bin, rel).is_file() {
            return "damaged";
        }
    }
    if live_keys_read(bin).is_err() {
        return "damaged";
    }
    let res_dll = sha256_file(&dll_res).unwrap_or_default();
    let res_lua = sha256_file(&lua_res).unwrap_or_default();
    if dll_h == res_dll && lua_h == res_lua {
        return "enabled";
    }
    for (old_dll, old_lua) in AUTORELOAD_OLD_VERSIONS {
        if dll_h == old_dll && lua_h == old_lua {
            return "update";
        }
    }
    "damaged"
}

/// `OM` — write keys.txt; requires state enabled.
pub fn live_keys_write(
    run: &TxRun,
    bin: &Path,
    res: &Resources,
    toggle: &str,
    reload: &str,
    ashley_return: Option<&str>,
) -> ModsResult<()> {
    if !valid_fkey(toggle) || !valid_fkey(reload) || toggle == reload {
        return Err(coded("invalid", "无效按键。", "Invalid key."));
    }
    if ashley_return.is_some() && !matches!(ashley_return, Some("ashley") | Some("local")) {
        return Err(coded("invalid", "无效按键。", "Invalid key."));
    }
    if autoreload_state(bin, res) != "enabled" {
        return Err(fi_err());
    }
    let p = autoreload_dir(bin).join(KEYS_FILE);
    run_tx(
        run,
        &[FsOp::WriteFile {
            path: p,
            data: format_keys(toggle, reload, ashley_return).into_bytes(),
        }],
        json!({"kind": "live-keys"}),
        json!({"op": "live-keys"}),
    )?;
    Ok(())
}

/// `kg` — liveSync enable/disable: stage UE4SS + AutoReload payload, migrate
/// loader mode, write the record, atomically move the staging dir into place;
/// disable reverses with exact file-set verification.
pub fn live_sync(run: &TxRun, root: &Path, res: &Resources, enable: bool) -> ModsResult<()> {
    let bin = bin_dir(root);
    separated_guard(root)?;
    let state = autoreload_state(&bin, res);
    if state == "damaged" {
        return Err(fi_err());
    }
    if enable && state == "update" {
        return autoreload_update(run, &bin, res);
    }
    if enable == (state == "enabled") {
        return Ok(());
    }
    let ar_dir = autoreload_dir(&bin);
    if !enable {
        // verify exact file set before removing
        let (added, _guide) = read_ar_record(&ar_dir).map_err(|_| fi_err())?;
        let allowed = [
            AUTORELOAD_RECORD,
            "request.txt",
            "reply.txt",
            "outfit.txt",
            "arrival.txt",
            "AutoReload.dll",
            "Scripts",
            "enabled.txt",
            KEYS_FILE,
        ];
        let entries = fs::read_dir(&ar_dir).map_err(|_| fi_err())?;
        for e in entries.flatten() {
            if !allowed.contains(&e.file_name().to_string_lossy().as_ref()) {
                return Err(fi_err());
            }
        }
        let scripts = ar_dir.join("Scripts");
        if scripts.is_dir() {
            for e in fs::read_dir(&scripts).map_err(|_| fi_err())?.flatten() {
                if e.file_name().to_string_lossy() != "main.lua" {
                    return Err(fi_err());
                }
            }
        }
        // ipc exchange files must be small when present
        for f in ["request.txt", "reply.txt", "outfit.txt", "arrival.txt"] {
            let p = ar_dir.join(f);
            if p.exists() {
                let meta = fs::metadata(&p).map_err(|e| ModsError::Io(e.to_string()))?;
                if !p.is_file() || meta.len() > 100 {
                    return Err(fi_err());
                }
            }
        }
        // migrate back to normal mode first (AB inside the same tx ordering as Electron:
        // Electron renames the dir away, migrates, then deletes — tx ordering is equivalent
        // because migration never touches the AutoReload dir)
        migrate_mode(run, root, res, false)?;
        // remove the AutoReload tree through the recycle bin (managed install;
        // allowed difference vs Electron's hard delete: recoverable).
        run_tx(
            run,
            &[FsOp::Trash { path: ar_dir.clone() }],
            json!({"kind": "live-sync-disable"}),
            json!({"op": "live-sync-disable"}),
        )?;
        // clean ue4ss files we added, only when byte-identical to the resource copies,
        // and only when nothing else remains in ue4ss/Mods
        let mods_dir = join_rel(&bin, "ue4ss/Mods");
        let mods_emptyish = !mods_dir.is_dir()
            || fs::read_dir(&mods_dir).map(|mut d| d.next().is_none()).unwrap_or(true);
        if mods_emptyish {
            let mut ops = Vec::new();
            for rel in &added {
                let deployed = join_rel(&bin, rel);
                let resource = res.freecam_res(rel);
                if deployed.is_file() && resource.is_file() {
                    let a = sha256_file(&deployed).unwrap_or_default();
                    let b = sha256_file(&resource).unwrap_or_default();
                    if !a.is_empty() && a == b {
                        ops.push(FsOp::RemoveFile { path: deployed });
                    }
                }
            }
            if !ops.is_empty() {
                run_tx(run, &ops, json!({"kind": "live-sync-cleanup"}), json!({"op": "live-sync-cleanup"}))?;
            }
            for d in ["ue4ss/Mods", "ue4ss/UE4SS_SDK_Backends", "ue4ss"] {
                let _ = fs::remove_dir(join_rel(&bin, d));
            }
        }
        return Ok(());
    }
    // enable: copy UE4SS files (byte-identical check when present), stage payload, migrate, activate
    let mut ops: Vec<FsOp> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    for rel in UE4SS_FILES {
        let deployed = join_rel(&bin, rel);
        let resource = res.freecam_res(rel);
        if !resource.is_file() {
            return Err(coded(
                "missing-payload",
                "此版本不包含自动重载组件。",
                "Bản này chưa hỗ trợ tự động nạp nóng.",
            ));
        }
        if deployed.exists() {
            let a = sha256_file(&deployed).unwrap_or_default();
            let b = sha256_file(&resource).unwrap_or_default();
            if a != b {
                return Err(coded(
                    "conflict",
                    "已有的 UE4SS 与内置组件不匹配，已保留原文件。",
                    "Bản UE4SS trên máy khác với bản đi kèm; launcher giữ nguyên các tệp hiện có.",
                ));
            }
        } else {
            added.push(rel.to_string());
            let sha = sha256_file(&resource).map_err(|e| ModsError::Io(e.to_string()))?;
            ops.push(FsOp::CopyVerified {
                from: resource,
                to: deployed,
                sha256: sha,
            });
        }
    }
    let dll = res.embedded_autoreload_dll();
    let lua = res.embedded_autoreload_lua();
    if !dll.is_file() || !lua.is_file() {
        return Err(coded(
            "missing-payload",
            "此版本不包含自动重载组件。",
            "Bản này chưa hỗ trợ tự động nạp nóng.",
        ));
    }
    let ar = autoreload_dir(&bin);
    if ar.exists() {
        return Err(fi_err());
    }
    ops.push(FsOp::CopyVerified {
        from: dll.clone(),
        to: ar.join("AutoReload.dll"),
        sha256: sha256_file(&dll).map_err(|e| ModsError::Io(e.to_string()))?,
    });
    ops.push(FsOp::CopyVerified {
        from: lua.clone(),
        to: ar.join("Scripts").join("main.lua"),
        sha256: sha256_file(&lua).map_err(|e| ModsError::Io(e.to_string()))?,
    });
    ops.push(FsOp::WriteFile {
        path: ar.join("enabled.txt"),
        data: Vec::new(),
    });
    ops.push(FsOp::WriteFile {
        path: ar.join(KEYS_FILE),
        data: format_keys(DEFAULT_TOGGLE, DEFAULT_RELOAD, None).into_bytes(),
    });
    ops.push(FsOp::WriteFile {
        path: ar.join(AUTORELOAD_RECORD),
        data: serde_json::to_string(&json!({
            "name": AUTORELOAD_RECORD_NAME,
            "added": added,
            "guide": null,
        }))
        .unwrap()
        .into_bytes(),
    });
    run_tx(run, &ops, json!({"kind": "live-sync-enable"}), json!({"op": "live-sync-enable"}))?;
    migrate_mode(run, root, res, true)?;
    Ok(())
}

/// `Fg` — in-place update of an "update"-state AutoReload install.
pub fn autoreload_update(run: &TxRun, bin: &Path, res: &Resources) -> ModsResult<()> {
    if autoreload_state(bin, res) != "update" {
        return Err(fi_err());
    }
    let dir = autoreload_dir(bin);
    let dll = res.embedded_autoreload_dll();
    let lua = res.embedded_autoreload_lua();
    let ops = vec![
        FsOp::WriteFile {
            path: dir.join("AutoReload.dll"),
            data: fs::read(&dll).map_err(|e| ModsError::Io(e.to_string()))?,
        },
        FsOp::WriteFile {
            path: dir.join("Scripts").join("main.lua"),
            data: fs::read(&lua).map_err(|e| ModsError::Io(e.to_string()))?,
        },
    ];
    run_tx(run, &ops, json!({"kind": "autoreload-update"}), json!({"op": "autoreload-update"}))?;
    if autoreload_state(bin, res) != "enabled" {
        return Err(fi_err());
    }
    Ok(())
}

/// `wB` — full install-loader orchestration: deploy loader, enable hot reload,
/// enable live sync — each stage verified, matching Electron's sequencing.
pub fn install_loader(run: &TxRun, root: &Path, res: &Resources, auto_reload: bool) -> ModsResult<()> {
    let bin = bin_dir(root);
    separated_guard(root)?;
    if !auto_reload {
        loader_deploy(run, root, res, true)?;
        return Ok(());
    }
    loader_deploy(run, root, res, true)?;
    let hot = hot_enabled(root)?;
    if !hot {
        let paks = project_dir(root).join("Content").join("Paks");
        let aurora = paks.join(PAKS_AURORA);
        if super::has_reparse_ancestor_or_target(&aurora) {
            return Err(coded(
                "conflict",
                "热重载目录是外部链接，已保留链接和文件。可在「Mod 启动与设置」中关闭热重载，使用普通模式。",
                "Thư mục nạp nóng là liên kết ngoài (symlink) nên đã giữ nguyên. Hãy tắt Nạp nóng trong Khởi chạy & cài đặt để dùng chế độ thường.",
            ));
        }
        if res.hot_payload_dir().is_none() {
            return Err(coded(
                "missing-payload",
                "自动重载组件缺失，请重新安装工具箱。",
                "Thiếu thành phần tự động nạp nóng. Hãy tải lại launcher.",
            ));
        }
    }
    if !verify_loader(root, &bin, res) {
        return Err(coded(
            "integrity",
            "Mod 加载器需要修复，请退出游戏后从工具箱重新启动。",
            "Trình nạp mod cần sửa chữa. Hãy thoát game rồi mở lại từ launcher.",
        ));
    }
    if !hot {
        hot_toggle(run, root, res, true)?;
    }
    live_sync(run, root, res, true)?;
    Ok(())
}


/// `cg` gate-lite — parse the session tail of the loader log the way Electron's
/// `cg` does and decide whether the live-sync RPC may run. Returns the pid when
/// the session qualifies (initialized, AuroraMods folder, engine loaded).
fn cg_live_pid(bin_dir: &Path) -> Option<u32> {
    let log_name = if crate::writes::loader::ve(bin_dir) { "ModLoader.log" } else { "Everlight.log" };
    let text = std::fs::read_to_string(bin_dir.join(log_name)).ok()?;
    let lines: Vec<&str> = text.split('\n').collect();
    let mut n: i64 = lines.len() as i64 - 1;
    let is_marker = |l: &str| {
        let low = l.to_lowercase();
        let tagpos = match (low.find("<proxy:"), low.find("<everlight:")) {
            (None, None) => return false,
            (a, b) => match (a, b) {
                (Some(x), Some(y)) => x.min(y),
                (Some(x), None) => x,
                (None, Some(y)) => y,
                (None, None) => unreachable!(),
            },
        };
        low[tagpos..].contains("loaded. host=\"silverpalaceclient-win64-shipping.exe\"")
    };
    while n >= 0 && !is_marker(lines[n as usize]) {
        n -= 1;
    }
    if n < 0 {
        return None;
    }
    let session = &lines[n as usize..];
    let first = session[0];
    let low_first = first.to_lowercase();
    let pid_pos = low_first.find("pid=")?;
    let digits: String = low_first[pid_pos + 4..].chars().take_while(|c| c.is_ascii_digit()).collect();
    let pid: u64 = digits.parse().ok()?;
    if pid == 0 || pid > u32::MAX as u64 {
        return None;
    }
    let initialized = session.iter().any(|l| {
        if let Some(p) = l.find("<Everlight:") {
            l[p..].contains("Everlight finished.")
        } else {
            false
        }
    });
    if !initialized {
        return None;
    }
    let joined = session.join(" ");
    let low_joined = joined.to_lowercase();
    let mut folder: Option<String> = None;
    let mut search = 0usize;
    while let Some(p) = low_joined[search..].find("config loaded.") {
        let abs = search + p;
        if let Some(fp) = low_joined[abs..].find("folder=\"") {
            let rest = &joined[abs + fp + 8..];
            let val: String = rest.chars().take_while(|c| !matches!(c, '"' | '\\' | '/' | '\r' | '\n')).collect();
            folder = Some(val);
            break;
        }
        search = abs + 1;
    }
    if folder.as_deref() != Some("AuroraMods") {
        return None;
    }
    let eng_lines: Vec<&&str> = session
        .iter()
        .filter(|l| {
            let low = l.to_lowercase();
            low.contains("everlightenginelib-x64.asi") || low.contains("hotreloadenginelib-x64.asi")
        })
        .collect();
    let engine_loaded = match eng_lines.last() {
        None => false,
        Some(l) => {
            let low = l.to_lowercase();
            if low.contains("not present") || low.contains("skipping") || low.contains("fail") || low.contains("error") {
                false
            } else {
                low.split(|c: char| !c.is_alphanumeric()).any(|w| w == "loaded")
            }
        }
    };
    if !engine_loaded {
        return None;
    }
    Some(pid as u32)
}

/// `BB` — the AutoReload live-sync file RPC (main_full @1441722): write
/// outfit.txt then request.txt with the session id, poll reply.txt every 90ms
/// for up to `timeout_ms`, classify the reply. Any failure → "failed".
pub fn bb_live_sync(bin_dir: &Path, timeout_ms: u64, outfit: Option<&str>) -> String {
    (|| -> String {
        let Some(pid) = cg_live_pid(bin_dir) else { return "failed".to_string() };
        let dir = autoreload_dir(bin_dir);
        let id = format!("{:08x}-{}", pid, crate::writes::gfx::dlss5::uuid_hex());
        let outfit_content = match outfit {
            Some(o) if o != "shared" => format!("{} {}", id, o),
            _ => id.clone(),
        };
        if std::fs::write(dir.join("outfit.txt"), &outfit_content).is_err() {
            return "failed".to_string();
        }
        if std::fs::write(dir.join("request.txt"), &id).is_err() {
            return "failed".to_string();
        }
        let mut interim = "unconfirmed".to_string();
        let start = std::time::Instant::now();
        let deadline = std::time::Duration::from_millis(timeout_ms);
        while start.elapsed() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(90));
            let content = std::fs::read_to_string(dir.join("reply.txt")).unwrap_or_default();
            let head: String = content.chars().take(80).collect();
            let prefix = format!("{} ", id);
            if !head.starts_with(&prefix) {
                continue;
            }
            let rest = &head[prefix.len()..];
            if rest == "complete" || rest == "partial" || rest == "failed" || rest == "deferred" {
                return rest.to_string();
            }
            if rest == "scanned" {
                interim = "queued".to_string();
            }
            if rest == "waiting" || rest == "queued" {
                interim = rest.to_string();
            }
        }
        interim
    })()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zt_loader_folder_and_file_table_switch_between_normal_and_hot() {
        assert_eq!(zt(IPC_TARGET), "ModLoader/Plugins/ModNotices.disabled");
        assert_eq!(zt("Everlight/EverlightEngineLib-x64.asi"), "ModLoader/HotReloadEngineLib-x64.asi");
        assert_eq!(loader_folder(false), "Everlight");
        assert_eq!(loader_folder(true), "ModLoader");

        let root = Path::new("C:\\G\\SP");
        let bin = bin_dir(root);
        let normal = file_table(root, &bin, false);
        assert_eq!(normal.len(), 6, "normal table carries pak_mount");
        assert!(normal.iter().any(|(r, _)| r == "Everlight/Modules/sp_pak_mount.asi"));

        let hot = file_table(root, &bin, true);
        assert_eq!(hot.len(), 5, "hot table omits pak_mount");
        assert!(!hot.iter().any(|(r, _)| r.contains("sp_pak_mount")));
        assert!(hot.iter().any(|(_, dst)| dst.to_string_lossy().contains("ModLoader")), "hot maps into ModLoader");
    }

    #[test]
    fn strip_cr_and_hash_possibly_normalized_collapse_crlf_only_for_cfg_and_sig() {
        assert_eq!(strip_cr(b"a\r\nb\rc\n"), b"a\nb\rc\n");

        let dir = crate::testutil::unique_dir("ev_hash");
        std::fs::write(dir.join("a.cfg"), b"k=1\r\nk=2\r\n").unwrap();
        std::fs::write(dir.join("b.cfg"), b"k=1\nk=2\n").unwrap();
        let ha = hash_possibly_normalized(&dir.join("a.cfg")).unwrap();
        let hb = hash_possibly_normalized(&dir.join("b.cfg")).unwrap();
        assert!(ha.is_some() && hb.is_some(), "cfg hashes present");
        assert_eq!(ha, hb, "crlf-normalized cfg hashes equal");

        std::fs::write(dir.join("a.dll"), b"k=1\r\n").unwrap();
        std::fs::write(dir.join("b.dll"), b"k=1\n").unwrap();
        assert_ne!(
            hash_possibly_normalized(&dir.join("a.dll")).unwrap(),
            hash_possibly_normalized(&dir.join("b.dll")).unwrap(),
            "dll hashes are raw byte hashes"
        );

        assert_eq!(hash_possibly_normalized(&dir.join("missing.cfg")).unwrap(), None, "missing file None");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn valid_fkey_format_keys_and_live_keys_read_defaults_and_rejects_oversized() {
        assert!(valid_fkey("F1") && valid_fkey("F12"));
        assert!(!valid_fkey("F13") && !valid_fkey("f1") && !valid_fkey("A"));

        assert_eq!(format_keys("F12", "F10", None), "F12 F10");
        assert_eq!(format_keys("F12", "F10", Some("local")), "F12 F10 local");
        assert_eq!(format_keys("F12", "F10", Some("other")), "F12 F10 ashley");

        let bin = crate::testutil::unique_dir("ev_keys");
        let empty = live_keys_read(&bin).unwrap();
        assert_eq!(empty, (DEFAULT_TOGGLE.to_string(), DEFAULT_RELOAD.to_string(), None));

        let ardir = autoreload_dir(&bin);
        std::fs::create_dir_all(&ardir).unwrap();
        std::fs::write(ardir.join(KEYS_FILE), "F12 F10 ashley extra_bytes_here").unwrap();
        assert!(live_keys_read(&bin).is_err(), "oversized keys.txt refused");

        let _ = std::fs::remove_dir_all(&bin);
    }
}
