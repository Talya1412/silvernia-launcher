use crate::config::{
    app_data_dir, load_prefs, read_graphics_settings, save_prefs, set_ray_tracing,
    write_graphics_settings, AppPreferences, GraphicsSettings,
};
use crate::detect::{
    auto_detect_game_dir, auto_detect_launcher_exe, inspect_game, is_valid_game_dir, GameStatus,
};
use crate::fast_launch::{launch_standard, spawn_self_fast_launch};
use crate::installer::{install_mfg6x_pack, uninstall_mfg6x};
use crate::patchers::{
    patch_dlss5_nr, patch_mfgunlock, restore_dlss5_nr, restore_mfgunlock, PatchState,
};
use crate::viet_hoa::{
    disable_vimod, download_and_run_vitools_setup, enable_or_install_vimod, fetch_remote_manifest,
    launch_vitools_app, ViRemoteManifest, VI_TOOLS_WEB_URL,
};
use chrono::Local;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

const BG_BASE: Color32 = Color32::from_rgb(13, 16, 23);
const BG_SIDEBAR: Color32 = Color32::from_rgb(17, 21, 32);
const BG_CARD: Color32 = Color32::from_rgb(22, 27, 38);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(40, 48, 66);
const GOLD: Color32 = Color32::from_rgb(216, 179, 106);
const GOLD_TEXT_DARK: Color32 = Color32::from_rgb(18, 21, 28);
const TEXT_MAIN: Color32 = Color32::from_rgb(235, 238, 245);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 163, 184);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const AMBER: Color32 = Color32::from_rgb(251, 191, 36);
const RED: Color32 = Color32::from_rgb(248, 113, 113);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Graphics,
    VietHoa,
    Diagnostics,
}

enum WorkerMsg {
    Progress(f32, String),
    Done(Result<String, String>),
    ViManifest(Result<ViRemoteManifest, String>),
}

pub struct SilverPalaceApp {
    tab: Tab,
    prefs: AppPreferences,
    status: GameStatus,
    gfx: GraphicsSettings,
    vi_manifest: Option<ViRemoteManifest>,
    vi_manifest_err: Option<String>,
    vi_checking: bool,

    busy: bool,
    progress: f32,
    progress_label: String,
    banner: Option<(bool, String)>,
    logs: Vec<String>,
    last_refresh: Instant,

    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl SilverPalaceApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);
        let mut prefs = load_prefs();
        if prefs.game_dir.is_empty() || !is_valid_game_dir(&PathBuf::from(&prefs.game_dir)) {
            if let Some(found) = auto_detect_game_dir() {
                prefs.game_dir = found.to_string_lossy().to_string();
                if prefs.launcher_exe.is_empty() {
                    if let Some(l) = auto_detect_launcher_exe(&found) {
                        prefs.launcher_exe = l.to_string_lossy().to_string();
                    }
                }
                let _ = save_prefs(&prefs);
            }
        } else if prefs.launcher_exe.is_empty() {
            if let Some(l) = auto_detect_launcher_exe(&PathBuf::from(&prefs.game_dir)) {
                prefs.launcher_exe = l.to_string_lossy().to_string();
                let _ = save_prefs(&prefs);
            }
        }

        let game_path = PathBuf::from(&prefs.game_dir);
        let status = inspect_game(&game_path);
        let gfx = if status.valid_game_dir {
            read_graphics_settings(&game_path)
        } else {
            GraphicsSettings::default()
        };

        let (tx, rx) = mpsc::channel();
        let mut app = Self {
            tab: Tab::Dashboard,
            prefs,
            status,
            gfx,
            vi_manifest: None,
            vi_manifest_err: None,
            vi_checking: false,
            busy: false,
            progress: 0.0,
            progress_label: String::new(),
            banner: None,
            logs: Vec::new(),
            last_refresh: Instant::now(),
            tx,
            rx,
        };
        app.push_log("Silver Palace Manager v2.0 (Rust Native) ready.");
        app.check_vi_manifest(cc.egui_ctx.clone());
        app
    }

    fn is_vi(&self) -> bool {
        self.prefs.lang == "vi"
    }

    fn t<'a>(&self, en: &'a str, vi: &'a str) -> &'a str {
        if self.is_vi() { vi } else { en }
    }

    fn push_log(&mut self, msg: impl Into<String>) {
        let ts = Local::now().format("%H:%M:%S");
        self.logs.push(format!("[{}] {}", ts, msg.into()));
        if self.logs.len() > 200 {
            self.logs.remove(0);
        }
    }

    fn refresh_status(&mut self) {
        let dir = PathBuf::from(&self.prefs.game_dir);
        self.status = inspect_game(&dir);
        if self.status.valid_game_dir {
            self.gfx = read_graphics_settings(&dir);
        }
        self.last_refresh = Instant::now();
    }

    fn check_vi_manifest(&mut self, ctx: egui::Context) {
        if self.vi_checking {
            return;
        }
        self.vi_checking = true;
        self.vi_manifest_err = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = fetch_remote_manifest();
            let _ = tx.send(WorkerMsg::ViManifest(res));
            ctx.request_repaint();
        });
    }

    fn run_bg<F>(&mut self, ctx: egui::Context, label: &str, f: F)
    where
        F: FnOnce(Box<dyn FnMut(f32, &str) + Send>) -> Result<String, String> + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.busy = true;
        self.progress = 0.05;
        self.progress_label = label.to_string();
        self.banner = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let tx_p = tx.clone();
            let ctx_p = ctx.clone();
            let cb = Box::new(move |p: f32, msg: &str| {
                let _ = tx_p.send(WorkerMsg::Progress(p, msg.to_string()));
                ctx_p.request_repaint();
            });
            let res = f(cb);
            let _ = tx.send(WorkerMsg::Done(res));
            ctx.request_repaint();
        });
    }

    fn save_gfx_now(&mut self) {
        if !self.status.valid_game_dir {
            return;
        }
        let dir = PathBuf::from(&self.prefs.game_dir);
        match write_graphics_settings(&dir, &self.gfx) {
            Ok(()) => {
                self.push_log("Saved ReShade.ini & MFGAdaUnlock.ini.");
                self.banner = Some((true, self.t("Settings saved.", "Đã lưu cấu hình.").into()));
            }
            Err(e) => {
                self.push_log(format!("Error saving settings: {}", e));
                self.banner = Some((false, e));
            }
        }
    }

    fn toggle_rt_now(&mut self, enabled: bool) {
        if !self.status.valid_game_dir || self.status.game_running {
            return;
        }
        let dir = PathBuf::from(&self.prefs.game_dir);
        match set_ray_tracing(&dir, enabled) {
            Ok(()) => {
                let msg = if enabled {
                    self.t("In-game Ray Tracing enabled.", "Đã bật Ray Tracing trong game.")
                } else {
                    self.t(
                        "In-game Ray Tracing disabled (recommended on 8 GB GPUs).",
                        "Đã tắt Ray Tracing (khuyến nghị trên GPU 8 GB).",
                    )
                };
                self.push_log(msg);
                self.banner = Some((true, msg.into()));
                self.refresh_status();
            }
            Err(e) => {
                self.push_log(format!("Ray Tracing update error: {}", e));
                self.banner = Some((false, e));
            }
        }
    }

    fn trigger_launch(&mut self) {
        let game_dir = PathBuf::from(&self.prefs.game_dir);
        let launcher = PathBuf::from(&self.prefs.launcher_exe);
        if !self.status.valid_game_dir {
            self.banner = Some((
                false,
                self.t("Select a valid Silver Palace folder first.", "Hãy chọn thư mục game Silver Palace trước.").into(),
            ));
            return;
        }
        if !launcher.is_file() {
            self.banner = Some((
                false,
                self.t("Official Launcher.exe not found. Click Browse Launcher.", "Không thấy Launcher.exe chính thức. Hãy chọn lại Launcher.").into(),
            ));
            return;
        }
        let res = if self.prefs.fast_launch {
            spawn_self_fast_launch(&game_dir, &launcher)
        } else {
            launch_standard(&launcher)
        };
        match res {
            Ok(msg) => {
                self.push_log(&msg);
                self.banner = Some((true, msg));
            }
            Err(e) => {
                self.push_log(format!("Launch error: {}", e));
                self.banner = Some((false, e));
            }
        }
    }

    fn trigger_install_mfg(&mut self, ctx: egui::Context, force_redownload: bool) {
        if !self.status.valid_game_dir {
            return;
        }
        let dir = PathBuf::from(&self.prefs.game_dir);
        let lbl = self.t("Installing MFG 6x + VRAM Bypass...", "Đang cài MFG 6× + Bỏ giới hạn VRAM...").to_string();
        self.run_bg(ctx, &lbl, move |mut cb| {
            install_mfg6x_pack(&dir, force_redownload, |p, s| cb(p, s))
        });
    }

    fn trigger_uninstall_mfg(&mut self, ctx: egui::Context) {
        if !self.status.valid_game_dir {
            return;
        }
        let dir = PathBuf::from(&self.prefs.game_dir);
        let lbl = self.t("Restoring backup...", "Đang gỡ MFG 6× và khôi phục bản sao lưu...").to_string();
        self.run_bg(ctx, &lbl, move |mut cb| {
            cb(0.3, "Restoring original files...");
            let r = uninstall_mfg6x(&dir);
            cb(1.0, "Done");
            r
        });
    }

    fn trigger_patch_local(&mut self) {
        if !self.status.valid_game_dir || self.status.game_running {
            return;
        }
        let win64 = PathBuf::from(&self.prefs.game_dir)
            .join("SilverPalace")
            .join("Binaries")
            .join("Win64");
        let mut msgs = Vec::new();
        let nr_p = win64.join("dlss5-nr.addon64");
        if nr_p.is_file() {
            match patch_dlss5_nr(&nr_p) {
                Ok(m) => msgs.push(m),
                Err(e) => msgs.push(format!("NR: {}", e)),
            }
        }
        let mfg_p = win64.join("renodx-mfgunlock.addon64");
        if mfg_p.is_file() {
            match patch_mfgunlock(&mfg_p) {
                Ok(m) => msgs.push(m),
                Err(e) => msgs.push(format!("MFG: {}", e)),
            }
        }
        if msgs.is_empty() {
            self.banner = Some((
                false,
                self.t("No add-ons found in Win64 to patch.", "Không tìm thấy addon nào trong Win64 để vá.").into(),
            ));
        } else {
            let joined = msgs.join(" | ");
            self.push_log(&joined);
            self.banner = Some((true, joined));
            self.refresh_status();
        }
    }

    fn trigger_restore_orig_patches(&mut self) {
        if !self.status.valid_game_dir || self.status.game_running {
            return;
        }
        let win64 = PathBuf::from(&self.prefs.game_dir)
            .join("SilverPalace")
            .join("Binaries")
            .join("Win64");
        let mut msgs = Vec::new();
        let nr_p = win64.join("dlss5-nr.addon64");
        if nr_p.is_file() {
            if let Ok(m) = restore_dlss5_nr(&nr_p) {
                msgs.push(m);
            }
        }
        let mfg_p = win64.join("renodx-mfgunlock.addon64");
        if mfg_p.is_file() {
            if let Ok(m) = restore_mfgunlock(&mfg_p) {
                msgs.push(m);
            }
        }
        let joined = if msgs.is_empty() {
            "Nothing to restore.".into()
        } else {
            msgs.join(" | ")
        };
        self.push_log(&joined);
        self.banner = Some((true, joined));
        self.refresh_status();
    }

    fn trigger_enable_vimod(&mut self, ctx: egui::Context) {
        if !self.status.valid_game_dir {
            return;
        }
        let dir = PathBuf::from(&self.prefs.game_dir);
        match enable_or_install_vimod(&dir) {
            Ok(m) => {
                self.push_log(&m);
                self.banner = Some((true, m));
                self.refresh_status();
            }
            Err(e) if e == "NO_LOCAL_BUILD" => {
                let lbl = self.t(
                    "Downloading official SilverPalaceTools Viet Hoa setup...",
                    "Đang tải bộ cài SilverPalaceTools Việt hóa chính thức...",
                ).to_string();
                self.run_bg(ctx, &lbl, move |mut cb| {
                    download_and_run_vitools_setup(|p, s| cb(p, s))
                });
            }
            Err(e) => {
                self.push_log(format!("ViMod error: {}", e));
                self.banner = Some((false, e));
            }
        }
    }

    fn trigger_disable_vimod(&mut self) {
        if !self.status.valid_game_dir {
            return;
        }
        let dir = PathBuf::from(&self.prefs.game_dir);
        match disable_vimod(&dir) {
            Ok(m) => {
                self.push_log(&m);
                self.banner = Some((true, m));
                self.refresh_status();
            }
            Err(e) => {
                self.push_log(format!("ViMod error: {}", e));
                self.banner = Some((false, e));
            }
        }
    }

    fn poll_worker(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Progress(p, lbl) => {
                    self.progress = p;
                    self.progress_label = lbl;
                }
                WorkerMsg::Done(res) => {
                    self.busy = false;
                    self.progress = 0.0;
                    self.progress_label.clear();
                    match res {
                        Ok(ok_msg) => {
                            self.push_log(&ok_msg);
                            self.banner = Some((true, ok_msg));
                        }
                        Err(err_msg) => {
                            self.push_log(format!("ERROR: {}", err_msg));
                            self.banner = Some((false, err_msg));
                        }
                    }
                    self.refresh_status();
                }
                WorkerMsg::ViManifest(res) => {
                    self.vi_checking = false;
                    match res {
                        Ok(m) => {
                            self.push_log(format!(
                                "SilverPalaceTools manifest: translation {} ({} strings), app v{}",
                                m.translation.version, m.translation.string_count, m.app.version
                            ));
                            self.vi_manifest = Some(m);
                        }
                        Err(e) => {
                            self.vi_manifest_err = Some(e);
                        }
                    }
                }
            }
        }
    }
}

impl eframe::App for SilverPalaceApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        if !self.busy && self.last_refresh.elapsed() >= Duration::from_secs(3) {
            self.refresh_status();
        }
        ctx.request_repaint_after(Duration::from_secs(3));

        // Top Header Bar
        egui::TopBottomPanel::top("header")
            .frame(
                Frame::new()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(16, 10))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("✦ SILVER PALACE MANAGER")
                            .color(GOLD)
                            .strong()
                            .size(16.0),
                    );
                    ui.label(
                        RichText::new("v2.0 · Rust Native")
                            .color(TEXT_MUTED)
                            .size(11.5),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lang_label = if self.is_vi() { "VI" } else { "EN" };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lang_label).strong().color(GOLD))
                                    .fill(BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text("Switch language (English / Tiếng Việt)")
                            .clicked()
                        {
                            self.prefs.lang = if self.is_vi() { "en".into() } else { "vi".into() };
                            let _ = save_prefs(&self.prefs);
                        }

                        if ui
                            .add(
                                egui::Button::new(RichText::new(self.t("Refresh", "Làm mới")).color(TEXT_MAIN))
                                    .fill(BG_CARD)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            self.refresh_status();
                        }

                        let (pill_txt, pill_col) = if self.status.game_running {
                            (self.t("Game Running", "Game đang chạy"), AMBER)
                        } else if self.status.valid_game_dir {
                            (self.t("Ready", "Sẵn sàng"), GREEN)
                        } else {
                            (self.t("Game Not Selected", "Chưa chọn game"), RED)
                        };
                        status_pill(ui, pill_txt, pill_col);
                    });
                });
            });

        // Bottom Status / Progress Bar
        egui::TopBottomPanel::bottom("footer")
            .frame(
                Frame::new()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(16, 8))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                if self.busy {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::ProgressBar::new(self.progress)
                                .desired_width(240.0)
                                .fill(GOLD)
                                .show_percentage(),
                        );
                        ui.label(RichText::new(&self.progress_label).color(TEXT_MAIN).size(12.0));
                    });
                } else if let Some((ok, msg)) = &self.banner {
                    ui.horizontal(|ui| {
                        let col = if *ok { GREEN } else { RED };
                        ui.label(RichText::new(if *ok { "●" } else { "▲" }).color(col));
                        ui.label(RichText::new(msg).color(TEXT_MAIN).size(12.0));
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(self.t(
                                "Hotkeys in-game: Home (ReShade) · Alt+Home (MFG Panel) · Alt+F8 (Perf Overlay) · F6 (DLSS 5 NR)",
                                "Phím tắt trong game: Home (ReShade) · Alt+Home (Bảng MFG) · Alt+F8 (Overlay FPS) · F6 (DLSS 5 NR)",
                            ))
                            .color(TEXT_MUTED)
                            .size(11.5),
                        );
                    });
                }
            });

        // Left Sidebar Navigation
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(185.0)
            .frame(
                Frame::new()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::same(12))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.add_space(4.0);
                let l_home = self.t("✦  Play & Home", "✦  Trang chủ").to_string();
                let l_gfx = self.t("⚡  MFG 6× & DLSS 5", "⚡  MFG 6× & DLSS 5").to_string();
                let l_vi = self.t("文  Vietnamese Mod", "文  Việt hóa game").to_string();
                let l_diag = self.t("⚙  Diagnostics", "⚙  Chẩn đoán").to_string();
                nav_item(ui, &mut self.tab, Tab::Dashboard, &l_home);
                nav_item(ui, &mut self.tab, Tab::Graphics, &l_gfx);
                nav_item(ui, &mut self.tab, Tab::VietHoa, &l_vi);
                nav_item(ui, &mut self.tab, Tab::Diagnostics, &l_diag);

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.add_space(4.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("GitHub Releases").size(11.5).color(TEXT_MUTED))
                                .fill(Color32::TRANSPARENT),
                        )
                        .clicked()
                    {
                        let _ = open::that("https://github.com/Talya1412/silverpalace-mfg6x");
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("silverpalacetools.com").size(11.5).color(TEXT_MUTED))
                                .fill(Color32::TRANSPARENT),
                        )
                        .clicked()
                    {
                        let _ = open::that(VI_TOOLS_WEB_URL);
                    }
                });
            });

        // Main Content Area
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG_BASE).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Dashboard => self.ui_dashboard(ui, ctx),
                    Tab::Graphics => self.ui_graphics(ui, ctx),
                    Tab::VietHoa => self.ui_viethoa(ui, ctx),
                    Tab::Diagnostics => self.ui_diagnostics(ui),
                });
            });
    }
}

impl SilverPalaceApp {
    fn ui_dashboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locked = self.busy || self.status.game_running || !self.status.valid_game_dir;

        // 1. Hero Launch Card
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(self.t("Silver Palace — All-in-One Launcher", "Silver Palace — Trình khởi chạy tất cả trong một"))
                            .color(TEXT_MAIN)
                            .strong()
                            .size(18.0),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(self.t(
                            "MFG 6× + DLSS 5 NR VRAM Bypass · Native Win32 FastLaunch · Ray Tracing · Vietnamese Mod",
                            "MFG 6× + Bỏ giới hạn VRAM DLSS 5 NR · Vào game siêu nhanh · Ray Tracing · Việt hóa game",
                        ))
                        .color(TEXT_MUTED)
                        .size(12.0),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_txt = if self.status.game_running {
                        self.t("Game Running", "Game đang chạy")
                    } else if self.prefs.fast_launch {
                        self.t("⚡ FAST LAUNCH", "⚡ VÀO SIÊU NHANH")
                    } else {
                        self.t("▶ LAUNCH GAME", "▶ CHƠI GAME")
                    };
                    if ui
                        .add_enabled(
                            !self.status.game_running && self.status.valid_game_dir && !self.busy,
                            gold_button(btn_txt, Vec2::new(178.0, 42.0)),
                        )
                        .clicked()
                    {
                        self.trigger_launch();
                    }
                });
            });
        });

        ui.add_space(12.0);

        // 2. Status Overview Grid (4 cards)
        ui.columns(4, |cols| {
            let (mfg_txt, mfg_col) = match self.status.mfg_state {
                PatchState::Patched if self.status.streamline_21416 => (
                    if self.gfx.mfg_enabled {
                        format!("{}× {}", self.gfx.mfg_multiplier, if self.gfx.mfg_dynamic { "DMFG" } else { "Fixed" })
                    } else {
                        self.t("Installed (Off)", "Đã cài (Tắt)").into()
                    },
                    if self.gfx.mfg_enabled { GREEN } else { TEXT_MUTED },
                ),
                PatchState::Original => (self.t("Unpatched", "Chưa vá VRAM").into(), AMBER),
                _ => (self.t("Not Installed", "Chưa cài").into(), RED),
            };
            mini_stat(&mut cols[0], "MFG 6×", &mfg_txt, mfg_col);

            let (nr_txt, nr_col) = match self.status.dlss5_nr_state {
                PatchState::Patched => (format!("Patched · {} Pass", self.gfx.nr_passes), GREEN),
                PatchState::Original => (self.t("Original (512MB Cap)", "Bản gốc (Bị khóa)").into(), AMBER),
                PatchState::Missing => (
                    if self.status.has_reshade {
                        self.t("ReShade Only", "Chỉ có ReShade").into()
                    } else {
                        self.t("Not Installed", "Chưa cài").into()
                    },
                    TEXT_MUTED,
                ),
                PatchState::Unknown => ("Custom".into(), AMBER),
            };
            mini_stat(&mut cols[1], "DLSS 5 NR", &nr_txt, nr_col);

            let (rt_txt, rt_col) = match self.status.ray_tracing {
                Some(false) => (self.t("OFF (Optimal)", "Tắt (Tối ưu)"), GREEN),
                Some(true) => (self.t("ON (Heavy VRAM)", "Đang bật (Nặng)"), AMBER),
                None => (self.t("No Config", "Chưa có file"), TEXT_MUTED),
            };
            mini_stat(&mut cols[2], "Ray Tracing", rt_txt, rt_col);

            let (vi_txt, vi_col) = if self.status.vimod.installed_in_game {
                let ver = if self.status.vimod.local_version.is_empty() {
                    self.t("Active", "Đang bật").to_string()
                } else {
                    self.status.vimod.local_version.clone()
                };
                (ver, GREEN)
            } else {
                (self.t("Disabled", "Đang tắt").into(), TEXT_MUTED)
            };
            mini_stat(&mut cols[3], self.t("Vietnamese", "Việt hóa"), &vi_txt, vi_col);
        });

        ui.add_space(12.0);

        // 3. Game & Launcher Path Card
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(self.t("Installation Paths", "Đường dẫn trò chơi"))
                    .color(GOLD)
                    .strong()
                    .size(13.5),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("Game Folder:", "Thư mục game:")).color(TEXT_MUTED).size(12.5));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.prefs.game_dir)
                        .desired_width(ui.available_width() - 180.0),
                );
                if resp.lost_focus() {
                    let _ = save_prefs(&self.prefs);
                    self.refresh_status();
                }
                if ui.button(self.t("Auto-Detect", "Tự tìm")).clicked() {
                    if let Some(found) = auto_detect_game_dir() {
                        self.prefs.game_dir = found.to_string_lossy().to_string();
                        if let Some(l) = auto_detect_launcher_exe(&found) {
                            self.prefs.launcher_exe = l.to_string_lossy().to_string();
                        }
                        let _ = save_prefs(&self.prefs);
                        self.refresh_status();
                    }
                }
                if ui.button(self.t("Browse...", "Duyệt...")).clicked() {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.prefs.game_dir = folder.to_string_lossy().to_string();
                        if let Some(l) = auto_detect_launcher_exe(&folder) {
                            self.prefs.launcher_exe = l.to_string_lossy().to_string();
                        }
                        let _ = save_prefs(&self.prefs);
                        self.refresh_status();
                    }
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("Official Launcher:", "Launcher chính thức:")).color(TEXT_MUTED).size(12.5));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.prefs.launcher_exe)
                        .desired_width(ui.available_width() - 95.0),
                );
                if resp.lost_focus() {
                    let _ = save_prefs(&self.prefs);
                }
                if ui.button(self.t("Browse...", "Duyệt...")).clicked() {
                    if let Some(file) = rfd::FileDialog::new()
                        .add_filter("Executable", &["exe"])
                        .pick_file()
                    {
                        self.prefs.launcher_exe = file.to_string_lossy().to_string();
                        let _ = save_prefs(&self.prefs);
                    }
                }
            });
        });

        ui.add_space(12.0);

        // 4. Quick Tweaks Card
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(self.t("Quick Tweaks", "Tinh chỉnh nhanh"))
                    .color(GOLD)
                    .strong()
                    .size(13.5),
            );
            ui.add_space(8.0);

            // Fast Launch toggle
            let mut fl = self.prefs.fast_launch;
            if setting_row_toggle(
                ui,
                self.t("Fast Launch (Native Rust Win32)", "Vào game siêu nhanh (FastLaunch)"),
                self.t(
                    "Auto-clicks Start Game via UIA, recovers from Detours startup deadlocks, boosts CPU priority, minimizes Launcher, and clicks CLICK TO START into 3D.",
                    "Tự bấm Start trên Launcher, tự phát hiện & gỡ deadlock Detours, nâng ưu tiên CPU AboveNormal, thu nhỏ Launcher và tự bấm CLICK TO START vào thẳng 3D.",
                ),
                &mut fl,
                !self.busy,
            ) {
                self.prefs.fast_launch = fl;
                let _ = save_prefs(&self.prefs);
            }

            ui.separator();

            // MFG Unlock quick toggle
            let mfg_ready = self.status.mfg_state == PatchState::Patched;
            let mut mfg_on = self.gfx.mfg_enabled && mfg_ready;
            if setting_row_toggle(
                ui,
                self.t("MFG 6× Unlock (RTX 40 Ada)", "Mở khóa MFG 6× (RTX 40 Ada)"),
                if mfg_ready {
                    self.t(
                        "Native DLSS-G Multi Frame Generation up to 6× with sl::Result 39 VRAM bypass.",
                        "Đa khung hình DLSS-G lên tới 6× kèm bản vá vượt lỗi tràn VRAM sl::Result 39.",
                    )
                } else {
                    self.t(
                        "Not installed yet — switch to the MFG 6× tab to install in 1 click.",
                        "Chưa cài — sang mục MFG 6× & DLSS 5 để cài bằng 1 click.",
                    )
                },
                &mut mfg_on,
                !locked && mfg_ready,
            ) {
                self.gfx.mfg_enabled = mfg_on;
                if mfg_on {
                    self.gfx.nr_frame_gen = false;
                }
                self.save_gfx_now();
            }

            ui.separator();

            // Ray Tracing quick toggle
            if let Some(rt_cur) = self.status.ray_tracing {
                let mut rt_val = rt_cur;
                if setting_row_toggle(
                    ui,
                    self.t("In-Game Ray Tracing", "Ray Tracing trong game"),
                    self.t(
                        "Recommended OFF on 8 GB GPUs when running MFG 6× + DLSS 5 NR for smooth camera & high base FPS.",
                        "Khuyến nghị TẮT trên GPU 8 GB khi chạy MFG 6× + DLSS 5 NR để xoay camera mượt và tăng FPS gốc.",
                    ),
                    &mut rt_val,
                    !locked,
                ) {
                    self.toggle_rt_now(rt_val);
                }
                ui.separator();
            }

            // Vietnamese Translation quick toggle
            let mut vi_on = self.status.vimod.installed_in_game;
            if setting_row_toggle(
                ui,
                self.t("Vietnamese Game Translation (silverpalacetools.com)", "Việt hóa game (silverpalacetools.com)"),
                self.t(
                    "Mounts ViMod UE5 PAK (68,845 strings, Text Language must be English in-game).",
                    "Nạp gói Việt hóa ViMod (68.845 chuỗi, đặt ngôn ngữ chữ trong game là English).",
                ),
                &mut vi_on,
                !locked,
            ) {
                if vi_on {
                    self.trigger_enable_vimod(ctx.clone());
                } else {
                    self.trigger_disable_vimod();
                }
            }
        });
    }

    fn ui_graphics(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locked = self.busy || self.status.game_running || !self.status.valid_game_dir;

        // 1. One-Click Install / Patch / Uninstall Card
        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.t("MFG 6× + DLSS 5 NR VRAM Bypass Pack", "Gói cài MFG 6× + Bỏ giới hạn VRAM DLSS 5 NR"))
                        .color(GOLD)
                        .strong()
                        .size(15.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (txt, col) = if self.status.mfg_state == PatchState::Patched && self.status.streamline_21416 {
                        (self.t("Installed & Patched", "Đã cài & Vá VRAM"), GREEN)
                    } else if self.status.mfg_state == PatchState::Original || self.status.dlss5_nr_state == PatchState::Original {
                        (self.t("Needs VRAM Patch", "Cần vá VRAM"), AMBER)
                    } else {
                        (self.t("Not Installed", "Chưa cài"), TEXT_MUTED)
                    };
                    status_pill(ui, txt, col);
                });
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(self.t(
                    "Automatically backs up originals to _Backups/, deploys Streamline 2.14.16 + DLSS/DLSS-G 310.9.16 + VRAM-bypass add-ons (sl::Result 39 shim & NR 512 MB guard bypass) + ReShade d3d12.dll if missing, and merges ReShade.ini.",
                    "Tự sao lưu tệp gốc vào _Backups/, cài Streamline 2.14.16 + DLSS/DLSS-G 310.9.16 + 2 addon đã vá bỏ giới hạn VRAM (vượt lỗi sl::Result 39 & bỏ chặn 512 MB NR) + ReShade d3d12.dll nếu chưa có, đồng thời gộp ReShade.ini.",
                ))
                .color(TEXT_MUTED)
                .size(12.0),
            );
            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !locked,
                        gold_button(
                            self.t("⚡ Install MFG 6× + VRAM Bypass", "⚡ Cài MFG 6× + Vá VRAM"),
                            Vec2::new(235.0, 34.0),
                        ),
                    )
                    .clicked()
                {
                    self.trigger_install_mfg(ctx.clone(), false);
                }

                if ui
                    .add_enabled(
                        !locked,
                        egui::Button::new(self.t("Patch Local Add-ons", "Vá addon có sẵn"))
                            .min_size(Vec2::new(140.0, 34.0)),
                    )
                    .clicked()
                {
                    self.trigger_patch_local();
                }

                if ui
                    .add_enabled(
                        !locked,
                        egui::Button::new(self.t("Re-download Pack", "Tải lại gói"))
                            .min_size(Vec2::new(125.0, 34.0)),
                    )
                    .clicked()
                {
                    self.trigger_install_mfg(ctx.clone(), true);
                }

                if self.status.mfg_state != PatchState::Missing || self.status.has_backup {
                    if ui
                        .add_enabled(
                            !locked,
                            egui::Button::new(
                                RichText::new(self.t("Uninstall & Restore", "Gỡ & Khôi phục")).color(RED),
                            )
                            .min_size(Vec2::new(145.0, 34.0)),
                        )
                        .clicked()
                    {
                        self.trigger_uninstall_mfg(ctx.clone());
                    }
                }
            });

            if !self.status.has_dlss5_runtime {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(self.t(
                        "Note: MFG 6× works standalone with ReShade d3d12.dll. If you also want DLSS 5 Neural Rendering (nvngx_dlssnr.dll), install ReShade DLSS5 once via Silver Palace Toolbox, then click 'Patch Local Add-ons' here.",
                        "Lưu ý: MFG 6× chạy độc lập được ngay chỉ với ReShade d3d12.dll. Nếu muốn chạy thêm DLSS 5 Neural Rendering (nvngx_dlssnr.dll), cài ReShade DLSS5 một lần bằng Toolbox rồi bấm «Vá addon có sẵn» tại đây.",
                    ))
                    .color(AMBER)
                    .size(11.5),
                );
            }
        });

        ui.add_space(12.0);

        // 2. MFG Unlock Live Settings Card
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(self.t("MFG Unlock Configuration (ReShade.ini)", "Cấu hình MFG Unlock (ReShade.ini)"))
                    .color(GOLD)
                    .strong()
                    .size(14.0),
            );
            ui.add_space(8.0);

            let mut changed = false;

            if setting_row_toggle(
                ui,
                self.t("Enable MFG Unlock", "Bật MFG Unlock"),
                self.t(
                    "Enables native DLSS-G Multi Frame Generation up to 6× (automatically disables plugin NRFrameGen).",
                    "Bật đa khung hình DLSS-G lên tới 6× (tự động tắt NRFrameGen của plugin để tránh xung đột).",
                ),
                &mut self.gfx.mfg_enabled,
                !locked,
            ) {
                if self.gfx.mfg_enabled {
                    self.gfx.nr_frame_gen = false;
                }
                changed = true;
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("Frame Multiplier:", "Bội số khung hình:")).color(TEXT_MAIN).size(13.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for m in [6u8, 5, 4, 3, 2] {
                        let selected = self.gfx.mfg_multiplier == m;
                        let btn = egui::Button::new(
                            RichText::new(format!("{}×", m))
                                .strong()
                                .color(if selected { GOLD_TEXT_DARK } else { TEXT_MAIN }),
                        )
                        .fill(if selected { GOLD } else { BG_BASE })
                        .stroke(Stroke::new(1.0_f32, if selected { GOLD } else { BORDER_SUBTLE }))
                        .min_size(Vec2::new(44.0, 28.0));
                        if ui.add_enabled(!locked && self.gfx.mfg_enabled, btn).clicked() {
                            self.gfx.mfg_multiplier = m;
                            changed = true;
                        }
                    }
                });
            });

            ui.add_space(6.0);
            if setting_row_toggle(
                ui,
                self.t("Dynamic MFG (Refresh-Rate Adaptive)", "Dynamic MFG (Tự động theo tần số quét)"),
                self.t(
                    "Dynamically scales between 2× and the chosen maximum multiplier to match display refresh rate.",
                    "Tự động điều chỉnh giữa 2× và mức tối đa theo tần số quét màn hình để tối ưu độ mượt & độ trễ.",
                ),
                &mut self.gfx.mfg_dynamic,
                !locked && self.gfx.mfg_enabled,
            ) {
                changed = true;
            }

            ui.add_space(6.0);
            if setting_row_toggle(
                ui,
                self.t("MFG Performance Overlay (Alt+F8)", "Overlay hiệu năng MFG (Alt+F8)"),
                self.t(
                    "Displays live base FPS, generated FPS, and multiplier in-game.",
                    "Hiển thị FPS gốc, FPS sau nội suy và bội số trực tiếp trong game.",
                ),
                &mut self.gfx.mfg_perf_overlay,
                !locked,
            ) {
                changed = true;
            }

            ui.separator();

            // DLSS 5 NR Tuning
            ui.label(
                RichText::new("DLSS 5 Neural Rendering")
                    .color(GOLD)
                    .strong()
                    .size(13.5),
            );
            ui.add_space(6.0);

            if setting_row_toggle(
                ui,
                self.t("Enable DLSS 5 Neural Uplift (F6)", "Bật DLSS 5 Neural Rendering (F6)"),
                self.t("Neural lighting & detail enhancement.", "Tăng cường chi tiết và ánh sáng bằng DLSS 5 NR."),
                &mut self.gfx.nr_enabled,
                !locked,
            ) {
                changed = true;
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("NR Passes:", "Số lần xử lý NR (Passes):")).color(TEXT_MAIN).size(13.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for p in [3u8, 2, 1] {
                        let selected = self.gfx.nr_passes == p;
                        let btn = egui::Button::new(
                            RichText::new(format!("{}", p))
                                .strong()
                                .color(if selected { GOLD_TEXT_DARK } else { TEXT_MAIN }),
                        )
                        .fill(if selected { GOLD } else { BG_BASE })
                        .stroke(Stroke::new(1.0_f32, if selected { GOLD } else { BORDER_SUBTLE }))
                        .min_size(Vec2::new(44.0, 26.0));
                        if ui.add_enabled(!locked && self.gfx.nr_enabled, btn).clicked() {
                            self.gfx.nr_passes = p;
                            changed = true;
                        }
                    }
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(self.t("NR Resolution Scale:", "Tỉ lệ phân giải NR:")).color(TEXT_MAIN).size(13.0));
                let resp = ui.add_enabled(
                    !locked && self.gfx.nr_enabled,
                    egui::Slider::new(&mut self.gfx.nr_res_scale, 0.50..=1.00).step_by(0.05),
                );
                if resp.drag_stopped() || resp.lost_focus() {
                    changed = true;
                }
            });

            if changed {
                self.save_gfx_now();
            }

            ui.separator();

            if let Some(rt_cur) = self.status.ray_tracing {
                let mut rt_val = rt_cur;
                if setting_row_toggle(
                    ui,
                    self.t("In-Game Ray Tracing (GameUserSettings.ini + GraphicsQuality.json)", "Ray Tracing trong game"),
                    self.t(
                        "Toggles sg.RayTracingQuality, r.RayTracing.EnableinGame, and GraphicsQuality.json together.",
                        "Bật/tắt đồng bộ cả sg.RayTracingQuality, r.RayTracing.EnableinGame và GraphicsQuality.json.",
                    ),
                    &mut rt_val,
                    !locked,
                ) {
                    self.toggle_rt_now(rt_val);
                }
            }
        });
    }

    fn ui_viethoa(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let locked = self.busy || self.status.game_running || !self.status.valid_game_dir;

        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(self.t(
                        "Vietnamese Game Translation (silverpalacetools.com/vi/viet-hoa)",
                        "Việt hóa Silver Palace (silverpalacetools.com/vi/viet-hoa)",
                    ))
                    .color(GOLD)
                    .strong()
                    .size(15.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.status.vimod.installed_in_game {
                        status_pill(ui, self.t("Active in Game", "Đang bật trong game"), GREEN);
                    } else {
                        status_pill(ui, self.t("Not Active", "Chưa bật"), TEXT_MUTED);
                    }
                });
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(self.t(
                    "Integrates directly with Silver Palace Tools (ViMod UE5 PAK + xinput1_4.dll loader). Set in-game Text Language to English (any voice language works).",
                    "Tích hợp trực tiếp với Silver Palace Tools Việt hóa (gói ViMod PAK + xinput1_4.dll). Đặt ngôn ngữ chữ (Text Language) trong game là English (giọng lồng tiếng tùy chọn).",
                ))
                .color(TEXT_MUTED)
                .size(12.0),
            );

            ui.add_space(10.0);

            // Local & Remote Status Box
            Frame::new()
                .fill(BG_BASE)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(10))
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(self.t("Local ViMod:", "Bản dịch trên máy:")).color(TEXT_MUTED));
                        let local_info = if self.status.vimod.installed_in_game {
                            format!(
                                "{} ({} strings, SHA-256: {})",
                                if self.status.vimod.local_version.is_empty() {
                                    "Installed"
                                } else {
                                    &self.status.vimod.local_version
                                },
                                self.status.vimod.local_strings,
                                self.status.vimod.pak_sha256_short
                            )
                        } else if self.status.vimod.has_cached_build {
                            format!(
                                "{} ({})",
                                self.t("Cached & ready for instant 1-click enable", "Đã có sẵn trong cache — bật lại tức thì"),
                                self.status.vimod.local_version
                            )
                        } else {
                            self.t("Not installed yet", "Chưa cài đặt").into()
                        };
                        ui.label(RichText::new(local_info).color(TEXT_MAIN).strong());
                    });

                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(self.t("Latest Online (silverpalacetools.com):", "Bản mới nhất trên máy chủ:")).color(TEXT_MUTED));
                        if self.vi_checking {
                            ui.label(RichText::new(self.t("Checking...", "Đang kiểm tra...")).color(AMBER));
                        } else if let Some(m) = &self.vi_manifest {
                            let up_to_date = self.status.vimod.local_version == m.translation.version;
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} strings (App v{})",
                                    m.translation.version, m.translation.string_count, m.app.version
                                ))
                                .color(if up_to_date { GREEN } else { AMBER })
                                .strong(),
                            );
                        } else if let Some(e) = &self.vi_manifest_err {
                            ui.label(RichText::new(e).color(RED).size(11.5));
                        }
                    });
                });

            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                if !self.status.vimod.installed_in_game {
                    let lbl = if self.status.vimod.has_cached_build {
                        self.t("✦ Enable Vietnamese (Instant)", "✦ Bật Việt hóa ngay")
                    } else {
                        self.t("✦ Download & Install SilverPalaceTools", "✦ Tải & Cài SilverPalaceTools Việt hóa")
                    };
                    if ui
                        .add_enabled(!locked, gold_button(lbl, Vec2::new(230.0, 34.0)))
                        .clicked()
                    {
                        self.trigger_enable_vimod(ctx.clone());
                    }
                } else if ui
                    .add_enabled(
                        !locked,
                        egui::Button::new(RichText::new(self.t("Disable Vietnamese", "Tắt Việt hóa")).color(AMBER))
                            .min_size(Vec2::new(165.0, 34.0)),
                    )
                    .clicked()
                {
                    self.trigger_disable_vimod();
                }

                if self.status.vimod.vitools_exe.is_some() {
                    if ui
                        .add(
                            egui::Button::new(self.t("Open SilverPalaceTools (Font / UID / OCR)", "Mở app Việt hóa (Font / Che UID / OCR)"))
                                .min_size(Vec2::new(240.0, 34.0)),
                        )
                        .clicked()
                    {
                        match launch_vitools_app() {
                            Ok(m) => {
                                self.push_log(&m);
                                self.banner = Some((true, m));
                            }
                            Err(e) => self.banner = Some((false, e)),
                        }
                    }
                }

                if ui
                    .add_enabled(
                        !self.busy,
                        egui::Button::new(self.t("Download Official Setup", "Tải bộ cài mới nhất"))
                            .min_size(Vec2::new(165.0, 34.0)),
                    )
                    .clicked()
                {
                    let lbl = self.t("Downloading SilverPalaceTools setup...", "Đang tải bộ cài SilverPalaceTools...").to_string();
                    self.run_bg(ctx.clone(), &lbl, move |mut cb| {
                        download_and_run_vitools_setup(|p, s| cb(p, s))
                    });
                }

                if ui
                    .add(egui::Button::new(self.t("Check Updates", "Kiểm tra bản mới")).min_size(Vec2::new(115.0, 34.0)))
                    .clicked()
                {
                    self.check_vi_manifest(ctx.clone());
                }

                if ui
                    .add(egui::Button::new(self.t("Open Website", "Mở trang chủ")).min_size(Vec2::new(105.0, 34.0)))
                    .clicked()
                {
                    let _ = open::that(VI_TOOLS_WEB_URL);
                }
            });

            if let Some(m) = &self.vi_manifest {
                ui.add_space(10.0);
                ui.label(RichText::new(self.t("Latest Translation Notes:", "Ghi chú bản dịch mới nhất:")).color(GOLD).size(12.0));
                ui.label(RichText::new(&m.translation.notes).color(TEXT_MUTED).size(11.5));
            }
        });
    }

    fn ui_diagnostics(&mut self, ui: &mut egui::Ui) {
        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(self.t("File Verification & Quick Actions", "Kiểm tra tệp & Truy cập nhanh"))
                    .color(GOLD)
                    .strong()
                    .size(14.5),
            );
            ui.add_space(8.0);

            let rows = [
                ("ReShade Proxy (d3d12.dll)", self.status.has_reshade, if self.status.has_reshade { "Present" } else { "Missing" }),
                ("DLSS 5 NR Runtime (nvngx_dlssnr.dll)", self.status.has_dlss5_runtime, if self.status.has_dlss5_runtime { "Present" } else { "Missing" }),
                ("dlss5-nr.addon64", self.status.dlss5_nr_state == PatchState::Patched, match self.status.dlss5_nr_state {
                    PatchState::Patched => "Patched (budget_guard=off)",
                    PatchState::Original => "Original (512 MB cap)",
                    PatchState::Missing => "Missing",
                    PatchState::Unknown => "Unknown version",
                }),
                ("renodx-mfgunlock.addon64", self.status.mfg_state == PatchState::Patched, match self.status.mfg_state {
                    PatchState::Patched => "Patched (sl::Result 39 -> eOk)",
                    PatchState::Original => "Original (unpatched)",
                    PatchState::Missing => "Missing",
                    PatchState::Unknown => "Unknown version",
                }),
                ("Streamline 2.14.16 (sl.dlss_g.dll)", self.status.streamline_21416, if self.status.streamline_21416 { "Verified 2.14.16 (NVIDIA-signed)" } else { "Not 2.14.16" }),
                ("Vietnamese Mod (ViMod PAK + Loader)", self.status.vimod.installed_in_game, if self.status.vimod.installed_in_game { "Active" } else { "Not active" }),
            ];

            for (name, ok, detail) in rows {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if ok { "●" } else { "○" }).color(if ok { GREEN } else { TEXT_MUTED }));
                    ui.label(RichText::new(name).color(TEXT_MAIN).size(12.5));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(detail).color(if ok { GREEN } else { AMBER }).size(12.0));
                    });
                });
            }

            ui.add_space(10.0);
            let game_dir = PathBuf::from(&self.prefs.game_dir);
            let win64 = game_dir.join("SilverPalace").join("Binaries").join("Win64");
            ui.horizontal_wrapped(|ui| {
                if ui.button(self.t("Open Game Folder", "Mở thư mục game")).clicked() && game_dir.is_dir() {
                    let _ = open::that(&game_dir);
                }
                if ui.button("Open Win64").clicked() && win64.is_dir() {
                    let _ = open::that(&win64);
                }
                if ui.button("Open ReShade.log").clicked() {
                    let p = win64.join("ReShade.log");
                    if p.is_file() {
                        let _ = open::that(&p);
                    }
                }
                if ui.button("Open FastLaunch.log").clicked() {
                    let p = app_data_dir().join("FastLaunch.log");
                    if p.is_file() {
                        let _ = open::that(&p);
                    }
                }
                if ui.button(self.t("Restore .orig Add-ons", "Hoàn nguyên addon .orig")).clicked() {
                    self.trigger_restore_orig_patches();
                }
            });
        });

        ui.add_space(12.0);

        card_frame().show(ui, |ui| {
            ui.label(
                RichText::new(self.t("Activity Log", "Nhật ký hoạt động"))
                    .color(GOLD)
                    .strong()
                    .size(13.5),
            );
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(210.0).stick_to_bottom(true).show(ui, |ui| {
                for line in &self.logs {
                    ui.label(RichText::new(line).monospace().color(TEXT_MUTED).size(11.5));
                }
            });
        });
    }
}

fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_BASE;
    visuals.panel_fill = BG_BASE;
    visuals.extreme_bg_color = Color32::from_rgb(10, 12, 18);
    visuals.faint_bg_color = BG_CARD;
    visuals.widgets.noninteractive.bg_fill = BG_CARD;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 34, 48);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(28, 34, 48);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 46, 64);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, GOLD);
    visuals.widgets.active.bg_fill = GOLD;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, GOLD_TEXT_DARK);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(216, 179, 106, 64);
    visuals.selection.stroke = Stroke::new(1.0_f32, GOLD);
    ctx.set_visuals(visuals);
}

fn card_frame() -> Frame {
    Frame::new()
        .fill(BG_CARD)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
}

fn gold_button(label: &str, min_size: Vec2) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).strong().color(GOLD_TEXT_DARK).size(13.0))
        .fill(GOLD)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(238, 206, 138)))
        .corner_radius(CornerRadius::same(8))
        .min_size(min_size)
}

fn status_pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 28))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 3))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110)))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(color).strong().size(11.5));
        });
}

fn nav_item(ui: &mut egui::Ui, current: &mut Tab, target: Tab, label: &str) {
    let active = *current == target;
    let btn = egui::Button::new(
        RichText::new(label)
            .strong()
            .color(if active { GOLD } else { TEXT_MAIN })
            .size(13.0),
    )
    .fill(if active {
        Color32::from_rgba_unmultiplied(216, 179, 106, 26)
    } else {
        Color32::TRANSPARENT
    })
    .stroke(if active {
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(216, 179, 106, 120))
    } else {
        Stroke::NONE
    })
    .corner_radius(CornerRadius::same(8))
    .min_size(Vec2::new(160.0, 36.0));
    if ui.add(btn).clicked() {
        *current = target;
    }
    ui.add_space(4.0);
}

fn mini_stat(ui: &mut egui::Ui, title: &str, value: &str, color: Color32) {
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).color(TEXT_MUTED).size(11.5));
        ui.add_space(2.0);
        ui.label(RichText::new(value).color(color).strong().size(13.5));
    });
}

fn setting_row_toggle(
    ui: &mut egui::Ui,
    title: &str,
    hint: &str,
    value: &mut bool,
    enabled: bool,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 62.0).max(160.0));
            ui.label(RichText::new(title).color(TEXT_MAIN).strong().size(13.0));
            ui.label(RichText::new(hint).color(TEXT_MUTED).size(11.5));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = if *value { "ON" } else { "OFF" };
            let btn = egui::Button::new(
                RichText::new(label)
                    .strong()
                    .color(if *value { GOLD_TEXT_DARK } else { TEXT_MUTED })
                    .size(11.5),
            )
            .fill(if *value { GOLD } else { BG_BASE })
            .stroke(Stroke::new(1.0_f32, if *value { GOLD } else { BORDER_SUBTLE }))
            .corner_radius(CornerRadius::same(14))
            .min_size(Vec2::new(48.0, 26.0));
            if ui.add_enabled(enabled, btn).clicked() {
                *value = !*value;
                changed = true;
            }
        });
    });
    changed
}
