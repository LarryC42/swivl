#![windows_subsystem = "windows"]

mod app;
mod cache;
mod indexer;
mod model;
mod ui;
mod windows_os;

use app::SwivlApp;

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../swivl.ico");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    env_logger::init();
    if windows_os::tray::summon_existing() {
        return Ok(());
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([880.0, 660.0])
        .with_min_inner_size([720., 520.])
        .with_decorations(false)
        .with_title("Swivl");

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Swivl",
        options,
        Box::new(|cc| Ok(Box::new(SwivlApp::new(cc)))),
    )
}
