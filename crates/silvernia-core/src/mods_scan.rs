use crate::readers::Ctx;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub struct ModItem {
    pub name: String,
    pub folder: String,
    pub stem: String,
    pub enabled: bool,
    pub size_bytes: u64,
    pub added_at: u64,
    pub updated_at: u64,
    pub dir: PathBuf,
    pub outfit: Option<String>,
    pub preview: Option<String>,
}

fn ts_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn created_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.created())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or_else(|| ts_ms(path))
}



pub fn library_dir(ctx: &Ctx) -> Option<PathBuf> {
    let game = ctx.game.as_ref()?;
    let root = &game.root;
    let parent = root.parent()?;
    let name = root.file_name()?.to_string_lossy();
    Some(parent.join(format!("{}.ToolboxMods", name)))
}

pub fn aurora_mods_dir(ctx: &Ctx) -> Option<PathBuf> {
    let game = ctx.game.as_ref()?;
    Some(game.root.join("SilverPalace").join("Content").join("Paks").join("AuroraMods"))
}


fn game_resolved(ctx: &Ctx) -> Option<String> {
    let g = ctx.game.as_ref()?;
    Some(g.root.to_string_lossy().replace('/', "\\"))
}

fn modpaths_dir(ctx: &Ctx) -> PathBuf {
    ctx.user_data.join("silver-mod-paths")
}

fn de_hash(text: &str) -> String {
    crate::status::sha256_bytes(text.as_bytes())
}

fn mp_file(ctx: &Ctx) -> Option<PathBuf> {
    let game = game_resolved(ctx)?;
    Some(modpaths_dir(ctx).join(format!("{}.json", de_hash(&game.to_lowercase()))))
}

pub fn current_library(ctx: &Ctx) -> Option<PathBuf> {
    let default = library_dir(ctx)?;
    let f = mp_file(ctx)?;
    match std::fs::read_to_string(&f) {
        Ok(s) => {
            let p = PathBuf::from(s.trim());
            if !p.is_absolute() {
                return Some(default);
            }
            let gamestr = game_resolved(ctx).unwrap_or_default().to_lowercase();
            let ps = p.to_string_lossy().replace('/', "\\").to_lowercase();
            let nested = |a: &str, b: &str| -> bool {
                if a.is_empty() || b.is_empty() {
                    return false;
                }
                if a == b {
                    return true;
                }
                b.starts_with(&format!("{}\\", a)) || a.starts_with(&format!("{}\\", b))
            };
            if nested(&gamestr, &ps) {
                return Some(default);
            }
            Some(p)
        }
        Err(_) => Some(default),
    }
}

pub fn auto_reload_enabled(ctx: &Ctx) -> bool {
    let Some(f) = mp_file(ctx) else { return true };
    let path = PathBuf::from(format!("{}.auto-reload", f.to_string_lossy()));
    match std::fs::read_to_string(&path) {
        Ok(s) => s.trim() == "true",
        Err(_) => true,
    }
}

fn saved_live_keys(ctx: &Ctx) -> Option<Value> {
    let f = mp_file(ctx)?;
    let path = PathBuf::from(format!("{}.live-keys", f.to_string_lossy()));
    let v = crate::readers::read_json_file(&path)?;
    let toggle = v.get("toggle").and_then(|x| x.as_str())?;
    let reload = v.get("reload").and_then(|x| x.as_str())?;
    if toggle == reload {
        return None;
    }
    Some(json!({"toggle": toggle, "reload": reload}))
}

fn js_key(name: &str, stem: &str) -> String {
    let json_str = serde_json::to_string(&json!([name, stem])).unwrap_or_default();
    de_hash(&json_str.to_lowercase())
}

fn order_map(ctx: &Ctx, lib: &Path) -> std::collections::HashMap<String, (u64, u64)> {
    let mut out = std::collections::HashMap::new();
    let Some(game) = game_resolved(ctx) else { return out };
    let libstr = lib.to_string_lossy().replace('/', "\\");
    let json_str = serde_json::to_string(&json!([game, libstr])).unwrap_or_default();
    let f = modpaths_dir(ctx).join(format!("{}.order", de_hash(&json_str.to_lowercase())));
    if let Some(v) = crate::readers::read_json_file(&f) {
        if let Some(obj) = v.as_object() {
            for (k, val) in obj {
                let added = val.get("addedAt").and_then(|x| x.as_u64()).unwrap_or(0);
                let updated = val.get("updatedAt").and_then(|x| x.as_u64()).unwrap_or(0);
                if added > 0 && updated >= added {
                    out.insert(k.clone(), (added, updated));
                }
            }
        }
    }
    out
}

const PAK_EXTS: [&str; 3] = ["pak", "ucas", "utoc"];

pub fn pak_set_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(m) = std::fs::symlink_metadata(&p) {
                if m.file_type().is_symlink() || !m.is_file() {
                    continue;
                }
                let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
                if PAK_EXTS.contains(&ext.as_str()) {
                    out.push(p);
                }
            }
        }
    }
    out
}

pub fn vi_valid(files: &[PathBuf]) -> bool {
    if files.is_empty() || files.len() > 3 {
        return false;
    }
    let exts: std::collections::HashSet<String> = files.iter().map(|p| p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default()).collect();
    if exts.len() != files.len() || !exts.contains("pak") {
        return false;
    }
    let stems: std::collections::HashSet<String> = files
        .iter()
        .map(|p| {
            let parent = p.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            format!("{}/{}", parent, p.file_stem().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default())
        })
        .collect();
    stems.len() == 1
}

pub fn is_real_dir(p: &Path) -> bool {
    match std::fs::symlink_metadata(p) {
        Ok(m) => m.is_dir() && !m.file_type().is_symlink() && !crate::mods::is_reparse_point(p),
        Err(_) => false,
    }
}

pub fn valid_folder_name(t: &str) -> bool {
    if t.is_empty() {
        return true;
    }
    if t.len() > 80 {
        return false;
    }
    if t.starts_with('.') || t.ends_with('.') || t.ends_with(' ') {
        return false;
    }
    !t.chars().any(|c| "\\/:*?\"<>|".contains(c)) && crate::mods::sanitize_rel(t).is_ok()
}

pub fn walk_library(lib: &Path) -> Vec<(String, String, Vec<PathBuf>)> {
    let mut out = vec![];
    let entries: Vec<PathBuf> = match std::fs::read_dir(lib) {
        Ok(rd) => rd.flatten().map(|e| e.path()).filter(|p| is_real_dir(p)).collect(),
        Err(_) => return out,
    };
    for dir in entries {
        let name = dir.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        if name.starts_with('.') {
            continue;
        }
        let files = pak_set_files(&dir);
        if vi_valid(&files) {
            out.push((String::new(), name, files));
        } else if files.is_empty() {
            if let Ok(rd2) = std::fs::read_dir(&dir) {
                for e2 in rd2.flatten() {
                    let sub = e2.path();
                    if !is_real_dir(&sub) {
                        continue;
                    }
                    let subname = sub.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                    if subname.starts_with('.') {
                        continue;
                    }
                    let subfiles = pak_set_files(&sub);
                    if vi_valid(&subfiles) {
                        out.push((name.clone(), subname, subfiles));
                    }
                }
            }
        }
    }
    out
}

pub fn hot_reload_active(ctx: &Ctx) -> bool {
    let Some(game) = ctx.game.as_ref() else { return false };
    let mark = game.root.join(".sp-hot-reload");
    match std::fs::read(&mark) {
        Ok(c) => c == b"Silver Palace Toolbox / Aurora 2.4.0",
        Err(_) => false,
    }
}

pub fn aurora_is_link(ctx: &Ctx) -> bool {
    let Some(game) = ctx.game.as_ref() else { return false };
    let p = game.root.join("SilverPalace").join("Content").join("Paks").join("AuroraMods");
    std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

/// deployed root per Electron: hot mode -> AuroraMods, otherwise the active classic root
pub fn deployed_dir(ctx: &Ctx) -> Option<PathBuf> {
    let game = ctx.game.as_ref()?;
    let ti = crate::mods::ti::TiGame::new(&game.root);
    Some(ti.deployed_root(hot_reload_active(ctx)))
}

fn sp_local_paks(ctx: &Ctx) -> Option<PathBuf> {
    let game = ctx.game.as_ref()?;
    Some(game.root.join("SilverPalace").join("Mods").join("SpLocalContent").join("Content").join("Paks").join("WindowsClient"))
}

fn sha256_of(p: &Path) -> Option<String> {
    crate::status::sha256_file_strict(p).ok()
}

/// `_spPureMatch`: the same-name file exists in SpLocalContent with equal size
/// and identical content (ino/dev fast path skipped; sha256 is equivalent).
fn pure_match(ctx: &Ctx, src: &Path) -> bool {
    let Some(dir) = sp_local_paks(ctx) else { return false };
    let dst = dir.join(src.file_name().unwrap_or_default());
    let (Ok(a), Ok(b)) = (std::fs::metadata(src), std::fs::metadata(&dst)) else { return false };
    if !a.is_file() || !b.is_file() || a.len() != b.len() {
        return false;
    }
    match (sha256_of(src), sha256_of(&dst)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// `_spIsPurePak`: exactly one file, a .pak
fn is_pure_pak(files: &[PathBuf]) -> bool {
    files.len() == 1 && files[0].extension().map(|x| x.to_string_lossy().eq_ignore_ascii_case("pak")).unwrap_or(false)
}

fn files_match_dir(files: &[PathBuf], dir: &Path) -> bool {
    // yi: every library file has a same-name counterpart in dir with equal sha
    if files.is_empty() || !is_real_dir(dir) {
        return false;
    }
    for f in files {
        let dst = dir.join(f.file_name().unwrap_or_default());
        if !dst.is_file() {
            return false;
        }
        match (sha256_of(f), sha256_of(&dst)) {
            (Some(x), Some(y)) if x == y => {}
            _ => return false,
        }
    }
    true
}

fn deployed_valid(deployed: &Path, folder: &str, name: &str) -> bool {
    let target = if folder.is_empty() { deployed.join(name) } else { deployed.join(folder).join(name) };
    is_real_dir(&target) && vi_valid(&pak_set_files(&target))
}

/// Electron `x()` enabled determination:
/// purepak-in-SpLocalContent || valid deployed copy || legacy AuroraMods match
/// (non-hot, non-linked, root-folder mods only)
fn item_enabled(ctx: &Ctx, files: &[PathBuf], folder: &str, name: &str) -> bool {
    if is_pure_pak(files) && pure_match(ctx, &files[0]) {
        return true;
    }
    if let Some(d) = deployed_dir(ctx) {
        if deployed_valid(&d, folder, name) {
            return true;
        }
    }
    let separated = ctx.game.as_ref().map(|g| crate::writes::separation::separated(&g.root)).unwrap_or(false);
    if !separated && !hot_reload_active(ctx) && !aurora_is_link(ctx) && folder.is_empty() {
        if let Some(game) = ctx.game.as_ref() {
            let legacy = game.root.join("SilverPalace").join("Content").join("Paks").join("AuroraMods").join(name);
            if files_match_dir(files, &legacy) {
                return true;
            }
        }
    }
    false
}

/// Cheap internal scan — no outfit/preview decoding. Electron computes those
/// only for user-facing detailed lists (K=true); internal scans (conflicts,
/// tiops, queue apply, status) must not pay the JPEG encode cost.
pub fn scan_library(ctx: &Ctx) -> Vec<ModItem> {
    scan_library_impl(ctx, false)
}

/// Detailed scan for user-facing lists (Electron K=true): outfit classification
/// + preview thumbnails included.
pub fn scan_library_detailed(ctx: &Ctx) -> Vec<ModItem> {
    scan_library_impl(ctx, true)
}

fn scan_library_impl(ctx: &Ctx, detailed: bool) -> Vec<ModItem> {
    let mut items = vec![];
    let Some(lib) = current_library(ctx) else { return items };
    let order = order_map(ctx, &lib);
    for (folder, name, files) in walk_library(&lib) {
        let stem = files[0].file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let enabled = item_enabled(ctx, &files, &folder, &name);
        let dir = if folder.is_empty() { lib.join(&name) } else { lib.join(&folder).join(&name) };
        let birth = created_ms(&dir);
        let key = js_key(&name, &stem);
        let (added, updated) = order.get(&key).copied().unwrap_or((birth, birth));
        let size: u64 = files.iter().filter_map(|f| std::fs::metadata(f).ok().map(|m| m.len())).sum();
        let outfit = if detailed && hot_reload_active(ctx) { cb_scan(&files) } else { None };
        let preview = if detailed { gs_preview(&dir) } else { None };
        items.push(ModItem {
            name,
            folder,
            stem,
            enabled,
            size_bytes: size,
            added_at: added,
            updated_at: updated,
            dir,
            outfit,
            preview,
        });
    }

    items
}


// ---------------------------------------------------------------------------
// Outfit classification — port of electron cB (offset 1443285): parse the
// .utoc container chunk-id table and classify the mod by which character /
// outfit object ids it references.
// ---------------------------------------------------------------------------

fn hex_ids(spec: &[&str]) -> std::collections::HashSet<[u8; 12]> {
    spec.iter()
        .filter_map(|h| {
            let mut out = [0u8; 12];
            for i in 0..12 {
                out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
            }
            Some(out)
        })
        .collect()
}

fn outfit_tables() -> (
    std::collections::HashSet<[u8; 12]>,
    Vec<(&'static str, std::collections::HashSet<[u8; 12]>)>,
    Vec<(&'static str, [u8; 12])>,
    Vec<[u8; 12]>,
) {
    let zg: [u8; 12] = {
        let h = "6bc140ed9e3c02dd00000001";
        let mut out = [0u8; 12];
        for i in 0..12 {
            out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap();
        }
        out
    };
    let wardrobe = hex_ids(&["59a431703876768d00000001", "cbaf708215ee81a900000001"]);
    let munin = hex_ids(&["742746accf110b5600000001", "8243a0867e3f93f200000001"]);
    let knit = hex_ids(&[
        "6bc140ed9e3c02dd00000001",
        "edaa9d914a5db90600000001",
        "93927da2b46f5c2f00000001",
        "85610d0ce87d09c300000001",
    ]);
    let camera: Vec<[u8; 12]> = hex_ids(&[
        "63bc61160a784ab700000001",
        "4a6405ae280325b200000001",
        "8591cc51bbd496fc00000001",
    ])
    .into_iter()
    .collect();
    let chars: Vec<(&'static str, [u8; 12])> = [
        ("body", "6bc140ed9e3c02dd00000001"),
        ("gratia", "f64adb70077e863200000001"),
        ("ashley", "e8210f91b0096ee400000001"),
        ("bentham", "5d65cda865949d7d00000001"),
        ("tinsley", "e41f602ef655bf8500000001"),
        ("faessy", "44a237f2f516ba2800000001"),
        ("firtho", "aadc5fed7aa8ebea00000001"),
        ("cordelia", "ef686bb8c900d50100000001"),
        ("alf", "1bafbb81ee23711500000001"),
        ("morgane", "5a5b8e3f89d6204e00000001"),
        ("rosy", "b92f9f57f7bf3fab00000001"),
    ]
    .iter()
    .map(|(n, h)| {
        let mut out = [0u8; 12];
        for i in 0..12 {
            out[i] = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap();
        }
        (*n, out)
    })
    .collect();
    let mut all: std::collections::HashSet<[u8; 12]> = std::collections::HashSet::new();
    for s in [&wardrobe, &munin, &knit] {
        for x in s {
            all.insert(*x);
        }
    }
    for (_, x) in &chars {
        all.insert(*x);
    }
    for x in &camera {
        all.insert(*x);
    }
    let _ = zg;
    (
        all,
        vec![("wardrobe", wardrobe), ("munin", munin), ("knit", knit)],
        chars,
        camera,
    )
}

/// cB(files): read the first .utoc, walk its chunk id table, classify.
pub fn cb_scan(files: &[PathBuf]) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let utoc = files.iter().find(|f| {
        f.extension().map(|e| e.to_string_lossy().eq_ignore_ascii_case("utoc")).unwrap_or(false)
    })?;
    let mut f = std::fs::File::open(utoc).ok()?;
    let mut head = [0u8; 28];
    if f.read_exact(&mut head).is_err() {
        return None;
    }
    if &head[0..16] != b"-==--==--==--==-" {
        return None;
    }
    let n = u32::from_le_bytes([head[20], head[21], head[22], head[23]]) as u64;
    let s = u32::from_le_bytes([head[24], head[25], head[26], head[27]]) as u64;
    if n < 28 || n > 4096 || s == 0 || s > 16384 {
        return None;
    }
    if f.seek(SeekFrom::Start(n)).is_err() {
        return None;
    }
    let buf_len = (s * 12) as usize;
    let mut buf = vec![0u8; buf_len];
    if f.read_exact(&mut buf).is_err() {
        return None;
    }
    let (all, groups, chars, camera) = outfit_tables();
    let mut found: std::collections::HashSet<[u8; 12]> = std::collections::HashSet::new();
    for c in (0..buf_len).step_by(12) {
        if buf[c + 11] != 1 {
            continue;
        }
        let mut id = [0u8; 12];
        id.copy_from_slice(&buf[c..c + 12]);
        if all.contains(&id) {
            found.insert(id);
        }
    }
    if camera.iter().all(|c| found.contains(c)) {
        return Some("camera".into());
    }
    let group_hits: Vec<&str> = groups
        .iter()
        .filter(|(_, set)| set.iter().all(|x| found.contains(x)))
        .map(|(n, _)| *n)
        .collect();
    let char_hits: Vec<&str> = chars.iter().filter(|(_, id)| found.contains(id)).map(|(n, _)| *n).collect();
    if group_hits.len() > 1
        || char_hits.len() > 1
        || (!group_hits.is_empty() && !char_hits.is_empty() && char_hits[0] != "body")
    {
        return Some("shared".into());
    }
    if let Some(g) = group_hits.first() {
        return Some(g.to_string());
    }
    char_hits.first().map(|c| c.to_string())
}

// ---------------------------------------------------------------------------
// Preview — port of gS + _S: preview_SP.(png|jpe?g|webp|gif|bmp), 8 MiB cap,
// JPEG data-url q82 width<=480 when decodable, raw data-url fallback for
// webp/gif/bmp <= 2 MiB, cached per path by size:mtime.
// ---------------------------------------------------------------------------

fn preview_cache() -> &'static std::sync::Mutex<std::collections::HashMap<PathBuf, (String, Option<String>)>> {
    static C: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<PathBuf, (String, Option<String>)>>> = std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn encode_preview(path: &Path) -> Option<String> {
    use base64::Engine as _;
    let bytes = std::fs::read(path).ok()?;
    if let Ok(img) = image::load_from_memory(&bytes) {
        let img = if img.width() > 480 {
            let h = ((img.height() as u64 * 480 + img.width() as u64 / 2) / img.width() as u64).max(1) as u32;
            image::DynamicImage::ImageRgba8(image::imageops::resize(&img.to_rgba8(), 480, h, image::imageops::FilterType::CatmullRom))
        } else {
            img
        };
        let mut out: Vec<u8> = vec![];
        let mut cursor = std::io::Cursor::new(&mut out);
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 82);
        if image::ImageEncoder::write_image(
            encoder,
            img.to_rgb8().as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .is_ok()
        {
            return Some(format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(&out)
            ));
        }
    }
    // raw passthrough fallback: webp/gif/bmp <= 2 MiB keep their own mime
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mime = match ext.as_str() {
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => return None,
    };
    if bytes.len() <= 2 * 1024 * 1024 {
        return Some(format!(
            "data:{};base64,{}",
            mime,
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        ));
    }
    None
}

/// gS(dir): find preview_SP.* in dir, cap 8 MiB, cache by size:mtime.
pub fn gs_preview(dir: &Path) -> Option<String> {
    let rd = std::fs::read_dir(dir).ok()?;
    let cand = rd.filter_map(|e| e.ok()).find(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if !n.starts_with("preview_sp.") {
            return false;
        }
        matches!(
            n.rsplit('.').next().unwrap_or(""),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
        )
    })?;
    let path = cand.path();
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let key = format!("{}:{}", meta.len(), mtime_ms);
    {
        let cache = preview_cache().lock().unwrap();
        if let Some((k, url)) = cache.get(&path) {
            if *k == key {
                return url.clone();
            }
        }
    }
    let url = encode_preview(&path);
    preview_cache().lock().unwrap().insert(path, (key, url.clone()));
    url
}

pub fn scan_unmanaged(ctx: &Ctx, items: &[ModItem]) -> Vec<Value> {
    scan_unmanaged_impl(ctx, items, false)
}

/// detailed variant for the user-facing list path (Electron K=true) — includes
/// the outfit classification on unmanaged entries.
pub fn scan_unmanaged_detailed(ctx: &Ctx, items: &[ModItem]) -> Vec<Value> {
    scan_unmanaged_impl(ctx, items, true)
}

fn scan_unmanaged_impl(ctx: &Ctx, items: &[ModItem], detailed: bool) -> Vec<Value> {
    let mut out = vec![];
    let Some(deployed) = deployed_dir(ctx) else { return out };
    let Some(lib) = current_library(ctx) else { return out };
    if !is_real_dir(&deployed) {
        return out;
    }
    for (folder, name, files) in walk_library(&deployed) {
        let dup = items.iter().any(|m| m.name.eq_ignore_ascii_case(&name) && m.folder.eq_ignore_ascii_case(&folder));
        if dup {
            continue;
        }
        let dir = if folder.is_empty() { deployed.join(&name) } else { deployed.join(&folder).join(&name) };
        let total_entries = std::fs::read_dir(&dir).map(|rd| rd.count()).unwrap_or(0);
        let lib_target = if folder.is_empty() { lib.join(&name) } else { lib.join(&folder).join(&name) };
        let name_clash = items.iter().any(|m| m.name.eq_ignore_ascii_case(&name));
        let recoverable = valid_folder_name(&folder) && !name_clash && !lib_target.exists() && total_entries == files.len();
        let stem = files[0].file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
        let mut entry = json!({"folder": folder, "name": name, "stem": stem, "recoverable": recoverable});
        if detailed && hot_reload_active(ctx) {
            if let Some(o) = cb_scan(&files) {
                entry["outfit"] = json!(o);
            }
        }
        out.push(entry);
    }
    out
}

pub fn mods_action_list(ctx: &Ctx) -> Value {
    let items = scan_library_detailed(ctx);
    let lib = current_library(ctx).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let installed = ctx.bin_dir().map(|b| crate::deploy::hot_issues(&b).is_empty() && (b.join("Everlight").exists() || b.join("ModLoader").exists())).unwrap_or(false);
    let list: Vec<Value> = items
        .iter()
        .map(|it| {
            // Electron key order: outfit/preview sit between folder and addedAt.
            let mut v = json!({
                "name": it.name,
                "enabled": it.enabled,
                "stem": it.stem,
                "folder": it.folder,
            });
            if let Some(o) = &it.outfit {
                v["outfit"] = json!(o);
            }
            if let Some(p) = &it.preview {
                v["preview"] = json!(p);
            }
            v["addedAt"] = json!(it.added_at);
            v["updatedAt"] = json!(it.updated_at);
            v["sizeBytes"] = json!(it.size_bytes);
            v
        })
        .collect();
    let unmanaged = scan_unmanaged_detailed(ctx, &items);
    let live_keys_saved = saved_live_keys(ctx);
    let mut out = json!({"library": lib, "installed": installed, "items": list});
    out["liveKeys"] = live_keys_saved.unwrap_or_else(|| json!({"toggle": "F12", "reload": "F10"}));
    if !unmanaged.is_empty() {
        out["unmanaged"] = json!(unmanaged);
    }
    out["autoReloadEnabled"] = json!(auto_reload_enabled(ctx));
    if let Some(aurora) = ctx.game.as_ref().map(|g| g.root.join("SilverPalace").join("Content").join("Paks").join("AuroraMods")) {
        if std::fs::symlink_metadata(&aurora).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
            out["auroraLinked"] = json!(true);
        }
    }
    if let Some(res) = crate::status::resources_dir() {
        if ["HotReload", "hot-reload"].iter().any(|d| res.join("silver").join(d).is_dir() || res.join(d).is_dir()) {
            out["bundledHotReload"] = json!(true);
        }
    }
    if let Some(bin) = ctx.bin_dir() {
        // Electron gates the hotReload/liveSync/liveKeys keys on E = the hot-mode
        // record (Ye), not on the loader dirs lingering after removal.
        let everlight = ctx
            .game
            .as_ref()
            .map(|g| crate::mods::everlight::hot_enabled(&g.root).unwrap_or(false))
            .unwrap_or(false);
        if everlight {
            let issues = crate::deploy::hot_issues(&bin);
            let ready = installed && issues.is_empty();
            let mut hr = json!({"ready": ready});
            let g = crate::deploy::gg(&bin, 0);
            if let Some(gv) = &g {
                if let Some(sc) = gv.get("shortcut") {
                    if !sc.is_null() {
                        hr["shortcut"] = sc.clone();
                    }
                }
            }
            out["hotReload"] = hr;
            if let Some(st) = crate::deploy::ai_status(&bin) {
                out["liveSync"] = json!(st);
                if st == "enabled" {
                    if let Ok(keys) = crate::deploy::ta_keys(&bin) {
                        out["liveKeys"] = keys;
                    }
                }
            }
        }
    }
    out
}

mod display_manifest;
mod user_meta_display;

pub fn mod_meta_get(ctx: &Ctx) -> Value {
    let items = scan_library(ctx);
    let user_meta = user_meta_display::read(&ctx.user_data.join("silver-mod-meta.json"));
    let queue = crate::readers::read_json_file(&ctx.user_data.join("silver-mod-queue.json")).filter(|v| v.is_array()).unwrap_or_else(|| json!([]));
    let qnames: std::collections::HashSet<String> = queue.as_array().map(|a| a.iter().filter_map(|x| x.get("modName").and_then(|m| m.as_str()).map(|m| m.to_lowercase())).collect()).unwrap_or_default();
    let mut manifests = serde_json::Map::new();
    let mut out_items = vec![];
    for it in &items {
        let mod_json = display_manifest::read(&it.dir.join("mod.json"));
        let key = it.name.to_lowercase();
        let queued = qnames.contains(&key);
        let mut requires_restart = queued;
        if let Some(mj) = &mod_json {
            manifests.insert(key.clone(), mj.clone());
            requires_restart = requires_restart || mj.get("requiresRestart").and_then(|v| v.as_bool()).unwrap_or(false);
        }
        out_items.push(json!({
            "name": it.name,
            "folder": it.folder,
            "stem": it.stem,
            "enabled": it.enabled,
            "group": "",
            "requiresRestart": requires_restart,
            "queued": queued,
        }));
    }
    let running = crate::game::game_running();
    json!({"ok": true, "userMeta": user_meta, "manifests": manifests, "items": out_items, "running": running})
}

fn ws_parse_prio(stem: &str) -> i64 {
    let re = regex::Regex::new(r"_(\d+)_P$").unwrap();
    re.captures(stem)
        .and_then(|c| c.get(1))
        .and_then(|m| m.as_str().parse::<i64>().ok())
        .unwrap_or(0)
}

fn asset_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, std::collections::HashMap<String, String>>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, std::collections::HashMap<String, String>>>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

pub fn scan_mod_assets(dir: &Path) -> std::collections::HashMap<String, String> {
    use std::collections::HashMap;
    let mut out = HashMap::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return out,
    };
    let mut names: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().map(|s| s.to_string())).collect();
    names.retain(|n| {
        let low = n.to_lowercase();
        low.ends_with(".utoc") || low.ends_with(".pak")
    });
    let utoc = names.iter().find(|n| n.to_lowercase().ends_with(".utoc"));
    let pak = names.iter().find(|n| n.to_lowercase().ends_with(".pak"));
    let target = utoc.or(pak).cloned();
    let Some(target) = target else { return out };
    let fp = dir.join(&target);
    let meta = match std::fs::metadata(&fp) {
        Ok(m) if m.is_file() => m,
        _ => return out,
    };
    let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
    let ck = format!("{}|{}|{}", fp.to_string_lossy(), meta.len(), mtime);
    if let Some(hit) = asset_cache().lock().unwrap().get(&ck) {
        return hit.clone();
    }
    let is_utoc = target.to_lowercase().ends_with(".utoc");
    let buf: Vec<u8> = if !is_utoc && meta.len() > 524288 {
        use std::io::{Read, Seek, SeekFrom};
        let mut v = vec![0u8; 524288];
        match std::fs::File::open(&fp) {
            Ok(mut f) => {
                if f.seek(SeekFrom::End(-524288)).is_err() || f.read_exact(&mut v).is_err() {
                    return out;
                }
                v
            }
            Err(_) => return out,
        }
    } else {
        match std::fs::read(&fp) {
            Ok(b) => b,
            Err(_) => return out,
        }
    };
    let re = regex::bytes::Regex::new(r"(?i)([A-Za-z0-9_][A-Za-z0-9_.\-]{2,110}\.(?:uasset|umap|lua))\b").unwrap();
    for cap in re.captures_iter(&buf) {
        if let Some(m) = cap.get(1) {
            let raw = String::from_utf8_lossy(m.as_bytes()).to_string();
            let low = raw.to_lowercase();
            if low == "modactor.uasset" || low == "assetregistry.uasset" {
                continue;
            }
            out.entry(low).or_insert(raw);
        }
    }
    {
        let mut cache = asset_cache().lock().unwrap();
        if cache.len() > 400 {
            cache.clear();
        }
        cache.insert(ck, out.clone());
    }
    out
}

fn ws_asset_rank(nm: &str) -> u8 {
    let low = nm.to_lowercase();
    if low.starts_with("sk_") {
        0
    } else if low.starts_with("bp_") || low.starts_with("mm_") || low.starts_with("wbp_") {
        1
    } else if low.ends_with(".lua") {
        2
    } else if low.starts_with("t_") {
        3
    } else {
        4
    }
}

pub fn compute_conflicts(items: &[&ModItem]) -> Value {
    use std::collections::HashMap;
    let t0 = std::time::Instant::now();
    let enabled: Vec<&&ModItem> = items.iter().filter(|x| x.enabled).collect();
    let scanned: Vec<(&ModItem, i64, std::collections::HashMap<String, String>)> = enabled
        .iter()
        .map(|it| (**it, ws_parse_prio(&it.stem), scan_mod_assets(&it.dir)))
        .collect();
    let n = scanned.len();
    let mut par: Vec<usize> = (0..n).collect();
    fn fnd(par: &mut [usize], mut x: usize) -> usize {
        while par[x] != x {
            par[x] = par[par[x]];
            x = par[x];
        }
        x
    }
    let mut edge_shared: Vec<(usize, usize, Vec<String>)> = vec![];
    for i in 0..n {
        if scanned[i].2.is_empty() {
            continue;
        }
        for j in (i + 1)..n {
            if scanned[j].2.is_empty() {
                continue;
            }
            let (small, big) = if scanned[i].2.len() <= scanned[j].2.len() {
                (&scanned[i].2, &scanned[j].2)
            } else {
                (&scanned[j].2, &scanned[i].2)
            };
            let mut shared: Vec<String> = vec![];
            for (low, raw) in small.iter() {
                if big.contains_key(low) {
                    shared.push(raw.clone());
                }
            }
            if !shared.is_empty() {
                let ra = fnd(&mut par, i);
                let rb = fnd(&mut par, j);
                if ra != rb {
                    par[ra] = rb;
                }
                edge_shared.push((i, j, shared));
            }
        }
    }
    let mut cluster_order: Vec<usize> = vec![];
    let mut clusters: HashMap<usize, (std::collections::BTreeSet<usize>, HashMap<String, String>)> = HashMap::new();
    for (i, j, shared) in edge_shared.iter() {
        let rt = fnd(&mut par, *i);
        if !clusters.contains_key(&rt) {
            cluster_order.push(rt);
        }
        let cl = clusters.entry(rt).or_default();
        cl.0.insert(*i);
        cl.0.insert(*j);
        for raw in shared {
            cl.1.entry(raw.to_lowercase()).or_insert_with(|| raw.clone());
        }
    }
    let mut groups: Vec<(String, Value)> = vec![];
    for rt in cluster_order.iter() {
        let (idx_set, assets) = clusters.remove(rt).unwrap();
        let mut mods: Vec<&usize> = idx_set.iter().collect();
        mods.sort_by(|a, b| {
            let pa = scanned[**a].1;
            let pb = scanned[**b].1;
            pb.cmp(&pa).then_with(|| scanned[**a].0.name.cmp(&scanned[**b].0.name))
        });
        let mods_json: Vec<Value> = mods
            .iter()
            .map(|idx| {
                let (it, prio, _) = &scanned[**idx];
                json!({"name": it.name, "folder": it.folder, "stem": it.stem, "priority": prio})
            })
            .collect();
        let mut shared_assets: Vec<&String> = assets.values().collect();
        shared_assets.sort_by(|a, b| ws_asset_rank(a).cmp(&ws_asset_rank(b)).then_with(|| a.cmp(b)));
        let mut names: Vec<&str> = mods_json.iter().map(|m| m["name"].as_str().unwrap_or("")).collect();
        names.sort();
        let id = names.join("|");
        let g = json!({"id": id, "mods": mods_json, "sharedAssets": shared_assets});
        groups.push((id.clone(), g));
    }
    let groups_json: Vec<Value> = groups.into_iter().map(|(_, g)| g).collect();
    json!({"groups": groups_json, "scannedCount": n, "elapsedMs": t0.elapsed().as_millis() as u64})
}

pub fn mod_conflicts(ctx: &Ctx) -> Value {
    let items = scan_library(ctx);
    let refs: Vec<&ModItem> = items.iter().collect();
    compute_conflicts(&refs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sp-conflict-test-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write_utoc(dir: &Path, stem: &str, assets: &[&str]) {
        std::fs::create_dir_all(dir).unwrap();
        let mut f = std::fs::File::create(dir.join(format!("{}.utoc", stem))).unwrap();
        f.write_all(b"\x00\x01fake-utoc-header\x00").unwrap();
        for a in assets {
            f.write_all(a.as_bytes()).unwrap();
            f.write_all(b"\x00\x00").unwrap();
        }
        std::fs::File::create(dir.join(format!("{}.pak", stem))).unwrap().write_all(b"pak").unwrap();
    }

    fn item(lib: &Path, name: &str, stem: &str, enabled: bool) -> ModItem {
        ModItem {
            name: name.into(),
            folder: String::new(),
            stem: stem.into(),
            enabled,
            size_bytes: 0,
            added_at: 0,
            updated_at: 0,
            dir: lib.join(name),
            outfit: None,
            preview: None,
        }
    }

    #[test]
    fn conflict_overlap_detected_with_priority_winner() {
        let lib = tmpdir("overlap");
        write_utoc(&lib.join("ModA"), "ModA_10_P", &["SK_Hero_Costume.uasset", "T_Shared.uasset"]);
        write_utoc(&lib.join("ModB"), "ModB_20_P", &["sk_hero_costume.uasset", "T_Other.uasset"]);
        let a = item(&lib, "ModA", "ModA_10_P", true);
        let b = item(&lib, "ModB", "ModB_20_P", true);
        let refs: Vec<&ModItem> = vec![&a, &b];
        let out = compute_conflicts(&refs);
        let groups = out["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 1, "expected one conflict group: {}", out);
        let g = &groups[0];
        let mods = g["mods"].as_array().unwrap();
        assert_eq!(mods.len(), 2);
        assert_eq!(mods[0]["name"], "ModB", "higher priority (20_P) first");
        assert_eq!(mods[0]["priority"], 20);
        let shared: Vec<&str> = g["sharedAssets"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert!(shared.iter().any(|s| s.to_lowercase() == "sk_hero_costume.uasset"), "shared asset listed: {:?}", shared);
        assert_eq!(out["scannedCount"], 2);
    }

    #[test]
    fn conflict_no_overlap_empty_groups() {
        let lib = tmpdir("nooverlap");
        write_utoc(&lib.join("ModA"), "ModA", &["SK_A.uasset"]);
        write_utoc(&lib.join("ModB"), "ModB", &["SK_B.uasset"]);
        let a = item(&lib, "ModA", "ModA", true);
        let b = item(&lib, "ModB", "ModB", true);
        let refs: Vec<&ModItem> = vec![&a, &b];
        let out = compute_conflicts(&refs);
        assert_eq!(out["groups"].as_array().unwrap().len(), 0);
        assert_eq!(out["scannedCount"], 2);
    }

    #[test]
    fn conflict_unreadable_files_no_crash_no_group() {
        let lib = tmpdir("unreadable");
        std::fs::create_dir_all(lib.join("ModA")).unwrap();
        std::fs::create_dir_all(lib.join("ModB")).unwrap();
        let a = item(&lib, "ModA", "ModA", true);
        let b = item(&lib, "ModB", "ModB", true);
        let refs: Vec<&ModItem> = vec![&a, &b];
        let out = compute_conflicts(&refs);
        assert_eq!(out["groups"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn conflict_disabled_mods_not_scanned() {
        let lib = tmpdir("disabled");
        write_utoc(&lib.join("ModA"), "ModA", &["SK_Same.uasset"]);
        write_utoc(&lib.join("ModB"), "ModB", &["sk_same.uasset"]);
        let a = item(&lib, "ModA", "ModA", true);
        let b = item(&lib, "ModB", "ModB", false);
        let refs: Vec<&ModItem> = vec![&a, &b];
        let out = compute_conflicts(&refs);
        assert_eq!(out["scannedCount"], 1);
        assert_eq!(out["groups"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn conflict_transitive_cluster() {
        let lib = tmpdir("transitive");
        write_utoc(&lib.join("ModA"), "ModA", &["SK_AB.uasset"]);
        write_utoc(&lib.join("ModB"), "ModB", &["sk_ab.uasset", "SK_BC.uasset"]);
        write_utoc(&lib.join("ModC"), "ModC", &["sk_bc.uasset"]);
        let a = item(&lib, "ModA", "ModA", true);
        let b = item(&lib, "ModB", "ModB", true);
        let c = item(&lib, "ModC", "ModC", true);
        let refs: Vec<&ModItem> = vec![&a, &b, &c];
        let out = compute_conflicts(&refs);
        let groups = out["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 1, "A-B-C transitive cluster merges into one group: {}", out);
        assert_eq!(groups[0]["mods"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn noise_assets_excluded() {
        let lib = tmpdir("noise");
        write_utoc(&lib.join("ModA"), "ModA", &["ModActor.uasset", "AssetRegistry.uasset"]);
        write_utoc(&lib.join("ModB"), "ModB", &["modactor.uasset", "assetregistry.umap"]);
        let a = item(&lib, "ModA", "ModA", true);
        let b = item(&lib, "ModB", "ModB", true);
        let refs: Vec<&ModItem> = vec![&a, &b];
        let out = compute_conflicts(&refs);
        assert_eq!(out["groups"].as_array().unwrap().len(), 0, "modactor/assetregistry must not conflict");
    }

    #[test]
    fn is_real_dir_rejects_windows_junction_and_valid_folder_name_rejects_reserved() {
        // valid_folder_name
        assert!(valid_folder_name(""));
        assert!(valid_folder_name("Outfits"));
        assert!(valid_folder_name("My Group"));
        assert!(!valid_folder_name("CON"));
        assert!(!valid_folder_name("nul"));
        assert!(!valid_folder_name("COM1"));
        assert!(!valid_folder_name("bad\x01name"));
        assert!(!valid_folder_name(".."));

        // is_real_dir junction test (graceful skip if mklink unavailable)
        let base = tmpdir("junction");
        let outside = base.join("real_target");
        std::fs::create_dir_all(&outside).unwrap();
        assert!(is_real_dir(&outside), "real dir must be accepted");

        let junc = base.join("junc_link");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J", junc.to_str().unwrap(), outside.to_str().unwrap()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match status {
            Ok(s) if s.success() && junc.exists() => {
                assert!(!is_real_dir(&junc), "junction must be rejected");
                // cleanup: remove junction BEFORE removing target
                let _ = std::fs::remove_dir(&junc);
            }
            _ => {
                // graceful skip: mklink not available or failed
                eprintln!("skipping junction test: mklink unavailable");
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
