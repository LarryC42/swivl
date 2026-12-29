#![windows_subsystem = "windows"]

mod app;
mod cache;
mod indexer;
mod model;
mod share;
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
    install_crash_log();
    if windows_os::tray::summon_existing() {
        share::pass_on();
        return Ok(());
    }
    let cfg = cache::storage::load_config();
    let (w, h) = cfg
        .window
        .as_ref()
        .map(|g| (g.width.max(720.0), g.height.max(520.0)))
        .unwrap_or((880.0, 660.0));

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([w, h])
        .with_min_inner_size([720., 520.])
        .with_decorations(false)
        .with_title("Swivl");

    if let Some(g) = &cfg.window {
        viewport = viewport.with_position([g.x, g.y]);
    }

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

/// A release build has no console, so a crash would vanish silently. Write the
/// panic and where it happened to `%APPDATA%\swivl\crash.log` before exiting.
fn install_crash_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = dirs::config_dir().map(|d| d.join("swivl")) {
            let _ = std::fs::create_dir_all(&dir);
            let trace = std::backtrace::Backtrace::force_capture();
            let entry = format!("{info}\n{trace}\n\n");
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("crash.log"))
            {
                use std::io::Write;
                let _ = file.write_all(entry.as_bytes());
            }
        }
        previous(info);
    }));
}
