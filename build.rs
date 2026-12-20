use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let target = env::var("TARGET").unwrap_or_default();
    if !target.contains("windows-gnu") {
        return;
    }
    let ico = PathBuf::from("assets/icon.ico");
    if !ico.is_file() {
        return;
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res.o");
    let ico_escaped = fs::canonicalize(&ico)
        .unwrap_or(ico)
        .to_string_lossy()
        .replace(r"\\?\", "")
        .replace('\\', "/");

    let rc = format!("1 ICON \"{}\"\n", ico_escaped);
    if fs::write(&rc_path, rc).is_err() {
        return;
    }
    if let Ok(status) = Command::new("windres")
        .args([
            rc_path.to_str().unwrap(),
            "-O",
            "coff",
            "-o",
            res_path.to_str().unwrap(),
        ])
        .status()
    {
        if status.success() {
            println!("cargo:rustc-link-arg-bin=sp-sfx-stub={}", res_path.display());
            println!("cargo:rustc-link-arg-bin=sp-helper={}", res_path.display());
        }
    }
}
