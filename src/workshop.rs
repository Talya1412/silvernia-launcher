use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const TRANSLATE_BASE: &str =
    "https://translate.googleapis.com/translate_a/single?client=gtx&tl=vi&dt=t";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) SilverPalaceToolbox/1.7.4";

#[derive(Debug, Clone, Deserialize)]
pub struct TranslateReqItem {
    pub id: u64,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub desc_en: String,
    #[serde(default)]
    pub variant: String,
    #[serde(default)]
    pub collection: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TranslatedEntry {
    pub sig: String,
    #[serde(rename = "nameVi")]
    pub name_vi: String,
    #[serde(rename = "descVi")]
    pub desc_vi: String,
    #[serde(rename = "variantVi", default)]
    pub variant_vi: String,
    #[serde(rename = "collectionVi", default)]
    pub collection_vi: String,
}

#[derive(Debug, Serialize)]
pub struct DownloadResult {
    pub ok: bool,
    #[serde(rename = "filePath")]
    pub file_path: String,
    #[serde(rename = "fileName")]
    pub file_name: String,
    #[serde(rename = "fileSize")]
    pub file_size: u64,
    #[serde(rename = "coverPath")]
    pub cover_path: Option<String>,
    #[serde(rename = "gbModId")]
    pub gb_mod_id: u64,
    #[serde(rename = "gbFile")]
    pub gb_file: String,
}

fn build_agent(timeout_secs: u64) -> ureq::Agent {
    let cfg = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .user_agent(USER_AGENT)
        .build();
    ureq::Agent::new_with_config(cfg)
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "%{:02X}", b);
            }
        }
    }
    out
}

fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn google_translate_vi(agent: &ureq::Agent, text: &str, sl: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let url = format!("{}&sl={}&q={}", TRANSLATE_BASE, sl, percent_encode(trimmed));
    let mut resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Translate HTTP failed: {}", e))?;
    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid translate JSON: {}", e))?;

    let mut acc = String::new();
    if let Some(arr) = val.get(0).and_then(|v| v.as_array()) {
        for seg in arr {
            if let Some(s) = seg.get(0).and_then(|x| x.as_str()) {
                acc.push_str(s);
            }
        }
    }
    Ok(clean_vi_terms(&acc))
}

fn clean_vi_terms(s: &str) -> String {
    let mut out = s.trim().to_string();
    // Preserve Silver Palace proper names & mod framework terminology
    for (from, to) in [
        ("Tác giả:", "Tác giả:"),
        ("作者：", "Tác giả: "),
        ("原址：", "Nguồn gốc: "),
        ("Cô bé Lọ Lem", "Cinderella"),
        ("Lọ Lem", "Cinderella"),
        ("Nữ chính -", "Munin -"),
        ("Nhân vật chính -", "Munin -"),
        ("Nội dung địa phương Sp", "SpLocalContent"),
        ("Hào quang Mod", "Aurora Mod"),
        ("Mod Hào quang", "Aurora Mod"),
    ] {
        if out.contains(from) {
            out = out.replace(from, to);
        }
    }
    out
}

fn item_sig(it: &TranslateReqItem) -> String {
    format!("{}|{}|{}", it.updated_at, it.name, it.name_en)
}

fn pick_src_title(it: &TranslateReqItem) -> String {
    let en = it.name_en.trim();
    if !en.is_empty() {
        en.to_string()
    } else {
        it.name.trim().to_string()
    }
}

fn pick_src_desc(it: &TranslateReqItem) -> String {
    let en = it.desc_en.trim();
    if !en.is_empty() {
        en.to_string()
    } else {
        it.desc.trim().to_string()
    }
}

/// Translate a single mod item cleanly (used as fallback if batch splitting mismatches).
fn translate_single_item(agent: &ureq::Agent, it: &TranslateReqItem) -> TranslatedEntry {
    let tr = |txt: &str| -> String {
        let t = txt.trim();
        if t.is_empty() {
            return String::new();
        }
        let sl = if has_cjk(t) { "zh-CN" } else { "en" };
        google_translate_vi(agent, t, sl).unwrap_or_else(|_| t.to_string())
    };
    TranslatedEntry {
        sig: item_sig(it),
        name_vi: tr(&pick_src_title(it)),
        desc_vi: tr(&pick_src_desc(it)),
        variant_vi: tr(&it.variant),
        collection_vi: tr(&it.collection),
    }
}

/// Batch-translate a list of same-language strings via numbered markers `[9001]`, `[9002]`, ...
fn translate_batch_lang(agent: &ureq::Agent, texts: &[String], sl: &str) -> Vec<String> {
    let mut out = texts.to_vec();
    let mut i = 0usize;
    while i < texts.len() {
        let mut end = i;
        let mut chars = 0usize;
        while end < texts.len() && (end - i) < 18 {
            let len = texts[end].len() + 12;
            if end > i && chars + len > 2800 {
                break;
            }
            chars += len;
            end += 1;
        }
        let slice = &texts[i..end];
        let mut payload = String::new();
        for (k, s) in slice.iter().enumerate() {
            if k > 0 {
                payload.push('\n');
            }
            payload.push_str(&format!("[{}]\n{}", 9001 + k, s));
        }
        let mut ok = false;
        if let Ok(joined) = google_translate_vi(agent, &payload, sl) {
            let mut pos: Vec<(usize, usize)> = Vec::with_capacity(slice.len());
            let mut cursor = 0usize;
            let mut all = true;
            for k in 0..slice.len() {
                let marker = format!("[{}]", 9001 + k);
                if let Some(rel) = joined[cursor..].find(&marker) {
                    let s_pos = cursor + rel;
                    let e_pos = s_pos + marker.len();
                    pos.push((s_pos, e_pos));
                    cursor = e_pos;
                } else {
                    all = false;
                    break;
                }
            }
            if all && pos.len() == slice.len() {
                for k in 0..slice.len() {
                    let vs = pos[k].1;
                    let ve = if k + 1 < pos.len() { pos[k + 1].0 } else { joined.len() };
                    out[i + k] = clean_vi_terms(joined[vs..ve].trim());
                }
                ok = true;
            }
        }
        if !ok {
            for k in 0..slice.len() {
                if let Ok(t) = google_translate_vi(agent, &slice[k], sl) {
                    out[i + k] = t;
                }
            }
        }
        i = end;
    }
    out
}

/// Batch-translate Workshop mod entries into Vietnamese with persistent disk caching.
pub fn translate_workshop(input_path: &Path, cache_path: &Path, force: bool) -> Result<String, String> {
    let raw_req = fs::read_to_string(input_path)
        .map_err(|e| format!("Failed reading translate input: {}", e))?;
    let items: Vec<TranslateReqItem> =
        serde_json::from_str(&raw_req).map_err(|e| format!("Invalid translate input JSON: {}", e))?;

    let mut cache: HashMap<String, TranslatedEntry> = if cache_path.is_file() {
        fs::read_to_string(cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        HashMap::new()
    };

    let mut pending: Vec<&TranslateReqItem> = Vec::new();
    for it in &items {
        let key = it.id.to_string();
        let sig = item_sig(it);
        let hit = !force
            && cache
                .get(&key)
                .map(|c| c.sig == sig && !c.name_vi.is_empty())
                .unwrap_or(false);
        if !hit {
            pending.push(it);
        }
    }

    if !pending.is_empty() {
        let agent = build_agent(15);
        // Split non-empty fields strictly by source language (en vs zh-CN) so Google Translate
        // translates both English titles/descriptions and Chinese variant/collection names cleanly!
        let mut en_refs: Vec<(usize, u8)> = Vec::new();
        let mut en_texts: Vec<String> = Vec::new();
        let mut zh_refs: Vec<(usize, u8)> = Vec::new();
        let mut zh_texts: Vec<String> = Vec::new();

        for (pi, it) in pending.iter().enumerate() {
            for (fk, txt) in [
                (0u8, pick_src_title(it)),
                (1u8, pick_src_desc(it)),
                (2u8, it.variant.trim().to_string()),
                (3u8, it.collection.trim().to_string()),
            ] {
                if txt.is_empty() {
                    continue;
                }
                if has_cjk(&txt) {
                    zh_refs.push((pi, fk));
                    zh_texts.push(txt);
                } else {
                    en_refs.push((pi, fk));
                    en_texts.push(txt);
                }
            }
        }

        let en_done = if !en_texts.is_empty() {
            translate_batch_lang(&agent, &en_texts, "en")
        } else {
            Vec::new()
        };
        let zh_done = if !zh_texts.is_empty() {
            translate_batch_lang(&agent, &zh_texts, "zh-CN")
        } else {
            Vec::new()
        };

        let mut entries: Vec<TranslatedEntry> = pending
            .iter()
            .map(|it| TranslatedEntry {
                sig: item_sig(it),
                ..Default::default()
            })
            .collect();

        for ((pi, fk), val) in en_refs.into_iter().zip(en_done.into_iter()) {
            match fk {
                0 => entries[pi].name_vi = val,
                1 => entries[pi].desc_vi = val,
                2 => entries[pi].variant_vi = val,
                3 => entries[pi].collection_vi = val,
                _ => {}
            }
        }
        for ((pi, fk), val) in zh_refs.into_iter().zip(zh_done.into_iter()) {
            match fk {
                0 => entries[pi].name_vi = val,
                1 => entries[pi].desc_vi = val,
                2 => entries[pi].variant_vi = val,
                3 => entries[pi].collection_vi = val,
                _ => {}
            }
        }

        for (pi, it) in pending.iter().enumerate() {
            if entries[pi].name_vi.is_empty() {
                entries[pi] = translate_single_item(&agent, it);
            }
            if !entries[pi].name_vi.is_empty() {
                cache.insert(it.id.to_string(), entries[pi].clone());
            }
        }

        // Persist cache atomically
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = cache_path.with_extension("json.tmp");
        if let Ok(serialized) = serde_json::to_string_pretty(&cache) {
            if fs::write(&tmp, serialized).is_ok() {
                let _ = fs::rename(&tmp, cache_path);
            }
        }
    }

    // Output subset matching requested items
    let mut out_map: HashMap<String, TranslatedEntry> = HashMap::new();
    for it in &items {
        let key = it.id.to_string();
        if let Some(entry) = cache.get(&key) {
            out_map.insert(key, entry.clone());
        }
    }
    serde_json::to_string(&out_map).map_err(|e| e.to_string())
}

pub fn extract_gamebanana_mod_id(url_or_text: &str) -> Option<u64> {
    let lower = url_or_text.to_ascii_lowercase();
    let idx = lower.find("gamebanana.com/mods/")?;
    let rest = &url_or_text[idx + "gamebanana.com/mods/".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u64>().ok()
    }
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            c if c.is_control() => ' ',
            _ => c,
        })
        .collect();
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(|c| c == '.' || c == ' ');
    let limited: String = trimmed.chars().take(72).collect();
    let final_s = limited.trim().trim_end_matches('.');
    if final_s.is_empty() {
        "SilverPalaceMod".to_string()
    } else {
        final_s.to_string()
    }
}

fn tokenize_ascii(s: &str) -> HashSet<String> {
    s.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 2)
        .map(|w| w.to_string())
        .collect()
}

#[derive(Debug, Deserialize)]
struct GbFile {
    #[serde(rename = "_sFile", default)]
    file: String,
    #[serde(rename = "_nFilesize", default)]
    size: u64,
    #[serde(rename = "_sDownloadUrl", default)]
    url: String,
    #[serde(rename = "_sDescription", default)]
    desc: String,
    #[serde(rename = "_bIsArchived", default)]
    archived: bool,
}

#[derive(Debug, Deserialize)]
struct GbProfile {
    #[serde(rename = "_aFiles", default)]
    files: Vec<GbFile>,
}

fn archive_ext(file_name: &str) -> Option<&'static str> {
    let lower = file_name.to_ascii_lowercase();
    if lower.ends_with(".zip") {
        Some("zip")
    } else if lower.ends_with(".7z") {
        Some("7z")
    } else if lower.ends_with(".rar") {
        Some("rar")
    } else if lower.ends_with(".pak") {
        Some("pak")
    } else {
        None
    }
}

fn pick_best_gb_file<'a>(
    files: &'a [GbFile],
    expected_size: u64,
    title: &str,
    variant: &str,
) -> Option<&'a GbFile> {
    let candidates: Vec<&GbFile> = files
        .iter()
        .filter(|f| !f.url.is_empty() && !f.archived && archive_ext(&f.file).is_some())
        .collect();
    if candidates.is_empty() {
        return files
            .iter()
            .find(|f| !f.url.is_empty() && archive_ext(&f.file).is_some());
    }
    if candidates.len() == 1 {
        return Some(candidates[0]);
    }

    let hint_tokens = tokenize_ascii(&format!("{} {}", title, variant));
    let mut best = candidates[0];
    let mut best_score: i64 = i64::MIN;

    for (idx, f) in candidates.iter().enumerate() {
        let mut score: i64 = 0;
        // Prefer closest file size match to Modulus metadata
        if expected_size > 0 && f.size > 0 {
            let diff = f.size.abs_diff(expected_size) as f64;
            let ratio = diff / (expected_size.max(1) as f64);
            if ratio <= 0.05 {
                score += 120;
            } else if ratio <= 0.15 {
                score += 80;
            } else if ratio <= 0.35 {
                score += 30;
            }
        }
        // Token overlap with filename + description
        let f_toks = tokenize_ascii(&format!("{} {}", f.file, f.desc));
        let overlap = hint_tokens.intersection(&f_toks).count() as i64;
        score += overlap * 15;
        // Slight tie-breaker toward first (primary) file
        if idx == 0 {
            score += 2;
        }
        if score > best_score {
            best_score = score;
            best = f;
        }
    }
    Some(best)
}

fn stream_download(agent: &ureq::Agent, url: &str, dst: &Path) -> Result<u64, String> {
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("Download failed ({}): {}", url, e))?;
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ct.contains("text/html") {
        return Err("Remote host returned an HTML page instead of a mod file.".into());
    }
    let tmp = dst.with_extension("part");
    let mut reader = resp.into_body().into_reader();
    let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 65536];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        total += n as u64;
    }
    drop(out);
    if total < 64 {
        let _ = fs::remove_file(&tmp);
        return Err("Downloaded file was unexpectedly empty.".into());
    }
    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    fs::rename(&tmp, dst).map_err(|e| e.to_string())?;
    Ok(total)
}

pub fn download_workshop_mod(
    gb_url: &str,
    title: &str,
    variant: &str,
    expected_size: u64,
    image_url: Option<&str>,
    out_dir: &Path,
) -> Result<String, String> {
    let gb_id = extract_gamebanana_mod_id(gb_url)
        .ok_or_else(|| "No public GameBanana download link found for this mod.".to_string())?;

    let agent = build_agent(120);
    let profile_url = format!("https://gamebanana.com/apiv11/Mod/{}/ProfilePage", gb_id);
    let mut resp = agent
        .get(&profile_url)
        .call()
        .map_err(|e| format!("Failed reaching GameBanana API (mod {}): {}", gb_id, e))?;
    let profile: GbProfile = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Invalid GameBanana API JSON: {}", e))?;

    let picked = pick_best_gb_file(&profile.files, expected_size, title, variant)
        .ok_or_else(|| format!("GameBanana mod {} has no downloadable archive file.", gb_id))?;
    let ext = archive_ext(&picked.file).unwrap_or("zip");

    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let stem = sanitize_filename(title);
    let file_name = format!("{}.{}", stem, ext);
    let dst = out_dir.join(&file_name);

    let size = stream_download(&agent, &picked.url, &dst)?;

    // Optional cover image download for Mod Library thumbnail
    let mut cover_path: Option<String> = None;
    if let Some(img) = image_url.filter(|s| s.starts_with("http://") || s.starts_with("https://")) {
        let img_ext = if img.to_ascii_lowercase().contains(".png") {
            "png"
        } else if img.to_ascii_lowercase().contains(".webp") {
            "webp"
        } else {
            "jpg"
        };
        let cover_dst: PathBuf = out_dir.join(format!("{}.cover.{}", stem, img_ext));
        if stream_download(&agent, img, &cover_dst).is_ok() {
            cover_path = Some(cover_dst.to_string_lossy().to_string());
        }
    }

    let result = DownloadResult {
        ok: true,
        file_path: dst.to_string_lossy().to_string(),
        file_name,
        file_size: size,
        cover_path,
        gb_mod_id: gb_id,
        gb_file: picked.file.clone(),
    };
    serde_json::to_string(&result).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_gamebanana_id() {
        assert_eq!(
            extract_gamebanana_mod_id("原址：https://gamebanana.com/mods/760151\nhello"),
            Some(760151)
        );
        assert_eq!(extract_gamebanana_mod_id("https://pan.quark.cn/s/abc"), None);
    }

    #[test]
    fn sanitizes_filename_cleanly() {
        assert_eq!(
            sanitize_filename("Cinderella: Gothic / Thicc? *Body*..."),
            "Cinderella Gothic Thicc Body"
        );
    }

    #[test]
    fn picks_closest_size_and_variant_file() {
        let files = vec![
            GbFile {
                file: "gothic_standard.zip".into(),
                size: 10_000_000,
                url: "https://gamebanana.com/dl/1".into(),
                desc: "Standard body".into(),
                archived: false,
            },
            GbFile {
                file: "gothic_thicc.zip".into(),
                size: 12_300_000,
                url: "https://gamebanana.com/dl/2".into(),
                desc: "Thicc body".into(),
                archived: false,
            },
        ];
        let picked = pick_best_gb_file(&files, 12_299_852, "Cinderella Gothic", "Thicc Body").unwrap();
        assert_eq!(picked.file, "gothic_thicc.zip");
    }
}
