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
    let total: u64 = entries.iter().filter(|e| !e.dir).fold(0u64, |acc, e| acc.saturating_add(e.size));
    if total > MAX_UNPACKED {
        return Err(ModsError::TooLarge(format!("{} bytes unpacked exceeds limit", total)));
    }
    let compressed: u64 = entries.iter().filter(|e| !e.dir).fold(0u64, |acc, e| acc.saturating_add(e.compressed));
    if compressed > 0 && total / compressed.max(1) > MAX_RATIO && total > 1024 * 1024 {
        return Err(ModsError::Unsafe(format!("compression ratio {} exceeds guard", total / compressed.max(1))));
    }
    Ok(())
}

fn list_zip(path: &Path) -> ModsResult<Listing> {
    let f = std::fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
    let mut entries = vec![];
    for i in 0..zip.len() {
        let zf = match zip.by_index(i) {
            Ok(f) => f,
            Err(zip::result::ZipError::UnsupportedArchive(msg))
                if msg.to_ascii_lowercase().contains("password")
                    || msg.to_ascii_lowercase().contains("encrypt") =>
            {
                return Err(ModsError::Encrypted("zip archive is encrypted".into()));
            }
            Err(e) => return Err(ModsError::Invalid(format!("zip entry: {}", e))),
        };
        let raw = zf.name_raw();
        let name = decode_name(raw, zf.name());
        if zf.is_dir() {
            entries.push(Entry { rel: name, size: 0, compressed: 0, dir: true });
            continue;
        }
        entries.push(Entry {
            rel: name,
            size: zf.size(),
            compressed: zf.compressed_size(),
            dir: false,
        });
    }
    check_limits(&entries)?;
    Ok(Listing { kind: ArchiveKind::Zip, entries, encrypted: false })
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
    .find(|cand| {
        std::fs::symlink_metadata(cand)
            .map(|m| !m.file_type().is_symlink() && !super::has_reparse_ancestor_or_target(cand) && m.is_file())
            .unwrap_or(false)
    })
}

fn list_rar(path: &Path) -> ModsResult<Listing> {
    let exe = sevenz_exe().ok_or_else(|| ModsError::Unsupported("7z.exe not bundled for rar support".into()))?;
    let out = std::process::Command::new(exe)
        .args(["l", "-slt", "-ba", "--"])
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
    if super::has_reparse_ancestor_or_target(dir) {
        return Err(ModsError::Unsafe(format!("symlink or reparse point in folder: {}", dir.display())));
    }
    let mut entries = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d)? {
            let e = e?;
            let p = e.path();
            let rel = p.strip_prefix(dir).unwrap_or(&p).to_string_lossy().replace('\\', "/");
            let meta = std::fs::symlink_metadata(&p)?;
            if meta.file_type().is_symlink() || super::is_reparse_point(&p) {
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
            if entries.len() > MAX_ENTRIES {
                return Err(ModsError::TooLarge(format!("{} entries exceeds limit {}", entries.len(), MAX_ENTRIES)));
            }
        }
    }
    check_limits(&entries)?;
    Ok(Listing { kind: ArchiveKind::Folder, entries, encrypted: false })
}

/// Build an unpredictable temp sibling path for atomic single-entry extraction:
/// the entry is streamed into this pid+nanos file (opened with `create_new`) and
/// only swapped into `dest` after a post-extract reparse re-check, so a symlink
/// planted at `dest` between the initial guard and the write cannot redirect it.
fn unique_extract_tmp(dest: &Path) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = dest.file_name().and_then(|s| s.to_str()).unwrap_or("extract");
    dest.with_file_name(format!(".{}.sp-ext-{}-{}.tmp", base, std::process::id(), nanos))
}

/// Atomically move an extracted temp file into `dest` after re-validating the
/// destination ancestor chain (TOCTOU reparse re-check). `std::fs::rename`
/// replaces an existing plain destination on Windows (MoveFileEx with
/// MOVEFILE_REPLACE_EXISTING), so the old file survives a failed rename
/// instead of being deleted up front. A symlink/reparse destination is refused.
pub fn swap_extracted_tmp(tmp: &Path, dest: &Path) -> ModsResult<()> {
    if super::has_reparse_ancestor_or_target(dest) {
        let _ = std::fs::remove_file(tmp);
        return Err(ModsError::Unsafe(format!("refusing to extract into symlink/reparse destination: {}", dest.display())));
    }
    match std::fs::rename(tmp, dest) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(tmp);
            Err(ModsError::Io(e.to_string()))
        }
    }
}

pub fn extract_one(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    let safe_rel = super::sanitize_rel(rel)?;
    // refuse to write into or through a junction/symlink anywhere along dest's
    // ancestor chain: a planted reparse point must not redirect the extraction.
    if super::has_reparse_ancestor_or_target(dest) {
        return Err(ModsError::Unsafe(format!("refusing to extract into reparse point: {}", dest.display())));
    }
    if source.is_dir() {
        let src = source.join(&safe_rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&src, dest)?;
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match sniff_kind(source) {
        ArchiveKind::Zip => {
            let f = std::fs::File::open(source)?;
            let mut zip = zip::ZipArchive::new(f).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
            let want = rel.replace('/', "\\").to_lowercase();
            for i in 0..zip.len() {
                let zf = zip.by_index(i).map_err(|e| ModsError::Invalid(format!("zip: {}", e)))?;
                let name = zf.name().replace('/', "\\").to_lowercase();
                if name == want {
                    if zf.size() > MAX_UNPACKED {
                        return Err(ModsError::TooLarge(format!("zip entry {} exceeds limit", rel)));
                    }
                    use std::io::Read;
                    let tmp = unique_extract_tmp(dest);
                    let mut out_f = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&tmp)?;
                    let written = match std::io::copy(&mut zf.take(MAX_UNPACKED.saturating_add(1)), &mut out_f) {
                        Ok(n) => n,
                        Err(e) => {
                            drop(out_f);
                            let _ = std::fs::remove_file(&tmp);
                            return Err(ModsError::Io(e.to_string()));
                        }
                    };
                    drop(out_f);
                    if written > MAX_UNPACKED {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(ModsError::TooLarge(format!("zip entry {} decompressed past limit", rel)));
                    }
                    swap_extracted_tmp(&tmp, dest)?;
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
            let mut found = false;
            let mut too_large = false;
            let mut io_err: Option<String> = None;
            reader
                .for_each_entries(|entry, rdr| {
                    let en = entry.name().replace('/', "\\").to_lowercase();
                    if en == want || entry.name().to_lowercase() == want2 {
                        if entry.size() > MAX_UNPACKED {
                            too_large = true;
                            return Ok(false);
                        }
                        let tmp = unique_extract_tmp(dest);
                        let mut out_f = match std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&tmp)
                        {
                            Ok(f) => f,
                            Err(e) => {
                                io_err = Some(e.to_string());
                                return Ok(false);
                            }
                        };
                        use std::io::Read as _;
                        match std::io::copy(&mut rdr.take(MAX_UNPACKED.saturating_add(1)), &mut out_f) {
                            Ok(written) => {
                                drop(out_f);
                                if written > MAX_UNPACKED {
                                    let _ = std::fs::remove_file(&tmp);
                                    too_large = true;
                                    return Ok(false);
                                }
                                match swap_extracted_tmp(&tmp, dest) {
                                    Ok(()) => {
                                        found = true;
                                        return Ok(false);
                                    }
                                    Err(e) => {
                                        io_err = Some(e.to_string());
                                        return Ok(false);
                                    }
                                }
                            }
                            Err(e) => {
                                drop(out_f);
                                let _ = std::fs::remove_file(&tmp);
                                io_err = Some(e.to_string());
                                return Ok(false);
                            }
                        }
                    }
                    Ok(true)
                })
                .map_err(|e| ModsError::Invalid(format!("7z read: {}", e)))?;
            if let Some(e) = io_err {
                return Err(ModsError::Io(e));
            }
            if too_large {
                return Err(ModsError::TooLarge(format!("7z entry {} exceeds limit", rel)));
            }
            if !found {
                return Err(ModsError::Invalid(format!("entry not in 7z: {}", rel)));
            }
            Ok(())
        }
        ArchiveKind::Rar => extract_rar_one(source, rel, dest),
        _ => Err(ModsError::Invalid("unknown archive kind".into())),
    }
}

fn extract_rar_one(source: &Path, rel: &str, dest: &Path) -> ModsResult<()> {
    let safe_rel = super::sanitize_rel(rel)?;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("sln-rar-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&tmp);
    if super::has_reparse_ancestor_or_target(&tmp) {
        return Err(ModsError::Unsafe("refusing to extract into reparse point".into()));
    }
    std::fs::create_dir_all(&tmp)?;
    struct TmpClean(std::path::PathBuf);
    impl Drop for TmpClean {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _guard = TmpClean(tmp.clone());
    let exe = sevenz_exe().ok_or_else(|| ModsError::Unsupported("7z.exe not bundled for rar".into()))?;
    let rel_fwd = safe_rel.to_string_lossy().replace('\\', "/");
    let out = std::process::Command::new(&exe)
        .args(["x", "-y", &format!("-o{}", tmp.display()), "--"])
        .arg(source)
        .arg(&rel_fwd)
        .output()
        .map_err(|e| ModsError::Io(e.to_string()))?;
    if !out.status.success() {
        return Err(ModsError::Invalid(format!("7z extract failed: {}", String::from_utf8_lossy(&out.stderr).chars().take(200).collect::<String>())));
    }
    let target = safe_rel.to_string_lossy().replace('/', "\\").to_lowercase();
    let mut found: Option<PathBuf> = None;
    let mut stack = vec![tmp.clone()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
                if meta.file_type().is_symlink() || super::is_reparse_point(&p) {
                    continue;
                }
                if meta.is_dir() {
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
            Ok(())
        }
        None => Err(ModsError::Invalid(format!("rar entry missing after extract: {}", rel))),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn write_bytes(p: &Path, bytes: &[u8]) {
        std::fs::write(p, bytes).unwrap();
    }

    #[test]
    fn sniff_kind_reads_magic_bytes_and_falls_back_to_ext() {
        let dir = crate::testutil::unique_dir("archive-sniff");
        std::fs::create_dir_all(&dir).unwrap();

        // magic bytes win over extension
        let zf = dir.join("fake.7z");
        write_bytes(&zf, &[0x50, 0x4b, 0x03, 0x04, 0, 0, 0, 0]);
        assert!(matches!(sniff_kind(&zf), ArchiveKind::Zip), "zip magic in .7z -> Zip");

        let sz = dir.join("fake.zip");
        write_bytes(&sz, &[0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c, 0, 0]);
        assert!(matches!(sniff_kind(&sz), ArchiveKind::SevenZ), "7z magic in .zip -> SevenZ");

        let rr = dir.join("fake2.zip");
        write_bytes(&rr, &[0x52, 0x61, 0x72, 0x21, 0x1a, 0x07, 0x00, 0]);
        assert!(matches!(sniff_kind(&rr), ArchiveKind::Rar), "rar magic in .zip -> Rar");

        // missing files fall back to extension
        assert!(matches!(sniff_kind(&dir.join("missing.7z")), ArchiveKind::SevenZ));
        assert!(matches!(sniff_kind(&dir.join("missing.rar")), ArchiveKind::Rar));
        assert!(matches!(sniff_kind(&dir.join("missing.zip")), ArchiveKind::Zip));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_limits_enforces_entry_count_unpacked_size_and_zip_bomb_ratio() {
        let ent = |size: u64, compressed: u64, dir: bool| Entry { rel: "x".into(), size, compressed, dir };

        // normal small entry passes
        assert!(check_limits(&[ent(1000, 500, false)]).is_ok(), "small entry ok");

        // oversized unpacked total -> TooLarge
        let big = check_limits(&[ent(MAX_UNPACKED + 1, MAX_UNPACKED + 1, false)]);
        assert!(matches!(big, Err(ModsError::TooLarge(_))), "oversize -> TooLarge");

        // zip-bomb ratio (large unpacked, tiny compressed) -> Unsafe
        let bomb = check_limits(&[ent(2 * 1024 * 1024, 1, false)]);
        assert!(matches!(bomb, Err(ModsError::Unsafe(_))), "zip bomb ratio -> Unsafe");

        // entry-count guard -> TooLarge
        let many: Vec<Entry> = (0..MAX_ENTRIES + 1).map(|_| ent(1, 1, false)).collect();
        let cnt = check_limits(&many);
        assert!(matches!(cnt, Err(ModsError::TooLarge(_))), "too many entries -> TooLarge");
    }

    #[test]
    fn check_limits_saturates_overflowing_sizes_instead_of_wrapping() {
        let ent = |size: u64, compressed: u64| Entry { rel: "x".into(), size, compressed, dir: false };

        // Two entries whose size sum would wrap u64::MAX back to 9 if added naively:
        // u64::MAX + 10 wraps to 9, bypassing MAX_UNPACKED. Saturating must trigger TooLarge.
        let res = check_limits(&[ent(u64::MAX, 1), ent(10, 1)]);
        assert!(matches!(res, Err(ModsError::TooLarge(_))), "overflowing sizes must saturate -> TooLarge");

        // Overflowing compressed sums with small sizes must not panic and stay Ok
        // (compressed only feeds the ratio guard).
        assert!(check_limits(&[ent(100, u64::MAX), ent(100, u64::MAX)]).is_ok(), "compressed overflow must not panic");
    }

    #[test]
    fn zip_list_extract_one_and_walk_folder_roundtrip() {
        let dir = crate::testutil::unique_dir("archive-zip");
        std::fs::create_dir_all(&dir).unwrap();

        // build a real zip with one entry
        let zp = dir.join("test.zip");
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("sub/hello.txt", opts).unwrap();
            w.write_all(b"hello world").unwrap();
            w.finish().unwrap();
        }

        // list_archive reads the zip entries
        let listing = list_archive(&zp).expect("list zip");
        assert!(matches!(listing.kind, ArchiveKind::Zip));
        assert!(listing.entries.iter().any(|e| e.rel == "sub/hello.txt" && e.size == 11), "entry present: {:?}", listing.entries.iter().map(|e| (&e.rel, e.size)).collect::<Vec<_>>());

        // extract_one pulls the entry bytes; missing entry errors
        let out = dir.join("out.txt");
        extract_one(&zp, "sub/hello.txt", &out).expect("extract");
        assert_eq!(std::fs::read(&out).unwrap(), b"hello world");
        assert!(matches!(extract_one(&zp, "missing.txt", &out), Err(ModsError::Invalid(_))), "missing entry");

        // walk_folder + extract_one on a plain folder
        let folder = dir.join("folder");
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("sub").join("hello.txt"), b"folder data").unwrap();
        let fl = walk_folder(&folder).expect("walk folder");
        assert!(matches!(fl.kind, ArchiveKind::Folder));
        assert!(fl.entries.iter().any(|e| e.rel == "sub/hello.txt" && e.size == 11), "folder entry: {:?}", fl.entries.iter().map(|e| (&e.rel, e.size)).collect::<Vec<_>>());
        let out2 = dir.join("out2.txt");
        extract_one(&folder, "sub/hello.txt", &out2).expect("extract from folder");
        assert_eq!(std::fs::read(&out2).unwrap(), b"folder data");

        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn walk_folder_rejects_windows_junction_reparse_point() {
        let dir = crate::testutil::unique_dir("archive-walk-junc");
        let outside = dir.join("outside");
        let folder = dir.join("folder");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        std::fs::write(folder.join("real.txt"), b"real").unwrap();
        let junc = folder.join("junc");
        let st = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&junc)
            .arg(&outside)
            .output()
            .unwrap();
        if !junc.exists() {
            eprintln!("mklink failed, skipping: {}", String::from_utf8_lossy(&st.stderr));
            let _ = std::fs::remove_dir_all(&dir);
            return;
        }
        assert!(matches!(walk_folder(&folder), Err(ModsError::Unsafe(_))), "junction must be rejected as unsafe");
        let _ = std::fs::remove_dir(&junc);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_one_from_folder_rejects_traversal_rel() {
        let dir = crate::testutil::unique_dir("archive-extract-slip");
        let folder = dir.join("folder");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(dir.join("secret.txt"), b"secret").unwrap();
        std::fs::write(folder.join("ok.txt"), b"ok").unwrap();
        let out = dir.join("out").join("stolen.txt");
        assert!(matches!(extract_one(&folder, "../secret.txt", &out), Err(ModsError::Unsafe(_))), "traversal rel must be rejected");
        assert!(!out.exists(), "no file copied outside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_zip_detects_encrypted_entry_as_mods_error_encrypted() {
        let dir = crate::testutil::unique_dir("archive-zip-enc");
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("enc.zip");
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("secret.pak", opts).unwrap();
            w.write_all(b"hello").unwrap();
            w.finish().unwrap();
        }
        // set the encrypted bit (bit 0) of the general-purpose flags in both
        // the local file header (PK\x03\x04, flag at offset 6) and the
        // central directory header (PK\x01\x02, flag at offset 8).
        let mut bytes = std::fs::read(&zp).unwrap();
        assert_eq!(&bytes[0..2], b"PK", "zip starts with local header");
        bytes[6] |= 0x01;
        let cd = bytes.windows(4).position(|w| w == b"PK\x01\x02").expect("central directory present");
        bytes[cd + 8] |= 0x01;
        std::fs::write(&zp, &bytes).unwrap();
        let res = list_archive(&zp);
        assert!(matches!(res, Err(ModsError::Encrypted(_))), "encrypted zip -> Encrypted, got: {:?}", res.map(|l| l.entries.len()));
        let _ = std::fs::remove_dir_all(&dir);
    }


    #[test]
    fn extract_one_rejects_traversal_in_zip() {
        let dir = crate::testutil::unique_dir("archive-zip-trav");
        std::fs::create_dir_all(&dir).unwrap();
        let zp = dir.join("evil.zip");
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut w = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("../evil.pak", opts).unwrap();
            w.write_all(b"payload").unwrap();
            w.finish().unwrap();
        }
        let out = dir.join("out.pak");
        let res = extract_one(&zp, "../evil.pak", &out);
        assert!(matches!(res, Err(ModsError::Unsafe(_))), "zip traversal rel -> Unsafe, got: {:?}", res);
        assert!(!out.exists(), "no bytes written for zip traversal rel");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn swap_extracted_tmp_replaces_existing_file() {
        let dir = crate::testutil::unique_dir("swap-replace");
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("tmp.bin");
        let dest = dir.join("dest.bin");
        std::fs::write(&tmp, b"new-content").unwrap();
        std::fs::write(&dest, b"old-content").unwrap();
        swap_extracted_tmp(&tmp, &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"new-content", "rename must atomically replace the old file");
        assert!(!tmp.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn swap_extracted_tmp_failed_rename_keeps_old_file() {
        let dir = crate::testutil::unique_dir("swap-fail");
        std::fs::create_dir_all(&dir).unwrap();
        let tmp = dir.join("tmp.bin");
        // dest is a non-empty directory: renaming a file over it must fail,
        // and the pre-fix delete-before-rename must not have eaten it.
        let dest = dir.join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("payload.txt"), b"precious").unwrap();
        std::fs::write(&tmp, b"new-content").unwrap();
        let res = swap_extracted_tmp(&tmp, &dest);
        assert!(res.is_err(), "rename over non-empty directory must fail");
        assert_eq!(std::fs::read(dest.join("payload.txt")).unwrap(), b"precious",
            "old destination must survive a failed rename");
        assert!(!tmp.exists(), "tmp is cleaned up after failure");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
