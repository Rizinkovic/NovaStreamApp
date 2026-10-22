#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod engine;
mod i18n;
mod settings;
mod theme;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("NovaStream Pro - Ultimate Downloader")
            .with_inner_size([1120.0, 800.0])
            .with_min_inner_size([920.0, 660.0]),
        ..Default::default()
    };
    eframe::run_native(
        "NovaStream Pro",
        opts,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
