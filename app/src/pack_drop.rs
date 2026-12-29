//! The overlay has no IPC capability. Forward only native pack drops to the
//! local main webview, where the normal Silver confirmation and IPC live.
use tauri::{DragDropEvent, Emitter, EventTarget, Manager, Runtime, Window, WindowEvent};

pub fn forward<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if window.label() != "mod-overlay" {
        return;
    }
    let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event else {
        return;
    };
    let Some(path) = paths.iter().find(|path| {
        path.is_absolute()
            && path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                e.eq_ignore_ascii_case("sppack") || e.eq_ignore_ascii_case("sppatch")
            })
    }) else {
        return;
    };
    if let Some(main) = window.get_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
        let _ = main.emit_to(EventTarget::webview("main"), "silver-pack-drop", path);
    }
}
