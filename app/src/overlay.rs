//! Mod overlay window manager — port of the Electron overlay controller
//! (main_full @1771163): a floating always-on-top panel window running the
//! same UI in `--mod-overlay` mode, a global hotkey toggling it, blur-hides
//! unless pinned, and a debounced mods-dir watcher publishing
//! `sp:toolbox:on-mods-changed`.

use serde_json::{json, Value};
use tauri::Manager;
use std::sync::Mutex;

pub struct OverlayState {
    pub root: Option<String>,
    pub game: String,
    pub shortcut_enabled: bool,
    pub pinned: bool,
    pub key: String,
    pub lang: String,
    pub running: bool,
    pub registered_accel: Option<String>,
    pub last_press_ms: u64,
}

impl Default for OverlayState {
    fn default() -> Self {
        OverlayState {
            root: None,
            game: "silver".into(),
            shortcut_enabled: false,
            pinned: false,
            key: String::new(),
            lang: "zh".into(),
            running: false,
            registered_accel: None,
            last_press_ms: 0,
        }
    }
}

pub static STATE: Mutex<Option<OverlayState>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut OverlayState) -> R) -> R {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(OverlayState::default());
    }
    f(g.as_mut().unwrap())
}

/// The Electron accelerator decode (JI): the display label for the overlay
/// hotkey, defaulting to Alt+O — same table the core reader uses.
pub fn decode_accelerator(key: &str) -> String {
    const DEFAULT: &str = "Alt+O";
    let mut fields = key.split(',').map(|field| {
        field.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
    });
    let raw = fields.next().unwrap_or_default();
    if raw.len() > 3 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return DEFAULT.into();
    }
    let Ok(vk) = raw.parse::<u8>() else { return DEFAULT.into() };
    let mut flags = [false; 3];
    for (i, value) in fields.enumerate() {
        let Some(flag) = flags.get_mut(i) else { return DEFAULT.into() };
        match value {
            "0" => (),
            "1" => *flag = true,
            _ => return DEFAULT.into(),
        }
    }
    let [ctrl, shift, alt] = flags;
    let label = match vk {
        115 if alt => return DEFAULT.into(),
        112..=135 => format!("F{}", vk - 111),
        33 => "PageUp".into(),
        34 => "PageDown".into(),
        35 => "End".into(),
        36 => "Home".into(),
        45 => "Insert".into(),
        32 if ctrl || alt => "Space".into(),
        b'0'..=b'9' | b'A'..=b'Z' if ctrl || alt => char::from(vk).to_string(),
        _ => return DEFAULT.into(),
    };
    format!(
        "{}{}{}{}",
        if ctrl { "Ctrl+" } else { "" },
        if shift { "Shift+" } else { "" },
        if alt { "Alt+" } else { "" },
        label
    )
}

/// Parse the same key format back into (vk, ctrl, shift, alt) for RegisterHotKey.
pub fn parse_hotkey(key: &str) -> Option<(u32, bool, bool, bool)> {
    let mut fields = key.split(',').map(|f| f.trim());
    let raw = fields.next()?;
    if raw.len() > 3 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let vk: u32 = raw.parse().ok()?;
    let mut flags = [false; 3];
    for (i, value) in fields.enumerate() {
        *flags.get_mut(i)? = value == "1";
    }
    let [ctrl, shift, alt] = flags;
    Some((vk, ctrl, shift, alt))
}

fn state_json(st: &OverlayState, visible: bool, shortcut: &str) -> Value {
    let mut out = serde_json::Map::new();
    out.insert("lang".into(), json!(st.lang));
    out.insert("pinned".into(), json!(st.pinned));
    out.insert("shortcut".into(), json!(shortcut));
    out.insert("accelerator".into(), json!(decode_accelerator(&st.key)));
    out.insert("visible".into(), json!(visible));
    out.insert("running".into(), json!(st.running));
    out.insert("game".into(), json!(st.game));
    if let Some(root) = &st.root {
        out.insert("root".into(), json!(root));
    }
    Value::Object(out)
}

fn shortcut_status(st: &OverlayState) -> &'static str {
    if !st.shortcut_enabled {
        "off"
    } else if st.root.is_none() {
        "off"
    } else if st.registered_accel.is_some() {
        "ready"
    } else {
        "idle"
    }
}

pub fn publish<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let (root_present, visible, payload) = {
        let st_visible = panel_visible(app);
        with_state(|st| (st.root.is_some(), st_visible, {
            let sc = shortcut_status(st);
            state_json(st, st_visible, sc)
        }))
    };
    let _ = root_present;
    crate::events::emit("sp:toolbox:on-mod-overlay", payload);
    let _ = visible;
}

fn panel_visible<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> bool {
    app.get_webview_window("mod-overlay")
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Toggle the panel visibility exactly like the hotkey handler.
pub fn toggle_panel<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let debounced = with_state(|st| {
        let now = now_ms();
        if now.saturating_sub(st.last_press_ms) < 300 {
            true
        } else {
            st.last_press_ms = now;
            false
        }
    });
    if debounced {
        return;
    }
    ensure_panel(app);
    if let Some(w) = app.get_webview_window("mod-overlay") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
    publish(app);
}

/// The `sp:toolbox:mod-overlay` command — port of the Electron `command()`
/// action state machine. `from_main` distinguishes the main window from the
/// panel (Electron rejects context actions from the panel).
pub fn command<R: tauri::Runtime>(app: &tauri::AppHandle<R>, from_main: bool, args: &Value) -> Value {
    let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("context");
    match action {
        "context" => {
            if !from_main {
                return json!({"ok":false,"error":{"code":"io","message":{"zh":"Only the main window can set the game context","en":"Only the main window can set the game context"}}});
            }
            let root = args.get("root").and_then(|v| v.as_str()).map(|s| s.to_string());
            let game = args.get("game").and_then(|v| v.as_str()).unwrap_or("silver").to_string();
            let shortcut = args.get("shortcut").and_then(|v| v.as_bool()).unwrap_or(false);
            let key = args.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let lang = args.get("lang").and_then(|v| v.as_str()).unwrap_or("zh").to_string();
            let running = args.get("running").and_then(|v| v.as_bool()).unwrap_or(false);
            let need_rebind = with_state(|st| {
                st.root = root.filter(|s| !s.is_empty());
                st.game = game;
                st.shortcut_enabled = shortcut;
                st.key = key;
                st.lang = lang;
                st.running = running;
                true
            });
            if need_rebind {
                rebind_hotkey(app);
            }
        }
        "check" => {
            if panel_visible(app) {
                let running = silvernia_core::game::game_running();
                with_state(|st| st.running = running);
                publish(app);
            }
        }
        "open" => {
            ensure_panel(app);
            if let Some(w) = app.get_webview_window("mod-overlay") {
                let _ = w.show();
                let _ = w.set_focus();
            }
            publish(app);
        }
        "pin" => {
            with_state(|st| st.pinned = !st.pinned);
            publish(app);
        }
        "resetSize" | "reset" => {
            if action == "reset" {
                with_state(|st| st.pinned = false);
                publish(app);
            }
            if let Some(w) = app.get_webview_window("mod-overlay") {
                let _ = w.set_size(tauri::Size::Logical(tauri::LogicalSize { width: 476.0, height: 640.0 }));
            }
        }
        "hide" => {
            if let Some(w) = app.get_webview_window("mod-overlay") {
                let _ = w.hide();
            }
            publish(app);
        }
        "close" => {
            ensure_panel(app);
            if let Some(w) = app.get_webview_window("mod-overlay") {
                let _ = w.hide();
            }
            publish(app);
        }
        _ => {}
    }
    let visible = panel_visible(app);
    with_state(|st| {
        let sc = shortcut_status(st);
        state_json(st, visible, sc)
    })
}

// ---------- global hotkey (thread-owned RegisterHotKey, polled config) ----------

use std::sync::atomic::{AtomicU64, Ordering as AOrd};

/// Desired hotkey packed as vk | ctrl<<32 | shift<<33 | alt<<34 | enabled<<35.
static WANT: AtomicU64 = AtomicU64::new(0);

fn rebind_hotkey<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let _ = app;
    let want = with_state(|st| {
        if st.shortcut_enabled && st.root.is_some() {
            parse_hotkey(&st.key)
        } else {
            None
        }
    });
    let packed = match want {
        Some((vk, ctrl, shift, alt)) => {
            vk as u64
                | ((ctrl as u64) << 32)
                | ((shift as u64) << 33)
                | ((alt as u64) << 34)
                | (1u64 << 35)
        }
        None => 0,
    };
    WANT.store(packed, AOrd::SeqCst);
}

/// Spawn the hotkey thread. The thread owns the registration: it polls the
/// desired config, (un)registers locally, pumps WM_HOTKEY and toggles the
/// panel. RegisterHotKey(None) targets the thread message queue — no window.
#[cfg(target_os = "windows")]
pub fn spawn_hotkey_thread(app: tauri::AppHandle) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE, WM_HOTKEY};
    std::thread::spawn(move || {
        let mut registered_for: u64 = 0;
        // force creation of this thread's message queue
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE);
        }
        loop {
            std::thread::sleep(std::time::Duration::from_millis(120));
            let want = WANT.load(AOrd::SeqCst);
            if want != registered_for {
                unsafe {
                    if registered_for != 0 {
                        let _ = UnregisterHotKey(None, 1);
                        registered_for = 0;
                    }
                    if want != 0 {
                        let vk = (want & 0xffff_ffff) as u32;
                        let ctrl = (want >> 32) & 1 == 1;
                        let shift = (want >> 33) & 1 == 1;
                        let alt = (want >> 34) & 1 == 1;
                        let mut mods: HOT_KEY_MODIFIERS = MOD_NOREPEAT;
                        if ctrl {
                            mods |= MOD_CONTROL;
                        }
                        if shift {
                            mods |= MOD_SHIFT;
                        }
                        if alt {
                            mods |= MOD_ALT;
                        }
                        if RegisterHotKey(None, 1, mods, vk).is_ok() {
                            registered_for = want;
                            with_state(|st| st.registered_accel = Some(decode_accelerator(&st.key)));
                        } else {
                            with_state(|st| st.registered_accel = None);
                            registered_for = want; // don't retry-spam; rebind on next change
                        }
                    } else {
                        with_state(|st| st.registered_accel = None);
                    }
                }
            }
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_HOTKEY {
                        toggle_panel(&app);
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn spawn_hotkey_thread(_app: tauri::AppHandle) {}

/// Ensure the panel window exists — created lazily on first use exactly like
/// Electron (never at startup, so CDP page order and baseline memory match the
/// single-window behavior until the user actually opens the overlay).
pub fn ensure_panel<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if app.get_webview_window("mod-overlay").is_some() {
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    if app.run_on_main_thread(move || {
        let _ = tx.send(build_panel(&handle));
    }).is_err() {
        return;
    }
    let _ = rx.recv_timeout(std::time::Duration::from_secs(8));
}

/// Create the hidden panel window (main thread) and wire the blur-hide
/// behavior. Mirrors the Electron panel window flags: frameless, skip-taskbar,
/// always-on-top floating, not minimizable.
pub fn create_panel<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
    build_panel(app)
}

fn build_panel<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
    let panel = tauri::WebviewWindowBuilder::new(app, "mod-overlay", tauri::WebviewUrl::App("index.html".into()))
        .title("Silver Palace · Mods")
        .inner_size(476.0, 640.0)
        .decorations(false)
        .visible(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .background_color(tauri::utils::config::Color(0x1a, 0x12, 0x0f, 255))
        .build()?;
    let panel_clone = panel.clone();
    let app_handle = app.clone();
    panel.on_window_event(move |ev| {
        if let tauri::WindowEvent::Focused(false) = ev {
            let pinned = with_state(|st| st.pinned);
            if !pinned && panel_clone.is_visible().unwrap_or(false) {
                let _ = panel_clone.hide();
                publish(&app_handle);
            }
        }
    });
    Ok(())
}

/// Debounced polling watcher for the mods library — emits
/// `sp:toolbox:on-mods-changed` when the tree hash changes. Polls every 2.5 s
/// and waits 600 ms of quiet before publishing, matching QA.watch debounce.
pub fn spawn_watcher(app: tauri::AppHandle<tauri::Wry>) {
    let _ = &app;
    std::thread::spawn(move || {
        let mut last_sig: u64 = 0;
        let mut dirty_since: Option<std::time::Instant> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(2500));
            let root = with_state(|st| st.root.clone());
            let Some(_root) = root else { continue };
            // Electron watches loader.modsDir (the configured-or-default
            // library) — not the AuroraMods deploy target. Resolve it the same
            // way the mods scanner does so storage moves are followed.
            let user_data = crate::ipc::user_data_dir();
            let ctx = silvernia_core::readers::Ctx {
                user_data: user_data.clone(),
                game: silvernia_core::game::resolve(&user_data),
            };
            let Some(lib) = silvernia_core::mods_scan::current_library(&ctx) else {
                continue;
            };
            if !lib.is_dir() {
                continue;
            }
            let root = lib.to_string_lossy().to_string();
            let mut sig: u64 = 0xcbf29ce484222325;
            let mut count = 0u64;
            fn mix(sig: &mut u64, b: u8) {
                *sig ^= b as u64;
                *sig = sig.wrapping_mul(0x100000001b3);
            }
            let mut stack = vec![(lib.clone(), 0usize)];
            while let Some((dir, depth)) = stack.pop() {
                if depth > 6 || count > 4000 {
                    continue;
                }
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().to_string();
                        let ft = match e.file_type() {
                            Ok(f) => f,
                            Err(_) => continue,
                        };
                        if ft.is_dir() {
                            stack.push((e.path(), depth + 1));
                            continue;
                        }
                        // electron filter: a file only feeds the signature when it
                        // could trigger the debounce — shallow (relative depth
                        // <= 2) or *.ini at any depth, excluding a root-level
                        // `_azur_live_toggles.ini`. Deep non-ini churn is invisible.
                        let rel = e.path().strip_prefix(&lib).map(|r| r.to_string_lossy().replace('/', "\\")).unwrap_or_default();
                        let lower = rel.to_lowercase();
                        let is_ini = lower.ends_with(".ini");
                        let shallow = depth + 1 <= 2;
                        if !(shallow || is_ini) || lower == "_azur_live_toggles.ini" {
                            continue;
                        }
                        for b in name.as_bytes() {
                            mix(&mut sig, *b);
                        }
                        if let Ok(md) = e.metadata() {
                            count += 1;
                            for b in md.len().to_le_bytes() {
                                mix(&mut sig, b);
                            }
                            if let Ok(mt) = md.modified() {
                                if let Ok(d) = mt.duration_since(std::time::UNIX_EPOCH) {
                                    for b in (d.as_secs() as u64).to_le_bytes() {
                                        mix(&mut sig, b);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if last_sig == 0 {
                last_sig = sig;
                continue;
            }
            if sig != last_sig {
                last_sig = sig;
                dirty_since = Some(std::time::Instant::now());
                continue;
            }
            if let Some(since) = dirty_since {
                if since.elapsed().as_millis() >= 600 {
                    dirty_since = None;
                    let payload = json!({"root": root, "mods": []});
                    crate::events::emit("sp:toolbox:on-mods-changed", payload);
                }
            }
        }
    });
}
