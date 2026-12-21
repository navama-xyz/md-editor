mod app;
mod text_stats;
mod theme;
mod ui;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("md-editor")
            .with_app_id("md-editor")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "md-editor",
        options,
        Box::new(|cc| Ok(Box::new(app::MdEditorApp::new(cc)))),
    )
}
