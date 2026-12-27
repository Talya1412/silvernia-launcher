use serde_json::{json, Value};
use silvernia_core::readers::mod_overlay;

fn label(spec: &str) -> Value {
    mod_overlay(&[json!({"key": spec})])["accelerator"].clone()
}

#[test]
fn function_keys_show_their_printed_names() {
    for vk in 112..=135 {
        assert_eq!(label(&format!("{vk},0,0,0")), format!("F{}", vk - 111));
    }
}

#[test]
fn navigation_keys_show_their_printed_names() {
    for (vk, name) in [(33, "PageUp"), (34, "PageDown"), (35, "End"), (36, "Home"), (45, "Insert")] {
        assert_eq!(label(&format!("{vk},0,0,0")), name);
    }
}

#[test]
fn modifier_order_matches_the_renderer() {
    assert_eq!(label("65,1,1,1"), "Ctrl+Shift+Alt+A");
    assert_eq!(label("57,0,1,1"), "Shift+Alt+9");
    assert_eq!(label("32,1,0,0"), "Ctrl+Space");
    assert_eq!(label("79,0,0,1"), "Alt+O");
}

#[test]
fn shortened_and_padded_specs_preserve_their_labels() {
    assert_eq!(label("120"), "F9");
    assert_eq!(label("  034, 1 "), "Ctrl+PageDown");
    assert_eq!(label("\u{feff}045 ,0,1"), "Shift+Insert");
}

#[test]
fn keys_without_a_display_label_use_the_renderer_default() {
    for spec in ["115,0,0,1", "65,0,1,0", "32", "255,0,0,0", "256", "0000",
                 "120,2", "120,", "120,0,0,0,1", "+120", "", "\u{85}120"] {
        assert_eq!(label(spec), "Alt+O", "{spec:?}");
    }
    assert_eq!(mod_overlay(&[])["accelerator"], "Alt+O");
}

#[test]
fn formatting_a_label_leaves_other_returned_fields_unchanged() {
    let result = mod_overlay(&[json!({
        "key":"120,0,0,0", "lang":"vi", "game":"silver", "root":"synthetic",
        "running":false, "shortcut":true
    })]);
    assert_eq!(result, json!({
        "accelerator":"F9", "lang":"vi", "game":"silver", "root":"synthetic",
        "running":false, "shortcut":"ready", "pinned":false, "visible":false
    }));
}
