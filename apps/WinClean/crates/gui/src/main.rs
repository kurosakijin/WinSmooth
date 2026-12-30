// No console window in release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod icons;
mod job;
mod pages;
mod shared;
mod theme;
#[allow(dead_code)]
#[path = "../../../../windows_style.rs"]
mod windows_style;

use eframe::egui;

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("WinClean")
        .with_inner_size([1080.0, 740.0])
        .with_min_inner_size([880.0, 560.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("WinClean", options, Box::new(|cc| Ok(Box::new(app::SysCleanXApp::new(cc)))))
}
