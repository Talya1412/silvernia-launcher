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
                    // oracle `{id: tg.id ?? fallback, ...tg}` — the generated id
                    // leads the key order, the tag's own keys follow.
                    let generated = format!("{}-{}", prefix, idx);
                    let mut rebuilt = Map::new();
                    rebuilt.insert("id".into(), json!(generated));
                    for (k, v) in t.clone() {
                        rebuilt.insert(k, v);
                    }
                    *t = rebuilt;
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

pub fn cache_file(ctx: &Ctx) -> std::path::PathBuf {
    ctx.user_data.join("silver-workshop-cache.json")
}

/// shared translation pass used by both the `silver:workshop` handler (oracle:
/// `_wsRunTr(merged.items, false)` inline before re-overlay) and
/// `silver:workshop-translate`. Incremental through the persistent vi cache;
/// non-fatal by contract.
/// Oracle `_wsRunTr` request projection: the catalogue fields are
/// `variantName`/`collectionName` (NOT `variant`/`collection` — that mismatch
/// silently starved the vi overlay of variant/collection translations).
pub(crate) fn translate_req_from_item(m: &Value) -> Option<crate::workshopdl::TranslateReqItem> {
    let id = m.get("id").and_then(|v| v.as_u64())?;
    let pick = |keys: &[&str]| -> String {
        for k in keys {
            if let Some(s) = m.get(*k).and_then(|v| v.as_str()) {
                return s.to_string();
            }
        }
        String::new()
    };
    Some(crate::workshopdl::TranslateReqItem {
        id,
        updated_at: pick(&["updatedAt", "updated_at"]),
        name: pick(&["name"]),
        name_en: pick(&["nameEn", "name_en"]),
        desc: pick(&["description", "desc"]),
        desc_en: pick(&["descriptionEn", "desc_en"]),
        variant: pick(&["variantName"]),
        collection: pick(&["collectionName"]),
    })
}

pub fn run_translate_pass(ctx: &Ctx, items: &[Value], force: bool) {
    let reqs: Vec<crate::workshopdl::TranslateReqItem> = items
        .iter()
        .filter_map(translate_req_from_item)
        .collect();
    if reqs.is_empty() {
        return;
    }
    let cache_path = ctx.user_data.join("silver-workshop-vi-cache.json");
    let _ = crate::workshopdl::translate_workshop_items(reqs, &cache_path, force);
}

fn assemble(snap: Option<Value>, extra: Option<Value>, ctx: &Ctx) -> Value {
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

/// Port of the `n("silver:workshop",…)` handler: cached mode reads the shared
/// vS state without network; sync/full refresh the Modulus snapshot (failure
/// keeps the previous snapshot and never overwrites the cache) plus the
/// GB/Nexus extras (60s throttle unless full), merge, run the translation
/// pass inline, then re-overlay.
pub fn workshop(ctx: &Ctx, mode: &str) -> Value {
    let file = cache_file(ctx);
    let extra_path = ctx.user_data.join("silver-workshop-extra-cache.json");
    if mode == "cached" {
        let snap = crate::modcatalog::load(&file, "cached").ok().flatten();
        let extra = read_json_file(&extra_path);
        return assemble(snap, extra, ctx);
    }
    // sync / full: refresh both catalogs; oracle fetches them concurrently —
    // the extras run on a worker thread so a slow network overlaps rather than adds.
    let file2 = file.clone();
    let mode_owned = mode.to_string();
    let cat_handle = std::thread::spawn(move || {
        match crate::modcatalog::load(&file2, &mode_owned) {
            Ok(s) => s,
            Err(_) => crate::modcatalog::snapshot(&file2),
        }
    });
    let force_extra = mode == "full";
    let extra_path2 = extra_path.clone();
    let ex_handle = std::thread::spawn(move || {
        crate::syncextra::fetch_extra_throttled(&extra_path2, force_extra);
        read_json_file(&extra_path2)
    });
    let snap = cat_handle.join().unwrap_or(None);
    let extra = ex_handle.join().unwrap_or(None);
    let merged = assemble(snap.clone(), extra.clone(), ctx);
    let items = merged.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if !items.is_empty() {
        run_translate_pass(ctx, &items, false);
        return assemble(snap, extra, ctx);
    }
    merged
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
    let file = cache_file(ctx);
    let snap = crate::modcatalog::snapshot(&file)
        .or_else(|| crate::modcatalog::load(&file, "sync").ok().flatten())
        .or_else(|| crate::modcatalog::snapshot(&file));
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

/// `silver:workshop-translate` — port of main_full.cjs @1582111. Merges the
/// cached snapshot with the extra catalog overlay, batch-translates all items
/// through the persistent Vietnamese disk cache (force re-translates), then
/// returns the freshly overlaid merge — exactly like the Electron handler which
/// re-runs `_wsMergeAndOverlay` after the translation pass.
pub fn workshop_translate(ctx: &Ctx, force: bool) -> Value {
    // oracle: snapshot ?? load("cached") ?? load("sync").catch(null); extras
    // read-then-fetch fallback; translate(force) then re-overlay.
    let file = cache_file(ctx);
    let snap = crate::modcatalog::snapshot(&file)
        .or_else(|| crate::modcatalog::load(&file, "cached").ok().flatten())
        .or_else(|| crate::modcatalog::load(&file, "sync").ok().flatten())
        .or_else(|| crate::modcatalog::snapshot(&file));
    let extra_path = ctx.user_data.join("silver-workshop-extra-cache.json");
    let extra = read_json_file(&extra_path).or_else(|| {
        crate::syncextra::fetch_extra_throttled(&extra_path, false);
        read_json_file(&extra_path)
    });
    let merged = assemble(snap.clone(), extra.clone(), ctx);
    let items = merged.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if !items.is_empty() {
        run_translate_pass(ctx, &items, force);
    }
    assemble(snap, extra, ctx)
}

#[cfg(test)]
mod tests {

    #[test]
    fn translate_req_carries_variant_and_collection_from_catalogue_fields() {
        // Oracle `_wsRunTr` reads m.variantName / m.collectionName; a regression
        // to the bare `variant`/`collection` keys must fail this test.
        let item = json!({
            "id": 10937,
            "updatedAt": "2026-12-20T10:00:00.000Z",
            "name": "灰姑娘-泳装与体型物理",
            "nameEn": "Cinderella-Phoenix Outfit",
            "description": "说明",
            "descriptionEn": "desc",
            "variantName": "V1.0",
            "collectionName": "泳装与体型物理"
        });
        let req = super::translate_req_from_item(&item).expect("request item");
        assert_eq!(req.variant, "V1.0");
        assert_eq!(req.collection, "泳装与体型物理");
        assert_eq!(req.name_en, "Cinderella-Phoenix Outfit");
        // bare keys must NOT be picked up (oracle parity: they do not exist in the catalogue)
        let bare = json!({"id": 1, "variant": "X", "collection": "Y"});
        let req2 = super::translate_req_from_item(&bare).expect("request item");
        assert_eq!(req2.variant, "");
        assert_eq!(req2.collection, "");
    }
    use super::*;
    use crate::readers::Ctx;

    fn ctx_for(ud: &std::path::Path) -> Ctx {
        Ctx { user_data: ud.to_path_buf(), game: None }
    }

    #[test]
    fn gb_url_and_gb_id_extract_from_field_and_description() {
        // direct gbModUrl field wins
        let m = json!({"gbModUrl": "https://gamebanana.com/mods/123"});
        assert_eq!(gb_url(&m).as_deref(), Some("https://gamebanana.com/mods/123"));
        // extract from description text
        let m = json!({"description": "see https://gamebanana.com/mods/222444 for info"});
        assert_eq!(gb_url(&m).as_deref(), Some("https://gamebanana.com/mods/222444"));
        // http variant inside descriptionEn
        let m = json!({"descriptionEn": "get it at http://gamebanana.com/mods/333 now"});
        assert_eq!(gb_url(&m).as_deref(), Some("http://gamebanana.com/mods/333"));
        // none when absent
        let m = json!({"description": "no links here"});
        assert!(gb_url(&m).is_none());
        // gb_id: numeric field
        assert_eq!(gb_id(&json!({"gbModId": 42})), 42);
        // gb_id: string numeric field
        assert_eq!(gb_id(&json!({"gbModId": "99"})), 99);
        // gb_id: extracted from url
        assert_eq!(gb_id(&json!({"gbModUrl": "https://gamebanana.com/mods/555123"})), 555123);
        // gb_id: empty object -> 0
        assert_eq!(gb_id(&json!({})), 0);
    }

    #[test]
    fn merge_and_overlay_merges_updates_marks_dups_and_tags_ids() {
        let snap = json!({"items": [{
            "id": 1,
            "description": "https://gamebanana.com/mods/777",
            "updatedAt": "2025-01-01",
            "version": "1.0"
        }]});
        let extra = json!({
            "gamebanana": [{
                "id": 10,
                "gbModId": 777,
                "updatedAt": "2025-02-01",
                "version": "2.0",
                "tags": [{"name": "a"}, {"id": "keep", "name": "b"}]
            }],
            "nexus": [{
                "id": 20,
                "tags": [{"name": "c"}]
            }]
        });
        let merged = merge_and_overlay(Some(snap), Some(extra));
        assert_eq!(merged.len(), 3);
        // modulus item: source tagged, gbModUrl lifted, updatedAt/version overwritten by newer gb entry
        assert_eq!(merged[0]["catalogSource"], "modulus");
        assert_eq!(merged[0]["gbModUrl"], "https://gamebanana.com/mods/777");
        assert_eq!(merged[0]["updatedAt"], "2025-02-01");
        assert_eq!(merged[0]["version"], "2.0");
        // gamebanana item: source tagged, dupOfModulus because gbModId 777 matches the modulus item
        assert_eq!(merged[1]["catalogSource"], "gamebanana");
        assert_eq!(merged[1]["dupOfModulus"], true);
        assert_eq!(merged[1]["tags"][0]["id"], "gb-10-0");
        assert_eq!(merged[1]["tags"][1]["id"], "keep");
        // nexus item: source tagged, missing tag ids filled
        assert_eq!(merged[2]["catalogSource"], "nexus");
        assert_eq!(merged[2]["tags"][0]["id"], "nx-20-0");
        // empty inputs produce empty output
        assert!(merge_and_overlay(None, None).is_empty());
    }

    #[test]
    fn overlay_vi_and_workshop_cached_hydrate_notices() {
        // overlay_vi copies translation fields keyed by stringified id
        let items = vec![json!({"id": 5, "name": "Orig"}), json!({"id": 6, "name": "NoTr"})];
        let vi = json!({"5": {"nameVi": "Ten", "descVi": "Mo ta", "variantVi": "Bien the", "collectionVi": "Bo suu tap"}});
        let overlaid = overlay_vi(items, &vi);
        assert_eq!(overlaid[0]["nameVi"], "Ten");
        assert_eq!(overlaid[0]["descriptionVi"], "Mo ta");
        assert_eq!(overlaid[0]["variantVi"], "Bien the");
        assert_eq!(overlaid[0]["collectionVi"], "Bo suu tap");
        assert!(overlaid[1].get("nameVi").is_none());

        // workshop("cached") strips channel, marks ready, overlays vi, hydrates notice entries
        let ud = crate::testutil::unique_dir("ws-cached");
        std::fs::write(
            ud.join("silver-workshop-cache.json"),
            r#"{"channel":"toolbox","state":"ready","items":[{"id":5,"name":"Orig","gameId":"silver-palace"}],"notice":{"syncedAt":"2025-01-02T00:00:00.000Z","added":[{"id":5}],"updated":[]}}"#,
        )
        .unwrap();
        std::fs::write(ud.join("silver-workshop-vi-cache.json"), r#"{"5":{"nameVi":"Ten"}}"#).unwrap();
        let ctx = ctx_for(&ud);
        let out = workshop(&ctx, "cached");
        assert!(out.get("channel").is_none());
        assert_eq!(out["state"], "ready");
        assert_eq!(out["items"][0]["nameVi"], "Ten");
        // notice entry with only {"id":5} must be hydrated to the full item
        assert_eq!(out["notice"]["added"][0]["name"], "Orig");
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn mods_workshop_updates_normalizes_cb_entries_and_returns_null_when_empty() {
        let ud = crate::testutil::unique_dir("ws-updates");
        let ctx = ctx_for(&ud);
        // missing file -> Null
        assert!(mods_workshop_updates(&ctx).is_null());
        // pending with empty added/updated -> Null
        std::fs::write(ud.join("workshop-seen.json"), r#"{"pending":{"syncedAt":"2025-03-01","added":[],"updated":[]}}"#).unwrap();
        assert!(mods_workshop_updates(&ctx).is_null());
        // populated pending: kind forcing, insecure image dropped, missing id skipped
        std::fs::write(
            ud.join("workshop-seen.json"),
            r#"{"pending":{"syncedAt":"2025-03-01","added":[
                {"id":1,"name":"LuaMod","kind":"lua","imageUrl":"https://img/x.png"},
                {"id":2,"name":"Insecure","kind":"custom","imageUrl":"http://img/x.png"},
                {"name":"NoId"}
            ],"updated":[]}}"#,
        )
        .unwrap();
        let out = mods_workshop_updates(&ctx);
        assert!(!out.is_null());
        assert_eq!(out["syncedAt"], "2025-03-01");
        let added = out["added"].as_array().unwrap();
        assert_eq!(added.len(), 2);
        // entry 1: lua kind preserved, https image kept
        assert_eq!(added[0]["kind"], "lua");
        assert_eq!(added[0]["imageUrl"], "https://img/x.png");
        // entry 2: non-lua kind forced to 3dmigoto, insecure imageUrl absent
        assert_eq!(added[1]["kind"], "3dmigoto");
        assert!(added[1].get("imageUrl").is_none());
        let _ = std::fs::remove_dir_all(&ud);
    }

    #[test]
    fn everlight_config_and_workshop_auto_download_paths() {
        // everlight_config with no game: fixed defaults
        let ud = crate::testutil::unique_dir("ws-everlight");
        let ctx = ctx_for(&ud);
        let out = everlight_config(&ctx);
        assert_eq!(out, json!({"installed": false, "luaScripting": false, "thirdPartyModules": true}));

        // with a fake bin dir: dbghelp.dll present + security section parsed
        let bin = ud.join("bin");
        let cfgdir = bin.join("Everlight").join("Configuration");
        std::fs::create_dir_all(&cfgdir).unwrap();
        std::fs::write(bin.join("dbghelp.dll"), b"x").unwrap();
        std::fs::write(cfgdir.join("Everlight.cfg"), "[security]\r\nlua_scripting = true\r\nthird_party_modules = false\r\n").unwrap();
        let ctx = Ctx {
            user_data: ud.clone(),
            game: Some(crate::game::GameLayout {
                root: ud.clone(),
                exe: bin.join("game.exe"),
                bin_dir: bin.clone(),
                launcher: None,
            }),
        };
        let out = everlight_config(&ctx);
        assert_eq!(out["installed"], true);
        assert_eq!(out["luaScripting"], true);
        assert_eq!(out["thirdPartyModules"], false);

        // auto-download with empty cache: ok:true, total:0
        // oracle fallback chain snapshot ?? sync hits the network — point the
        // modulus base at a closed port so the fetch fails fast and the test
        // stays deterministic (failed fetch = no snapshot, oracle semantics).
        let _lock = crate::modcatalog::tests::env_lock().lock().unwrap_or_else(|e| e.into_inner());
        let prev_base = std::env::var("SILVERNIA_MODULUS_BASE").ok();
        std::env::set_var("SILVERNIA_MODULUS_BASE", "http://127.0.0.1:9");
        let ctx2 = ctx_for(&ud);
        let out = workshop_auto_download(&ctx2, &json!({}));
        assert_eq!(out["ok"], true);
        assert_eq!(out["total"], 0);

        // cache item installed at the same version: nothing needed -> ok:true total:0
        // fresh user-data dir: the vS state machine is process-global per cache
        // file and restores once — the oracle never re-reads a cache that
        // appears after first use in the same process.
        let ud = crate::testutil::unique_dir("ws-everlight2");
        let ctx2 = ctx_for(&ud);
        std::fs::write(
            ud.join("silver-workshop-cache.json"),
            r#"{"channel":"toolbox","state":"ready","items":[{"id":1,"name":"m","gameId":"silver-palace","description":"get it at https://gamebanana.com/mods/777","version":"1.0","updatedAt":"2025-01-01"}]}"#,
        )
        .unwrap();
        std::fs::write(ud.join("silver-workshop-installed.json"), r#"{"1":{"version":"1.0","updatedAt":"2025-01-01"}}"#).unwrap();
        let out = workshop_auto_download(&ctx2, &json!({}));
        assert_eq!(out["ok"], true);
        assert_eq!(out["total"], 0);

        // same cache without the installed record: candidate exists -> unsupported
        std::fs::remove_file(ud.join("silver-workshop-installed.json")).unwrap();
        let out = workshop_auto_download(&ctx2, &json!({}));
        assert_eq!(out["ok"], false);
        assert_eq!(out["error"]["code"], "unsupported");
        match &prev_base {
            Some(v) => std::env::set_var("SILVERNIA_MODULUS_BASE", v),
            None => std::env::remove_var("SILVERNIA_MODULUS_BASE"),
        }
        let _ = std::fs::remove_dir_all(&ud);
    }
}
