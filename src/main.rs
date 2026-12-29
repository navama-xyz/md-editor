mod app;
mod document;
mod editing;
mod export;
mod find;
mod folder;
mod fonts;
mod layout;
mod links;
mod markdown;
mod memory;
mod new_file;
mod outline;
mod paste;
mod picker;
mod plugins;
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

/// The message for `--mcp` without the MCP plugin (RD v0.7 FR-42).
const NO_MCP_PLUGIN: &str = "The MCP plugin is not installed: ☰ menu → Plugins… → Install from file…";

fn main() -> eframe::Result {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("md-editor {}", version::version());
        return Ok(());
    }
    // `md-editor --mcp`: an AI agent drives md-editor through the MCP plugin,
    // over standard input and output (RD v0.7 FR-42). Checked before the
    // window opens, so the agent sees the error at once.
    let mcp_plugin = if args.iter().any(|a| a == "--mcp") {
        match plugins::dir().and_then(|d| plugins::for_feature(&d, plugins::MCP_FEATURE)) {
            Some(plugin) => Some(plugin.path),
            None => {
                eprintln!("{NO_MCP_PLUGIN}");
                std::process::exit(1);
            }
        }
    } else {
        None
    };
    let folder_arg = args.iter().find(|a| *a != "--mcp").map(std::path::PathBuf::from);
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
            match folder_arg {
                Some(dir) if dir.is_dir() => app.open_folder(dir, &cc.egui_ctx),
                _ => app.restore(&session, &cc.egui_ctx),
            }
            if let Some(path) = &mcp_plugin
                && let Err(e) = app.start_plugin(path, plugins::MCP_FEATURE, &cc.egui_ctx)
            {
                eprintln!("The MCP plugin could not start: {e}");
                std::process::exit(1);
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
