mod app;
mod document;
mod editing;
mod export;
mod find;
mod folder;
mod fonts;
mod layout;
mod markdown;
mod outline;
mod paste;
mod picker;
mod remote;
mod session;
mod settings;
mod spell;
mod sync;
mod text_stats;
mod theme;
mod ui;
mod version;
mod watch;

use eframe::egui;

fn main() -> eframe::Result {
    let state_dir = session::state_dir();
    let session = state_dir.as_deref().map(session::Session::load).unwrap_or_default();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("md-editor")
            .with_app_id("md-editor")
            .with_inner_size(session.window.unwrap_or([1280.0, 800.0]))
            .with_maximized(session.maximized)
            .with_min_inner_size([800.0, 500.0])
            .with_icon(app_icon()),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "md-editor",
        options,
        Box::new(|cc| {
            let mut app = app::MdEditorApp::new(cc, state_dir, session.clone());
            // `md-editor <folder>` opens that folder instead of the last session.
            match std::env::args_os().nth(1).map(std::path::PathBuf::from) {
                Some(dir) if dir.is_dir() => app.open_folder(dir, &cc.egui_ctx),
                _ => app.restore(&session, &cc.egui_ctx),
            }
            Ok(Box::new(app))
        }),
    )
}

/// wgpu with only its OpenGL backend (RD D-039): starting Vulkan as well
/// loads every GPU driver, which roughly doubled startup time and idle memory
/// (NFR-01). `WGPU_BACKEND=vulkan` (or any other) still overrides it.
fn wgpu_options() -> eframe::WgpuConfiguration {
    let mut options = eframe::WgpuConfiguration::default();
    if std::env::var_os("WGPU_BACKEND").is_none()
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup
    {
        setup.instance_descriptor.backends = eframe::wgpu::Backends::GL;
    }
    options
}

/// The window icon (design/icon). X11 shows it; on Wayland the compositor
/// takes the icon of the installed .desktop file instead.
fn app_icon() -> std::sync::Arc<egui::IconData> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/md-editor.png"))
        .unwrap_or_default();
    std::sync::Arc::new(icon)
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_icon_decodes() {
        let icon = super::app_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    }
}
