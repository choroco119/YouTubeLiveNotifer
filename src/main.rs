#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod youtube;
mod x;
mod app;

use app::NotifierApp;

fn load_icon() -> Option<eframe::egui::IconData> {
    let icon_bytes = include_bytes!("../assets/icon.png");
    if let Ok(image) = image::load_from_memory(icon_bytes) {
        let image = image.to_rgba8();
        let (width, height) = image.dimensions();
        Some(eframe::egui::IconData {
            rgba: image.into_raw(),
            width,
            height,
        })
    } else {
        None
    }
}

#[tokio::main]
async fn main() -> Result<(), eframe::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size([640.0, 520.0])
        .with_min_inner_size([400.0, 300.0]);
        
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    
    eframe::run_native(
        "YouTube Live Notifier",
        options,
        Box::new(|cc| Box::new(NotifierApp::new(cc))),
    )
}
