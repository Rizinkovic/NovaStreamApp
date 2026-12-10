use crate::engine::{self, Handle, JobParams, Msg, Outcome, Progress};
use crate::i18n::tr;
use crate::settings::*;
use crate::theme::{self, Colors};
use crate::widgets::*;
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Sense, Shape,
    Stroke, TextEdit, Ui,
};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Download,
    Library,
    Settings,
    About,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Ready,
    Starting,
    Retry,
    Downloading,
    Finalizing,
    Done,
    Error,
    Cancelled,
}

pub struct App {
    s: Settings,
    saved: Settings,
    hist: Vec<HistoryItem>,
    page: Page,
    fade_start: f64,
    c: Colors,
    url: String,
    playlist: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    job: Option<Handle>,
    stage: Stage,
    prog: Progress,
    wave: f32,
    log: Vec<String>,
    engine_ver: String,
    updating: bool,
    app_update: Option<(String, String)>,
    app_update_status: String,
    app_updating: bool,
    installer_ready: Option<String>,
}

fn blank_progress() -> Progress {
    Progress { pct: 0.0, speed: "—".into(), speed_mb: 0.0, eta: "—".into(), idx: None, title: String::new() }
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let s = Settings::load();
        theme::setup_style(&cc.egui_ctx);
        let c = Colors::target(s.dark, s.palette);
        let (tx, rx) = channel();
        engine::update_engine(s.auto_update, tx.clone(), cc.egui_ctx.clone());
        engine::check_app_update(tx.clone(), cc.egui_ctx.clone());
        Self {
            saved: s.clone(),
            s,
            hist: load_history(),
            page: Page::Download,
            fade_start: 0.0,
            c,
            url: String::new(),
            playlist: false,
            tx,
            rx,
            job: None,
            stage: Stage::Ready,
            prog: blank_progress(),
            wave: 0.0,
            log: vec![],
            engine_ver: String::new(),
            updating: true,
            app_update: None,
            app_update_status: "Checking GitHub for updates…".into(),
            app_updating: true,
            installer_ready: None,
        }
    }

    fn running(&self) -> bool {
        self.job.is_some()
    }

    fn push_log(&mut self, l: String) {
        self.log.push(l);
        if self.log.len() > 400 {
            self.log.drain(0..100);
        }
    }

    // ── messages from the engine thread ────────────────────────────────────
    fn pump(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Log(l) => self.push_log(l),
                Msg::Retry => {
                    self.stage = Stage::Retry;
                    self.push_log(tr(self.s.lang, "retrying").into());
                }
                Msg::Progress(p) => {
                    self.stage = Stage::Downloading;
                    self.prog = p;
                }
                Msg::Finalizing => self.stage = Stage::Finalizing,
                Msg::File(path) => {
                    let name = std::path::Path::new(&path)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or(path.clone());
                    self.hist.insert(0, HistoryItem { name, path, audio: self.s.audio, when: now_secs() });
                    self.hist.truncate(200);
                    save_history(&self.hist);
                }
                Msg::Finished(o) => {
                    self.job = None;
                    let l = self.s.lang;
                    match o {
                        Outcome::Ok => {
                            self.stage = Stage::Done;
                            self.prog.pct = 1.0;
                            self.push_log(tr(l, "log_success").into());
                            if self.s.auto_open {
                                let _ = open::that(&self.s.download_dir);
                            }
                        }
                        Outcome::Cancelled => self.stage = Stage::Cancelled,
                        Outcome::Bot => {
                            self.stage = Stage::Error;
                            self.push_log(tr(l, "log_bot").into());
                        }
                        Outcome::EngineMissing => {
                            self.stage = Stage::Error;
                            self.push_log(tr(l, "log_engine_missing").into());
                        }
                        Outcome::Failed => self.stage = Stage::Error,
                    }
                }
                Msg::Engine(v) => self.engine_ver = v,
                Msg::UpdateDone => self.updating = false,
                Msg::AppUpdateAvailable(version, url) => {
                    self.app_update = Some((version.clone(), url));
                    self.app_update_status = format!("Version {version} is available.");
                    self.app_updating = false;
                }
                Msg::AppUpdateCurrent(version) => {
                    self.app_update = None;
                    self.app_update_status = format!("NovaStream Pro {version} is up to date.");
                    self.app_updating = false;
                }
                Msg::AppUpdateError(error) => {
                    self.app_update_status = error;
                    self.app_updating = false;
                }
                Msg::AppInstallerReady(path) => {
                    self.app_update_status = "Installer downloaded. Opening setup…".into();
                    self.app_updating = false;
                    self.installer_ready = Some(path);
                }
            }
        }
    }

    fn start_download(&mut self, ctx: &egui::Context) {
        let l = self.s.lang;
        let Some(url) = engine::sanitize_url(&self.url) else {
            self.stage = Stage::Error;
            self.push_log(tr(l, "log_url_bad").into());
            return;
        };
        self.log.clear();
        self.prog = blank_progress();
        self.stage = Stage::Starting;
        let mut subs = vec![];
        if self.s.sub_en {
            subs.push("en");
        }
        if self.s.sub_fr {
            subs.push("fr");
        }
        let p = JobParams {
            url,
            out_dir: self.s.download_dir.clone(),
            audio: self.s.audio,
            quality: self.s.quality.clone(),
            mp3_kbps: self.s.mp3_kbps,
            subs,
            playlist: self.playlist,
            embed_meta: self.s.embed_meta,
            browser: self.s.cookies_browser,
            cookies_file: self.s.cookies_file.clone(),
        };
        self.job = Some(engine::start(p, self.tx.clone(), ctx.clone()));
    }

    fn goto(&mut self, p: Page, now: f64) {
        if self.page != p {
            self.page = p;
            self.fade_start = now;
        }
    }

    // ── layout ──────────────────────────────────────────────────────────────
    fn sidebar(&mut self, ui: &mut Ui, now: f64) {
        let c = self.c;
        let l = self.s.lang;
        ui.add_space(26.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.label(RichText::new("NovaStream").size(27.0).strong().color(c.text));
            let (r, _) = ui.allocate_exact_size(vec2(44.0, 22.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(11), c.accent);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "PRO", FontId::proportional(13.0), Color32::WHITE);
        });
        ui.add_space(22.0);
        for (p, k) in [
            (Page::Download, "nav_download"),
            (Page::Library, "nav_library"),
            (Page::Settings, "nav_settings"),
            (Page::About, "nav_about"),
        ] {
            if nav_item(ui, &c, tr(l, k), self.page == p).clicked() {
                self.goto(p, now);
            }
        }
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(8.0);
            ui.hyperlink_to(RichText::new(tr(l, "made_by")).size(15.0).underline(), "https://github.com/Rizinkovic");
            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(14.0).color(c.muted));
        });
    }

    fn stage_text(&self) -> (&'static str, Color32) {
        let l = self.s.lang;
        let c = &self.c;
        match self.stage {
            Stage::Ready => (tr(l, "ready"), c.muted),
            Stage::Starting => (tr(l, "starting"), c.text),
            Stage::Retry => (tr(l, "retrying"), c.text),
            Stage::Downloading => (tr(l, "downloading"), c.text),
            Stage::Finalizing => (tr(l, "finalizing"), c.text),
            Stage::Done => (tr(l, "done"), c.accent),
            Stage::Error => (tr(l, "error"), Color32::from_rgb(235, 87, 87)),
            Stage::Cancelled => (tr(l, "cancelled"), c.muted),
        }
    }

    fn page_download(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let c = self.c;
        let l = self.s.lang;
        ui.label(RichText::new(tr(l, "hero")).size(36.0).strong().color(c.text));
        muted(ui, &c, tr(l, "hero_sub"));
        ui.add_space(6.0);

        card(ui, &c, |ui| {
            let before = self.url.clone();
            ui.add_enabled(
                !self.running(),
                TextEdit::singleline(&mut self.url)
                    .hint_text(tr(l, "url_hint"))
                    .desired_width(f32::INFINITY)
                    .margin(Margin::symmetric(18, 16))
                    .font(FontId::proportional(19.0)),
            );
            if self.url != before {
                self.playlist = engine::looks_like_playlist(&self.url);
            }
            ui.add_space(4.0);
            let mut m = self.s.audio as usize;
            let labels = [tr(l, "mode_video").to_string(), tr(l, "mode_audio").to_string()];
            if segmented(ui, &c, "mode", &mut m, &labels) {
                self.s.audio = m == 1;
            }
            if !self.s.audio {
                row(ui, tr(l, "quality"), &c, |ui| {
                    egui::ComboBox::from_id_salt("quality")
                        .selected_text(self.s.quality.clone())
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            for q in ["best", "2160p", "1440p", "1080p", "720p", "480p", "360p", "240p"] {
                                ui.selectable_value(&mut self.s.quality, q.to_string(), q);
                            }
                        });
                });
            }
            row(ui, tr(l, "playlist"), &c, |ui| {
                toggle(ui, &c, &mut self.playlist);
            });
            if self.playlist {
                muted(ui, &c, tr(l, "playlist_hint"));
            }
            row(ui, tr(l, "sub_en"), &c, |ui| {
                toggle(ui, &c, &mut self.s.sub_en);
            });
            row(ui, tr(l, "sub_fr"), &c, |ui| {
                toggle(ui, &c, &mut self.s.sub_fr);
            });
            ui.add_space(6.0);
            if self.running() {
                if accent_button(ui, &c, tr(l, "cancel_btn"), true, 60.0).clicked() {
                    if let Some(h) = &self.job {
                        h.cancel();
                    }
                }
            } else if accent_button(ui, &c, tr(l, "dl_btn"), !self.url.trim().is_empty(), 60.0).clicked() {
                self.start_download(ctx);
            }
        });

        card(ui, &c, |ui| {
            let (txt, col) = self.stage_text();
            ui.horizontal(|ui| {
                ui.label(RichText::new(txt).size(24.0).strong().color(col));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some((i, n)) = self.prog.idx {
                        ui.label(RichText::new(format!("{} {}/{}", tr(l, "item"), i, n)).size(17.0).color(c.muted));
                    }
                });
            });
            if !self.prog.title.is_empty() {
                ui.add(egui::Label::new(RichText::new(&self.prog.title).size(16.0).color(c.muted)).truncate());
            }
            progress_bar(ui, &c, "pb", if self.stage == Stage::Done { 1.0 } else { self.prog.pct });
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:.0}%", self.prog.pct * 100.0)).size(17.0).strong());
                if self.s.show_speed {
                    ui.label(RichText::new(format!("{}: {}", tr(l, "speed"), self.prog.speed)).size(16.0).color(c.muted));
                }
                ui.label(RichText::new(format!("{}: {}", tr(l, "eta"), self.prog.eta)).size(16.0).color(c.muted));
            });
            self.draw_wave(ui, ctx);
            egui::CollapsingHeader::new(RichText::new(tr(l, "details")).size(17.0).color(c.muted))
                .id_salt("log")
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(170.0).stick_to_bottom(true).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for line in &self.log {
                            ui.add(egui::Label::new(RichText::new(line).monospace().color(c.muted)).wrap());
                        }
                    });
                });
        });
    }

    fn draw_wave(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let c = self.c;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
        let target = if self.running() { self.prog.speed_mb.clamp(0.5, 15.0) } else { 0.0 };
        self.wave += (target - self.wave) * 0.07;
        let t = ctx.input(|i| i.time) as f32;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::same(18), c.canvas);
        let (w, cy) = (rect.width(), rect.center().y);
        let line = |amp: f32, freq: f32, sp: f32, col: Color32, lw: f32, ph: f32| {
            let pts: Vec<_> = (0..=(w as i32 / 3))
                .map(|i| {
                    let x = i as f32 * 3.0;
                    pos2(rect.left() + x, cy + amp * (x * freq + t * sp + ph).sin())
                })
                .collect();
            Shape::line(pts, Stroke::new(lw, col))
        };
        if self.wave < 0.05 {
            p.add(line(5.0, 0.018, 0.8, c.wave[1], 1.5, 0.0));
        } else {
            let amp = (6.0 + self.wave * 3.2).min(36.0);
            p.add(line(amp * 0.50, 0.022, 3.5, c.wave[1], 1.5, 0.0));
            p.add(line(amp * 0.85, 0.015, 2.2, c.wave[0], 2.5, 1.1));
            p.add(line(amp * 0.40, 0.036, 5.0, c.wave[2], 1.5, 2.5));
        }
    }

    fn page_library(&mut self, ui: &mut Ui) {
        let c = self.c;
        let l = self.s.lang;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(l, "nav_library")).size(36.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.hist.is_empty() && ghost_button(ui, &c, tr(l, "clear")).clicked() {
                    self.hist.clear();
                    save_history(&self.hist);
                }
            });
        });
        if self.hist.is_empty() {
            muted(ui, &c, tr(l, "library_empty"));
            return;
        }
        let mut open_file: Option<String> = None;
        let mut open_folder: Option<String> = None;
        for it in &self.hist {
            card(ui, &c, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width() - 130.0);
                        let title = ui.add(egui::Label::new(RichText::new(&it.name).size(18.0).strong()).truncate().sense(Sense::click()));
                        if title.clicked() { open_file = Some(it.path.clone()); }
                        if title.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                        let kind = if it.audio { "MP3" } else { "MP4" };
                        muted(ui, &c, &format!("{kind} · {}", fmt_time(it.when)));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ghost_button(ui, &c, tr(l, "show")).clicked() {
                            open_folder = Some(it.path.clone());
                        }
                    });
                });
            });
        }
        if let Some(path) = open_file {
            let _ = open::that(path);
        }
        if let Some(path) = open_folder {
            if let Some(parent) = std::path::Path::new(&path).parent() {
                let _ = open::that(parent);
            }
        }
    }

    fn page_settings(&mut self, ui: &mut Ui) {
        let c = self.c;
        let l = self.s.lang;
        ui.label(RichText::new(tr(l, "nav_settings")).size(36.0).strong());

        section_title(ui, &c, tr(l, "folder"));
        card(ui, &c, |ui| {
            ui.add(egui::Label::new(RichText::new(&self.s.download_dir).size(16.0).color(c.muted)).truncate());
            ui.horizontal(|ui| {
                if ghost_button(ui, &c, tr(l, "choose_folder")).clicked() {
                    if let Some(p) = pick_folder(&self.s.download_dir) {
                        self.s.download_dir = p;
                    }
                }
                if ghost_button(ui, &c, tr(l, "open_folder")).clicked() {
                    let _ = open::that(&self.s.download_dir);
                }
            });
        });

        section_title(ui, &c, tr(l, "appearance"));
        card(ui, &c, |ui| {
            ui.label(RichText::new(tr(l, "theme")).size(17.0).color(c.muted));
            let mut d = if self.s.dark { 0usize } else { 1 };
            if segmented(ui, &c, "theme", &mut d, &[tr(l, "theme_dark").to_string(), tr(l, "theme_light").to_string()]) {
                self.s.dark = d == 0;
            }
            ui.label(RichText::new(tr(l, "palette")).size(17.0).color(c.muted));
            ui.horizontal(|ui| {
                for (p, k) in Palette::ALL.iter().zip(["pal_blue", "pal_green", "pal_pink", "pal_orange"]) {
                    let col = Colors::target(self.s.dark, *p).accent;
                    if swatch(ui, &c, col, self.s.palette == *p, tr(l, k)).clicked() {
                        self.s.palette = *p;
                    }
                }
            });
            ui.label(RichText::new(tr(l, "language")).size(17.0).color(c.muted));
            let mut li = if self.s.lang == Lang::En { 0usize } else { 1 };
            if segmented(ui, &c, "lang", &mut li, &["English".to_string(), "Français".to_string()]) {
                self.s.lang = if li == 0 { Lang::En } else { Lang::Fr };
            }
        });

        section_title(ui, &c, tr(l, "audio"));
        card(ui, &c, |ui| {
            ui.label(RichText::new(tr(l, "mp3_quality")).size(17.0).color(c.muted));
            let opts = [96u32, 128, 192, 320];
            let mut i = opts.iter().position(|v| *v == self.s.mp3_kbps).unwrap_or(1);
            let labels: Vec<String> = opts.iter().map(|v| v.to_string()).collect();
            if segmented(ui, &c, "mp3", &mut i, &labels) {
                self.s.mp3_kbps = opts[i];
            }
        });

        section_title(ui, &c, tr(l, "behavior"));
        card(ui, &c, |ui| {
            row(ui, tr(l, "auto_open"), &c, |ui| {
                toggle(ui, &c, &mut self.s.auto_open);
            });
            row(ui, tr(l, "show_speed"), &c, |ui| {
                toggle(ui, &c, &mut self.s.show_speed);
            });
            row(ui, tr(l, "embed_meta"), &c, |ui| {
                toggle(ui, &c, &mut self.s.embed_meta);
            });
            row(ui, tr(l, "auto_update"), &c, |ui| {
                toggle(ui, &c, &mut self.s.auto_update);
            });
        });

        section_title(ui, &c, tr(l, "app_updates"));
        card(ui, &c, |ui| {
            muted(ui, &c, &self.app_update_status);
            ui.horizontal(|ui| {
                if let Some((version, url)) = self.app_update.clone() {
                    if ghost_button(ui, &c, tr(l, "download_install")).clicked() && !self.app_updating {
                        self.app_updating = true;
                        self.app_update_status = "Downloading installer (resumable)…".into();
                        engine::download_app_update(version, url, self.tx.clone(), ui.ctx().clone());
                    }
                } else if ghost_button(ui, &c, tr(l, "check_updates")).clicked() && !self.app_updating {
                    self.app_updating = true;
                    self.app_update_status = "Checking GitHub for updates…".into();
                    engine::check_app_update(self.tx.clone(), ui.ctx().clone());
                }
            });
        });

        section_title(ui, &c, tr(l, "advanced"));
        card(ui, &c, |ui| {
            row(ui, tr(l, "engine"), &c, |ui| {
                let txt = if self.updating { tr(l, "updating") } else { tr(l, "update_now") };
                if ghost_button(ui, &c, txt).clicked() && !self.updating {
                    self.updating = true;
                    engine::update_engine(true, self.tx.clone(), ui.ctx().clone());
                }
                if !self.engine_ver.is_empty() {
                    ui.label(RichText::new(&self.engine_ver).size(15.0).color(c.muted));
                }
            });
            row(ui, tr(l, "cookies_browser"), &c, |ui| {
                egui::ComboBox::from_id_salt("browser")
                    .selected_text(browser_label(l, self.s.cookies_browser))
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for b in Browser::ALL {
                            ui.selectable_value(&mut self.s.cookies_browser, b, browser_label(l, b));
                        }
                    });
            });
            muted(ui, &c, tr(l, "cookies_browser_hint"));
            ui.label(RichText::new(tr(l, "cookies_file")).size(17.0).color(c.muted));
            ui.horizontal(|ui| {
                if ghost_button(ui, &c, "…").clicked() {
                    if let Some(p) = pick_file() {
                        self.s.cookies_file = p;
                    }
                }
                ui.add(TextEdit::singleline(&mut self.s.cookies_file).desired_width(f32::INFINITY).margin(Margin::symmetric(12, 10)));
            });
        });
        ui.add_space(20.0);
    }

    fn page_about(&mut self, ui: &mut Ui) {
        let c = self.c;
        let l = self.s.lang;
        ui.label(RichText::new("NovaStream Pro").size(36.0).strong());
        card(ui, &c, |ui| {
            ui.label(RichText::new(tr(l, "about_text")).size(18.0));
            ui.label(RichText::new(format!("{}: {}", tr(l, "version"), env!("CARGO_PKG_VERSION"))).size(17.0).color(c.muted));
            ui.hyperlink_to("srichard.site", "https://srichard.site");
            ui.hyperlink_to("github.com/Rizinkovic", "https://github.com/Rizinkovic");
        });
    }
}

fn browser_label(l: Lang, b: Browser) -> &'static str {
    match b {
        Browser::None => tr(l, "none"),
        Browser::Chrome => "Chrome",
        Browser::Edge => "Edge",
        Browser::Firefox => "Firefox",
        Browser::Brave => "Brave",
    }
}

#[cfg(windows)]
fn pick_folder(cur: &str) -> Option<String> {
    rfd::FileDialog::new().set_directory(cur).pick_folder().map(|p| p.to_string_lossy().into_owned())
}
#[cfg(not(windows))]
fn pick_folder(_cur: &str) -> Option<String> {
    None
}
#[cfg(windows)]
fn pick_file() -> Option<String> {
    rfd::FileDialog::new().add_filter("cookies", &["txt"]).pick_file().map(|p| p.to_string_lossy().into_owned())
}
#[cfg(not(windows))]
fn pick_file() -> Option<String> {
    None
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.pump();
        if let Some(path) = self.installer_ready.take() {
            if std::process::Command::new(&path).spawn().is_ok() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.app_update_status = "Could not launch the installer. Open the downloaded file manually.".into();
            }
        }
        let now = ctx.input(|i| i.time);

        // eased colour transition
        let target = Colors::target(self.s.dark, self.s.palette);
        if self.c.ease_to(&target, 0.14) {
            ctx.request_repaint();
        }
        theme::apply(ctx, &self.c, self.s.dark);
        let c = self.c;

        egui::SidePanel::left("nav")
            .exact_width(250.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(c.sidebar).inner_margin(Margin::symmetric(16, 8)).stroke(Stroke::new(1.0_f32, c.stroke)))
            .show(ctx, |ui| self.sidebar(ui, now));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(c.bg).inner_margin(Margin::symmetric(40, 28)))
            .show(ctx, |ui| {
                // page-change fade + slide
                let k = (((now - self.fade_start) / 0.28) as f32).clamp(0.0, 1.0);
                let e = 1.0 - (1.0 - k).powi(3);
                if k < 1.0 {
                    ctx.request_repaint();
                }
                ui.set_opacity(e);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space((1.0 - e) * 18.0);
                    ui.set_max_width(880.0);
                    match self.page {
                        Page::Download => self.page_download(ui, ctx),
                        Page::Library => self.page_library(ui),
                        Page::Settings => self.page_settings(ui),
                        Page::About => self.page_about(ui),
                    }
                });
            });

        // keep the idle/active wave animating only on the Download page
        if self.page == Page::Download {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }

        if self.s != self.saved {
            self.s.save();
            self.saved = self.s.clone();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(h) = &self.job {
            h.cancel();
        }
    }
}
