//! Точка входа GUI-просмотрщика botyris.
//!
//! Запуск: `cargo run -p byr-viewer`.

use byr_viewer::app::ViewerApp;
use byr_viewer::config::Config;
use eframe::egui;

fn main() -> eframe::Result {
    // При первом запуске конфигурации ещё нет — покажем выбор языка.
    let (config, first_run) = match Config::load() {
        Some(config) => (config, false),
        None => (Config::default(), true),
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 900.0])
        .with_min_inner_size([760.0, 560.0])
        .with_title("Botyris Viewer")
        .with_drag_and_drop(true);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Botyris Viewer",
        options,
        Box::new(move |cc| {
            let mut app = ViewerApp::new(cc, config, first_run);
            app.apply_theme(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

/// Загружает иконку приложения из вшитого PNG 256×256.
fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon.png");
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = image.dimensions();
    Some(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}
