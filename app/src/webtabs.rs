use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{Emitter, Listener, LogicalPosition, LogicalSize, Manager, Position, Size, WebviewUrl};
use tauri::webview::{NewWindowResponse, WebviewBuilder};

pub struct WebTabEntry {
    pub wv: tauri::Webview,
    modulus: bool,
    pub history: Vec<String>,
    pub hindex: usize,
}

pub struct WebTabs(pub Mutex<HashMap<String, WebTabEntry>>);

/// Cap on simultaneous child webviews: each one is a full WebView2 process
/// tree, so an uncapped renderer could exhaust memory/handles by creating
/// thousands of `webtab-N` ids through the compromised-renderer IPC surface.
const MAX_WEBTABS: usize = 8;

/// Webview ids become Tauri window/webview labels. Restrict to a conservative
/// alphabet and reserve the main window's own label so a renderer can neither
/// target the main window nor inject label-control characters.
fn validate_webtab_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.len() > 64
        || id.eq_ignore_ascii_case("main")
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("invalid webtab id".into());
    }
    Ok(())
}

fn emit(app: &tauri::AppHandle, id: &str, kind: &str, url: &str) {
    let _ = app.emit("webtab-event", serde_json::json!({"id": id, "kind": kind, "url": url}));
}

pub fn host_allowed(url_str: &str) -> bool {
    // Reject oversize, control/whitespace and quote/angle/backtick injection
    // before parsing (backslash can smuggle the authority past a naive suffix
    // check; quotes/angles break out of downstream shell/html embedding).
    if url_str.len() > 2048
        || url_str.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '"' | '\'' | '<' | '>' | '`'))
    {
        return false;
    }
    let parsed = match url::Url::parse(url_str) {
        Ok(u) => u,
        Err(_) => return false,
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
        return false;
    }
    let h = parsed.host_str().unwrap_or("").to_lowercase();
    h == "silverpalacetools.com"
        || h.ends_with(".silverpalacetools.com")
        || h == "silverpalacewikivietnam.com"
        || h.ends_with(".silverpalacewikivietnam.com")
}

pub fn host_oauth(url_str: &str) -> bool {
    // Oracle new URL() semantics: `'` is legal in URLs and whitespace is
    // trimmed/canonicalized away; control chars, backslash, double quote,
    // angles and backtick reject.
    if url_str.len() > 2048
        || url_str.chars().any(|c| c.is_control() || matches!(c, '\\' | '"' | '<' | '>' | '`'))
    {
        return false;
    }
    let parsed = match url::Url::parse(url_str.trim()) {
        Ok(u) => u,
        Err(_) => return false,
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
        return false;
    }
    let h = parsed.host_str().unwrap_or("").to_lowercase();
    for domain in ["accounts.google.com", "discord.com", "discordapp.com", "github.com", "facebook.com"] {
        if h == domain || h.ends_with(&format!(".{}", domain)) {
            return true;
        }
    }
    false
}

fn open_in_browser_with(url: &str, host: &dyn silvernia_core::host::Host) {
    if url.is_empty()
        || url.len() > 2048
        || url.chars().any(|c| c.is_control() || matches!(c, '\\' | '"' | '<' | '>' | '`'))
    {
        return;
    }
    // canonical href: spaces become %20, `'` passes through harmlessly
    let Some(canonical) = silvernia_core::net::canonical_href(url) else {
        return;
    };
    let _ = host.open_url(&canonical);
}

fn open_in_browser(url: &str) {
    let host = silvernia_core::host::select_host();
    open_in_browser_with(url, host.as_ref());
}

fn data_dir() -> std::path::PathBuf {
    crate::ipc::user_data_dir().join("webview2").join("webtabs")
}

// Only public Workshop landing pages may be supplied by the launcher.
// In-page sign-in redirects stay inside the provider's own origin.
const WORKSHOP: &str = "https://modulus.top/mods/";

fn modulus_entry(url: &str) -> bool {
    if url == WORKSHOP {
        return true;
    }
    let Some(id) = url.strip_prefix(WORKSHOP).and_then(|s| s.strip_prefix("?mod=")) else {
        return false;
    };
    !id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit())
        && matches!(id.parse::<u64>(), Ok(1..=9_007_199_254_740_991))
}

fn modulus_navigation(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("modulus.top")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn webtab_ensure(app: tauri::AppHandle, id: String, url: String, x: f64, y: f64, w: f64, h: f64, visible: bool) -> Result<(), String> {
    validate_webtab_id(&id)?;
    let state = app.state::<WebTabs>();
    if state.0.lock().unwrap().contains_key(&id) {
        webtab_bounds(app.clone(), id, x, y, w, h, visible).await?;
        return Ok(());
    }
    if state.0.lock().unwrap().len() >= MAX_WEBTABS {
        return Err("too many webtabs".into());
    }
    let modulus = modulus_entry(&url);
    if !modulus && !host_allowed(&url) {
        return Err("blocked host".into());
    }
    let win = app.get_window("main").ok_or("no main window")?;
    let parsed = url.parse::<url::Url>().map_err(|e| e.to_string())?;
    let idc = id.clone();
    let idc2 = id.clone();
    let appc = app.clone();
    let appc2 = app.clone();
    let appc3 = app.clone();
    let idc3 = id.clone();
    let initial_url = url.clone();
    let builder = WebviewBuilder::new(id.clone(), WebviewUrl::External(parsed));
    let builder = if modulus {
        // Separate WebView2 profile; no launcher scripting, OAuth popup
        // exceptions, external redirects or silent saves from a signed-in tab.
        builder
            .data_directory(crate::ipc::user_data_dir().join("webview2").join("modulus"))
            .incognito(true)
            .on_download(|_, _| false)
    } else {
        builder.data_directory(data_dir())
    };
    let builder = builder
        .on_navigation(move |u| {
            if modulus {
                return modulus_navigation(u);
            }
            if host_allowed(u.as_str()) {
                emit(&appc, &idc, "nav", u.as_str());
                if let Some(state) = appc.try_state::<WebTabs>() {
                    if let Some(entry) = state.0.lock().unwrap().get_mut(&idc) {
                        let cur = u.as_str().to_string();
                        entry.history.truncate(entry.hindex + 1);
                        entry.history.push(cur);
                        entry.hindex = entry.history.len() - 1;
                    }
                }
                true
            } else {
                if u.scheme() == "https" || u.scheme() == "http" {
                    open_in_browser(u.as_str());
                }
                false
            }
        })
        .on_page_load(move |_wv, payload| {
            if modulus {
                // Do not relay or retain private redirect URLs.
                let kind = match payload.event() {
                    tauri::webview::PageLoadEvent::Started => "start",
                    tauri::webview::PageLoadEvent::Finished => "stop",
                };
                emit(&appc2, &idc2, kind, "");
                return;
            }
            match payload.event() {
                tauri::webview::PageLoadEvent::Started => emit(&appc2, &idc2, "start", payload.url().as_str()),
                tauri::webview::PageLoadEvent::Finished => {
                    emit(&appc2, &idc2, "stop", payload.url().as_str());
                    emit(&appc2, &idc2, "nav", payload.url().as_str());
                }
            }
        })
        .on_new_window(move |u, _features| {
            if modulus {
                return NewWindowResponse::Deny;
            }
            if host_allowed(u.as_str()) {
                if let Some(state) = appc3.try_state::<WebTabs>() {
                    let guard = state.0.lock().unwrap();
                    if let Some(entry) = guard.get(&idc3) {
                        let _ = entry.wv.navigate(u.clone());
                    }
                }
                NewWindowResponse::Deny
            } else if host_oauth(u.as_str()) {
                NewWindowResponse::Allow
            } else {
                if u.scheme() == "https" || u.scheme() == "http" {
                    open_in_browser(u.as_str());
                }
                NewWindowResponse::Deny
            }
        });
    let size = if visible { Size::Logical(LogicalSize::new(w.max(1.0), h.max(1.0))) } else { Size::Logical(LogicalSize::new(1.0, 1.0)) };
    let wv = win.add_child(builder, Position::Logical(LogicalPosition::new(x, y)), size).map_err(|e| e.to_string())?;
    state.0.lock().unwrap().insert(id, WebTabEntry { wv, modulus, history: vec![initial_url], hindex: 0 });
    Ok(())
}

#[tauri::command]
pub async fn webtab_bounds(app: tauri::AppHandle, id: String, x: f64, y: f64, w: f64, h: f64, visible: bool) -> Result<(), String> {
    let state = app.state::<WebTabs>();
    let map = state.0.lock().unwrap();
    let entry = match map.get(&id) { Some(v) => v, None => return Ok(()) };
    let _ = entry.wv.set_position(Position::Logical(LogicalPosition::new(x, y)));
    let (w, h) = if visible && w > 2.0 && h > 2.0 { (w, h) } else { (1.0, 1.0) };
    let _ = entry.wv.set_size(Size::Logical(LogicalSize::new(w, h)));
    Ok(())
}

#[tauri::command]
pub async fn webtab_navigate(app: tauri::AppHandle, id: String, url: String) -> Result<(), String> {
    let state = app.state::<WebTabs>();
    let map = state.0.lock().unwrap();
    let entry = match map.get(&id) { Some(v) => v, None => return Ok(()) };
    let allowed = if entry.modulus { modulus_entry(&url) } else { host_allowed(&url) };
    if !allowed {
        return Err("blocked host".into());
    }
    let wv = entry.wv.clone();
    drop(map);
    let parsed = url.parse::<url::Url>().map_err(|e| e.to_string())?;
    wv.navigate(parsed).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn webtab_go(app: tauri::AppHandle, id: String, action: String) -> Result<(), String> {
    let state = app.state::<WebTabs>();
    let map = state.0.lock().unwrap();
    let entry = match map.get(&id) { Some(v) => v, None => return Ok(()) };
    if entry.modulus {
        return Err("scripting disabled".into());
    }
    let js = match action.as_str() {
        "back" => "history.back()",
        "forward" => "history.forward()",
        "reload" => "location.reload()",
        "stop" => "window.stop()",
        _ => return Err("bad action".into()),
    };
    entry.wv.eval(js).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn webtab_can_go_back(app: tauri::AppHandle, id: String) -> Result<bool, String> {
    let state = app.state::<WebTabs>();
    let map = state.0.lock().unwrap();
    Ok(map.get(&id).map(|e| e.hindex > 0).unwrap_or(false))
}

#[tauri::command]
pub async fn webtab_eval(app: tauri::AppHandle, id: String, script: String) -> Result<(), String> {
    let state = app.state::<WebTabs>();
    let map = state.0.lock().unwrap();
    let entry = match map.get(&id) { Some(v) => v, None => return Err("no such webtab".into()) };
    if entry.modulus {
        return Err("scripting disabled".into());
    }
    entry.wv.eval(script).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn webtab_destroy(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let state = app.state::<WebTabs>();
    if let Some(entry) = state.0.lock().unwrap().remove(&id) {
        let _ = entry.wv.close();
    }
    Ok(())
}

pub fn setup_close_cleanup(app: &tauri::App) {
    let handle = app.handle().clone();
    app.listen_any("tauri://close-requested", move |_e| {
        if let Some(state) = handle.try_state::<WebTabs>() {
            let ids: Vec<String> = state.0.lock().unwrap().keys().cloned().collect();
            for id in ids {
                if let Some(entry) = state.0.lock().unwrap().remove(&id) {
                    let _ = entry.wv.close();
                }
            }
        }
    });
}

// ---------- unit tests: webtab host allowlists + browser routing ----------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modulus_landing_pages_are_canonical_and_not_regular_tabs() {
        for page in [WORKSHOP, "https://modulus.top/mods/?mod=11231"] {
            assert!(modulus_entry(page));
            assert!(!host_allowed(page));
        }
        for suffix in ["?mod=", "?mod=0", "?mod=-1", "?mod=01", "?mod=1#x", "?mod=1&x=2",
                       "?mod=9007199254740992", "../api/auth/me", "?q=test"] {
            assert!(!modulus_entry(&format!("{WORKSHOP}{suffix}")));
        }
    }

    #[test]
    fn modulus_navigation_never_inherits_other_tabs_or_oauth_exceptions() {
        assert!(modulus_navigation(&"https://modulus.top/account".parse().unwrap()));
        for bad in [
            "http://modulus.top", "https://modulus.top:444", "https://user@modulus.top",
            "https://modulus.top.evil.example", "https://modulus.top@evil.example",
            "https://dl.modulus.top", "https://silverpalacetools.com", "https://github.com",
            "javascript:void(0)", "file:///local", "tauri://localhost", "custom://modulus.top",
        ] {
            assert!(!modulus_navigation(&bad.parse().unwrap()), "{bad}");
        }
    }

    #[test]
    fn host_allowed_enforces_https_and_exact_or_subdomain() {
        for good in [
            "https://silverpalacetools.com",
            "https://SILVERPALACETOOLS.COM/vi",
            "https://sub.silverpalacetools.com/a",
            "https://silverpalacewikivietnam.com/",
            "https://docs.silverpalacewikivietnam.com/x",
        ] {
            assert!(host_allowed(good), "{} should be allowed", good);
        }
        for bad in [
            "http://silverpalacetools.com/",
            "https://evilsilverpalacetools.com/",
            "https://evil.example.com/",
            "javascript:alert(1)",
            "not-a-url",
        ] {
            assert!(!host_allowed(bad), "{} should be rejected", bad);
        }
    }

    #[test]
    fn host_oauth_enforces_https_and_provider_allowlist() {
        for good in [
            "https://accounts.google.com/o/oauth2",
            "https://discord.com/oauth2",
            "https://cdn.discordapp.com/x",
            "https://github.com/login",
            "https://m.facebook.com/dialog",
        ] {
            assert!(host_oauth(good), "{} should be allowed", good);
        }
        for bad in [
            "http://github.com/login",
            "https://evilgithub.com/",
            "https://google.com/",
            "https://example.com/",
            "bad",
        ] {
            assert!(!host_oauth(bad), "{} should be rejected", bad);
        }
    }

    #[test]
    fn open_in_browser_with_routes_http_https_only() {
        let host = silvernia_core::host::RecordingHost::new();
        open_in_browser_with("https://example.com/a", &host);
        open_in_browser_with("http://example.com/b", &host);
        let rec = host.recorded();
        assert_eq!(rec.len(), 2);
        assert_eq!(rec[0].op, "open_url");
        assert_eq!(rec[0].args["url"], "https://example.com/a");
        assert_eq!(rec[1].op, "open_url");
        assert_eq!(rec[1].args["url"], "http://example.com/b");

        for bad in ["file:///C:/Windows/calc.exe", "javascript:alert(1)", ""] {
            open_in_browser_with(bad, &host);
        }
        assert_eq!(host.recorded().len(), 2, "non-http(s) urls never reach the host");
    }
}
