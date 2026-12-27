mod chunks;

use regex::Regex;
use serde_json::{json, Value};
use std::sync::Mutex;

static CACHE: Mutex<Option<std::collections::HashMap<String, String>>> = Mutex::new(None);

fn cache_get(k: &str) -> Option<String> {
    CACHE.lock().ok()?.as_ref()?.get(k).cloned()
}
fn cache_put(k: String, v: String) {
    if let Ok(mut g) = CACHE.lock() {
        g.get_or_insert_with(std::collections::HashMap::new).insert(k, v);
    }
}

/// Electron `_uxTrCache.clear()`: dropping a key change invalidates every cached
/// translation (the Gemini provider answer depends on the key).
pub fn clear_cache() {
    if let Ok(mut g) = CACHE.lock() {
        if let Some(m) = g.as_mut() {
            m.clear();
        }
    }
}

fn pre_norm(s: &str) -> String {
    let rules: &[(&str, &str)] = &[
        (r"____+", " - "),
        (r"(?i)(?-u:\b)stock[- ]bust(?-u:\b)", "default bust size"),
        (r"(?i)(?-u:\b)thicc[- ]body(?-u:\b)", "curvier body"),
        (r"(?i)(?-u:\b)Bedroom Eyes(?-u:\b)", "alluring sleepy eyes"),
        (r"(?i)(?-u:\b)Keybind Unlocker(?-u:\b)", "hotkey unlocker"),
        (r"(?i)(?-u:\b)Treasure Highlight(?-u:\b)", "treasure radar"),
        (r"(?i)(?-u:\b)pure PAK(?-u:\b)", "standalone PAK file"),
        (r"(?i)(?-u:\b)body mesh(?-u:\b)", "character 3D mesh"),
        (r"(?i)(?-u:\b)triangles(?-u:\b)", "polygons"),
        (r"(?i)(?-u:\b)retexture(?-u:\b)", "recolor textures"),
        (r"(?i)(?-u:\b)minimap(?-u:\b)", "mini-map"),
        (r"(?i)(?-u:\b)Hot Spring(?-u:\b)", "onsen bath"),
        (r"(?i)(?-u:\b)Battle Damage(?-u:\b)", "battle-worn outfit"),
        (r"(?i)(?-u:\b)Braless(?-u:\b)", "no bra"),
        (r"(?i)(?-u:\b)Skirtless(?-u:\b)", "no skirt"),
    ];
    let mut out = s.to_string();
    for (pat, rep) in rules {
        if let Ok(re) = Regex::new(pat) {
            out = re.replace_all(&out, *rep).to_string();
        }
    }
    out
}

fn post_vi(s: &str) -> String {
    let rules: &[(&str, &str)] = &[
        (r"(?i)Danh mục:\s*Da(?-u:\b)", "Danh mục: Trang phục"),
        (r"(?i)Thể loại:\s*Trò chơi(?-u:\b)", "Danh mục: Lối chơi"),
        (r"(?i)Khác/Khác", "Khác"),
        (r"(?i)(?-u:\b)Mắt phòng ngủ(?-u:\b)", "Mắt quyến rũ"),
        (r"(?i)(?-u:\b)trình mở khóa liên kết phím(?-u:\b)", "Mở khóa gán phím"),
        (r"(?i)(?-u:\b)hình tam giác(?-u:\b)", "đa giác"),
        (r"(?i)(?-u:\b)lưới cơ thể(?-u:\b)", "mô hình cơ thể"),
        (r"(?i)(?-u:\b)bản đồ nhỏ(?-u:\b)", "minimap"),
        (r"(?i)(?-u:\b)định dạng PAK thuần túy(?-u:\b)", "tệp PAK thuần"),
        (r"(?i)(?-u:\b)không có áo ngực(?-u:\b)", "không áo lót"),
        (r"(?i)(?-u:\b)Cởi váy(?-u:\b)", "Bỏ váy"),
        (r"(?-u:\b)Muning(?-u:\b)", "Munin"),
        (r"(?i)(?-u:\b)Máy Nước Nóng(?-u:\b)", "Suối nước nóng"),
        (r"(?i)(?-u:\b)tập tin(?-u:\b)", "tệp"),
        (r"(?i)(?-u:\b)bộ công cụ(?-u:\b)", "launcher"),
        (r"(?i)(?-u:\b)trò chơi(?-u:\b)", "game"),
        (r"(?i)(?-u:\b)chìa khóa(?-u:\b)", "phím tắt"),
        (r"\s+([,.;:!?])", "$1"),
        (r"[ \t]{2,}", " "),
    ];
    let mut out = s.to_string();
    for (pat, rep) in rules {
        if let Ok(re) = Regex::new(pat) {
            out = re.replace_all(&out, *rep).to_string();
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod protected_match_position_tests {
    use super::{protect, restore};

    #[test]
    fn word_and_shortcut_tokens_use_actual_match_spans() {
        assert_eq!(protect("Overlaying Overlay and plainOverlay then Overlay"), ("Overlaying __SPTK0__ and plainOverlay then __SPTK1__".to_string(), vec!["Overlay".to_string(), "Overlay".to_string()]));
        assert_eq!(protect("MyCtrl+F1 Ctrl+F1 / PreReShade ReShade / Homeward Home"), ("MyCtrl+__SPTK1__ __SPTK0__ / PreReShade __SPTK2__ / Homeward __SPTK3__".to_string(), vec!["Ctrl+F1".to_string(), "F1".to_string(), "ReShade".to_string(), "Home".to_string()]));
    }

    #[test]
    fn author_label_ignores_nonboundary_lookalike() {
        let (out, tokens) = protect("NotAuthor: Nia|Author: Nia");
        assert_eq!(restore(&out, &tokens), "NotAuthor: Nia|Tác giả: Nia");
        assert_eq!(protect("NotAuthor: Nia|Author: Nia"), ("NotAuthor: Nia|Tác giả: __SPTK0__".to_string(), vec!["Nia".to_string()]));
    }

    #[test]
    fn category_label_ignores_nonboundary_lookalike() {
        assert_eq!(protect("RawCategory: UI|Category: UI"), ("RawCategory: UI|Danh mục: Giao diện".to_string(), vec![]));
    }
}

fn protect(s: &str) -> (String, Vec<String>) {
    let mut toks: Vec<String> = Vec::new();
    let mut out = s.to_string();
    if let Ok(re) = Regex::new(r"(?i)(?-u:\b)(Author|Tác giả)\s*[:：]\s*([^|\r\n]{1,64})") {
        out = re.replace_all(&out, |c: &regex::Captures| {
            toks.push(c[2].trim().to_string());
            format!("Tác giả: __SPTK{}__", toks.len() - 1)
        }).into_owned();
    }
    if let Ok(re) = Regex::new(r"(?i)(?-u:\b)Category\s*[:：]\s*(Skins?|Gameplay|Misc/Other|Other/Misc|Misc|Other|UI|GUI|HUD|Tools?|Utilities|Characters?|Textures?|Presets?|ReShade|Shaders?|Audio|Sound|Patches|Fixes)(?-u:\b)") {
        out = re.replace_all(&out, |c: &regex::Captures| {
            let cat = c[1].to_lowercase();
            let vi = if cat.starts_with("skin") {
                "Trang phục"
            } else if cat == "gameplay" {
                "Lối chơi"
            } else if cat == "ui" || cat == "gui" || cat == "hud" {
                "Giao diện"
            } else if cat.starts_with("tool") || cat == "utilities" {
                "Công cụ"
            } else if cat.starts_with("char") {
                "Nhân vật"
            } else if cat.starts_with("tex") {
                "Texture"
            } else if cat == "audio" || cat == "sound" {
                "Âm thanh"
            } else if cat == "patches" || cat == "fixes" {
                "Bản vá"
            } else if cat == "presets" || cat == "reshade" || cat == "shaders" {
                "Cấu hình đồ họa"
            } else {
                "Khác"
            };
            format!("Danh mục: {}", vi)
        }).into_owned();
    }
    if let Ok(re) = Regex::new(r"(?i)(?-u:\b)Source\s*[:：]") {
        out = re.replace_all(&out, "Nguồn:").to_string();
    }
    let tok_patterns = [
        r"https?://\S+",
        r"(?-u:\b)(?:Ctrl|Shift|Alt)\+(?:Ctrl|Shift|Alt\+)*[A-Za-z0-9\[\]\\]+",
        r"(?-u:\b)(?:F(?:1[0-2]|[1-9])|Home|End|Insert|Backspace|Delete|Escape|Anti-Dither|FreeCam|Hot\s?Reload|AutoReload|ReShade|DLSS5|DLSS|MFG|PAK|Mod|Overlay|MuninMenu|BenthamMenu|Bilibili|LuaAppOld|SpLocalContent|GameBanana|Nexus Mods)(?-u:\b)",
    ];
    for pat in tok_patterns {
        if let Ok(re) = Regex::new(pat) {
            out = re.replace_all(&out, |c: &regex::Captures| {
                toks.push(c[0].to_string());
                format!("__SPTK{}__", toks.len() - 1)
            }).into_owned();
        }
    }
    (out, toks)
}

fn restore(s: &str, toks: &[String]) -> String {
    if let Ok(re) = Regex::new(r"(?i)__\s*SPTK\s*(\d+)\s*__") {
        re.replace_all(s, |caps: &regex::Captures| {
            let idx: usize = caps[1].parse().unwrap_or(usize::MAX);
            toks.get(idx).cloned().unwrap_or_else(|| caps[0].to_string())
        })
        .to_string()
    } else {
        s.to_string()
    }
}

fn detect_lang(s: &str) -> &'static str {
    use unicode_normalization::UnicodeNormalization;
    // Match the full Vietnamese alphabet used by the Workshop renderer,
    // including vowels carrying both a vowel mark and a tone mark (e.g. ệ).
    const VI_HINTS: &str = "ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ";
    if s.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)) {
        "zh"
    } else if s.nfc().flat_map(char::to_lowercase).any(|ch| VI_HINTS.contains(ch)) {
        "vi"
    } else {
        "en"
    }
}

#[cfg(test)]
mod language_detection_tests {
    use super::detect_lang;
    use unicode_normalization::UnicodeNormalization;

    #[test]
    fn recognizes_vietnamese_workshop_labels_in_both_normalization_forms() {
        for label in ["Việt", "TIẾNG", "Mẫu", "Hộp", "Bản dịch", "Tệp", "Chức"] {
            assert_eq!(detect_lang(label), "vi", "{label}");
            assert_eq!(detect_lang(&label.nfd().collect::<String>()), "vi", "NFD({label})");
        }
    }

    #[test]
    fn recognizes_all_toned_vietnamese_vowels_in_both_cases() {
        for base in ['a', 'ă', 'â', 'e', 'ê', 'i', 'o', 'ô', 'ơ', 'u', 'ư', 'y'] {
            for tone in ['\u{300}', '\u{301}', '\u{303}', '\u{309}', '\u{323}'] {
                let label = format!("{base}{tone}").nfc().collect::<String>();
                assert_eq!(detect_lang(&label), "vi", "{label}");
                assert_eq!(detect_lang(&label.to_uppercase()), "vi", "{label}");
            }
        }
    }

    #[test]
    fn auto_source_vietnamese_can_use_the_same_language_fast_path() {
        let label = "Việt";
        // Fail locally rather than permit a provider call if the detector regresses.
        assert_eq!(detect_lang(label), "vi");
        let ctx = crate::readers::Ctx { user_data: Default::default(), game: None };
        let got = super::translate_text(&ctx, &[serde_json::json!({
            "text": label, "sourceLang": "auto", "targetLang": "vi"
        })]);
        assert_eq!(got["text"], label);
    }

    #[test]
    fn keeps_existing_english_fallback_and_chinese_precedence() {
        assert_eq!(detect_lang("Workshop mod details"), "en");
        assert_eq!(detect_lang("123 — ..."), "en");
        assert_eq!(detect_lang("打開設定"), "zh");
        assert_eq!(detect_lang("Việt / 中文"), "zh");
    }
}

fn read_gemini_key(ctx: &crate::readers::Ctx) -> String {
    if let Ok(k) = std::env::var("GEMINI_API_KEY") {
        if !k.is_empty() {
            return k.trim().to_string();
        }
    }
    let fp = ctx.user_data.join("gemini-api-key.txt");
    if let Ok(raw) = std::fs::read_to_string(&fp) {
        let raw = raw.trim();
        if raw.is_empty() {
            return String::new();
        }
        if let Some(enc) = raw.strip_prefix("enc:") {
            if let Some(dec) = crate::dpapi::decrypt_base64(enc) {
                let dec = dec.trim().to_string();
                return if dec.len() >= 16 { dec } else { String::new() };
            }
            return String::new();
        }
        return if raw.len() >= 16 { raw.to_string() } else { String::new() };
    }
    String::new()
}

fn gemini_translate(txt: &str, key: &str, tl: &str) -> String {
    // The key is interpolated into the `?key=` query parameter. A key carrying
    // control/whitespace (e.g. corrupted or attacker-planted gemini-api-key.txt)
    // would corrupt the request URL, so reject control/whitespace and oversize keys.
    if key.is_empty()
        || key.len() > 512
        || key.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return String::new();
    }
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-lite:generateContent?key={}",
        urlenc(key)
    );
    let inst = match tl {
        "en" => "Translate the following Markdown release notes or mod text into natural, concise English for gamers. Keep Markdown structure (##, -, **, backticks), proper nouns, usernames, URLs, hotkeys (F1-F12, Alt+O, End...), filenames, and technical terms intact. Return ONLY the translation:\n\n",
        "zh" => "将以下 Markdown 更新日志或 Mod 文本翻译为自然简洁的简体中文。保留 Markdown 结构（##、-、**、反引号）、专有名词、用户名、URL、快捷键、文件名及技术术语。仅返回译文：\n\n",
        _ => "Dịch đoạn sau sang tiếng Việt tự nhiên, súc tích chuẩn cộng đồng mod game. Giữ nguyên tên riêng, username, URL, phím tắt (F1-F12, Alt+O, End...), tên tệp và thuật ngữ như Bikini, Gothic, PAK, ReShade, DLSS5, FreeCam, Anti-Dither, UI, HUD, FPS, UID. Chỉ trả về bản dịch:\n\n",
    };
    let body = json!({
        "contents": [{"parts": [{"text": format!("{}{}", inst, txt)}]}],
        "generationConfig": {"temperature": 0.15}
    });
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_millis(9000))).build().new_agent();
    let Ok(mut resp) = agent.post(&url).header("Content-Type", "application/json").send_json(&body) else { return String::new() };
    let Ok(j) = resp.body_mut().read_json::<Value>() else { return String::new() };
    let out = j.pointer("/candidates/0/content/parts/0/text").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    if tl == "vi" { post_vi(&out) } else { out }
}

fn urlenc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn gtx_url(text: &str, sl: &str, tl: &str) -> Option<String> {
    fn gl(l: &str) -> &str { if l == "zh" { "zh-CN" } else { l } }
    // sl/tl come from the caller's IPC args and are interpolated into the query
    // string. Percent-encode them like the text and reject control/whitespace or
    // overlong values so a crafted lang tag cannot break out of the parameter.
    for l in [sl, tl] {
        if l.is_empty()
            || l.len() > 32
            || l.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return None;
        }
    }
    Some(format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={}&tl={}&dt=t&q={}",
        urlenc(gl(sl)),
        urlenc(gl(tl)),
        urlenc(text)
    ))
}

fn gtx_translate(text: &str, sl: &str, tl: &str) -> Option<String> {
    let url = gtx_url(text, sl, tl)?;
    let agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_millis(6500))).build().new_agent();
    let mut resp = agent.get(&url).header("User-Agent", "Mozilla/5.0").call().ok()?;
    if resp.status() != 200 {
        return None;
    }
    let j = resp.body_mut().read_json::<Value>().ok()?;
    let arr = j.get(0)?.as_array()?;
    let mut joined = String::new();
    for part in arr {
        if let Some(p) = part.as_array() {
            if let Some(t) = p.first().and_then(|x| x.as_str()) {
                joined.push_str(t);
            }
        }
    }
    Some(joined)
}

fn translate_one(txt: &str, sl: &str, tl: &str, ctx: &crate::readers::Ctx) -> String {
    let src = txt.trim();
    if src.is_empty() {
        return String::new();
    }
    let src_l = if sl == "auto" { detect_lang(src) } else { sl };
    if src_l == tl {
        return src.to_string();
    }
    let ck = format!("v5|{}->{}|{}", src_l, tl, src);
    if let Some(hit) = cache_get(&ck) {
        return hit;
    }
    let gkey = read_gemini_key(ctx);
    if !gkey.is_empty() {
        let gm = gemini_translate(src, &gkey, tl);
        if !gm.is_empty() {
            cache_put(ck, gm.clone());
            return gm;
        }
    }
    let use_vi = tl == "vi";
    let pre = if use_vi && src_l == "en" { pre_norm(src) } else { src.to_string() };
    let (out, toks) = if use_vi { protect(&pre) } else { (pre.clone(), vec![]) };
    let result = match gtx_translate(&out, src_l, tl) {
        Some(joined) => {
            let cleaned = if use_vi { post_vi(&restore(&(if joined.is_empty() { out.clone() } else { joined }), &toks)) } else { joined.trim().to_string() };
            if cleaned.is_empty() { src.to_string() } else { cleaned }
        }
        None => src.to_string(),
    };
    if !result.is_empty() && result != src {
        cache_put(ck, result.clone());
    }
    if result.is_empty() { src.to_string() } else { result }
}

fn has_letters(v: &str) -> bool {
    Regex::new(r"[a-zA-Z\u{4e00}-\u{9fff}]{4}").unwrap().is_match(v)
}

pub fn translate_text(ctx: &crate::readers::Ctx, argv: &[Value]) -> Value {
    let args = argv.first().cloned().unwrap_or_else(|| json!({}));
    let args = &args;
    let text = args.get("text").and_then(|x| x.as_str()).unwrap_or("").chars().take(12000).collect::<String>();
    let sl = args.get("sourceLang").and_then(|x| x.as_str()).unwrap_or("en").to_string();
    let tl = args.get("targetLang").and_then(|x| x.as_str()).unwrap_or("vi").to_string();
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let mut out: Vec<String> = vec![];
    let one_line = |ln: &str| -> String {
        let tr = translate_one(ln, &sl, &tl, ctx);
        if !tr.is_empty() && tr != ln {
            return tr;
        }
        if !has_letters(ln) {
            return ln.to_string();
        }
        let r2 = translate_one(ln, &sl, &tl, ctx);
        if !r2.is_empty() && r2 != ln { r2 } else { ln.to_string() }
    };
    let mut remaining = lines.as_slice();
    while !remaining.is_empty() {
        let count = chunks::line_count(remaining, 1400);
        let (cl, tail) = remaining.split_at(count);
        remaining = tail;
        let chunk = cl.join("\n");
        if chunk.trim().is_empty() {
            out.push(chunk);
            continue;
        }
        let tr = translate_one(&chunk, &sl, &tl, ctx);
        let tl_lines: Vec<&str> = tr.split('\n').collect();
        if tr != chunk && tl_lines.len() == cl.len() {
            let mut fixed: Vec<String> = tl_lines.iter().map(|s| s.to_string()).collect();
            for k in 0..cl.len() {
                if fixed[k] == cl[k] && has_letters(cl[k]) {
                    fixed[k] = one_line(cl[k]);
                }
            }
            out.push(fixed.join("\n"));
        } else {
            let res: Vec<String> = cl.iter().map(|ln| if ln.trim().is_empty() { ln.to_string() } else { one_line(ln) }).collect();
            out.push(res.join("\n"));
        }
    }
    json!({"ok": true, "text": out.join("\n")})
}

#[cfg(test)]
mod chunk_ipc_tests {
    use super::*;

    #[test]
    fn same_language_preserves_long_workshop_text_and_empty_lines_offline() {
        // Equal languages take the local fast path, before provider or key access.
        let ctx = crate::readers::Ctx { user_data: Default::default(), game: None };
        let paragraph = "Hướng dẫn sử dụng. ".repeat(100);
        let input = format!("\n\n{}\n\n結束\n", paragraph.trim_end());
        let got = translate_text(&ctx, &[json!({
            "sourceLang": "vi", "targetLang": "vi", "text": input
        })]);
        assert_eq!(got["text"], input);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_norm_and_post_vi_apply_domain_glossary_rules() {
        // english pre-normalization swaps mod-scene jargon for plainer phrases
        let out = pre_norm("Hot Spring Battle Damage ____ Keybind Unlocker");
        assert!(out.contains("onsen bath"), "got: {}", out);
        assert!(out.contains("battle-worn outfit"), "got: {}", out);
        assert!(out.contains(" - "), "got: {}", out);
        assert!(out.contains("hotkey unlocker"), "got: {}", out);
        // vietnamese post-processing fixes mistranslations and whitespace/punctuation
        assert_eq!(
            post_vi("Danh mục: Da , trò chơi  tập tin   Muning !"),
            "Danh mục: Trang phục, game tệp Munin!"
        );
        // the category rule fires before the standalone trò chơi rule
        assert_eq!(post_vi("Thể loại: Trò chơi"), "Danh mục: Lối chơi");
        // dead rule shared with the electron original: the phrase ends in the
        // diacritic ủ, and ascii \b semantics treat both ủ and the trailing
        // boundary as non-word, so this rule can never match. byte-fidelity
        // means replicating the electron behavior exactly, brokenness included.
        assert_eq!(post_vi("Mắt phòng ngủ"), "Mắt phòng ngủ");
    }

    #[test]
    fn protect_and_restore_preserve_authors_categories_urls_and_hotkeys() {
        let (masked, toks) = protect("Author: Alice | Category: Skins | Source: https://example.com/a | Press Ctrl+Shift+F1 and DLSS5");
        // author name and category are replaced inline
        assert!(masked.contains("Tác giả: __SPTK0__"), "got: {}", masked);
        assert!(masked.contains("Danh mục: Trang phục"), "got: {}", masked);
        assert!(masked.contains("Nguồn:"), "got: {}", masked);
        // urls, hotkeys and protected terms are masked out
        assert!(!masked.contains("https://example.com/a"), "got: {}", masked);
        assert!(!masked.contains("Ctrl+Shift+F1"), "got: {}", masked);
        assert!(!masked.contains("DLSS5"), "got: {}", masked);
        // restore brings every token back
        let restored = restore(&masked, &toks);
        assert!(restored.contains("Alice"), "got: {}", restored);
        assert!(restored.contains("https://example.com/a"), "got: {}", restored);
        assert!(restored.contains("Ctrl+Shift+F1"), "got: {}", restored);
        assert!(restored.contains("DLSS5"), "got: {}", restored);
        // spacer-tolerant token syntax restores; unknown indexes pass through
        assert_eq!(restore("__ SPTK 0 __ and __SPTK99__", &toks), "Alice and __SPTK99__");
    }

    #[test]
    fn detect_lang_urlenc_and_has_letters() {
        // language sniffing: cjk first, then vietnamese diacritics, default english
        assert_eq!(detect_lang("你好世界"), "zh");
        assert_eq!(detect_lang("Việt hóa game"), "vi");
        assert_eq!(detect_lang("Hello world"), "en");
        // percent encoding keeps unreserved characters only
        assert_eq!(urlenc("a-z_0.9~ !/?&"), "a-z_0.9~%20%21%2F%3F%26");
        // letter detection needs four consecutive letters/cjk
        assert!(has_letters("abcd"));
        assert!(!has_letters("1234"));
        assert!(!has_letters("ab"));
        assert!(has_letters("中文测试"));
    }

    #[test]
    fn gtx_url_validates_lang_tags_and_encodes() {
        // valid lang tags produce an encoded url
        let u = gtx_url("hello world", "en", "vi").expect("valid url");
        assert!(u.contains("sl=en"), "got: {}", u);
        assert!(u.contains("tl=vi"), "got: {}", u);
        assert!(u.contains("q=hello%20world"), "text encoded, got: {}", u);
        // zh maps to zh-CN
        let u = gtx_url("x", "en", "zh").expect("zh url");
        assert!(u.contains("tl=zh-CN"), "got: {}", u);
        // control/whitespace lang tags rejected
        assert!(gtx_url("x", "en\r\n", "vi").is_none(), "control in sl");
        assert!(gtx_url("x", "en", "vi vi").is_none(), "whitespace in tl");
        // empty / overlong rejected
        assert!(gtx_url("x", "", "vi").is_none(), "empty sl");
        assert!(gtx_url("x", &"e".repeat(33), "vi").is_none(), "overlong sl");
        // boundary: 32 chars accepted
        assert!(gtx_url("x", &"e".repeat(32), "vi").is_some(), "32-char sl accepted");
    }

    #[test]
    fn gemini_key_guard_rejects_control_whitespace_and_oversize() {
        // The guard is the first thing in gemini_translate; invalid keys must bail
        // to empty before any network work. Valid-shape keys pass the guard (the
        // network call itself fails offline, which is fine — we only assert the
        // guard does not panic and returns a String).
        assert_eq!(gemini_translate("hi", "", "vi"), "", "empty key");
        assert_eq!(gemini_translate("hi", &"k".repeat(513), "vi"), "", "oversize key");
        assert_eq!(gemini_translate("hi", "key\r\nX-Injected: 1", "vi"), "", "CRLF key");
        assert_eq!(gemini_translate("hi", "key with space", "vi"), "", "whitespace key");
    }

    #[test]
    fn translate_text_same_lang_and_empty_bypass_network() {
        let ud = crate::testutil::unique_dir("tr-same");
        let ctx = crate::readers::Ctx { user_data: ud.clone(), game: None };
        // same source/target language returns the input unchanged without network
        let out = translate_text(&ctx, &[json!({"text": "Hello world\n\nSecond line", "sourceLang": "en", "targetLang": "en"})]);
        assert_eq!(out, json!({"ok": true, "text": "Hello world\n\nSecond line"}));
        // whitespace-only input short-circuits empty
        let out = translate_text(&ctx, &[json!({"text": "   \n  ", "sourceLang": "en", "targetLang": "vi"})]);
        assert_eq!(out, json!({"ok": true, "text": "   \n  "}));
        let _ = std::fs::remove_dir_all(&ud);
    }
}
