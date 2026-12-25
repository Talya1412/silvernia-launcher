fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "ipc",
                "webtab_ensure",
                "webtab_bounds",
                "webtab_navigate",
                "webtab_destroy",
                "webtab_go",
                "webtab_eval",
                "webtab_can_go_back",
            ]),
        ),
    )
    .expect("failed to run tauri-build");
}
