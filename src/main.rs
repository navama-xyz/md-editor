mod app;
mod document;
mod folder;
mod markdown;
mod picker;
mod remote;
mod sync;
mod text_stats;
mod theme;
mod ui;
mod watch;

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
        Box::new(|cc| {
            let mut app = app::MdEditorApp::new(cc);
            // `md-editor <folder>` opens that folder right away.
            if let Some(dir) = std::env::args_os().nth(1).map(std::path::PathBuf::from)
                && dir.is_dir()
            {
                app.open_folder(dir, &cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    )
}
