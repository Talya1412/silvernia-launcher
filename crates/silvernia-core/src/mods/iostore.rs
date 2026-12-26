//! mods::iostore — the utoc/pak asset-index scanner (`_wsScanModAssets` port),
//! moved here from mods_scan so the engine's plan.conflicts and variants use the
//! same implementation as the scanner channels. The format scan is heuristic in
//! Electron itself: latin1 string scan for asset names in the container tail.
use std::path::{Path, PathBuf};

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
    let meta = std::fs::metadata(&fp).ok().filter(|m| m.is_file())?;
    let is_utoc = target.to_lowercase().ends_with(".utoc");
    let buf: Vec<u8> = if !is_utoc && meta.len() > 524288 {
        use std::io::{Read, Seek, SeekFrom};
        let mut v = vec![0u8; 524288];
        let mut f = std::fs::File::open(&fp).ok()?;
        if f.seek(SeekFrom::End(-524288)).is_err() || f.read_exact(&mut v).is_err() {
            return None;
        }
        v
    } else {
        std::fs::read(&fp).ok()?
    };
    Some(parse_asset_names(&buf))
}

pub fn parse_asset_names(buf: &[u8]) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let re = regex::bytes::Regex::new(r"(?i)([A-Za-z0-9_][A-Za-z0-9_.\-]{2,110}\.(?:uasset|umap|lua))\b").unwrap();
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
    let meta = std::fs::metadata(fp).ok().filter(|m| m.is_file())?;
    let is_utoc = fp.extension().map(|x| x == "utoc").unwrap_or(false);
    let buf: Vec<u8> = if !is_utoc && meta.len() > 524288 {
        use std::io::{Read, Seek, SeekFrom};
        let mut v = vec![0u8; 524288];
        let mut f = std::fs::File::open(fp).ok()?;
        if f.seek(SeekFrom::End(-524288)).is_err() || f.read_exact(&mut v).is_err() {
            return None;
        }
        v
    } else {
        std::fs::read(fp).ok()?
    };
    Some(parse_asset_names(&buf))
}

pub fn containers_in(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let ep = e.path();
                if ep.is_dir() {
                    stack.push(ep);
                } else if ep.extension().map(|x| x == "utoc" || x == "pak").unwrap_or(false) {
                    out.push(ep);
                }
            }
        }
    }
    out
}
