use crate::readers::{read_json_file, Ctx};
use serde_json::{json, Value};
use std::sync::Mutex;

pub trait Wd<'a> {
    fn into_val(self) -> Option<&'a Value>;
}
impl<'a> Wd<'a> for &'a Value {
    fn into_val(self) -> Option<&'a Value> {
        Some(self)
    }
}
impl<'a> Wd<'a> for Option<&'a Value> {
    fn into_val(self) -> Option<&'a Value> {
        self
    }
}
impl<'a> Wd<'a> for &'a Option<Value> {
    fn into_val(self) -> Option<&'a Value> {
        self.as_ref()
    }
}

fn wd_arr<'a, T: Wd<'a>>(v: T, max: usize) -> Vec<Value> {
    v.into_val().and_then(|x| x.as_array()).map(|a| a.iter().take(max).cloned().collect()).unwrap_or_default()
}

fn wd_str<'a, T: Wd<'a>>(v: T, max: usize) -> String {
    let s = match v.into_val() {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return String::new(),
    };
    s.chars().take(max).collect()
}

fn wd_num<'a, T: Wd<'a>>(v: T) -> u64 {
    let n = match v.into_val() {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    };
    if n.is_finite() && n > 0.0 { n as u64 } else { 0 }
}

fn wd_url<'a, T: Wd<'a>>(v: T) -> String {
    let s = match v.into_val() {
        Some(Value::String(s)) => s.clone(),
        _ => return String::new(),
    };
    wd_url_str(&s)
}

pub(crate) fn wd_url_str(s: &str) -> String {
    // Oracle `new URL().href` semantics: trim, parse, require https with a
    // non-empty host and no userinfo, and return the CANONICAL href — spaces
    // in catalogue image URLs become %20 and `'` survives (encodeURIComponent
    // leaves it unescaped too). Anything suspicious sanitizes to empty.
    let Some(href) = crate::net::canonical_href(s) else {
        return String::new();
    };
    if !href.starts_with("https://") {
        return String::new();
    }
    let Ok(u) = url::Url::parse(&href) else {
        return String::new();
    };
    if !u.username().is_empty() || u.password().is_some() {
        return String::new();
    }
    href
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let yy = if m <= 2 { y - 1 } else { y };
    let era = if yy >= 0 { yy } else { yy - 399 } / 400;
    let yoe = yy - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + (d as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn iso_format(secs: i64, millis: u32) -> String {
    let days = secs.div_euclid(86400);
    let tod = secs.rem_euclid(86400);
    let (hh, mm, ss) = (tod / 3600, (tod % 3600) / 60, tod % 60);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let yy = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", yy, m, d, hh, mm, ss, millis)
}

#[cfg(windows)]
fn local_civil_to_epoch(y: i64, mo: u32, d: u32, hh: i64, mm: i64, ss: i64) -> Option<i64> {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Time::TzSpecificLocalTimeToSystemTime;
    let local = SYSTEMTIME {
        wYear: y as u16,
        wMonth: mo as u16,
        wDayOfWeek: 0,
        wDay: d as u16,
        wHour: hh as u16,
        wMinute: mm as u16,
        wSecond: ss as u16,
        wMilliseconds: 0,
    };
    let mut utc = SYSTEMTIME::default();
    if unsafe { TzSpecificLocalTimeToSystemTime(None, &local, &mut utc) }.is_err() {
        return None;
    }
    Some(days_from_civil(utc.wYear as i64, utc.wMonth as u32, utc.wDay as u32) * 86400 + utc.wHour as i64 * 3600 + utc.wMinute as i64 * 60 + utc.wSecond as i64)
}

#[cfg(not(windows))]
fn local_civil_to_epoch(y: i64, mo: u32, d: u32, hh: i64, mm: i64, ss: i64) -> Option<i64> {
    Some(days_from_civil(y, mo, d) * 86400 + hh * 3600 + mm * 60 + ss)
}

fn parse_iso(s: &str) -> Option<(i64, u32)> {
    let t = s.trim().replace(' ', "T");
    let bytes = t.as_bytes();
    if bytes.len() < 10 {
        return None;
    }
    let y: i64 = t.get(0..4)?.parse().ok()?;
    let mo: u32 = t.get(5..7)?.parse().ok()?;
    let d: u32 = t.get(8..10)?.parse().ok()?;
    let mut hh = 0i64;
    let mut mm = 0i64;
    let mut ss = 0i64;
    let mut ms = 0u32;
    let mut offset: Option<i64> = None;
    if t.len() >= 19 {
        hh = t.get(11..13)?.parse().ok()?;
        mm = t.get(14..16)?.parse().ok()?;
        ss = t.get(17..19)?.parse().ok()?;
        let rest = &t[19..];
        let mut idx = 0;
        if let Some(stripped) = rest.strip_prefix('.') {
            let frac: String = stripped.chars().take_while(|c| c.is_ascii_digit()).collect();
            idx = 1 + frac.len();
            let mut f = frac;
            while f.len() < 3 {
                f.push('0');
            }
            ms = f.get(0..3).and_then(|x| x.parse().ok()).unwrap_or(0);
        }
        let tail = &rest[idx.min(rest.len())..];
        if tail.starts_with('Z') || tail.is_empty() {
            if tail.starts_with('Z') {
                offset = Some(0);
            }
        } else if let Some(sign) = tail.chars().next().filter(|c| *c == '+' || *c == '-') {
            let sgn = if sign == '-' { -1 } else { 1 };
            let nums: String = tail[1..].chars().filter(|c| c.is_ascii_digit()).collect();
            if nums.len() >= 4 {
                let oh: i64 = nums[0..2].parse().ok()?;
                let om: i64 = nums[2..4].parse().ok()?;
                offset = Some(sgn * (oh * 3600 + om * 60));
            }
        }
    }
    let has_time = t.len() >= 19;
    let secs = match offset {
        Some(off) => days_from_civil(y, mo, d) * 86400 + hh * 3600 + mm * 60 + ss - off,
        None if !has_time => days_from_civil(y, mo, d) * 86400,
        None => local_civil_to_epoch(y, mo, d, hh, mm, ss)?,
    };
    Some((secs, ms))
}

// The detail reference accepts ISO clocks without a seconds component. Keep
// this extension in the display projection, not in the shared timestamp parser.
fn wd_iso_minute(s: &str) -> Option<(i64, u32)> {
    let (clock, zone) = s.trim().split_at_checked(16)?;
    let bytes = clock.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' || bytes[13] != b':' {
        return None;
    }
    let fmt = match bytes[10] {
        b'T' => "%Y-%m-%dT%H:%M",
        b' ' => "%Y-%m-%d %H:%M",
        _ => return None,
    };
    match zone.as_bytes() {
        [] | [b'Z'] => {}
        [b'+' | b'-', h1, h2, m1, m2] | [b'+' | b'-', h1, h2, b':', m1, m2]
            if [h1, h2, m1, m2].into_iter().all(u8::is_ascii_digit)
                && [*h1, *h2] <= *b"23" && [*m1, *m2] <= *b"59" => {}
        _ => return None,
    }
    chrono::NaiveDateTime::parse_from_str(clock, fmt).ok()?;
    parse_iso(&format!("{clock}:00{zone}"))
}

fn wd_iso<'a, T: Wd<'a>>(v: T) -> String {
    match v.into_val() {
        Some(Value::Number(n)) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f <= 0.0 {
                return String::new();
            }
            iso_format(f as i64, ((f.fract() * 1000.0).round() as u32).min(999))
        }
        Some(Value::String(s)) => {
            if s.is_empty() {
                return String::new();
            }
            match wd_iso_minute(s).or_else(|| parse_iso(s)) {
                Some((secs, ms)) => iso_format(secs, ms),
                None => String::new(),
            }
        }
        _ => String::new(),
    }
}

fn wd_entities(v: &str) -> String {
    v.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

fn wd_text<'a, T: Wd<'a>>(v: T) -> String {
    let raw = wd_str(v, 20000);
    let mut s = String::with_capacity(raw.len());
    let re_br = regex::Regex::new(r"(?i)<br\s*/?>").unwrap();
    let re_close = regex::Regex::new(r"(?i)</(p|li|h\d|div)>").unwrap();
    // Consume a complete opening tag first, so a quoted attribute may contain '>'.
    // Otherwise keep the legacy first-delimiter rule (including malformed markup).
    static TAG: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re_tag = TAG.get_or_init(|| {
        regex::Regex::new(concat!(
            r#"<[A-Za-z][A-Za-z0-9:._-]*"#,
            r#"(?:\s+[^\s"'<>/=]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'=<>`]+))?)*"#,
            r#"\s*/?>|<[^>]*>"#,
        ))
        .expect("valid opening-tag and legacy tag pattern")
    });
    let step1 = re_br.replace_all(&raw, "\n");
    let step2 = re_close.replace_all(&step1, "\n");
    let step3 = re_tag.replace_all(&step2, "");
    s.push_str(&step3);
    let out = wd_entities(&s);
    let re_nl = regex::Regex::new(r"\n{3,}").unwrap();
    re_nl.replace_all(&out, "\n\n").trim().to_string()
}

fn wd_plain_html<'a, T: Wd<'a>>(v: T) -> String {
    let raw = wd_str(v, 20000);
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("\r\n", "<br>")
        .replace('\n', "<br>")
}

fn wd_empty(source: &str, page_url: &str) -> Value {
    json!({
        "source": source,
        "pageUrl": wd_url_str(page_url),
        "fetchedAt": iso_format(crate::detail::now_secs(), (now_millis() % 1000) as u32),
        "partial": [],
        "title": "",
        "author": {"name": "", "avatar": "", "url": "", "title": ""},
        "category": "",
        "version": "",
        "license": "",
        "stats": {"views": 0, "likes": 0, "downloads": 0, "comments": 0, "subscribers": 0, "thanks": 0},
        "added": "",
        "updated": "",
        "ratings": [],
        "images": [],
        "body": {"format": "text", "text": ""},
        "files": [],
        "updates": [],
        "requirements": [],
        "embeds": [],
        "credits": [],
        "comments": [],
        "commentsTotal": 0,
        "commentsPage": 1
    })
}

pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn now_secs() -> i64 {
    (now_millis() / 1000) as i64
}

struct CacheEntry {
    at: u64,
    data: Value,
}

type CacheStore = (std::collections::HashMap<String, CacheEntry>, std::collections::VecDeque<String>);

static CACHE: Mutex<Option<CacheStore>> = Mutex::new(None);

fn cache_get(key: &str) -> Option<(u64, Value)> {
    let guard = CACHE.lock().ok()?;
    let (map, _) = guard.as_ref()?;
    map.get(key).map(|e| (e.at, e.data.clone()))
}

fn cache_put(key: &str, data: &Value) {
    if let Ok(mut guard) = CACHE.lock() {
        let (map, order) = guard.get_or_insert_with(|| (std::collections::HashMap::new(), std::collections::VecDeque::new()));
        if let Some(pos) = order.iter().position(|k| k == key) {
            order.remove(pos);
        }
        order.push_back(key.to_string());
        map.insert(key.to_string(), CacheEntry { at: now_millis(), data: data.clone() });
        while map.len() > 60 {
            if let Some(oldest) = order.pop_front() {
                map.remove(&oldest);
            } else {
                break;
            }
        }
    }
}

fn wd_get(url: &str, body: Option<&str>, force: bool) -> Result<Value, String> {
    let key = format!("{}|{}", url, body.unwrap_or(""));
    let hit = cache_get(&key);
    if !force {
        if let Some((at, ref data)) = hit {
            if now_millis().saturating_sub(at) < 600_000 {
                return Ok(data.clone());
            }
        }
    }
    match wd_fetch(url, body) {
        Ok(data) => {
            cache_put(&key, &data);
            Ok(data)
        }
        Err(e) => {
            if let Some((_, stale)) = hit {
                return Ok(stale);
            }
            Err(e)
        }
    }
}

fn wd_fetch(url: &str, body: Option<&str>) -> Result<Value, String> {
    if crate::test_offline() {
        return Err("offline".into());
    }
    if !url.starts_with("https://") {
        return Err("https only".into());
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .build()
        .new_agent();
    let ua = "SilverniaLauncher (+https://github.com/Talya1412/silvernia-launcher)";
    let mut resp = match body {
        Some(b) => agent
            .post(url)
            .header("User-Agent", ua)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .send(b.as_bytes())
            .map_err(|e| e.to_string())?,
        None => agent
            .get(url)
            .header("User-Agent", ua)
            .header("Accept", "application/json")
            .call()
            .map_err(|e| e.to_string())?,
    };
    use std::io::Read;
    let mut reader = resp.body_mut().as_reader().take(4 * 1024 * 1024 + 1);
    let mut buf = Vec::new();
    reader.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    if buf.len() > 4 * 1024 * 1024 {
        return Err("response too large".into());
    }
    let text = String::from_utf8_lossy(&buf).to_string();
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn wd_gb_file(f: &Value, archived: bool) -> Value {
    let scan = [f.get("_sAnalysisResult"), f.get("_sAvResult")]
        .into_iter()
        .flatten()
        .map(|x| wd_str(x, 40))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    json!({
        "id": wd_num(f.get("_idRow")),
        "name": wd_str(f.get("_sFile"), 200),
        "version": wd_str(f.get("_sVersion"), 60),
        "size": wd_num(f.get("_nFilesize")),
        "date": wd_iso(f.get("_tsDateAdded")),
        "downloads": wd_num(f.get("_nDownloadCount")),
        "desc": wd_text(f.get("_sDescription")),
        "md5": wd_str(f.get("_sMd5Checksum"), 64),
        "scan": scan,
        "archived": archived,
        "category": "",
        "url": wd_url(f.get("_sDownloadUrl"))
    })
}

pub fn wd_gb_profile(out: &mut Value, p: &Value) -> Result<(), String> {
    if !p.is_object() || wd_str(p.get("_sName"), 1).is_empty() {
        return Err("invalid profile".into());
    }
    let who = p.get("_aSubmitter").cloned().unwrap_or(json!({}));
    let obj = out.as_object_mut().ok_or("bad out")?;
    obj.insert("title".into(), json!(wd_str(p.get("_sName"), 300)));
    obj.insert("author".into(), json!({
        "name": wd_str(who.get("_sName"), 100),
        "avatar": wd_url(who.get("_sAvatarUrl")),
        "url": wd_url(who.get("_sProfileUrl")),
        "title": wd_str(who.get("_sUserTitle"), 80)
    }));
    obj.insert("category".into(), json!(wd_str(p.get("_aCategory").and_then(|c| c.get("_sName")), 100)));
    obj.insert("version".into(), json!(wd_str(p.get("_sVersion"), 60)));
    obj.insert("license".into(), json!(wd_text(p.get("_sLicense"))));
    obj.insert("stats".into(), json!({
        "views": wd_num(p.get("_nViewCount")),
        "likes": wd_num(p.get("_nLikeCount")),
        "downloads": wd_num(p.get("_nDownloadCount")),
        "comments": wd_num(p.get("_nPostCount")),
        "subscribers": wd_num(p.get("_nSubscriberCount")),
        "thanks": wd_num(p.get("_nThanksCount"))
    }));
    obj.insert("added".into(), json!(wd_iso(p.get("_tsDateAdded"))));
    obj.insert("updated".into(), json!(wd_iso(if p.get("_tsDateUpdated").is_some() { p.get("_tsDateUpdated") } else { p.get("_tsDateModified") })));
    let ratings: Vec<Value> = p
        .get("_aContentRatings")
        .and_then(|r| r.as_object())
        .map(|m| m.values().take(10).map(|v| json!(wd_str(v, 80))).filter(|v| !v.as_str().unwrap_or("").is_empty()).collect())
        .unwrap_or_default();
    obj.insert("ratings".into(), Value::Array(ratings));
    let media = p.get("_aPreviewMedia").cloned().unwrap_or(Value::Null);
    let imgs_raw = media.get("_aImages").cloned().unwrap_or(Value::Null);
    let images: Vec<Value> = wd_arr(&imgs_raw, 40)
        .iter()
        .map(|i| {
            let base = i.get("_sBaseUrl").and_then(|v| v.as_str()).unwrap_or("");
            let file = i.get("_sFile").and_then(|v| v.as_str()).unwrap_or("");
            let thumb = i.get("_sFile220").and_then(|v| v.as_str()).unwrap_or(file);
            json!({
                "url": wd_url_str(&format!("{}/{}", base, file)),
                "thumb": wd_url_str(&format!("{}/{}", base, thumb)),
                "caption": wd_text(i.get("_sCaption"))
            })
        })
        .filter(|i| !i.get("url").and_then(|v| v.as_str()).unwrap_or("").is_empty())
        .collect();
    obj.insert("images".into(), Value::Array(images));
    obj.insert("body".into(), json!({"format": "html", "text": wd_str(p.get("_sText"), 100000)}));
    let mut files: Vec<Value> = wd_arr(p.get("_aFiles"), 50).iter().map(|f| wd_gb_file(f, false)).collect();
    files.extend(wd_arr(p.get("_aArchivedFiles"), 50).iter().map(|f| wd_gb_file(f, true)));
    obj.insert("files".into(), Value::Array(files));
    let requirements: Vec<Value> = wd_arr(p.get("_aRequirements"), 30)
        .iter()
        .map(|r| {
            let name = r.get(0).map(|v| wd_str(v, 200)).unwrap_or_default();
            let url = r.get(1).map(wd_url).unwrap_or_default();
            json!({"name": name, "url": url})
        })
        .filter(|r| !r.get("name").and_then(|v| v.as_str()).unwrap_or("").is_empty())
        .collect();
    obj.insert("requirements".into(), Value::Array(requirements));
    let embeds: Vec<Value> = wd_arr(p.get("_aEmbeddedMedia"), 20).iter().map(wd_url).map(Value::from).filter(|v| !v.as_str().unwrap_or("").is_empty()).collect();
    obj.insert("embeds".into(), Value::Array(embeds));
    let credits: Vec<Value> = wd_arr(p.get("_aCredits"), 20)
        .iter()
        .map(|c| {
            json!({
                "group": wd_str(c.get("_sGroupName"), 120),
                "people": wd_arr(c.get("_aAuthors"), 40).iter().map(|a| json!({
                    "name": wd_str(a.get("_sName"), 100),
                    "role": wd_str(a.get("_sRole"), 120)
                })).collect::<Vec<_>>()
            })
        })
        .collect();
    obj.insert("credits".into(), Value::Array(credits));
    Ok(())
}

pub fn wd_gb_updates(data: &Value) -> Vec<Value> {
    wd_arr(data.get("_aRecords"), 20)
        .iter()
        .map(|u| {
            json!({
                "title": wd_str(u.get("_sName"), 200),
                "version": wd_str(u.get("_sVersion"), 60),
                "date": wd_iso(u.get("_tsDateAdded")),
                "html": wd_str(u.get("_sText"), 20000),
                "changes": wd_arr(u.get("_aChangeLog"), 60).iter().map(|c| json!({
                    "cat": wd_str(c.get("cat"), 40),
                    "text": wd_text(c.get("text"))
                })).collect::<Vec<_>>()
            })
        })
        .collect()
}

pub fn wd_gb_comments(out: &mut Value, data: &Value, page: u64) {
    let comments: Vec<Value> = wd_arr(data.get("_aRecords"), 30)
        .iter()
        .map(|c| {
            json!({
                "id": wd_num(c.get("_idRow")),
                "author": wd_str(c.get("_aPoster").and_then(|p| p.get("_sName")), 100),
                "avatar": wd_url(c.get("_aPoster").and_then(|p| p.get("_sAvatarUrl"))),
                "date": wd_iso(c.get("_tsDateAdded")),
                "html": wd_str(c.get("_sText"), 12000),
                "likes": wd_num(c.get("_nStampScore")),
                "replies": wd_num(c.get("_nReplyCount")),
                "pinned": wd_num(c.get("_iPinLevel")) > 0
            })
        })
        .collect();
    if let Some(obj) = out.as_object_mut() {
        obj.insert("comments".into(), Value::Array(comments));
        obj.insert("commentsTotal".into(), json!(wd_num(data.get("_aMetadata").and_then(|m| m.get("_nRecordCount")))));
        obj.insert("commentsPage".into(), json!(page));
    }
}

fn gb_posts_url(id: u64, page: u64) -> String {
    format!("https://gamebanana.com/apiv11/Mod/{}/Posts?_nPage={}&_nPerpage=15&_sSort=popular", id, page)
}

pub fn wd_gamebanana_fetch(id: u64, force: bool) -> Value {
    let mut out = wd_empty("gamebanana", &format!("https://gamebanana.com/mods/{}", id));
    let base = format!("https://gamebanana.com/apiv11/Mod/{}", id);
    let mut partial: Vec<String> = vec![];
    match wd_get(&format!("{}/ProfilePage", base), None, force) {
        Ok(data) => {
            if wd_gb_profile(&mut out, &data).is_err() {
                partial.push("profile".into());
            }
        }
        Err(_) => partial.push("profile".into()),
    }
    match wd_get(&format!("{}/Updates?_nPage=1&_nPerpage=20", base), None, force) {
        Ok(data) => {
            let updates = wd_gb_updates(&data);
            if let Some(obj) = out.as_object_mut() {
                obj.insert("updates".into(), Value::Array(updates));
            }
        }
        Err(_) => partial.push("updates".into()),
    }
    match wd_get(&gb_posts_url(id, 1), None, force) {
        Ok(data) => wd_gb_comments(&mut out, &data, 1),
        Err(_) => partial.push("comments".into()),
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("partial".into(), json!(partial));
    }
    out
}

pub fn wd_gamebanana_with(data: &GbData, id: u64) -> Value {
    let mut out = wd_empty("gamebanana", &format!("https://gamebanana.com/mods/{}", id));
    let mut partial: Vec<String> = vec![];
    match &data.profile {
        Some(p) => {
            if wd_gb_profile(&mut out, p).is_err() {
                partial.push("profile".into());
            }
        }
        None => partial.push("profile".into()),
    }
    match &data.updates {
        Some(u) => {
            let updates = wd_gb_updates(u);
            if let Some(obj) = out.as_object_mut() {
                obj.insert("updates".into(), Value::Array(updates));
            }
        }
        None => partial.push("updates".into()),
    }
    match &data.posts {
        Some(p) => wd_gb_comments(&mut out, p, 1),
        None => partial.push("comments".into()),
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("partial".into(), json!(partial));
    }
    out
}

pub struct GbData {
    pub profile: Option<Value>,
    pub updates: Option<Value>,
    pub posts: Option<Value>,
}

const NEXUS_QUERY: &str = "query($id:ID!,$game:ID!){mod(modId:$id,gameId:$game){name summary description endorsements downloads version author uploader{name avatar} category createdAt updatedAt adultContent pictureUrl modRequirements{nexusRequirements{nodes{modName modId notes url}}}} modFiles(modId:$id,gameId:$game){fileId name version category description sizeInBytes date totalDownloads changelogText}}";

pub fn wd_nexus_data(out: &mut Value, data: &Value, id: u64) -> Result<(), String> {
    let md = data.get("data").and_then(|d| d.get("mod"));
    let m = match md {
        Some(m) if m.is_object() => m,
        _ => return Err("invalid profile".into()),
    };
    let obj = out.as_object_mut().ok_or("bad out")?;
    obj.insert("title".into(), json!(wd_str(m.get("name"), 300)));
    let uploader_name = m.get("uploader").and_then(|u| u.get("name"));
    let author_name = if uploader_name.map(|v| !wd_str(v, 1).is_empty()).unwrap_or(false) { uploader_name } else { m.get("author") };
    obj.insert("author".into(), json!({
        "name": wd_str(author_name, 100),
        "avatar": wd_url(m.get("uploader").and_then(|u| u.get("avatar"))),
        "url": "",
        "title": ""
    }));
    obj.insert("category".into(), json!(wd_str(m.get("category"), 100)));
    obj.insert("version".into(), json!(wd_str(m.get("version"), 60)));
    if let Some(stats) = obj.get_mut("stats") {
        if let Some(so) = stats.as_object_mut() {
            so.insert("likes".into(), json!(wd_num(m.get("endorsements"))));
            so.insert("downloads".into(), json!(wd_num(m.get("downloads"))));
        }
    }
    obj.insert("added".into(), json!(wd_iso(m.get("createdAt"))));
    obj.insert("updated".into(), json!(wd_iso(m.get("updatedAt"))));
    let adult = m.get("adultContent").and_then(|v| v.as_bool()).unwrap_or(false);
    obj.insert("ratings".into(), if adult { json!(["18+"]) } else { json!([]) });
    let pic = wd_url(m.get("pictureUrl"));
    obj.insert("images".into(), if pic.is_empty() { json!([]) } else { json!([{"url": pic, "thumb": wd_url(m.get("pictureUrl")), "caption": ""}]) });
    let body_text = {
        let d = m.get("description").map(|v| wd_str(v, 100000)).unwrap_or_default();
        if !d.is_empty() { d } else { wd_str(m.get("summary"), 100000) }
    };
    obj.insert("body".into(), json!({"format": "bbcode", "text": body_text}));
    let files_container = data.get("data").cloned().unwrap_or(Value::Null);
    let files_raw = wd_arr(&files_container.get("modFiles").cloned().unwrap_or(Value::Null), 60);
    let re_bb = regex::Regex::new(r"\[[^\]]*\]").unwrap();
    let re_arch = regex::Regex::new(r"(?i)OLD_VERSION|ARCHIVED|REMOVED").unwrap();
    let mut files: Vec<Value> = files_raw
        .iter()
        .map(|f| {
            let desc_raw = f.get("description").map(|v| wd_str(v, 20000)).unwrap_or_default();
            let desc_stripped = re_bb.replace_all(&desc_raw, "");
            json!({
                "id": wd_num(f.get("fileId")),
                "name": wd_str(f.get("name"), 200),
                "version": wd_str(f.get("version"), 60),
                "size": wd_num(f.get("sizeInBytes")),
                "date": wd_iso(f.get("date")),
                "downloads": wd_num(f.get("totalDownloads")),
                "desc": wd_text(&Value::String(desc_stripped.to_string())),
                "md5": "",
                "scan": "",
                "archived": re_arch.is_match(&f.get("category").map(|v| wd_str(v, 100)).unwrap_or_default()),
                "category": wd_str(f.get("category"), 40),
                "url": format!("https://www.nexusmods.com/silverpalace/mods/{}?tab=files&file_id={}", id, wd_num(f.get("fileId")))
            })
        })
        .collect();
    files.sort_by(|a, b| {
        let da = a.get("date").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let db = b.get("date").and_then(|v| v.as_str()).unwrap_or("").to_string();
        db.cmp(&da)
    });
    obj.insert("files".into(), Value::Array(files.clone()));
    let mut updates: Vec<Value> = files_raw
        .iter()
        .map(|f| {
            let changes: Vec<Value> = match f.get("changelogText") {
                Some(Value::Array(arr)) => arr.iter().take(60).map(|t| json!({"cat": "", "text": wd_text(t)})).filter(|c| !c.get("text").and_then(|v| v.as_str()).unwrap_or("").is_empty()).collect(),
                Some(v) if !wd_str(v, 1).is_empty() => vec![json!({"cat": "", "text": wd_text(v)})].into_iter().filter(|c| !c.get("text").and_then(|x| x.as_str()).unwrap_or("").is_empty()).collect(),
                _ => vec![],
            };
            json!({
                "title": wd_str(f.get("name"), 200),
                "version": wd_str(f.get("version"), 60),
                "date": wd_iso(f.get("date")),
                "html": "",
                "changes": changes
            })
        })
        .filter(|u| u.get("changes").and_then(|c| c.as_array()).map(|a| !a.is_empty()).unwrap_or(false))
        .collect();
    updates.sort_by(|a, b| {
        let da = a.get("date").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let db = b.get("date").and_then(|v| v.as_str()).unwrap_or("").to_string();
        db.cmp(&da)
    });
    obj.insert("updates".into(), Value::Array(updates));
    let reqs_outer = m.get("modRequirements").cloned().unwrap_or(Value::Null);
    let reqs_inner = reqs_outer.get("nexusRequirements").cloned().unwrap_or(Value::Null);
    let reqs_nodes = reqs_inner.get("nodes").cloned().unwrap_or(Value::Null);
    let requirements: Vec<Value> = wd_arr(&reqs_nodes, 30)
        .iter()
        .map(|r| {
            let url = wd_url(r.get("url"));
            let mid = wd_num(r.get("modId"));
            json!({
                "name": wd_str(r.get("modName"), 200),
                "url": if !url.is_empty() { url } else if mid > 0 { format!("https://www.nexusmods.com/silverpalace/mods/{}", mid) } else { String::new() }
            })
        })
        .filter(|r| !r.get("name").and_then(|v| v.as_str()).unwrap_or("").is_empty())
        .collect();
    obj.insert("requirements".into(), Value::Array(requirements));
    Ok(())
}

pub fn wd_nexus_fetch(id: u64, force: bool) -> Value {
    let mut out = wd_empty("nexus", &format!("https://www.nexusmods.com/silverpalace/mods/{}", id));
    let body = json!({"query": NEXUS_QUERY, "variables": {"id": id.to_string(), "game": "11554"}}).to_string();
    let mut partial: Vec<String> = vec![];
    match wd_get("https://api.nexusmods.com/v2/graphql", Some(&body), force) {
        Ok(data) => {
            if wd_nexus_data(&mut out, &data, id).is_err() {
                partial.push("profile".into());
            }
        }
        Err(_) => partial.push("profile".into()),
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("partial".into(), json!(partial));
    }
    out
}

pub fn wd_modulus_data(out: &mut Value, md: &Value) -> Result<(), String> {
    if !md.is_object() || wd_str(md.get("name"), 1).is_empty() {
        return Err("invalid profile".into());
    }
    let obj = out.as_object_mut().ok_or("bad out")?;
    obj.insert("title".into(), json!(wd_str(md.get("name"), 300)));
    if let Some(a) = obj.get_mut("author") {
        if let Some(ao) = a.as_object_mut() {
            ao.insert("name".into(), json!(wd_str(md.get("author"), 100)));
        }
    }
    obj.insert("category".into(), json!(wd_str(md.get("characterName"), 100)));
    let ver = {
        let v = wd_str(md.get("version"), 60);
        if v.is_empty() { wd_str(md.get("variantVersion"), 60) } else { v }
    };
    obj.insert("version".into(), json!(ver.clone()));
    if let Some(stats) = obj.get_mut("stats") {
        if let Some(so) = stats.as_object_mut() {
            so.insert("downloads".into(), json!(wd_num(md.get("downloadCount"))));
        }
    }
    let added = {
        let v = wd_iso(md.get("publishedAt"));
        if v.is_empty() { wd_iso(md.get("createdAt")) } else { v }
    };
    obj.insert("added".into(), json!(added));
    obj.insert("updated".into(), json!(wd_iso(md.get("updatedAt"))));
    let nsfw = md.get("isNsfw").and_then(|v| v.as_bool()).unwrap_or(false);
    obj.insert("ratings".into(), if nsfw { json!(["18+"]) } else { json!([]) });
    let images: Vec<Value> = wd_arr(md.get("images"), 40)
        .iter()
        .map(|i| {
            let u = wd_url(i.get("url"));
            json!({"url": u.clone(), "thumb": u, "caption": ""})
        })
        .filter(|i| !i.get("url").and_then(|v| v.as_str()).unwrap_or("").is_empty())
        .collect();
    obj.insert("images".into(), Value::Array(images));
    obj.insert("body".into(), json!({"format": "text", "text": wd_str(md.get("description"), 50000)}));
    let file = md.get("directInstall");
    let enabled = file.and_then(|f| f.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(false);
    let fname = file.map(|f| wd_str(f.get("fileName"), 200)).unwrap_or_default();
    if enabled && !fname.is_empty() {
        let f = file.cloned().unwrap_or(json!({}));
        obj.insert("files".into(), json!([{
            "id": wd_num(md.get("id")),
            "name": fname,
            "version": ver,
            "size": wd_num(f.get("fileSize")),
            "date": wd_iso(f.get("updatedAt")),
            "downloads": 0,
            "desc": "",
            "md5": "",
            "scan": "",
            "archived": false,
            "category": "",
            "url": ""
        }]));
    } else {
        obj.insert("files".into(), json!([]));
    }
    Ok(())
}

pub fn wd_modulus_comments(out: &mut Value, data: &Value, page: u64) {
    let comments: Vec<Value> = wd_arr(data.get("comments"), 50)
        .iter()
        .map(|c| {
            let replies = c.get("replies").and_then(|r| r.as_array()).map(|a| a.len()).unwrap_or(0);
            json!({
                "id": wd_num(c.get("id")),
                "author": wd_str(c.get("nickname"), 100),
                "avatar": wd_url(c.get("avatarUrl")),
                "date": wd_iso(c.get("createdAt")),
                "html": wd_plain_html(c.get("content")),
                "likes": wd_num(c.get("likes")),
                "replies": replies,
                "pinned": false
            })
        })
        .collect();
    let total = {
        let t = wd_num(data.get("total"));
        if t > 0 { t } else { comments.len() as u64 }
    };
    if let Some(obj) = out.as_object_mut() {
        obj.insert("comments".into(), Value::Array(comments));
        obj.insert("commentsTotal".into(), json!(total));
        obj.insert("commentsPage".into(), json!(page));
    }
}

fn modulus_posts_url(id: u64, page: u64) -> String {
    format!("https://modulus.top/api/mods/{}/comments?page={}&limit=20", id, page)
}

pub fn wd_modulus_fetch(id: u64, force: bool) -> Value {
    let mut out = wd_empty("modulus", &format!("https://modulus.top/mods/{}", id));
    let mut partial: Vec<String> = vec![];
    match wd_get(&format!("https://modulus.top/api/mods/{}", id), None, force) {
        Ok(data) => {
            let md = data.get("mod").cloned().unwrap_or(Value::Null);
            if wd_modulus_data(&mut out, &md).is_err() {
                partial.push("profile".into());
            }
        }
        Err(_) => partial.push("profile".into()),
    }
    match wd_get(&modulus_posts_url(id, 1), None, force) {
        Ok(data) => wd_modulus_comments(&mut out, &data, 1),
        Err(_) => partial.push("comments".into()),
    }
    if let Some(obj) = out.as_object_mut() {
        obj.insert("partial".into(), json!(partial));
    }
    out
}

pub fn wd_sources(m: &Value) -> Value {
    let source = m.get("catalogSource").and_then(|v| v.as_str()).unwrap_or("modulus");
    let text = [
        m.get("sourceUrl").and_then(|v| v.as_str()).unwrap_or(""),
        m.get("source_url").and_then(|v| v.as_str()).unwrap_or(""),
        m.get("pageUrl").and_then(|v| v.as_str()).unwrap_or(""),
        m.get("description").and_then(|v| v.as_str()).unwrap_or(""),
        m.get("descriptionEn").and_then(|v| v.as_str()).unwrap_or(""),
    ]
    .join(" ");
    let gb = {
        let direct = m.get("gbModId").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
        if direct > 0 {
            direct
        } else {
            let re = regex::Regex::new(r"(?i)gamebanana\.com/mods/(\d+)").unwrap();
            re.captures(&text).and_then(|c| c.get(1)).and_then(|x| x.as_str().parse().ok()).unwrap_or(0)
        }
    };
    let nexus = {
        let direct = m.get("nexusModId").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
        if direct > 0 {
            direct
        } else {
            let re = regex::Regex::new(r"(?i)nexusmods\.com/[a-z0-9]+/mods/(\d+)").unwrap();
            re.captures(&text).and_then(|c| c.get(1)).and_then(|x| x.as_str().parse().ok()).unwrap_or(0)
        }
    };
    let id = m.get("id").and_then(|v| v.as_u64().or_else(|| v.as_i64().map(|x| x as u64))).unwrap_or(0);
    match source {
        "gamebanana" => json!({"main": ["gamebanana", gb]}),
        "nexus" => json!({"main": ["nexus", nexus]}),
        _ => {
            let mut o = json!({"main": ["modulus", id]});
            if gb > 0 {
                o["origin"] = json!(["gamebanana", gb]);
            } else if nexus > 0 {
                o["origin"] = json!(["nexus", nexus]);
            }
            o
        }
    }
}

fn wd_load(source: &str, id: u64, force: bool) -> Value {
    match source {
        "gamebanana" => wd_gamebanana_fetch(id, force),
        "nexus" => wd_nexus_fetch(id, force),
        _ => wd_modulus_fetch(id, force),
    }
}

fn find_mod(ctx: &Ctx, mod_id: u64) -> Result<Value, String> {
    let snap = read_json_file(&ctx.user_data.join("silver-workshop-cache.json"));
    let extra = read_json_file(&ctx.user_data.join("silver-workshop-extra-cache.json"));
    let items = crate::workshop::merge_and_overlay(snap, extra);
    for m in items {
        let id = m.get("id").and_then(|v| v.as_u64().or_else(|| v.as_i64().map(|x| x as u64))).unwrap_or(0);
        if id == mod_id {
            return Ok(m);
        }
    }
    Err("Không tìm thấy mod trong kho. Hãy làm mới danh sách.".into())
}

pub fn workshop_detail(ctx: &Ctx, mod_id: u64, force: bool) -> Result<Value, String> {
    let m = find_mod(ctx, mod_id)?;
    let plan = wd_sources(&m);
    let main_src = plan.get("main").and_then(|v| v.get(0)).and_then(|v| v.as_str()).unwrap_or("modulus");
    let main_id = plan.get("main").and_then(|v| v.get(1)).and_then(|v| v.as_u64()).unwrap_or(0);
    let mut main = wd_load(main_src, main_id, force);
    if let Some(origin) = plan.get("origin") {
        let osrc = origin.get(0).and_then(|v| v.as_str()).unwrap_or("");
        let oid = origin.get(1).and_then(|v| v.as_u64()).unwrap_or(0);
        let o = wd_load(osrc, oid, force);
        let has_profile = o.get("partial").and_then(|p| p.as_array()).map(|a| a.iter().any(|x| x.as_str() == Some("profile"))).unwrap_or(false);
        if has_profile {
            if let Some(obj) = main.as_object_mut() {
                if let Some(p) = obj.get_mut("partial").and_then(|p| p.as_array_mut()) {
                    p.push(json!("origin"));
                }
            }
        } else if let Some(obj) = main.as_object_mut() {
            obj.insert("origin".into(), o);
        }
    }
    Ok(main)
}

pub fn workshop_comments(ctx: &Ctx, mod_id: u64, page: u64, origin: bool) -> Result<Value, String> {
    let m = find_mod(ctx, mod_id)?;
    let plan = wd_sources(&m);
    let pick = if origin { plan.get("origin").cloned() } else { plan.get("main").cloned() };
    let mut out = wd_empty(pick.as_ref().and_then(|p| p.get(0)).and_then(|v| v.as_str()).unwrap_or("modulus"), "");
    if let Some(p) = pick {
        let src = p.get(0).and_then(|v| v.as_str()).unwrap_or("");
        let id = p.get(1).and_then(|v| v.as_u64()).unwrap_or(0);
        match src {
            "gamebanana" => {
                if let Ok(data) = wd_get(&gb_posts_url(id, page), None, false) {
                    wd_gb_comments(&mut out, &data, page);
                }
            }
            "modulus" => {
                if let Ok(data) = wd_get(&modulus_posts_url(id, page), None, false) {
                    wd_modulus_comments(&mut out, &data, page);
                }
            }
            _ => {}
        }
    }
    Ok(json!({
        "comments": out.get("comments").cloned().unwrap_or(json!([])),
        "commentsTotal": out.get("commentsTotal").cloned().unwrap_or(json!(0)),
        "commentsPage": out.get("commentsPage").cloned().unwrap_or(json!(1))
    }))
}

pub fn iso_format_pub(secs: i64, millis: u32) -> String {
    iso_format(secs, millis)
}

pub fn local_civil_to_epoch_pub(y: i64, mo: u32, d: u32, hh: i64, mm: i64, ss: i64) -> Option<i64> {
    local_civil_to_epoch(y, mo, d, hh, mm, ss)
}

pub fn parse_iso_pub(s: &str) -> Option<(i64, u32)> {
    parse_iso(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../toolbox/testmfg_fixtures.json");
        let text = std::fs::read_to_string(path).expect("fixtures file");
        serde_json::from_str(&text).expect("fixtures json")
    }

    #[test]
    fn gb_normalisers() {
        let f = fixtures();
        let data = GbData {
            profile: Some(f["gamebanana"]["profile"].clone()),
            updates: Some(f["gamebanana"]["updates"].clone()),
            posts: Some(f["gamebanana"]["posts"].clone()),
        };
        let gb = wd_gamebanana_with(&data, 756749);
        assert_eq!(gb["partial"], json!([]));
        assert_eq!(gb["title"], json!("Censorship Remover"));
        let img0 = gb["images"][0]["url"].as_str().unwrap().to_string();
        assert!(img0.starts_with("https://images.gamebanana.com/img/ss/mods/"));
        assert!(!img0.contains("/220-90_"));
        assert_eq!(gb["files"].as_array().unwrap().len(), 2);
        assert_eq!(gb["files"][1]["archived"], json!(true));
        assert_eq!(gb["files"][0]["md5"].as_str().unwrap().len(), 32);
        assert!(gb["updates"][0]["changes"].as_array().map(|a| !a.is_empty()).unwrap_or(false));
        assert_eq!(gb["comments"].as_array().unwrap().len(), 2);
        assert!(gb["commentsTotal"].as_u64().unwrap() > 2);
        let license = gb["license"].as_str().unwrap();
        assert!(license.contains("Creative Commons") && !license.contains('<'));
    }

    #[test]
    fn gb_partial_when_missing() {
        let data = GbData { profile: None, updates: None, posts: None };
        let gb = wd_gamebanana_with(&data, 1);
        let mut p: Vec<String> = gb["partial"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        p.sort();
        assert_eq!(p, vec!["comments", "profile", "updates"]);
    }

    #[test]
    fn nexus_normalisers() {
        let f = fixtures();
        let mut out = wd_empty("nexus", "https://www.nexusmods.com/silverpalace/mods/48");
        wd_nexus_data(&mut out, &f["nexus"], 48).expect("nexus data");
        assert_eq!(out["body"]["format"], json!("bbcode"));
        assert!(!out["title"].as_str().unwrap().is_empty());
        assert_eq!(out["files"].as_array().unwrap().len(), 1);
        assert!(out["files"][0]["url"].as_str().unwrap().contains("file_id="));
        assert!(out["author"]["avatar"].as_str().unwrap().starts_with("https://"));
    }

    #[test]
    fn modulus_normalisers() {
        let f = fixtures();
        let mut out = wd_empty("modulus", "https://modulus.top/mods/11231");
        wd_modulus_data(&mut out, &f["modulus"]["detail"]["mod"]).expect("modulus data");
        assert!(!out["title"].as_str().unwrap().is_empty());
        wd_modulus_comments(&mut out, &f["modulus"]["comments"], 1);
        assert_eq!(out["comments"].as_array().unwrap().len(), 2);
        assert_eq!(out["comments"][0]["html"], json!("nice &lt;b&gt;mod&lt;/b&gt;<br>thanks"));
    }

    #[test]
    fn sources_plan() {
        let m = json!({"id": 5, "description": "x https://gamebanana.com/mods/761715"});
        assert_eq!(wd_sources(&m), json!({"main": ["modulus", 5], "origin": ["gamebanana", 761715]}));
        let m2 = json!({"id": 6, "catalogSource": "nexus", "nexusModId": 48});
        assert_eq!(wd_sources(&m2), json!({"main": ["nexus", 48]}));
    }

    #[test]
    fn iso_dates_minute_utc_preserves_clock() {
        assert_eq!(wd_iso(&json!("2026-12-24T00:15Z")), "2026-12-24T00:15:00.000Z");
        assert_eq!(wd_iso(&json!("2026-12-24T18:42Z")), "2026-12-24T18:42:00.000Z");
        assert_eq!(wd_iso(&json!("2026-12-24")), "2026-12-24T00:00:00.000Z");
    }

    #[test]
    fn iso_dates_minute_numeric_offsets_cross_calendar_boundaries() {
        assert_eq!(wd_iso(&json!("2027-01-01T00:15+07:00")), "2026-12-31T17:15:00.000Z");
        assert_eq!(wd_iso(&json!("2026-12-31T23:50-0130")), "2027-01-01T01:20:00.000Z");
    }

    #[test]
    fn iso_dates_minute_local_matches_explicit_zero_seconds() {
        for (short, full) in [
            ("2026-12-24T18:43", "2026-12-24T18:43:00"),
            ("2026-12-24 06:39", "2026-12-24 06:39:00"),
        ] {
            let expected = wd_iso(&json!(full));
            assert!(!expected.is_empty());
            assert_eq!(wd_iso(&json!(short)), expected);
        }
    }

    #[test]
    fn iso_dates() {
        assert_eq!(wd_iso(&json!(1700000000)), "2023-11-14T22:13:20.000Z");
        assert_eq!(wd_iso(&json!("2026-12-24T01:00:00Z")), "2026-12-24T01:00:00.000Z");
        assert_eq!(wd_iso(&json!("2026-12-24T01:00:00+07:00")), "2026-12-23T18:00:00.000Z");
        let naive = wd_iso(&json!("2026-12-24 01:00:00"));
        assert!(naive.ends_with('Z') && naive.len() == 24, "naive local parse: {}", naive);
        assert_eq!(wd_iso(&json!("bad")), "");
        assert_eq!(wd_iso(&Value::Null), "");
    }

    #[test]
    fn text_skips_double_quoted_attribute_with_greater_than() {
        assert_eq!(
            wd_text(&json!(r#"<span title="one > two">Visible</span>"#)),
            "Visible"
        );
    }

    #[test]
    fn text_skips_single_quoted_attribute_with_greater_than() {
        assert_eq!(
            wd_text(&json!("<b class=label title='one > two' hidden>First</b><br>Next")),
            "First\nNext"
        );
    }

    #[test]
    fn text_unterminated_quote_falls_back_to_first_greater_than() {
        assert_eq!(wd_text(&json!("<x-meter title='m > n>OK</x-meter>")), "n>OK");
        assert_eq!(wd_text(&json!("A<x-meter title='m > n>OK</x-meter>")), "A n>OK");
    }

    #[test]
    fn text_non_ascii_tag_falls_back_to_legacy_rule() {
        assert_eq!(wd_text(&json!("<x-α title='m > n'>OK</x-α>")), "n'>OK");
        assert_eq!(wd_text(&json!("A<x-α title='m > n'>OK</x-α>")), "A n'>OK");
    }

    #[test]
    fn entities_and_text() {
        assert_eq!(wd_entities("a &amp; b &lt;x&gt; &#39;q&#39;"), "a & b <x> 'q'");
        let v = json!("<p>line1</p><p>line2<br>line3</p>");
        assert_eq!(wd_text(&v), "line1\nline2\nline3");
        assert_eq!(wd_plain_html(&json!("a<b>\nc")), "a&lt;b&gt;<br>c");
    }

    #[test]
    fn wd_url_str_rejects_smuggling_userinfo_controls_and_oversize() {
        // valid https url passes verbatim
        assert_eq!(wd_url_str("https://gamebanana.com/mods/1"), "https://gamebanana.com/mods/1");
        // non-https rejected
        assert_eq!(wd_url_str("http://gamebanana.com/x"), "");
        // empty authority rejected
        assert_eq!(wd_url_str("https://"), "");
        // WHATWG host parsing (both `new URL` and the url crate) rewrites
        // triple-slash into a host — canonical output matches the oracle
        assert_eq!(wd_url_str("https:///path"), "https://path/");
        // userinfo smuggling rejected
        assert_eq!(wd_url_str("https://good.com@evil.com/x"), "");
        // backslash smuggling rejected
        assert_eq!(wd_url_str("https://evil.com\\good.com/x"), "");
        // leading/trailing whitespace incl. control is trimmed like the oracle href
        assert_eq!(wd_url_str("https://a.com/x
"), "https://a.com/x");
        // spaces in catalogue image URLs canonicalize to %20 (new URL().href)
        assert_eq!(wd_url_str("https://a.com/x y"), "https://a.com/x%20y");
        // interior control chars that trimming cannot reach are still rejected
        assert_eq!(wd_url_str("https://a.com/x
y"), "");
        // apostrophe survives (encodeURIComponent leaves it unescaped)
        assert_eq!(wd_url_str("https://a.com/it's fine"), "https://a.com/it's%20fine");
        // quote injection rejected
        assert_eq!(wd_url_str("https://a.com/\"x"), "");
        // oversize rejected (2049 chars)
        let long = format!("https://a.com/{}", "x".repeat(2048));
        assert_eq!(wd_url_str(&long), "");
    }
}
