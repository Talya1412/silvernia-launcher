use std::{env, fs, path::PathBuf, process::Command};

// WinLibs GCC injects default-manifest.o even when Tauri supplies RT_MANIFEST.
// Retain the selected driver's other end files, including the CRT terminator.
fn configure_mingw_manifest() {
    if !env::var("TARGET").unwrap().ends_with("-windows-gnu") {
        return;
    }
    let linker = env::var_os("RUSTC_LINKER").unwrap_or_else(|| "gcc".into());
    let Ok(specs) = Command::new(linker).arg("-dumpspecs").output() else {
        return;
    };
    if !specs.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&specs.stdout);
    let mut lines = text.lines();
    if !lines.any(|line| line == "*endfile:") {
        return;
    }
    let Some(rule) = lines.next() else { return };
    let default = "%{!shared:%:if-exists(default-manifest.o%s)}";
    if rule.contains(default) && rule.contains("crtend.o") {
        let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("silvernia.specs");
        fs::write(
            &path,
            format!("*endfile:\n{}\n\n", rule.replace(default, "")),
        )
        .expect("write MinGW manifest override");
        println!(
            "cargo:rustc-link-arg-bin=silvernia=-specs={}",
            path.display()
        );
    }
}

fn main() {
    configure_mingw_manifest();
    println!("cargo:rerun-if-changed=windows.manifest");
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows.manifest"));
    let commands = tauri_build::AppManifest::new().commands(&[
        "ipc",
        "webtab_ensure",
        "webtab_bounds",
        "webtab_navigate",
        "webtab_destroy",
        "webtab_go",
        "webtab_eval",
        "webtab_can_go_back",
    ]);
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(windows)
            .app_manifest(commands),
    )
    .expect("failed to run tauri-build");
}
