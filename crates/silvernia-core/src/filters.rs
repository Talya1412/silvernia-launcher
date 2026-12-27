use crate::readers::{read_json_file, Ctx};
use crate::status::{ha, sha256_file};
use serde_json::{json, Map, Value};

const FA: &str = "DLSS5-XeFG-ReShade";
const NI: &str = ".sp-filters.json";
const JA: &str = "Disabled.ini";
const LO: u64 = 1024 * 1024;

fn b64encode(data: &[u8]) -> String {
    const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[(n >> 18) as usize & 63] as char);
        out.push(TBL[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(TBL[(n >> 6) as usize & 63] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TBL[n as usize & 63] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn ct(name: &str) -> String {
    let no_ini = regex::Regex::new(r"(?i)\.ini$").unwrap().replace(name, "").to_string();
    no_ini.replace('/', "__")
}

fn qi(file: &str) -> String {
    let base = file.rsplit('/').next().unwrap_or(file);
    regex::Regex::new(r"(?i)\.ini$").unwrap().replace(base, "").to_string()
}

fn ur(file: &str) -> String {
    regex::Regex::new(r"(?i)\.ini$").unwrap().replace(file, ".dlss5.ini").to_string()
}

fn gd(file: &str) -> String {
    regex::Regex::new(r"(?i)\.ini$").unwrap().replace(file, ".orig.ini").to_string()
}

fn wd(file: &str) -> String {
    regex::Regex::new(r"(?i)\.ini$").unwrap().replace(file, ".base_dlss5.ini").to_string()
}

struct Technique {
    name: String,
    file: Option<String>,
}

fn parse_techniques(text: &str) -> Vec<Technique> {
    let text = text.trim_start_matches('\u{feff}');
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r').trim();
        if line.starts_with('[') {
            break;
        }
        static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        let re = RE.get_or_init(|| regex::Regex::new(r"(?i)^Techniques\s*=(.*)$").unwrap());
        if let Some(caps) = re.captures(line) {
            let body = caps.get(1).unwrap().as_str();
            return body
                .split(',')
                .map(|p| p.trim())
                .filter(|p| !p.is_empty())
                .map(|p| {
                    if let Some(at) = p.rfind('@') {
                        if at > 0 {
                            return Technique {
                                name: p[..at].to_string(),
                                file: Some(p[at + 1..].to_string()),
                            };
                        }
                    }
                    Technique { name: p.to_string(), file: None }
                })
                .collect();
        }
    }
    vec![]
}

fn effect_table() -> Vec<(regex::Regex, &'static str, &'static str)> {
    let entries: Vec<(&str, &str, &str)> = vec![
        (r"(?i)launchpad|uimask|letterbox|depth.?to|displaydepth", "", ""),
        (r"(?i)rtgi|turbogi|specgi|radiantgi|ssgi|\bgi\b", "全局光照", "Chiếu sáng toàn cục"),
        (r"(?i)mxao|ssao|gtao|hbao|ambientocclusion", "环境光遮蔽", "Đổ bóng tiếp xúc"),
        (r"(?i)ssr|reflection", "屏幕反射", "Phản chiếu trên màn hình"),
        (r"(?i)dof|bokeh", "景深", "Độ sâu trường ảnh"),
        (r"(?i)relight|ambientlight", "重打光", "Chỉnh sáng"),
        (r"(?i)bloom|glow", "泛光", "Quầng sáng"),
        (r"(?i)hdr", "HDR", "HDR"),
        (r"(?i)sharpen|\bcas\b|clarity|lumasharpen", "锐化", "Tăng nét"),
        (r"(?i)lut|grade|lightroom|curves|levels|prod80|chromaticity|contrast|vibrance|tonemap|exposure|daltonize|color", "调色", "Chỉnh màu"),
        (r"(?i)aa\b|antialias|fxaa|smaa|tfaa|taa", "抗锯齿", "Khử răng cưa"),
        (r"(?i)fog|haze", "雾效", "Sương mù"),
        (r"(?i)denoise|deband|blur", "柔化降噪", "Làm mịn"),
    ];
    entries
        .into_iter()
        .filter_map(|(pat, zh, en)| regex::Regex::new(pat).ok().map(|r| (r, zh, en)))
        .collect()
}

fn analyze(techs: &[Technique]) -> (Vec<Value>, i64) {
    let table = effect_table();
    let skip_re = &table[0].0;
    let heavy_re = regex::Regex::new(r"(?i)mxao|ssao|gtao|hbao|ambientocclusion|ssr|reflection|relight|dof|bokeh").unwrap();
    let gi_re = regex::Regex::new(r"(?i)rtgi|turbogi|specgi|radiantgi|ssgi|immerse.*gi").unwrap();
    let mut effects: Vec<Value> = vec![];
    for t in techs {
        for (re, zh, en) in &table {
            if re.is_match(&t.name) {
                if !zh.is_empty() && !effects.iter().any(|e| e.get("zh").and_then(|v| v.as_str()) == Some(zh)) {
                    effects.push(json!({"zh": zh, "en": en}));
                }
                break;
            }
        }
    }
    let mut total = 0f64;
    for t in techs {
        if skip_re.is_match(&t.name) {
            total += 0.0;
        } else if heavy_re.is_match(&t.name) {
            total += 1.0;
        } else {
            total += 0.25;
        }
    }
    let cost = if techs.iter().any(|t| gi_re.is_match(&t.name)) || total >= 3.0 {
        3
    } else if total >= 1.5 {
        2
    } else {
        1
    };
    effects.truncate(4);
    (effects, cost)
}

pub struct PackState {
    pub version: String,
    pub edition: Option<String>,
    pub files: Vec<Value>,
    pub root: std::path::PathBuf,
    pub source: String,
}

pub fn library_current(ctx: &Ctx) -> Option<PackState> {
    let dir = ctx.user_data.join("modules").join("silver").join("reshade-filters");
    let v = read_json_file(&dir.join("pack.json"))?;
    let version = v.get("version").and_then(|x| x.as_str())?.to_string();
    let edition = v.get("edition").and_then(|x| x.as_str()).map(|s| s.to_string());
    let files = v.get("files").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if files.is_empty() {
        return None;
    }
    Some(PackState {
        version,
        edition,
        files,
        root: dir.join("files"),
        source: "installed".to_string(),
    })
}

fn user_dir(ctx: &Ctx) -> std::path::PathBuf {
    ctx.user_data.join("modules").join("silver").join("reshade-filters-user")
}

fn walk_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    const MAX_DEPTH: usize = 32;
    const MAX_ENTRIES: usize = 20_000;
    if crate::mods::is_reparse_point(dir) {
        return vec![];
    }
    let mut out = vec![];
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((d, depth)) = stack.pop() {
        if visited >= MAX_ENTRIES {
            break;
        }
        if let Ok(rd) = std::fs::read_dir(&d) {
            for ent in rd.flatten() {
                visited += 1;
                if visited > MAX_ENTRIES {
                    break;
                }
                let p = ent.path();
                let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
                if meta.file_type().is_symlink() || crate::mods::is_reparse_point(&p) {
                    continue;
                }
                if meta.is_dir() {
                    if depth < MAX_DEPTH {
                        stack.push((p, depth + 1));
                    }
                } else if meta.is_file() {
                    out.push(p);
                }
            }
        }
    }
    out
}

fn user_shader_names(ctx: &Ctx) -> std::collections::HashSet<String> {
    walk_files(&user_dir(ctx).join("Shaders"))
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .collect()
}

fn user_cover(ctx: &Ctx, preset: &str) -> Option<std::path::PathBuf> {
    for ext in [".webp", ".png", ".jpg"] {
        let p = user_dir(ctx).join("Covers").join(format!("{}{}", ct(preset), ext));
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn user_preset_files(ctx: &Ctx) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(user_dir(ctx).join("Presets"))
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.to_lowercase().ends_with(".ini") {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn read_game_state(bin: &std::path::Path) -> Option<Value> {
    read_json_file(&bin.join(FA).join(NI)).filter(|v| v.get("schemaVersion").and_then(|x| x.as_i64()) == Some(1))
}

fn current_preset(bin: &std::path::Path) -> Option<String> {
    let txt = std::fs::read_to_string(bin.join("ReShade.ini")).ok()?;
    let raw = ha(&txt, "GENERAL", "PresetPath")?;
    preset_rel(bin, &raw)
}

fn preset_rel(bin: &std::path::Path, raw: &str) -> Option<String> {
    let e = raw.trim().replace('/', "\\");
    if e.is_empty() {
        return None;
    }
    let lower = e.to_lowercase();
    let n = bin.to_string_lossy().replace('/', "\\");
    let n = n.trim_end_matches('\\');
    for prefix in [
        format!(".\\{}\\Presets\\", FA),
        format!("{}\\Presets\\", FA),
        format!("{}\\{}\\Presets\\", n, FA),
    ] {
        if lower.starts_with(&prefix.to_lowercase()) {
            return Some(e[prefix.len()..].replace('\\', "/"));
        }
    }
    None
}

fn signature_ok(reshade_ini: &str) -> bool {
    let pairs = [
        ("EffectSearchPaths", format!(".\\{}\\Shaders\\**", FA)),
        ("TextureSearchPaths", format!(".\\{}\\Textures\\**", FA)),
    ];
    pairs.iter().all(|(key, expect)| {
        let val = ha(reshade_ini, "GENERAL", key).unwrap_or_default();
        let first = val.split(',').next().unwrap_or("").trim();
        first.to_lowercase() == expect.to_lowercase()
    })
}

fn synced(pack: &PackState, state: &Value) -> bool {
    if state.get("version").and_then(|v| v.as_str()) != Some(pack.version.as_str()) {
        return false;
    }
    let files = state.get("files").and_then(|v| v.as_object());
    let Some(state_files) = files else { return false };
    let mut pack_names: std::collections::HashSet<String> = std::collections::HashSet::new();
    for f in &pack.files {
        let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if !(name.starts_with("Presets/") || name.starts_with("Shaders/") || name.starts_with("Textures/")) {
            continue;
        }
        pack_names.insert(name.to_string());
        let sha = f.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
        let in_state = state_files.get(name).and_then(|v| v.as_str());
        match in_state {
            None => return false,
            Some(sv) => {
                if !name.starts_with("Presets/") && sv != sha {
                    return false;
                }
            }
        }
    }
    for key in state_files.keys() {
        if (key.starts_with("Shaders/") || key.starts_with("Textures/")) && !pack_names.contains(key) {
            return false;
        }
    }
    true
}

pub fn filters_status(ctx: &Ctx) -> Value {
    let pack = library_current(ctx);
    let bin = ctx.bin_dir();
    let game_state = bin.as_ref().and_then(|b| read_game_state(b));
    let mut pack_shaders: std::collections::HashSet<String> = std::collections::HashSet::new();
    if let Some(p) = &pack {
        for f in &p.files {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.starts_with("Shaders/") {
                let base = name.rsplit('/').next().unwrap_or(name).to_lowercase();
                pack_shaders.insert(base);
            }
        }
    }
    let user_shaders = user_shader_names(ctx);
    let meta: Option<Value> = pack.as_ref().and_then(|p| {
        if p.files.iter().any(|f| f.get("name").and_then(|v| v.as_str()) == Some("filters.json")) {
            read_json_file(&p.root.join("filters.json"))
        } else {
            None
        }
    });
    let previews: std::collections::HashSet<String> = pack
        .as_ref()
        .map(|p| {
            p.files
                .iter()
                .filter_map(|f| f.get("name").and_then(|v| v.as_str()))
                .filter(|n| n.starts_with("Previews/"))
                .map(|n| {
                    let stripped = &n[9..];
                    let noext = match stripped.rfind('.') {
                        Some(pos) => &stripped[..pos],
                        None => stripped,
                    };
                    noext.to_lowercase()
                })
                .collect()
        })
        .unwrap_or_default();
    let empty_meta = json!({});
    let presets_meta = meta.as_ref().and_then(|m| m.get("presets")).unwrap_or(&empty_meta);

    let build_entry = |u: &str, fpath: &std::path::Path, source: &str| -> Option<Value> {
        let text = std::fs::read_to_string(fpath).ok()?;
        let techs = parse_techniques(&text);
        if techs.is_empty() && source == "pack" {
            return None;
        }
        let (effects, cost) = analyze(&techs);
        let mut missing: Vec<String> = vec![];
        for t in &techs {
            if let Some(f) = &t.file {
                let low = f.to_lowercase();
                if !pack_shaders.contains(&low) && !user_shaders.contains(&low) && !missing.iter().any(|m| m == f) {
                    missing.push(f.clone());
                }
            }
        }
        let x = if source == "pack" { presets_meta.get(u) } else { None };
        let preview = (source == "pack" && previews.contains(&ct(u).to_lowercase())) || user_cover(ctx, u).is_some();
        let mut modified = false;
        if source == "pack" {
            if let (Some(b), Some(gs)) = (&bin, &game_state) {
                let key = format!("Presets/{}", u);
                if gs.get("files").and_then(|f| f.get(&key)).is_some() {
                    let disk = sha256_file(&b.join(FA).join("Presets").join(u));
                    let recorded = gs.get("files").and_then(|f| f.get(&key)).and_then(|v| v.as_str()).unwrap_or("");
                    modified = !disk.is_empty() && disk != recorded;
                }
            }
        }
        let mut o = Map::new();
        o.insert("file".into(), json!(u));
        o.insert("name".into(), json!(qi(u)));
        if let Some(x) = x {
            if let Some(t) = x.get("title") {
                o.insert("title".into(), t.clone());
            }
        }
        o.insert("source".into(), json!(source));
        if let Some(x) = x {
            if let Some(s) = x.get("scene") {
                o.insert("scene".into(), s.clone());
            }
        }
        o.insert("tags".into(), x.and_then(|v| v.get("tags")).cloned().unwrap_or_else(|| json!([])));
        o.insert("effects".into(), json!(effects));
        o.insert("cost".into(), json!(cost));
        o.insert("missing".into(), json!(missing));
        o.insert("preview".into(), json!(preview));
        if let Some(x) = x {
            if let Some(note) = x.get("note").and_then(|v| v.as_str()) {
                let en = x.get("noteEn").and_then(|v| v.as_str()).unwrap_or(note);
                o.insert("note".into(), json!({"zh": note, "en": en}));
            }
        }
        if modified {
            o.insert("modified".into(), json!(true));
        }
        Some(Value::Object(o))
    };

    let mut entries: Vec<Value> = vec![];
    if let Some(p) = &pack {
        let mut pack_presets: Vec<&Value> = p
            .files
            .iter()
            .filter(|f| {
                let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let re = regex::Regex::new(r"(?i)^Presets/[^/]+\.ini$").unwrap();
                re.is_match(name) && !name[8..].eq_ignore_ascii_case(JA)
            })
            .collect();
        let order_of = |f: &Value| -> f64 {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            presets_meta
                .get(&name[8..])
                .and_then(|m| m.get("order"))
                .and_then(|v| v.as_f64())
                .unwrap_or(1000.0)
        };
        pack_presets.sort_by(|a, b| {
            let oa = order_of(a);
            let ob = order_of(b);
            oa.partial_cmp(&ob).unwrap_or(std::cmp::Ordering::Equal).then_with(|| {
                let na = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let nb = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
                na.cmp(nb)
            })
        });
        for f in pack_presets {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let u = &name[8..];
            let fpath = p.root.join("Presets").join(u);
            if let Some(e) = build_entry(u, &fpath, "pack") {
                entries.push(e);
            }
        }
    }
    for u in user_preset_files(ctx) {
        let uname = format!("User/{}", u);
        let fpath = user_dir(ctx).join("Presets").join(&u);
        if let Some(e) = build_entry(&uname, &fpath, "user") {
            entries.push(e);
        }
    }

    let mut shader_count = 0i64;
    let mut texture_count = 0i64;
    let mut total_size = 0i64;
    if let Some(p) = &pack {
        for f in &p.files {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let size = f.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
            total_size += size;
            if name.starts_with("Shaders/") && name.to_lowercase().ends_with(".fx") {
                shader_count += 1;
            } else if name.starts_with("Textures/") {
                texture_count += 1;
            }
        }
    }

    let reshade = bin.as_ref().map(|b| b.join("ReShade.ini").exists()).unwrap_or(false);
    let running = crate::game::game_running();
    let sig_ok = if reshade {
        bin.as_ref()
            .and_then(|b| std::fs::read_to_string(b.join("ReShade.ini")).ok())
            .map(|txt| signature_ok(&txt))
            .unwrap_or(false)
    } else {
        true
    };

    let mut out = Map::new();
    if let Some(p) = &pack {
        let preset_count = entries.iter().filter(|e| e.get("source").and_then(|v| v.as_str()) == Some("pack")).count();
        out.insert(
            "pack".into(),
            json!({
                "version": p.version,
                "presets": preset_count,
                "shaders": shader_count,
                "textures": texture_count,
                "size": total_size,
                "source": p.source,
            }),
        );
    }
    out.insert("game".into(), json!(bin.is_some()));
    out.insert("reshade".into(), json!(reshade));
    if let Some(gs) = &game_state {
        if let Some(v) = gs.get("version").and_then(|v| v.as_str()) {
            if sig_ok {
                out.insert("inGame".into(), json!(v));
            }
        }
    }
    if pack.is_some() && bin.is_some() {
        let sy = game_state.as_ref().map(|gs| sig_ok && synced(pack.as_ref().unwrap(), gs)).unwrap_or(false);
        out.insert("synced".into(), json!(sy));
    }
    if let Some(b) = &bin {
        if let Some(cur) = current_preset(b) {
            out.insert("active".into(), json!(cur));
        }
    }
    out.insert("running".into(), json!(running));
    out.insert("presets".into(), json!(entries));
    if let Some(m) = &meta {
        if let Some(tn) = m.get("tagNames") {
            out.insert("tagNames".into(), tn.clone());
        }
    }
    out.insert("userDir".into(), json!(user_dir(ctx).to_string_lossy().replace('/', "\\")));
    Value::Object(out)
}

fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("webp") => "image/webp",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("bmp") => "image/bmp",
        _ => "image/webp",
    }
}

pub fn filters_previews(ctx: &Ctx) -> Value {
    let status = filters_status(ctx);
    let pack = library_current(ctx);
    let mut preview_files: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    if let Some(p) = &pack {
        for f in &p.files {
            let name = f.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let size = f.get("size").and_then(|v| v.as_i64()).unwrap_or(0);
            if name.starts_with("Previews/") && size <= LO as i64 && size >= 0 {
                let stripped = &name[9..];
                let noext = match stripped.rfind('.') {
                    Some(pos) => &stripped[..pos],
                    None => stripped,
                };
                preview_files.insert(noext.to_lowercase(), name.to_string());
            }
        }
    }
    let mut out = Map::new();
    let mut grab = |s: &str, is_pack: bool| {
        let cover = user_cover(ctx, s);
        let pack_path = if is_pack && cover.is_none() {
            preview_files.get(&ct(s).to_lowercase()).and_then(|rel| pack.as_ref().map(|p| p.root.join(rel)))
        } else {
            None
        };
        let path = cover.or(pack_path);
        let Some(path) = path else { return };
        let Ok(data) = std::fs::read(&path) else { return };
        if data.len() as u64 > LO {
            return;
        }
        let url = format!("data:{};base64,{}", mime_for(&path), b64encode(&data));
        out.insert(s.to_string(), json!(url));
    };
    if let Some(presets) = status.get("presets").and_then(|v| v.as_array()) {
        for p in presets {
            let file = p.get("file").and_then(|v| v.as_str()).unwrap_or("");
            let is_pack = p.get("source").and_then(|v| v.as_str()) == Some("pack");
            grab(file, is_pack);
            grab(&ur(file), is_pack);
            grab(&gd(file), is_pack);
            grab(&wd(file), is_pack);
        }
    }
    grab(JA, true);
    grab(&ur(JA), true);
    Value::Object(out)
}
