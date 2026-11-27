// Im Release-Build kein Konsolenfenster
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod config;
mod discord;
mod engine;
mod input;
mod system;
mod updater;

mod icon;

/// Fenster- und Taskleistensymbol (dasselbe Motiv wie das Symbol der .exe).
fn app_icon() -> eframe::egui::IconData {
    eframe::egui::IconData { rgba: icon::render(64), width: 64, height: 64 }
}

fn main() -> eframe::Result<()> {
    let after_update = std::env::args().any(|a| a == "--after-update");
    if actions::already_running(after_update) {
        actions::message_box("Hotkeys läuft bereits.\nSieh in der Taskleiste nach.");
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Hotkeys")
            .with_inner_size([940.0, 600.0])
            .with_min_inner_size([760.0, 460.0])
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Hotkeys",
        options,
        Box::new(|cc| Ok(Box::new(app::HotkeyApp::new(cc)))),
    )
}
