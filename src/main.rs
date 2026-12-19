#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod plot;
mod theme;

use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("StageScope")
            .with_app_id("stagescope")
            .with_inner_size([1440.0, 920.0])
            .with_min_inner_size([1080.0, 700.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("stagescope", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
