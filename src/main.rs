#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod files;
mod plot;
mod theme;

use eframe::egui::ViewportBuilder;

/// There is no console, so an error that ends the program has to be shown in a window.
fn show_errors() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |e| {
        before(e);
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("StageScope")
            .set_description(format!("StageScope {}\n{e}", env!("CARGO_PKG_VERSION")))
            .show();
    }));
}

fn icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()
}

fn main() -> eframe::Result {
    show_errors();
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("StageScope")
            .with_app_id("stagescope")
            .with_inner_size([1440.0, 920.0])
            .with_min_inner_size([1280.0, 700.0])
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native("stagescope", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
