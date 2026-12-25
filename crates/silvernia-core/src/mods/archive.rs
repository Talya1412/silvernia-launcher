use super::{ModsError, ModsResult, MAX_ENTRIES, MAX_RATIO, MAX_UNPACKED};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Entry {
    pub rel: String,
    pub size: u64,
    pub compressed: u64,
    pub dir: bool,
}

#[derive(Debug)]
pub enum ArchiveKind {
    Zip,
    SevenZ,
    Rar,
    Folder,
    Files,
}

pub struct Listing {
    pub kind: ArchiveKind,
    pub entries: Vec<Entry>,
    pub encrypted: bool,
}

pub fn sniff_kind(path: &Path) -> ArchiveKind {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "zip" | "7z" | "rar" => {
            if let Ok(mut f) = std::fs::File::open(path) {
                use std::io::Read;
                let mut magic = [0u8; 8];
                if f.read(&mut magic).is_ok() {
                    if magic[..4] == [0x50, 0x4b, 0x03, 0x04] || magic[..4] == [0x50, 0x4b, 0x05, 0x06] || magic[..4] == [0x50, 0x4b, 0x07, 0x08] {
                        return ArchiveKind::Zip;
                    }
                    if magic[..6] == [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c] {
                        return ArchiveKind::SevenZ;
                    }
                    if magic[..7] == [0x52, 0x61, 0x72, 0x21, 0x1a, 0x07, 0x00] || magic[..8] == [0x52, 0x61, 0x72, 0x21, 0x1a, 0x07, 0x01, 0x00] {
                        return ArchiveKind::Rar;
                    }
                }
            }
            match ext.as_str() {
                "7z" => ArchiveKind::SevenZ,
                "rar" => ArchiveKind::Rar,
                _ => ArchiveKind::Zip,
            }
        }
        _ => ArchiveKind::Zip,
    }
}

pub fn list_archive(path: &Path) -> ModsResult<Listing> {
    match sniff_kind(path) {
        ArchiveKind::Zip => list_zip(path),
        ArchiveKind::SevenZ => list_7z(path),
        ArchiveKind::Rar => list_rar(path),
        _ => Err(ModsError::Invalid("not an archive".into())),
    }
}

fn check_limits(entries: &[Entry]) -> ModsResult<()> {
    if entries.len() > MAX_ENTRIES {
        return Err(ModsError::TooLarge(format!("{} entries exceeds {}", entries.len(), MAX_ENTRIES)));
    }
    let total: u64 = entries.iter().filter(|e| !e.dir).map(|e| e.size).sum();
    if total > MAX_UNPACKED {
        return Err(ModsError::TooLarge(format!("{} bytes unpacked exceeds limit", total)));
    }
    let compressed: u64 = entries.iter().filter(|e| !e.dir).map(|e| e.compressed).sum();
    if compressed > 0 && total / compressed.max(1) > MAX_RATIO && total > 1024 * 1024 {
        return Err(ModsError::Unsafe(format!("compression ratio {} exceeds guard", total / compressed.max(1))));
    }
    Ok(())
}

fn list_zip(path: &Path) -> ModsResult<Listing> {
    let f = std::fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
    let mut entries = vec![];
    let mut encrypted = false;
    for i in 0..zip.len() {
        let zf = zip.by_index(i).map_err(|e| ModsError::Invalid(format!("zip entry: {}", e)))?;
        let raw = zf.name_raw();
        let name = decode_name(raw, zf.name());
        if zf.is_dir() {
            entries.push(Entry { rel: name, size: 0, compressed: 0, dir: true });
            continue;
        }
        encrypted = encrypted || zf.enclosed_name().is_none() && false;
        entries.push(Entry {
            rel: name,
            size: zf.size(),
            compressed: zf.compressed_size(),
            dir: false,
        });
    }
    check_limits(&entries)?;
    Ok(Listing { kind: ArchiveKind::Zip, entries, encrypted })
}

pub fn decode_name(raw: &[u8], lossy: &str) -> String {
    if std::str::from_utf8(raw).is_ok() {
        return lossy.to_string();
    }
    let high = raw.iter().filter(|b| **b >= 0x80).count();
    if high == 0 {
        return lossy.to_string();
    }
    lossy.to_string()
}

fn list_7z(path: &Path) -> ModsResult<Listing> {
    let archive = sevenz_rust::Archive::open(path).map_err(|e| ModsError::Invalid(format!("7z: {}", e)))?;
    let mut entries = vec![];
    for f in archive.files.iter() {
        entries.push(Entry {
            rel: f.name().to_string(),
            size: f.size(),
            compressed: f.size(),
            dir: f.is_directory(),
        });
    }
    check_limits(&entries)?;
    Ok(Listing { kind: ArchiveKind::SevenZ, entries, encrypted: false })
}

fn sevenz_exe() -> Option<PathBuf> {
    let res = crate::status::resources_dir()?;
    [
        res.join("archiver").join("7z.exe"),
        res.join("silver").join("archiver").join("7z.exe"),
        res.join("silver").join("bin").join("7z.exe"),
        res.join("bin").join("7z.exe"),
    ]
    .into_iter()
    .find(|cand| cand.is_file())
}

fn list_rar(path: &Path) -> ModsResult<Listing> {
    let exe = sevenz_exe().ok_or_else(|| ModsError::Unsupported("7z.exe not bundled for rar support".into()))?;
    let out = std::process::Command::new(exe)
        .args(["l", "-slt", "-ba"])
        .arg(path)
        .output()
        .map_err(|e| ModsError::Io(e.to_string()))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.to_lowercase().contains("password") || String::from_utf8_lossy(&out.stdout).to_lowercase().contains("encrypted") {
            return Err(ModsError::Encrypted("rar archive is encrypted".into()));
        }
        return Err(ModsError::Invalid(format!("7z listing failed: {}", stderr.chars().take(200).collect::<String>())));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = vec![];
    let mut cur_name: Option<String> = None;
    let mut cur_size = 0u64;
    let mut cur_packed = 0u64;
    let mut cur_dir = false;
    let flush = |name: &mut Option<String>, size: u64, packed: u64, dir: bool, entries: &mut Vec<Entry>| {
        if let Some(n) = name.take() {
            entries.push(Entry { rel: n, size, compressed: packed, dir });
        }
    };
    for line in text.lines() {
        if line.is_empty() {
            flush(&mut cur_name, cur_size, cur_packed, cur_dir, &mut entries);
            cur_size = 0;
            cur_packed = 0;
            cur_dir = false;
            continue;
        }
        if let Some((k, v)) = line.split_once(" = ") {
            match k {
                "Path" => {
                    flush(&mut cur_name, cur_size, cur_packed, cur_dir, &mut entries);
                    cur_name = Some(v.to_string());
                }
                "Size" => cur_size = v.parse().unwrap_or(0),
                "Packed Size" => cur_packed = v.parse().unwrap_or(0),
                "Attributes" => cur_dir = v.contains('D'),
                _ => {}
            }
        }
    }
    flush(&mut cur_name, cur_size, cur_packed, cur_dir, &mut entries);
    check_limits(&entries)?;
    Ok(Listing { kind: ArchiveKind::Rar, entries, encrypted: false })
}

pub fn walk_folder(dir: &Path) -> ModsResult<Listing> {
    let mut entries = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)? {
            let e = e?;
            let p = e.path();
            let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            let meta = std::fs::symlink_metadata(&p)?;
            if meta.file_type().is_symlink() {
                return Err(ModsError::Unsafe(format!("symlink in folder: {}", rel)));
            }
            if meta.is_dir() {
                entries.push(Entry { rel, size: 0, compressed: 0, dir: true });
                stack.push(p);
            } else {
                entries.push(Entry {
                    rel,
                    size: meta.len(),
                    compressed: meta.len(),
                    dir: false,
                });
            }
        }
    }
    check_limits(&entries)?;
    Ok(Listing { kind: ArchiveKind::Folder, entries, encrypted: false })
}

pub fn extract_one(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if source.is_dir() {
        let src = source.join(rel.replace('/', "\\"));
        std::fs::copy(&src, dest)?;
        return Ok(());
    }
    match sniff_kind(source) {
        ArchiveKind::Zip => {
            let f = std::fs::File::open(source)?;
            let mut zip = zip::ZipArchive::new(f).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
            let want = rel.replace('/', "\\").to_lowercase();
            for i in 0..zip.len() {
                let mut zf = zip.by_index(i).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
                let name = zf.name().replace('/', "\\").to_lowercase();
                if name == want {
                    use std::io::Read;
                    let mut buf = Vec::with_capacity(zf.size() as usize);
                    zf.read_to_end(&mut buf).map_err(|e| ModsError::Io(e.to_string()))?;
                    std::fs::write(dest, &buf)?;
                    return Ok(());
                }
            }
            Err(ModsError::Invalid(format!("entry not in archive: {}", rel)))
        }
        ArchiveKind::SevenZ => {
            let file = std::fs::File::open(source)?;
            let len = file.metadata()?.len();
            let mut reader = sevenz_rust::SevenZReader::new(file, len, sevenz_rust::Password::empty())
                .map_err(|e| ModsError::Invalid(format!("7z: {}", e)))?;
            let want = rel.replace('/', "\\").to_lowercase();
            let want2 = rel.replace('\\', "/").to_lowercase();
            let mut data: Vec<u8> = vec![];
            let mut found = false;
            reader
                .for_each_entries(|entry, rdr| {
                    let en = entry.name().replace('/', "\\").to_lowercase();
                    if en == want || entry.name().to_lowercase() == want2 {
                        let mut buf = vec![];
                        rdr.read_to_end(&mut buf)?;
                        data = buf;
                        found = true;
                        return Ok(false);
                    }
                    Ok(true)
                })
                .map_err(|e| ModsError::Invalid(format!("7z read: {}", e)))?;
            if !found {
                return Err(ModsError::Invalid(format!("entry not in 7z: {}", rel)));
            }
            std::fs::write(dest, &data)?;
            Ok(())
        }
        ArchiveKind::Rar => extract_rar_one(source, rel, dest),
        _ => Err(ModsError::Invalid("unknown archive kind".into())),
    }
}

fn extract_rar_one(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    let tmp = std::env::temp_dir().join(format!("sln-rar-{}-{}", std::process::id(), rel.len()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let exe = sevenz_exe().ok_or_else(|| ModsError::Unsupported("7z.exe not bundled for rar".into()))?;
    let out = std::process::Command::new(&exe)
        .args(["x", "-y", &format!("-o{}", tmp.display())])
        .arg(source)
        .arg(rel.replace('\\', "/"))
        .output()
        .map_err(|e| ModsError::Io(e.to_string()))?;
    if !out.status.success() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(ModsError::Invalid(format!("7z extract failed: {}", String::from_utf8_lossy(&out.stderr).chars().take(200).collect::<String>())));
    }
    let target = rel.replace('/', "\\").to_lowercase();
    let mut found: Option<PathBuf> = None;
    let mut stack = vec![tmp.clone()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(r) = p.strip_prefix(&tmp) {
                    if r.to_string_lossy().replace('/', "\\").to_lowercase() == target {
                        found = Some(p);
                    }
                }
            }
        }
    }
    match found {
        Some(f) => {
            std::fs::copy(&f, dest)?;
            let _ = std::fs::remove_dir_all(&tmp);
            Ok(())
        }
        None => {
            let _ = std::fs::remove_dir_all(&tmp);
            Err(ModsError::Invalid(format!("rar entry missing after extract: {}", rel)))
        }
    }
}
