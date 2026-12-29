//! `tS`/`checkModLoader` — the pre-launch mod-loader verification (Electron
//! main_full 1.7.6.11). Hot-mode (AutoReload) branch ported byte-verbatim for
//! the scan outcomes: state machine, file classification, log texts. The Fg
//! AutoReload update rewrite, the non-hot Everlight copy/swap repair and the
//! iS enablement sync are follow-up work — see P1P2_STATE.md checkpoint 14.

use std::path::{Path, PathBuf};

#[path = "loader_health.rs"]
mod health;
pub use health::loader_health;

pub const FE: &str = "ue4ss/Mods/AutoReload";
pub const GE: &str = "Everlight/Configuration/Everlight.sig";
pub const HH: &str = "Everlight/Plugins/ipc.asi";
pub const SS: &str = "installed-by-toolbox.json";
pub const IA_KEYS: &str = "keys.txt";

/// `Rn`/`Zo` — the classic payload manifest (source, target, sha256).
pub const RN: [(&str, &str, &str); 3] = [
    ("EverlightEngineLib-x64.asi", "Everlight/EverlightEngineLib-x64.asi", "c9839a373ed6cf8abf8052966c7d719445a0aaa93ffca1255049c8d1f0ef7d48"),
    ("Plugins/ipc.asi", "Everlight/Plugins/ipc.asi", "0c9f54e5767aac95f17fd68d2173afcdbb4b7091dedddc2be666211ccb3d8100"),
    ("Configurations/Everlight.sig", "Everlight/Configuration/Everlight.sig", "3463785fb9ee0fc5c4901686613e33fd5c49deee9fd978691bfe6180b548d73a"),
];

/// `eS` — known-old hashes eligible for the "old" (upgradeable) classification.
pub const ES: [(&str, &[&str]); 3] = [
    ("Everlight/Everlight.asi", &["1271bcf599313223f0ccc38a3eebd85eafa3bee2780642b9006e4606fce3cfd5"]),
    ("Everlight/Configuration/Everlight.sig", &["8df308fcb8f63efc2f7298332a65dbf8cd624643f455620f54330e93c6802b1e"]),
    ("Everlight/Modules/sp_pak_mount.asi", &[
        "d28e396ba5c3972c8805273748b7cdc1decb6a941b567c4554e18d0d52c26a51",
        "7e911503433a248d67944049dd2942eeb32ea18954b851a7ba0a570e6ce53f05",
        "b3570b9b701048599c32c13667ca8a910e160bd256b1f25816714106d2d22115",
    ]),
];

/// `Mt` — ue4ss install files whose absence damages the AutoReload state.
pub const MT: [&str; 5] = [
    "dwmapi.dll",
    "ue4ss/UE4SS.dll",
    "ue4ss/UE4SS-settings.ini",
    "ue4ss/UE4SS_SDK_Backends/UE4SS.json",
    "ue4ss/LICENSE",
];

/// `ve` — the AutoReload installed-by-toolbox marker.
pub fn ve(bin_dir: &Path) -> bool {
    bin_dir.join(FE).join(SS).is_file()
}

/// `zt` — hot-mode target renaming: Everlight→ModLoader with the engine-lib
/// basename swap and the ipc special case.
pub fn zt(rel: &str) -> String {
    if rel == HH {
        return "ModLoader/Plugins/ModNotices.disabled".to_string();
    }
    rel.replace("EverlightEngineLib-x64.asi", "HotReloadEngineLib-x64.asi")
        .replace("Everlight", "ModLoader")
}

fn join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in rel.split('/') {
        p.push(part);
    }
    p
}

/// `ka` — verification pairs: (resource-relative key, absolute target).
pub fn ka(root: &Path, bin_dir: &Path, hot: bool) -> Vec<(String, PathBuf)> {
    let x = |n: &str| {
        let mapped = if hot { zt(n) } else { n.to_string() };
        join_rel(bin_dir, &mapped)
    };
    let mut out = vec![
        ("dbghelp.dll".to_string(), root.join("dbghelp.dll")),
        ("dbghelp.dll".to_string(), bin_dir.join("dbghelp.dll")),
        ("Everlight/Everlight.asi".to_string(), x("Everlight/Everlight.asi")),
        ("Everlight/Configuration/Everlight.cfg".to_string(), x("Everlight/Configuration/Everlight.cfg")),
        (GE.to_string(), x(GE)),
    ];
    if !hot {
        out.push(("Everlight/Modules/sp_pak_mount.asi".to_string(), x("Everlight/Modules/sp_pak_mount.asi")));
    }
    out
}

/// `kt` — payload source under resources: ModLoader/ preferred, mod-loader/ fallback.
pub fn kt(resources: &Path, rel: &str) -> PathBuf {
    let base = if resources.join("ModLoader").exists() {
        resources.join("ModLoader")
    } else {
        resources.join("mod-loader")
    };
    join_rel(&base, rel)
}

fn sha256_bytes(data: &[u8]) -> String {
    crate::status::sha256_bytes(data)
}

fn sha256_file_bytes(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    Some(sha256_bytes(&data))
}

/// `AI` — sha256 of a verification target; cfg/sig files are hashed on the
/// latin1 newline-normalized text (\r\n → \n).
pub fn ai_hash(path: &Path) -> Option<String> {
    let name = path.file_name().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    let is_cfgsig = name.ends_with(".cfg") || name.ends_with(".sig");
    if !is_cfgsig {
        if !path.is_file() {
            return None;
        }
        return sha256_file_bytes(path);
    }
    if !path.is_file() {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    // latin1 identity: bytes are chars; normalize CRLF to LF at the byte level.
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        if data[i] == b'\r' && i + 1 < data.len() && data[i + 1] == b'\n' {
            out.push(b'\n');
            i += 2;
        } else {
            out.push(data[i]);
            i += 1;
        }
    }
    Some(sha256_bytes(&out))
}

/// `Oo` — hot-mode embedded payload content for comparison, sourced from the
/// resources `embedded/` files (byte-identical to Electron's `_r` blobs).
fn oo(resources: &Path, rel: &str) -> Option<Vec<u8>> {
    let name = match rel {
        "dbghelp.dll" => "dbghelp-wrapper.dll",
        "Everlight/Everlight.asi" => "everlight-hot.asi",
        _ => return None,
    };
    std::fs::read(resources.join("embedded").join(name)).ok()
}

/// `er` — classify a verification target: current / old / foreign.
pub fn er(rel: &str, target: &Path, resources: &Path, hot: bool) -> &'static str {
    let Some(n) = ai_hash(target) else { return "foreign" };
    if rel == GE && !hot {
        if let Some((root, bin)) = crate::mods::everlight::classic_root_bin_for_sig(target) {
            if crate::writes::separation::separated(&root) {
                let verified = crate::mods::everlight::separated_verified(&root, &bin);
                let exact = std::fs::read(kt(resources, rel)).ok()
                    .zip(std::fs::read(target).ok())
                    .map(|(classic, candidate)| {
                        crate::mods::everlight::silvernia_sig_matches(&classic, &candidate)
                    })
                    .unwrap_or(false);
                return if verified && exact { "current" } else { "foreign" };
            }
        }
    }
    if rel == GE && hot {
        let expected = RN
            .iter()
            .find(|(_, t, _)| *t == GE)
            .map(|(_, _, s)| *s)
            .unwrap_or("");
        return if n == expected { "current" } else { "foreign" };
    }
    if hot && !rel.ends_with(".cfg") {
        return match oo(resources, rel) {
            Some(s) if n == sha256_bytes(&s) => "current",
            _ => "foreign",
        };
    }
    if Some(&n) == ai_hash(&kt(resources, rel)).as_ref() {
        return "current";
    }
    if let Some((_, olds)) = ES.iter().find(|(k, _)| *k == rel) {
        if olds.contains(&n.as_str()) {
            return "old";
        }
    }
    "foreign"
}

/// `sa` — every ka pair present and current.
pub fn sa(root: &Path, bin_dir: &Path, resources: &Path) -> bool {
    let hot = ve(bin_dir);
    for (rel, target) in ka(root, bin_dir, hot) {
        if rel == GE && hot {
            let expected = RN
                .iter()
                .find(|(_, t, _)| *t == GE)
                .map(|(_, _, s)| *s)
                .unwrap_or("");
            if ai_hash(&target).as_deref() != Some(expected) {
                return false;
            }
            continue;
        }
        if !target.is_file() || er(&rel, &target, resources, hot) != "current" {
            return false;
        }
    }
    true
}

/// `HI` — scan the classic payload targets for content mismatch; hot mode
/// evaluates the zt-mapped paths. Missing/oversize/unverifiable count as bad.
pub fn hi_scan(bin_dir: &Path) -> Vec<PathBuf> {
    let hot = ve(bin_dir);
    let mut out = Vec::new();
    for (_source, target, sha) in RN {
        let mapped = if hot { zt(target) } else { target.to_string() };
        let abs = join_rel(bin_dir, &mapped);
        let bad = match std::fs::metadata(&abs) {
            Ok(md) if md.is_file() && md.len() <= 1024 * 1024 => {
                match std::fs::read(&abs) {
                    Ok(data) => {
                        // `_s` — sig files hashed latin1-newline-normalized
                        let h = if target == GE {
                            let mut buf = Vec::with_capacity(data.len());
                            let mut i = 0;
                            while i < data.len() {
                                if data[i] == b'\r' && i + 1 < data.len() && data[i + 1] == b'\n' {
                                    buf.push(b'\n');
                                    i += 2;
                                } else {
                                    buf.push(data[i]);
                                    i += 1;
                                }
                            }
                            sha256_bytes(&buf)
                        } else {
                            sha256_bytes(&data)
                        };
                        h != sha
                    }
                    Err(_) => true,
                }
            }
            _ => true,
        };
        if bad {
            out.push(abs);
        }
    }
    out
}

/// `Pg` — validate the installed-by-toolbox record; throws on anything foreign.
fn pg_valid(ar_dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(ar_dir.join(SS)) else { return false };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return false };
    if v.get("name").and_then(|x| x.as_str()) != Some("AutoReload v1") {
        return false;
    }
    if let Some(added) = v.get("added").and_then(|x| x.as_array()) {
        added.iter().all(|e| {
            e.as_str().map(|s| MT.contains(&s)).unwrap_or(false)
        })
    } else {
        false
    }
}

/// `ta` — the keys.txt validation; currently lenient structure check (the exact
/// ji roundtrip is a documented approximation). Throws (Err) on invalid content.
fn ta_keys_valid(bin_dir: &Path) -> bool {
    let p = bin_dir.join(FE).join(IA_KEYS);
    if !p.exists() {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(&p) else { return false };
    let text = text.trim();
    if text.len() > 16 {
        return false;
    }
    let parts: Vec<&str> = text.split(' ').collect();
    if parts.len() < 2 {
        return false;
    }
    !parts[0].is_empty() && !parts[1].is_empty()
}

/// `KI` embedded payload hashes — sourced at runtime from the resources
/// embedded files so the comparison uses the exact shipped bytes.
fn ki_hashes(resources: &Path) -> Option<Vec<(String, String)>> {
    let dll = sha256_file_bytes(&resources.join("embedded").join("AutoReload.dll"))?;
    let lua = sha256_file_bytes(&resources.join("embedded").join("main.lua"))?;
    let empty = sha256_bytes(b"");
    Some(vec![
        ("AutoReload.dll".to_string(), dll),
        ("Scripts/main.lua".to_string(), lua),
        ("enabled.txt".to_string(), empty),
    ])
}

/// `mg` — known-old AutoReload generations eligible for the update path.
pub const MG: [(&str, &str); 2] = [
    ("4b1f1c717fe7c58361a0174e3108b03b88138ba45116b2bbe21c1e2624843b65", "31d043df59b8486f37654785d887423f0a069bae7da5ca313ef46380bc8282ec"),
    ("3c1110c16645a3a34b94ea71a65fdf4b489420aecefe852315fb1697c404f38a", "e93daa59c0bdd44351e75fecaad32f03a24d3668254a06bec9f52e7cc655c07d"),
];

/// `Ai` — AutoReload state machine: available / enabled / update / damaged.
pub fn ai_state(bin_dir: &Path, resources: &Path) -> &'static str {
    let Some(ki) = ki_hashes(resources) else { return "available" };
    let ar = bin_dir.join(FE);
    if !ar.exists() {
        return "available";
    }
    let result = (|| -> &'static str {
        if !pg_valid(&ar) {
            return "damaged";
        }
        // directory purity: only the known file set may exist
        let allowed = [
            SS, "request.txt", "reply.txt", "outfit.txt", "arrival.txt",
            "AutoReload.dll", "Scripts", "enabled.txt", IA_KEYS,
        ];
        if let Ok(rd) = std::fs::read_dir(&ar) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !allowed.contains(&n.as_str()) {
                    return "damaged";
                }
            }
        }
        if let Ok(rd) = std::fs::read_dir(ar.join("Scripts")) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy() != "main.lua" {
                    return "damaged";
                }
            }
        }
        let mut hashes: Vec<(String, Option<String>)> = Vec::new();
        for (rel, _) in &ki {
            hashes.push((rel.clone(), ai_hash(&join_rel(&ar, rel))));
        }
        let empty_sha = sha256_bytes(b"");
        let enabled_hash = hashes.iter().find(|(r, _)| r == "enabled.txt").and_then(|(_, h)| h.clone());
        if enabled_hash.as_deref() != Some(empty_sha.as_str()) {
            return "damaged";
        }
        for m in MT {
            if !join_rel(bin_dir, m).is_file() {
                return "damaged";
            }
        }
        if !ta_keys_valid(bin_dir) {
            return "damaged";
        }
        if ki.iter().all(|(rel, expect)| {
            hashes.iter().find(|(r, _)| r == rel).and_then(|(_, h)| h.clone()).as_deref() == Some(expect.as_str())
        }) {
            return "enabled";
        }
        let dll_now = hashes.iter().find(|(r, _)| r == "AutoReload.dll").and_then(|(_, h)| h.clone());
        let lua_now = hashes.iter().find(|(r, _)| r == "Scripts/main.lua").and_then(|(_, h)| h.clone());
        for (dll, lua) in MG {
            if dll_now.as_deref() == Some(dll) && lua_now.as_deref() == Some(lua) {
                return "update";
            }
        }
        "damaged"
    })();
    result
}

pub struct LoaderScan {
    pub state: String,
    pub files: Vec<PathBuf>,
}

/// `tS` — hot mode runs the verification scan; non-hot runs the copy/swap
/// repair. Repair io errors propagate like Electron's rethrow.
pub fn ts_scan(root: &Path, bin_dir: &Path, resources: &Path) -> Result<LoaderScan, String> {
    let hot = ve(bin_dir);
    if !hot || crate::writes::separation::separated(root) {
        return ts_scan_classic(root, bin_dir, resources);
    }
    let ye = crate::deploy::ye_hot_reload(root);
    let mut a: Vec<PathBuf> = Vec::new();
    if ye {
        a.extend(hi_scan(bin_dir));
    }
    if !ye || !sa(root, bin_dir, resources) {
        a.push(bin_dir.join("ModLoader"));
    }
    let l = ai_state(bin_dir, resources);
    if l != "enabled" {
        a.push(join_rel(bin_dir, FE));
    }
    Ok(LoaderScan {
        state: if a.is_empty() { "ok".to_string() } else { "changed".to_string() },
        files: a,
    })
}

/// `Tg`/`AS` — the first-line install-marker identities.
pub const TG_MARKER: &str = "silverpalace toolbox mod loader";
pub const AS_LEGACY: &str = "aurora silver palace pak chain";
pub const UN_MARKER_FILE: &str = "installed-by-silverpalace-toolbox.txt";
pub const MA_LEGACY_FILE: &str = "installed-by-aurora-chain.txt";

/// `Ng` — the marker file body written for current installs (CRLF-joined).
pub fn ng_marker_text() -> String {
    [
        TG_MARKER,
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

fn first_line_trimmed(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.split('\n').next().unwrap_or("");
    Some(line.trim_end_matches('\r').trim().to_string())
}

/// `za` — install-marker classification of the loader dir: "current" when the
/// silverpalace marker matches, "legacy" for the aurora-chain marker.
pub fn za_marker_kind(dir: &Path) -> Option<&'static str> {
    if first_line_trimmed(&dir.join(UN_MARKER_FILE)).as_deref() == Some(TG_MARKER) {
        return Some("current");
    }
    if first_line_trimmed(&dir.join(MA_LEGACY_FILE)).as_deref() == Some(AS_LEGACY) {
        return Some("legacy");
    }
    None
}

/// classic (non-hot) branch — verbatim port of the copy/swap repair: missing
/// files copy exclusive-create, known-old files swap through `.sp-new`/`.sp-old`
/// with reverse-order rollback, foreign files abort to `changed` without any
/// repair, then the legacy aurora-chain marker migrates to the current one.
fn ts_scan_classic(root: &Path, bin_dir: &Path, resources: &Path) -> Result<LoaderScan, String> {
    let ye = crate::deploy::ye_hot_reload(root);
    let mut n_list: Vec<(PathBuf, PathBuf)> = Vec::new(); // (source, target) missing
    let mut s_list: Vec<(PathBuf, PathBuf)> = Vec::new(); // (source, target) old
    let mut foreign: Vec<PathBuf> = Vec::new();
    // electron pushes the HI component conflicts BEFORE the ka-loop results
    // whenever the hot-reload record is present — in both hot and non-hot scans.
    if ye {
        foreign.extend(hi_scan(bin_dir));
    }
    let separated = crate::writes::separation::separated(root);
    let verified_classic = crate::mods::everlight::separated_verified(root, bin_dir);
    for (rel, target) in ka(root, bin_dir, false) {
        if ye && rel == GE && !separated {
            continue;
        }
        if separated {
            let exact_sig = rel == GE
                && verified_classic
                && target.is_file()
                && std::fs::read(kt(resources, &rel)).ok()
                    .zip(std::fs::read(&target).ok())
                    .map(|(classic, candidate)| {
                        crate::mods::everlight::silvernia_sig_matches(&classic, &candidate)
                    })
                    .unwrap_or(false);
            if exact_sig {
                continue;
            }
            if rel == GE || !target.exists() || er(&rel, &target, resources, false) != "current" {
                foreign.push(target);
            }
            continue;
        }
        if !target.exists() {
            n_list.push((kt(resources, &rel), target));
        } else {
            match er(&rel, &target, resources, false) {
                "old" => s_list.push((kt(resources, &rel), target)),
                "foreign" => foreign.push(target),
                _ => {}
            }
        }
    }
    if !foreign.is_empty() {
        let state = if separated { "separated-conflict" } else { "changed" };
        return Ok(LoaderScan { state: state.to_string(), files: foreign });
    }

    // repair execution — copy missing, swap old; any failure rolls back.
    let mut copied: Vec<PathBuf> = Vec::new();
    let mut swapped: Vec<PathBuf> = Vec::new();
    let result = (|| -> Result<(), std::io::Error> {
        for (source, target) in &n_list {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            // COPYFILE_EXCL semantics: fail when the target already exists.
            if target.exists() {
                return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "target exists"));
            }
            std::fs::copy(source, target)?;
            copied.push(target.clone());
        }
        for (source, target) in &s_list {
            let sp_new = target.with_file_name(format!("{}.sp-new", target.file_name().unwrap().to_string_lossy()));
            let sp_old = target.with_file_name(format!("{}.sp-old", target.file_name().unwrap().to_string_lossy()));
            std::fs::copy(source, &sp_new)?;
            std::fs::rename(target, &sp_old)?;
            swapped.push(target.clone());
            std::fs::rename(&sp_new, target)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        for target in &swapped {
            let sp_old = target.with_file_name(format!("{}.sp-old", target.file_name().unwrap().to_string_lossy()));
            let _ = std::fs::remove_file(target);
            let _ = std::fs::rename(&sp_old, target);
        }
        for (_, target) in &s_list {
            let sp_new = target.with_file_name(format!("{}.sp-new", target.file_name().unwrap().to_string_lossy()));
            let _ = std::fs::remove_file(&sp_new);
        }
        for target in &copied {
            let _ = std::fs::remove_file(target);
        }
        // electron rethrows the io error — it propagates through
        // checkModLoader's log-and-rethrow catch.
        return Err(e.to_string());
    }
    for target in &swapped {
        let sp_old = target.with_file_name(format!("{}.sp-old", target.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_file(&sp_old);
    }

    // legacy migration: rewrite the aurora-chain marker as the current one.
    let marker_dir = bin_dir.join("Everlight");
    if !separated && za_marker_kind(&marker_dir) == Some("legacy") {
        let un = marker_dir.join(UN_MARKER_FILE);
        if !un.exists() {
            if std::fs::write(&un, ng_marker_text()).is_ok() {
                let _ = std::fs::remove_file(marker_dir.join(MA_LEGACY_FILE));
            }
        }
    }

    let mut files: Vec<PathBuf> = copied.clone();
    files.extend(swapped.clone());
    Ok(LoaderScan {
        state: if files.is_empty() { "ok".to_string() } else { "repaired".to_string() },
        files,
    })
}
