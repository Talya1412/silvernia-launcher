//! mods::iostore — the utoc/pak asset-index scanner (`_wsScanModAssets` port),
//! moved here from mods_scan so the engine's plan.conflicts and variants use the
//! same implementation as the scanner channels. The format scan is heuristic in
//! Electron itself: latin1 string scan for asset names in the container tail.
use std::path::{Path, PathBuf};

const MAX_TAIL_BYTES: u64 = 524_288;
const MAX_UTOC_BYTES: u64 = 16 * 1024 * 1024;
const MAX_WALK_DEPTH: usize = 32;
const MAX_WALK_ENTRIES: usize = 10_000;

/// Read a container's asset-index bytes. For large containers only the tail is
/// read (the asset names live in the index at the end): pak over 512 KiB reads
/// the last 512 KiB; utoc over 16 MiB also reads the last 512 KiB instead of an
/// unbounded full-file allocation.
fn read_container_bytes(fp: &Path, is_utoc: bool) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(fp).ok().filter(|m| m.is_file())?;
    let over_cap = if is_utoc { meta.len() > MAX_UTOC_BYTES } else { meta.len() > MAX_TAIL_BYTES };
    if over_cap {
        use std::io::{Read, Seek, SeekFrom};
        let mut v = vec![0u8; MAX_TAIL_BYTES as usize];
        let mut f = std::fs::File::open(fp).ok()?;
        if f.seek(SeekFrom::End(-(MAX_TAIL_BYTES as i64))).is_err() || f.read_exact(&mut v).is_err() {
            return None;
        }
        Some(v)
    } else {
        std::fs::read(fp).ok()
    }
}

/// Scan one mod directory's container (utoc preferred, else pak) for asset names.
/// Returns None when the container cannot be read at all (io failure) — callers use
/// that as the tri-state `unknown` signal. Ok(Some(map)) means the index was read.
pub fn scan_container_assets(dir: &Path) -> Option<std::collections::HashMap<String, String>> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut names: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().map(|s| s.to_string())).collect();
    names.retain(|n| {
        let low = n.to_lowercase();
        low.ends_with(".utoc") || low.ends_with(".pak")
    });
    let utoc = names.iter().find(|n| n.to_lowercase().ends_with(".utoc"));
    let pak = names.iter().find(|n| n.to_lowercase().ends_with(".pak"));
    let target = utoc.or(pak).cloned()?;
    let fp = dir.join(&target);
    let is_utoc = target.to_lowercase().ends_with(".utoc");
    let buf = read_container_bytes(&fp, is_utoc)?;
    Some(parse_asset_names(&buf))
}

pub fn parse_asset_names(buf: &[u8]) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    static ASSET_RE: std::sync::OnceLock<regex::bytes::Regex> = std::sync::OnceLock::new();
    let re = ASSET_RE.get_or_init(|| regex::bytes::Regex::new(r"(?i)([A-Za-z0-9_][A-Za-z0-9_.\-]{2,110}\.(?:uasset|umap|lua))\b").unwrap());
    for cap in re.captures_iter(buf) {
        if let Some(m) = cap.get(1) {
            let raw = String::from_utf8_lossy(m.as_bytes()).to_string();
            let low = raw.to_lowercase();
            if low == "modactor.uasset" || low == "assetregistry.uasset" {
                continue;
            }
            out.entry(low).or_insert(raw);
        }
    }
    out
}

/// Assets of a package unit's own files (for plan-time conflict computation):
/// scan the extracted/staged container bytes directly.
pub fn assets_of_file(fp: &Path) -> Option<std::collections::HashMap<String, String>> {
    let is_utoc = fp
        .extension()
        .and_then(|x| x.to_str())
        .map(|x| x.eq_ignore_ascii_case("utoc"))
        .unwrap_or(false);
    let buf = read_container_bytes(fp, is_utoc)?;
    Some(parse_asset_names(&buf))
}

pub fn containers_in(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((d, depth)) = stack.pop() {
        if visited >= MAX_WALK_ENTRIES {
            break;
        }
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                visited += 1;
                if visited > MAX_WALK_ENTRIES {
                    break;
                }
                let ft = match e.file_type() {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                // skip symlinks and Windows directory junctions: following them can
                // escape the tree or loop back into it (cycle).
                if ft.is_symlink() {
                    continue;
                }
                let ep = e.path();
                if ft.is_dir() {
                    if depth < MAX_WALK_DEPTH {
                        stack.push((ep, depth + 1));
                    }
                } else if ft.is_file()
                    && ep
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case("utoc") || x.eq_ignore_ascii_case("pak"))
                        .unwrap_or(false)
                {
                    out.push(ep);
                }
            }
        }
    }
    out
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_asset_names_extracts_uasset_umap_lua_and_skips_boilerplate() {
        let buf = b"\x00SK_Hero.uasset\x00Level_01.umap\x00main.lua\x00ModActor.uasset\x00AssetRegistry.uasset\x00sk_hero.uasset\x00";
        let m = parse_asset_names(buf);
        assert_eq!(m.len(), 3, "sk_hero dedup + level + main, boilerplate skipped: {:?}", m);
        // first-seen casing preserved (SK_Hero before the lowercase duplicate)
        assert_eq!(m.get("sk_hero.uasset").map(|s| s.as_str()), Some("SK_Hero.uasset"));
        assert_eq!(m.get("level_01.umap").map(|s| s.as_str()), Some("Level_01.umap"));
        assert_eq!(m.get("main.lua").map(|s| s.as_str()), Some("main.lua"));
        assert!(!m.contains_key("modactor.uasset"), "boilerplate skipped");
        assert!(!m.contains_key("assetregistry.uasset"), "boilerplate skipped");
    }

    #[test]
    fn scan_container_assets_prefers_utoc_and_containers_in_walks_tree() {
        let dir = crate::testutil::unique_dir("iostore-scan");
        std::fs::create_dir_all(&dir).unwrap();

        // empty dir -> None (no container)
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(scan_container_assets(&empty).is_none(), "no container -> None");

        // pak + utoc in one dir: utoc preferred
        std::fs::write(dir.join("a.pak"), b"T_PakOnly.uasset").unwrap();
        std::fs::write(dir.join("a.utoc"), b"SK_Utoc.uasset").unwrap();
        let m = scan_container_assets(&dir).expect("utoc read");
        assert!(m.contains_key("sk_utoc.uasset"), "utoc asset present");
        assert!(!m.contains_key("t_pakonly.uasset"), "utoc preferred over pak");

        // assets_of_file reads the pak directly regardless of preference
        let pm = assets_of_file(&dir.join("a.pak")).expect("pak read");
        assert!(pm.contains_key("t_pakonly.uasset"), "pak asset present");

        // containers_in walks subdirectories
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("b.pak"), b"x").unwrap();
        let c = containers_in(&dir);
        assert_eq!(c.len(), 3, "a.pak + a.utoc + sub/b.pak: {:?}", c);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn containers_in_skips_junctions_and_matches_case_insensitive_extensions() {
        let dir = crate::testutil::unique_dir("iostore-junc");
        let outside = crate::testutil::unique_dir("iostore-out");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(dir.join("Mod.PAK"), b"SK_UpperPak.uasset").unwrap();
        std::fs::write(dir.join("sub").join("Upper.UTOC"), b"SK_UpperUtoc.uasset").unwrap();
        std::fs::write(outside.join("Secret.pak"), b"SK_Secret.uasset").unwrap();

        #[cfg(windows)]
        {
            let loop_junc = dir.join("sub").join("loop_back");
            let ext_junc = dir.join("ext_link");
            for (link, target) in [(&loop_junc, &dir), (&ext_junc, &outside)] {
                let st = std::process::Command::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .arg(link)
                    .arg(target)
                    .output()
                    .expect("mklink spawn");
                assert!(st.status.success(), "mklink failed: {:?}", st);
            }
            let c = containers_in(&dir);
            assert_eq!(c.len(), 2, "junction loops/external must be skipped: {:?}", c);
            assert!(c.iter().any(|p| p.ends_with("Mod.PAK")), "uppercase .PAK matched: {:?}", c);
            assert!(c.iter().any(|p| p.ends_with("Upper.UTOC")), "uppercase .UTOC matched: {:?}", c);
            assert!(!c.iter().any(|p| p.to_string_lossy().contains("Secret")), "external target not followed");
            // uppercase .UTOC is read as a utoc container (case-insensitive ext)
            let m = assets_of_file(&dir.join("sub").join("Upper.UTOC")).expect("utoc read");
            assert!(m.contains_key("sk_upperutoc.uasset"), "utoc asset parsed: {:?}", m);
            let _ = std::fs::remove_dir(&loop_junc);
            let _ = std::fs::remove_dir(&ext_junc);
        }

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
