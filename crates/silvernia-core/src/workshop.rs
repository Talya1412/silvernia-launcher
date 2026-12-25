use crate::readers::{read_json_file, Ctx};
use serde_json::{json, Map, Value};

fn gb_url(m: &Value) -> Option<String> {
    if let Some(u) = m.get("gbModUrl").and_then(|v| v.as_str()) {
        return Some(u.to_string());
    }
    let txt = format!(
        "{} {}",
        m.get("description").and_then(|v| v.as_str()).unwrap_or(""),
        m.get("descriptionEn").and_then(|v| v.as_str()).unwrap_or("")
    );
    extract_gb_url(&txt)
}

fn extract_gb_url(txt: &str) -> Option<String> {
    let needle = "gamebanana.com/mods/";
    for (proto_len, start) in [("https://".len(), txt.find("https://gamebanana.com/mods/")), ("http://".len(), txt.find("http://gamebanana.com/mods/"))] {
        if let Some(i) = start {
            let rest = &txt[i..];
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || "/:.-_".contains(c))).unwrap_or(rest.len());
            let _ = proto_len;
            return Some(rest[..end].to_string());
        }
    }
    let _ = needle;
    None
}

fn gb_id(m: &Value) -> u64 {
    if let Some(id) = m.get("gbModId").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))) {
        return id;
    }
    if let Some(u) = gb_url(m) {
        if let Some(pos) = u.find("/mods/") {
            let rest = &u[pos + 6..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            return digits.parse().unwrap_or(0);
        }
    }
    0
}

pub fn merge_and_overlay(snap: Option<Value>, extra: Option<Value>) -> Vec<Value> {
    let mod_items: Vec<Value> = snap.as_ref().and_then(|s| s.get("items").and_then(|v| v.as_array()).cloned()).unwrap_or_default();
    let gb_list: Vec<Value> = extra.as_ref().and_then(|e| e.get("gamebanana").and_then(|v| v.as_array()).cloned()).unwrap_or_default();
    let nx_list: Vec<Value> = extra.as_ref().and_then(|e| e.get("nexus").and_then(|v| v.as_array()).cloned()).unwrap_or_default();

    let mut gb_by_id: std::collections::HashMap<u64, Value> = std::collections::HashMap::new();
    for gm in &gb_list {
        let gid = gm.get("gbModId").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
        if gid != 0 {
            gb_by_id.insert(gid, gm.clone());
        }
    }

    let mut mod_gb_ids: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut combined: Vec<Value> = vec![];

    for m in &mod_items {
        let mut obj = m.clone();
        let gb = gb_url(m);
        let gid = gb_id(m);
        if gid != 0 {
            mod_gb_ids.insert(gid);
        }
        if let Some(map) = obj.as_object_mut() {
            map.insert("catalogSource".into(), json!("modulus"));
            if let Some(u) = &gb {
                map.insert("gbModUrl".into(), json!(u));
            }
            if let Some(gm) = gb_by_id.get(&gid) {
                let gm_upd = gm.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                let m_upd = m.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                if !gm_upd.is_empty() && (m_upd.is_empty() || gm_upd > m_upd) {
                    map.insert("updatedAt".into(), json!(gm_upd));
                    if let Some(ver) = gm.get("version") {
                        map.insert("version".into(), ver.clone());
                    }
                }
            }
        }
        combined.push(obj);
    }

    for m in &gb_list {
        let mut obj = m.clone();
        let gid = m.get("gbModId").and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
        if let Some(map) = obj.as_object_mut() {
            map.insert("catalogSource".into(), json!("gamebanana"));
            tag_ids(map, &format!("gb-{}", m.get("id").and_then(|v| v.as_u64()).unwrap_or(0)));
            if gid != 0 && mod_gb_ids.contains(&gid) {
                map.insert("dupOfModulus".into(), json!(true));
            }
        }
        combined.push(obj);
    }

    for m in &nx_list {
        let mut obj = m.clone();
        if let Some(map) = obj.as_object_mut() {
            map.insert("catalogSource".into(), json!("nexus"));
            tag_ids(map, &format!("nx-{}", m.get("id").and_then(|v| v.as_u64()).unwrap_or(0)));
        }
        combined.push(obj);
    }

    combined
}

fn tag_ids(map: &mut Map<String, Value>, prefix: &str) {
    if let Some(tags) = map.get_mut("tags").and_then(|v| v.as_array_mut()) {
        for (idx, tg) in tags.iter_mut().enumerate() {
            if let Some(t) = tg.as_object_mut() {
                if t.get("id").is_none() {
                    t.insert("id".into(), json!(format!("{}-{}", prefix, idx)));
                }
            }
        }
    }
}

pub fn overlay_vi(items: Vec<Value>, vi_cache: &Value) -> Vec<Value> {
    items
        .into_iter()
        .map(|mut m| {
            let id = m.get("id").map(|v| v.to_string()).unwrap_or_default();
            if let Some(tr) = vi_cache.get(&id) {
                if let Some(map) = m.as_object_mut() {
                    if let Some(v) = tr.get("nameVi") {
                        map.insert("nameVi".into(), v.clone());
                    }
                    if let Some(v) = tr.get("descVi") {
                        map.insert("descriptionVi".into(), v.clone());
                    }
                    if let Some(v) = tr.get("variantVi") {
                        map.insert("variantVi".into(), v.clone());
                    }
                    if let Some(v) = tr.get("collectionVi") {
                        map.insert("collectionVi".into(), v.clone());
                    }
                }
            }
            m
        })
        .collect()
}

pub fn workshop(ctx: &Ctx, mode: &str) -> Value {
    if mode == "sync" || mode == "full" {
        let cache = ctx.user_data.join("silver-workshop-extra-cache.json");
        let _ = crate::syncextra::fetch_extra_catalogs(&cache);
    }
    let snap = read_json_file(&ctx.user_data.join("silver-workshop-cache.json"));
    let extra = read_json_file(&ctx.user_data.join("silver-workshop-extra-cache.json"));
    let items = merge_and_overlay(snap.clone(), extra);
    let vi = read_json_file(&ctx.user_data.join("silver-workshop-vi-cache.json")).unwrap_or_else(|| json!({}));
    let raw_items = snap.as_ref().and_then(|s| s.get("items").and_then(|v| v.as_array()).cloned()).unwrap_or_default();
    let overlaid = overlay_vi(items, &vi);
    let mut out = snap.unwrap_or_else(|| json!({}));
    if let Some(map) = out.as_object_mut() {
        map.remove("channel");
        map.insert("state".into(), json!("ready"));
        map.insert("items".into(), json!(overlaid.clone()));
        if let Some(notice) = map.get_mut("notice").and_then(|n| n.as_object_mut()) {
            for key in ["added", "updated"] {
                if let Some(arr) = notice.get_mut(key).and_then(|v| v.as_array_mut()) {
                    for entry in arr.iter_mut() {
                        let id = entry.get("id").cloned();
                        if let Some(id) = id {
                            if let Some(full) = raw_items.iter().find(|m| m.get("id") == Some(&id)) {
                                *entry = full.clone();
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

pub fn workshop_installed(ctx: &Ctx) -> Value {
    read_json_file(&ctx.user_data.join("silver-workshop-installed.json")).unwrap_or_else(|| json!({}))
}

pub fn mods_workshop_cached(ctx: &Ctx) -> Value {
    let mut cache = read_json_file(&ctx.user_data.join("workshop-cache.json")).unwrap_or_else(|| json!({}));
    if let Some(map) = cache.as_object_mut() {
        map.remove("channel");
        map.insert("cached".into(), json!(true));
    }
    cache
}

pub fn mods_workshop_liked(ctx: &Ctx) -> Value {
    read_json_file(&ctx.user_data.join("workshop-likes.json"))
        .and_then(|v| v.get("liked").cloned())
        .unwrap_or_else(|| json!([]))
}

// Port of Electron FS.updates(): read <userData>/workshop-seen.json, validate shape,
// normalize entries through the CB mapper, return pending or null.
pub fn mods_workshop_updates(ctx: &Ctx) -> Value {
    let Some(raw) = read_json_file(&ctx.user_data.join("workshop-seen.json")) else {
        return Value::Null;
    };
    let Some(pending) = raw.get("pending") else {
        return Value::Null;
    };
    let (Some(added), Some(updated)) = (pending.get("added").and_then(|v| v.as_array()), pending.get("updated").and_then(|v| v.as_array())) else {
        return Value::Null;
    };
    let map_entries = |arr: &Vec<Value>| -> Vec<Value> {
        arr.iter().filter_map(cb_normalize).collect()
    };
    let added_v: Vec<Value> = map_entries(added);
    let updated_v: Vec<Value> = map_entries(updated);
    if added_v.is_empty() && updated_v.is_empty() {
        return Value::Null;
    }
    let synced_at = pending.get("syncedAt").map(|v| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }).unwrap_or_default();
    json!({"syncedAt": synced_at, "added": added_v, "updated": updated_v})
}

fn cb_normalize(t: &Value) -> Option<Value> {
    let id = t.get("id").and_then(|v| v.as_f64())?;
    let name = t.get("name").and_then(|v| v.as_str())?;
    let s200 = |key: &str| -> Option<String> {
        t.get(key).and_then(|v| v.as_str()).map(|x| x.chars().take(200).collect())
    };
    let mut o = serde_json::Map::new();
    o.insert("id".into(), json!(id));
    let kind = if t.get("kind").and_then(|v| v.as_str()) == Some("lua") { "lua" } else { "3dmigoto" };
    o.insert("kind".into(), json!(kind));
    let game_id = match t.get("gameId") {
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    };
    o.insert("gameId".into(), json!(game_id));
    o.insert("name".into(), json!(name.chars().take(200).collect::<String>()));
    if let Some(v) = s200("nameEn") { o.insert("nameEn".into(), json!(v)); }
    if let Some(v) = s200("characterName") { o.insert("characterName".into(), json!(v)); }
    o.insert("characterAliases".into(), json!([]));
    if let Some(v) = s200("author") { o.insert("author".into(), json!(v)); }
    o.insert("version".into(), json!(s200("version").unwrap_or_default()));
    if let Some(v) = s200("updatedAt") { o.insert("updatedAt".into(), json!(v)); }
    if let Some(img) = t.get("imageUrl").and_then(|v| v.as_str()).filter(|x| x.starts_with("https://")) {
        o.insert("imageUrl".into(), json!(img));
    }
    o.insert("images".into(), json!([]));
    o.insert("tags".into(), json!([]));
    o.insert("downloadCount".into(), json!(t.get("downloadCount").and_then(|v| v.as_f64()).unwrap_or(0.0)));
    o.insert("hasDirectInstall".into(), json!(false));
    o.insert("pageUrl".into(), json!(""));
    o.insert("sources".into(), json!([]));
    Some(Value::Object(o))
}

pub fn everlight_config(ctx: &Ctx) -> Value {
    let Some(bin) = ctx.bin_dir() else {
        return json!({"installed": false, "luaScripting": false, "thirdPartyModules": true});
    };
    let cfg_path = bin.join("Everlight").join("Configuration").join("Everlight.cfg");
    let installed = bin.join("dbghelp.dll").exists();
    let default_txt = "[security]\r\nroot_loading = true\r\nlua_scripting = false\r\nthird_party_modules = true\r\n";
    let txt = std::fs::read_to_string(&cfg_path).unwrap_or_else(|_| default_txt.to_string());
    let ini = crate::ini::Ini::parse(&txt);
    json!({
        "installed": installed,
        "luaScripting": ini.get_bool("security", "lua_scripting", false),
        "thirdPartyModules": ini.get_bool("security", "third_party_modules", true),
    })
}

pub fn extra_mods_list(ctx: &Ctx) -> Value {
    let items = read_json_file(&ctx.user_data.join("silver-workshop-extra-mods.json")).unwrap_or_else(|| json!([]));
    json!({"items": items, "everlight": everlight_config(ctx)})
}

pub fn workshop_account() -> Value {
    Value::Null
}

fn read_enc_key(fp: &std::path::Path) -> String {
    let Ok(raw) = std::fs::read_to_string(fp) else { return String::new() };
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    if let Some(enc) = raw.strip_prefix("enc:") {
        return crate::dpapi::decrypt_base64(enc).map(|s| s.trim().to_string()).unwrap_or_default();
    }
    raw.to_string()
}

pub fn workshop_auto_download(ctx: &Ctx, args: &Value) -> Value {
    let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("updates").to_string();
    let limit = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(5);
    let snap = read_json_file(&ctx.user_data.join("silver-workshop-cache.json"));
    let extra = read_json_file(&ctx.user_data.join("silver-workshop-extra-cache.json"));
    let items = merge_and_overlay(snap.clone(), extra);
    let inst_map = workshop_installed(ctx);
    let base = |skipped_running: bool, downloaded: i64, skipped: i64, failed: i64, errors: Value, total: i64, installed: Value, include_errors: bool| {
        let mut o = Map::new();
        o.insert("ok".into(), json!(true));
        o.insert("mode".into(), json!(mode));
        o.insert("skippedRunning".into(), json!(skipped_running));
        o.insert("downloaded".into(), json!(downloaded));
        o.insert("skipped".into(), json!(skipped));
        o.insert("failed".into(), json!(failed));
        if include_errors {
            o.insert("errors".into(), errors);
        }
        o.insert("total".into(), json!(total));
        o.insert("installed".into(), installed);
        Value::Object(o)
    };
    if items.is_empty() {
        let mut v = base(false, 0, 0, 0, json!([]), 0, inst_map, true);
        if let Some(m) = v.as_object_mut() {
            m.remove("total");
            m.insert("total".into(), json!(0));
        }
        return v;
    }
    if mode == "installed-updates" && crate::game::game_running() {
        let mut o = Map::new();
        o.insert("ok".into(), json!(true));
        o.insert("mode".into(), json!(mode));
        o.insert("skippedRunning".into(), json!(true));
        o.insert("downloaded".into(), json!(0));
        o.insert("skipped".into(), json!(0));
        o.insert("failed".into(), json!(0));
        o.insert("total".into(), json!(0));
        o.insert("installed".into(), inst_map);
        return Value::Object(o);
    }
    let has_nx_key = !read_enc_key(&ctx.user_data.join("nexus-api-key.txt")).is_empty();
    let is_outdated = |m: &Value, rec: Option<&Value>| -> bool {
        let Some(rec) = rec else { return false };
        let rv = rec.get("version").and_then(|v| v.as_str()).unwrap_or("");
        let mv = m.get("version").and_then(|v| v.as_str()).unwrap_or("1.0");
        if rv != mv {
            return true;
        }
        let mu = m.get("updatedAt").and_then(|v| v.as_str());
        if let Some(mu) = mu {
            if !mu.is_empty() && rec.get("updatedAt").and_then(|v| v.as_str()) != Some(mu) {
                return true;
            }
        }
        false
    };
    let can_dl = |m: &Value| -> bool {
        gb_url(m).is_some() || (has_nx_key && m.get("nexusModId").is_some())
    };
    let needs = |m: &Value| -> bool {
        if m.get("dupOfModulus").and_then(|v| v.as_bool()).unwrap_or(false) {
            return false;
        }
        if !can_dl(m) {
            return false;
        }
        let id = m.get("id").map(|v| v.to_string()).unwrap_or_default();
        let rec = inst_map.get(&id);
        match rec {
            None => true,
            Some(r) => is_outdated(m, Some(r)),
        }
    };
    let mut cands: Vec<Value> = vec![];
    if mode == "installed-updates" {
        for m in &items {
            let id = m.get("id").map(|v| v.to_string()).unwrap_or_default();
            if can_dl(m) && is_outdated(m, inst_map.get(&id)) {
                cands.push(m.clone());
            }
        }
    } else if mode == "notice" || mode == "updates" {
        let mut ids: std::collections::HashSet<String> = std::collections::HashSet::new();
        if let Some(notice) = snap.as_ref().and_then(|s| s.get("notice")) {
            for key in ["added", "updated"] {
                if let Some(arr) = notice.get(key).and_then(|v| v.as_array()) {
                    for e in arr {
                        if let Some(id) = e.get("id") {
                            ids.insert(id.to_string());
                        }
                    }
                }
            }
        }
        for m in &items {
            let id = m.get("id").map(|v| v.to_string()).unwrap_or_default();
            if ids.contains(&id) && needs(m) {
                cands.push(m.clone());
            }
        }
        if mode == "updates" && cands.is_empty() {
            let mut rest: Vec<Value> = items.iter().filter(|m| needs(m)).cloned().collect();
            rest.sort_by(|x, y| {
                let xa = x.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                let ya = y.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                ya.cmp(xa).then_with(|| {
                    let xi = x.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                    let yi = y.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                    yi.cmp(&xi)
                })
            });
            cands = rest.into_iter().take(limit as usize).collect();
        }
    } else {
        cands = items.iter().filter(|m| needs(m)).cloned().collect();
    }
    let total = cands.len() as i64;
    if total > 0 {
        return json!({"ok":false,"error":{"code":"unsupported","message":{"zh":"Rust 版尚未支持此功能。","en":"Bản Rust chưa hỗ trợ chức năng này."}}});
    }
    base(false, 0, 0, 0, json!([]), 0, inst_map, true)
}
