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

/// Fenstersymbol: blaues, abgerundetes Quadrat mit einer hellen Taste.
fn app_icon() -> eframe::egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];
    let rounded = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> f32 {
        // Abdeckung (0..1) eines abgerundeten Rechtecks mit weicher Kante
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r;
        (0.5 - d).clamp(0.0, 1.0)
    };
    for y in 0..S {
        for x in 0..S {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let bg = rounded(fx, fy, 2.0, 2.0, 62.0, 62.0, 14.0);
            let key = rounded(fx, fy, 16.0, 18.0, 48.0, 44.0, 6.0);
            let shade = rounded(fx, fy, 16.0, 22.0, 48.0, 48.0, 6.0) * (1.0 - key);
            let i = (y * S + x) * 4;
            // Akzent #6C8CFF, Taste weiß, Tastenschatten dunkler
            let mut c = [0x6c as f32, 0x8c as f32, 0xff as f32];
            for k in 0..3 {
                c[k] = c[k] * (1.0 - key) + 255.0 * key;
                c[k] *= 1.0 - 0.35 * shade;
            }
            rgba[i] = c[0] as u8;
            rgba[i + 1] = c[1] as u8;
            rgba[i + 2] = c[2] as u8;
            rgba[i + 3] = (bg * 255.0) as u8;
        }
    }
    eframe::egui::IconData { rgba, width: S as u32, height: S as u32 }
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
