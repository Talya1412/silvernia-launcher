#![windows_subsystem = "windows"]

mod app;
mod config;
mod detect;
mod fast_launch;
mod installer;
mod patchers;
mod viet_hoa;

use std::path::PathBuf;
use std::sync::Arc;

fn load_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    for p in candidates {
        if let Ok(bytes) = std::fs::read(p) {
            fonts.font_data.insert(
                "win_ui".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "win_ui".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("win_ui".to_owned());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn maybe_run_cli_fast_launch() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if !args.iter().any(|a| a == "--fast-launch") {
        return None;
    }
    let mut game_dir = PathBuf::new();
    let mut launcher = PathBuf::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--game-dir" if i + 1 < args.len() => {
                game_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--launcher" if i + 1 < args.len() => {
                launcher = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            _ => i += 1,
        }
    }
    if game_dir.as_os_str().is_empty() {
        if let Some(d) = detect::auto_detect_game_dir() {
            game_dir = d;
        }
    }
    if launcher.as_os_str().is_empty() {
        if let Some(l) = detect::auto_detect_launcher_exe(&game_dir) {
            launcher = l;
        }
    }
    match fast_launch::run_fast_launch_worker(&game_dir, &launcher) {
        Ok(()) => Some(0),
        Err(_) => Some(1),
    }
}

fn main() {
    if let Some(code) = maybe_run_cli_fast_launch() {
        std::process::exit(code);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Silver Palace Manager — MFG 6× · DLSS 5 · FastLaunch")
            .with_inner_size([920.0, 650.0])
            .with_min_inner_size([800.0, 560.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Silver Palace Manager",
        options,
        Box::new(|cc| {
            load_system_fonts(&cc.egui_ctx);
            Ok(Box::new(app::SilverPalaceApp::new(cc)))
        }),
    );
}
