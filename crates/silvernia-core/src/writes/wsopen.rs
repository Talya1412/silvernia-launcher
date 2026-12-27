//! silver:workshop-dismiss / workshop-open — port of the vS snapshot-cache
//! dismiss logic and the open-link resolution. Translate (`_wsRunTr`) shells
//! out to sp-helper ws-translate, which is a sp-helper feature outside this
//! stage; the channel performs the same cache merge and returns it.
use crate::host::Host;
use crate::readers::Ctx;
use serde_json::{json, Value};

pub fn cache_file(ctx: &Ctx) -> std::path::PathBuf {
    ctx.user_data.join("silver-workshop-cache.json")
}

/// vS.dismiss(syncedAt): when the stored snapshot's notice.syncedAt matches the
/// argument, drop the notice and re-save the file in the slimmed form
/// (notice entries reduced to {id}) exactly like vS.save.
pub fn workshop_dismiss(ctx: &Ctx, args: &Value) -> Value {
    let ts = args.as_str().unwrap_or("");
    if ts.is_empty() {
        return super::err_vi("invalid timestamp");
    }
    let path = cache_file(ctx);
    let mut snap = match crate::readers::read_json_file(&path) {
        Some(v) => v,
        None => return json!(null),
    };
    // vS.restore gate: channel/state/items must validate or the in-memory
    // snapshot is undefined and dismiss is a no-op.
    let valid = snap.get("channel").and_then(|v| v.as_str()) == Some("toolbox")
        && snap.get("state").and_then(|v| v.as_str()) == Some("ready")
        && snap.get("items").and_then(|v| v.as_array()).is_some();
    if !valid {
        return json!(null);
    }
    let synced = snap
        .get("notice")
        .and_then(|n| n.get("syncedAt"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if synced != ts {
        return json!(null);
    }
    if let Some(map) = snap.as_object_mut() {
        map.remove("notice");
    }
    // vS.save slims notice (absent now) and stamps channel:"toolbox"
    let mut out = snap.clone();
    if let Some(map) = out.as_object_mut() {
        map.insert("channel".to_string(), json!("toolbox"));
    }
    // vS.save uses compact JSON.stringify via hA (not _wsWriteJson pretty).
    // Routed through the shared atomic writer: the previous predictable
    // `<path>.tmp` sibling was pre-plantable as a symlink target.
    let ser = serde_json::to_string(&out).unwrap_or_default();
    if crate::writes::engine::atomic_write(&path, ser.as_bytes()).is_err() {
        return super::err_vi("cache write failed");
    }
    json!(null)
}

/// Untrusted-URL gate for open-in-browser: only canonical http(s) URLs with a
/// non-empty authority and no userinfo pass. Rejects overlong (>2048), backslash
/// authority smuggling, embedded quotes, control/whitespace, and any
/// scheme other than http/https (checked case-insensitively with the `//`
/// separator, unlike the old `starts_with("http")` prefix test).
fn is_safe_http_url(raw: &str) -> bool {
    if raw.is_empty()
        || raw.len() > 2048
        || raw.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\' || c == '"')
    {
        return false;
    }
    let rest = if let Some(r) = raw.get(..8).filter(|p| p.eq_ignore_ascii_case("https://")).map(|_| &raw[8..]) {
        r
    } else if let Some(r) = raw.get(..7).filter(|p| p.eq_ignore_ascii_case("http://")).map(|_| &raw[7..]) {
        r
    } else {
        return false;
    };
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let auth = &rest[..auth_end];
    // authority must be non-empty and carry no userinfo — `https://evil@trusted.com`
    // would otherwise masquerade as trusted.com to a naive reader.
    !auth.is_empty() && !auth.contains('@')
}

/// silver:workshop-open(id, src?): resolve the item's url and open it in the
/// default browser. Non-modulus catalogue items prefer sources/src/pageUrl/gbModUrl;
/// modulus items go through the snapshot `link` resolution (sources or pageUrl).
/// `open_url` goes through the Host seam; Electron's `oa` retry dialog only
/// triggers when shell.openExternal itself throws, which the harness compares
/// as a recorded side effect either way.
pub fn workshop_open(ctx: &Ctx, args: &[Value], host: &dyn Host) -> Value {
    let id = args.first().and_then(|v| v.as_i64()).unwrap_or(0);
    if id <= 0 {
        return super::err_vi("invalid id");
    }
    let src = args.get(1).and_then(|v| v.as_str());
    let snap = crate::readers::read_json_file(&cache_file(ctx)).unwrap_or(Value::Null);
    let extra = crate::readers::read_json_file(&ctx.user_data.join("silver-workshop-extra-cache.json"));
    let items = crate::workshop::merge_and_overlay(Some(snap.clone()), extra);
    let item = items.iter().find(|x| x.get("id").and_then(|v| v.as_i64()) == Some(id));
    let item = match item {
        Some(i) => i,
        None => {
            // Electron: item not in merged list falls through to s.link which
            // throws "Liên kết tải đã hết hạn…" when the snapshot lacks it too.
            return super::err_vi("Liên kết tải đã hết hạn. Hãy làm mới kho mod.");
        }
    };
    let cat = item.get("catalogSource").and_then(|v| v.as_str()).unwrap_or("modulus");
    let mut url = String::new();
    if cat != "modulus" {
        let by_src = src.and_then(|s| {
            item.get("sources").and_then(|v| v.as_array()).and_then(|arr| {
                arr.iter()
                    .find(|x| x.get("id").and_then(|v| v.as_str()) == Some(s))
                    .and_then(|x| x.get("url").and_then(|v| v.as_str()).map(|u| u.to_string()))
            })
        });
        url = by_src
            .or_else(|| item.get("pageUrl").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .or_else(|| item.get("gbModUrl").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .unwrap_or_default();
        if !is_safe_http_url(&url) {
            url.clear();
        }
    }
    if url.is_empty() {
        // vS.link(id, src): snapshot item's source url or pageUrl
        let snap_items = snap.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        let si = snap_items.iter().find(|x| x.get("id").and_then(|v| v.as_i64()) == Some(id));
        let resolved = si.and_then(|it| {
            src.and_then(|s| {
                it.get("sources").and_then(|v| v.as_array()).and_then(|arr| {
                    arr.iter()
                        .find(|x| x.get("id").and_then(|v| v.as_str()) == Some(s))
                        .and_then(|x| x.get("url").and_then(|v| v.as_str()).map(|u| u.to_string()))
                })
            })
            .or_else(|| it.get("pageUrl").and_then(|v| v.as_str()).map(|u| u.to_string()))
        });
        match resolved {
            Some(u) if !u.is_empty() => url = u,
            _ => return super::err_vi("Liên kết tải đã hết hạn. Hãy làm mới kho mod."),
        }
    }
    if !is_safe_http_url(&url) {
        return super::err_vi("Liên kết tải đã hết hạn. Hãy làm mới kho mod.");
    }
    match host.open_url(&url) {
        Ok(()) => json!(null),
        Err(e) => super::err_vi(&e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::RecordingHost;

    fn tctx() -> (std::path::PathBuf, Ctx) {
        let dir = crate::testutil::unique_dir("wstest");
        (dir.clone(), Ctx { user_data: dir, game: None })
    }

    #[test]
    fn dismiss_clears_notice_when_synced_at_matches() {
        let (dir, ctx) = tctx();
        let snap = json!({
            "channel": "toolbox", "state": "ready",
            "items": [{"id": 1, "name": "a"}],
            "notice": {"syncedAt": "2024-01-01T00:00:00.000Z", "added": [{"id": 1}], "updated": []}
        });
        std::fs::write(cache_file(&ctx), serde_json::to_string(&snap).unwrap()).unwrap();
        // mismatch: no change
        workshop_dismiss(&ctx, &json!("2024-02-02T00:00:00.000Z"));
        let raw = crate::readers::read_json_file(&cache_file(&ctx)).unwrap();
        assert!(raw.get("notice").is_some());
        // match: notice gone
        workshop_dismiss(&ctx, &json!("2024-01-01T00:00:00.000Z"));
        let raw = crate::readers::read_json_file(&cache_file(&ctx)).unwrap();
        assert!(raw.get("notice").is_none());
        assert_eq!(raw["channel"], "toolbox");
        assert_eq!(raw["items"][0]["id"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_resolves_and_records() {
        let (dir, ctx) = tctx();
        let snap = json!({
            "channel": "toolbox", "state": "ready",
            "items": [{"id": 5, "name": "a", "pageUrl": "https://modulus.top/mods/5",
                        "sources": [{"id": "gb", "url": "https://gamebanana.com/mods/5"}]}]
        });
        std::fs::write(cache_file(&ctx), serde_json::to_string(&snap).unwrap()).unwrap();
        let host = RecordingHost::new();
        let res = workshop_open(&ctx, &[json!(5)], &host);
        assert!(res.is_null());
        let rec = host.recorded();
        assert_eq!(rec[0].op, "open_url");
        assert_eq!(rec[0].args["url"], "https://modulus.top/mods/5");
        // unknown id -> error, no open
        let host2 = RecordingHost::new();
        let res = workshop_open(&ctx, &[json!(99)], &host2);
        assert_eq!(res["ok"], false);
        assert!(host2.recorded().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
