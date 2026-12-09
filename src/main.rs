mod app;
mod icons;
mod mpris;
mod mpv_ffi;
mod player;
mod storage;
mod theme;
mod ytdlp;

use eframe::egui;

static APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon-256.png");

fn main() -> eframe::Result<()> {
    let initial_url = std::env::args().nth(1);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Lumina")
        .with_app_id("lumina")
        .with_inner_size([1240.0, 740.0])
        .with_min_inner_size([640.0, 400.0])
        .with_drag_and_drop(true);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(APP_ICON_PNG) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "Lumina",
        options,
        Box::new(move |cc| Ok(Box::new(app::LuminaApp::new(cc, initial_url)))),
    )
}
