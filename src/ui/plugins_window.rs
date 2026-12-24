//! The Plugins window (RD v0.7 FR-38, FR-39; design 20b, 20c, 20d): the
//! installed plugins with Remove, Open folder, and Install from file… with a
//! confirmation that shows the plugin's details (read without running it)
//! and a warning.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, Frame, Id, Modal, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use egui_plugin::Info;

use crate::app::MdEditorApp;
use crate::plugins::{self, Installed};
use crate::session;
use crate::theme::*;

const WIDTH: f32 = 480.0;
const DIALOG_WIDTH: f32 = 440.0;
const PAD: f32 = 20.0;

/// The window's state while it is open.
#[derive(Default)]
pub struct PluginsWindow {
    pub list: Vec<Installed>,
    /// A question on top of the window.
    pub confirm: Option<Confirm>,
    /// Why the last action failed (a file that isn't a plugin, say).
    pub error: Option<String>,
}

pub enum Confirm {
    /// Install this file (design 20d); `replaces` is the version installed now.
    Install { file: PathBuf, info: Info, replaces: Option<String> },
    Remove(Installed),
}

impl PluginsWindow {
    pub fn new() -> Self {
        let mut window = Self::default();
        window.refresh();
        window
    }

    pub fn refresh(&mut self) {
        self.list = plugins::dir().map(|d| plugins::list(&d)).unwrap_or_default();
    }

    /// A file picked with Install from file…: checked without loading it.
    pub fn picked(&mut self, file: PathBuf) {
        self.error = None;
        match egui_plugin::info::read_file(&file) {
            Ok(info) => {
                let replaces = plugins::dir()
                    .and_then(|d| plugins::installed_as(&d, &info))
                    .map(|p| p.info.version);
                self.confirm = Some(Confirm::Install { file, info, replaces });
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }
}

enum Action {
    Close,
    OpenFolder,
    InstallFromFile,
    AskRemove(Installed),
    Cancel,
    Install,
    Remove,
}

pub fn show(ctx: &egui::Context, app: &mut MdEditorApp) {
    let Some(window) = app.plugins.as_ref() else {
        return;
    };
    let dir = plugins::dir();
    let folder = dir.as_deref().map(session::tilde).unwrap_or_else(|| "~/.local/share/md-editor/plugins".into());
    let mut action = None;

    let modal = Modal::new(Id::unique("plugins_window"))
        .backdrop_color(Color32::from_black_alpha(140))
        .frame(window_frame())
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            if header(ui, WIDTH, "Plugins", "plugins_close") {
                action = Some(Action::Close);
            }
            divider(ui, WIDTH);
            section(ui, "INSTALLED");
            if window.list.is_empty() {
                let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 26.0), Sense::hover());
                ui.painter().text(pos2(r.left() + PAD, r.center().y), Align2::LEFT_CENTER, "No plugins installed.", ui_font(13.0), TEXT);
                wrapped(
                    ui,
                    WIDTH,
                    "Plugins add features to md-editor. The MCP server plugin lets AI agents drive the app: start it with md-editor --mcp.",
                    11.0,
                    TEXT_MUTED,
                );
                ui.add_space(14.0);
            }
            for plugin in &window.list {
                if plugin_row(ui, &plugin.info) {
                    action = Some(Action::AskRemove(plugin.clone()));
                }
            }
            if let Some(error) = &window.error {
                ui.add_space(4.0);
                wrapped(ui, WIDTH, error, 12.0, ACCENT);
                ui.add_space(10.0);
            }
            divider(ui, WIDTH);
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 56.0), Sense::hover());
            let (install, clicked) = primary_button(ui, r.right() - PAD, r.center().y, "Install from file…");
            if clicked {
                action = Some(Action::InstallFromFile);
            }
            let (open, clicked) = text_button(ui, install.left() - 8.0, r.center().y, "Open folder");
            if clicked {
                action = Some(Action::OpenFolder);
            }
            // The folder gives way to the buttons when it is long.
            let clip = ui.painter().with_clip_rect(r.with_max_x(open.left() - 12.0));
            clip.text(pos2(r.left() + PAD, r.center().y - 8.0), Align2::LEFT_CENTER, "Installed in", ui_font(11.0), TEXT_MUTED);
            clip.text(pos2(r.left() + PAD, r.center().y + 8.0), Align2::LEFT_CENTER, &folder, ui_font(11.0), TEXT_DIM);
        });
    if modal.should_close() && window.confirm.is_none() {
        action = Some(Action::Close);
    }

    if let Some(confirm) = &window.confirm {
        let dialog = Modal::new(Id::unique("plugins_confirm"))
            .backdrop_color(Color32::from_black_alpha(90))
            .frame(window_frame())
            .show(ctx, |ui| {
                ui.set_width(DIALOG_WIDTH);
                ui.spacing_mut().item_spacing.y = 0.0;
                let (title, button) = match confirm {
                    Confirm::Install { .. } => ("Install plugin?".to_owned(), "Install"),
                    Confirm::Remove(p) => (format!("Remove {}?", p.info.name), "Remove"),
                };
                if header(ui, DIALOG_WIDTH, &title, "plugins_confirm_close") {
                    action = Some(Action::Cancel);
                }
                divider(ui, DIALOG_WIDTH);
                ui.add_space(8.0);
                match confirm {
                    Confirm::Install { file, info, replaces } => {
                        details(ui, info);
                        if let Some(version) = replaces {
                            wrapped(ui, DIALOG_WIDTH, &format!("Replaces version {version}, installed now."), 11.0, TEXT_DIM);
                        }
                        ui.add_space(8.0);
                        warning(ui);
                        ui.add_space(8.0);
                        divider(ui, DIALOG_WIDTH);
                        footer(ui, "From", &file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), button, &mut action);
                    }
                    Confirm::Remove(plugin) => {
                        details(ui, &plugin.info);
                        wrapped(ui, DIALOG_WIDTH, "Its file is deleted from the plugin folder.", 11.0, TEXT_DIM);
                        ui.add_space(8.0);
                        divider(ui, DIALOG_WIDTH);
                        footer(ui, "File", &session::tilde(&plugin.path), button, &mut action);
                    }
                }
            });
        if dialog.should_close() {
            action = Some(Action::Cancel);
        }
    }

    let Some(window) = app.plugins.as_mut() else {
        return;
    };
    match action {
        Some(Action::Close) => app.plugins = None,
        Some(Action::Cancel) => window.confirm = None,
        Some(Action::AskRemove(plugin)) => {
            window.error = None;
            window.confirm = Some(Confirm::Remove(plugin));
        }
        Some(Action::InstallFromFile) => app.pick_plugin(ctx),
        Some(Action::OpenFolder) => {
            if let Some(dir) = dir {
                let _ = std::fs::create_dir_all(&dir);
                app.open_url(&dir.to_string_lossy());
            }
        }
        Some(Action::Install) => {
            if let (Some(Confirm::Install { file, info, .. }), Some(dir)) = (window.confirm.take(), dir) {
                window.error = plugins::install(&dir, &file, &info).err().map(|e| format!("Can't install the plugin: {e}"));
                window.refresh();
            }
        }
        Some(Action::Remove) => {
            if let Some(Confirm::Remove(plugin)) = window.confirm.take() {
                window.error = plugins::remove(&plugin).err().map(|e| format!("Can't remove the plugin: {e}"));
                window.refresh();
            }
        }
        None => {}
    }
}

fn window_frame() -> Frame {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 4 })
        .shadow(egui::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(128) })
}

/// Title and close button; true when the close button is clicked.
fn header(ui: &mut Ui, width: f32, title: &str, id: &str) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
    ui.painter().text(pos2(r.left() + PAD, r.center().y), Align2::LEFT_CENTER, title, ui_strong_font(16.0), TEXT);
    let close = Rect::from_center_size(pos2(r.right() - 26.0, r.center().y), vec2(28.0, 28.0));
    let response = ui.interact(close, ui.scope_id().with(id), Sense::click()).on_hover_text("Close (Escape)");
    if response.hovered() {
        ui.painter().rect_filled(close, 6, ROW_ACTIVE);
    }
    let c = close.center();
    let stroke = Stroke::new(1.5, TEXT_DIM);
    ui.painter().line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
    ui.painter().line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], stroke);
    response.clicked()
}

fn divider(ui: &mut Ui, width: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(width, 17.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, BORDER));
}

fn section(ui: &mut Ui, title: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 28.0), Sense::hover());
    ui.painter().text(pos2(r.left() + PAD, r.bottom() - 4.0), Align2::LEFT_BOTTOM, title, ui_strong_font(11.0), TEXT_MUTED);
}

/// Text wrapped to the window's width, less padding.
fn wrapped(ui: &mut Ui, width: f32, text: &str, size: f32, color: Color32) {
    let galley = ui.painter().layout(text.to_owned(), ui_font(size), color, width - 2.0 * PAD);
    let (r, _) = ui.allocate_exact_size(vec2(width, galley.size().y + 3.0), Sense::hover());
    ui.painter().galley(pos2(r.left() + PAD, r.top()), galley, color);
}

/// An installed plugin (design 20c); true when Remove is clicked.
fn plugin_row(ui: &mut Ui, info: &Info) -> bool {
    let text_width = WIDTH - 2.0 * PAD - 110.0;
    let painter = ui.painter().clone();
    let description = painter.layout(info.description.clone(), ui_font(11.0), TEXT_DIM, text_width);
    let height = 8.0 + 18.0 + 16.0 + description.size().y + 16.0;
    let (r, _) = ui.allocate_exact_size(vec2(WIDTH, height), Sense::hover());
    let x = r.left() + PAD;
    painter.text(pos2(x, r.top() + 8.0), Align2::LEFT_TOP, &info.name, ui_strong_font(13.0), TEXT);
    let line = format!("Version {} · by {}", info.version, info.author);
    painter.text(pos2(x, r.top() + 27.0), Align2::LEFT_TOP, line, ui_font(11.0), TEXT_MUTED);
    painter.galley(pos2(x, r.top() + 43.0), description, TEXT_DIM);
    text_button(ui, r.right() - PAD, r.top() + 22.0, "Remove").1
}

/// A plugin's name, version, author and description (design 20d).
fn details(ui: &mut Ui, info: &Info) {
    let (r, _) = ui.allocate_exact_size(vec2(DIALOG_WIDTH, 38.0), Sense::hover());
    ui.painter().text(pos2(r.left() + PAD, r.top() + 2.0), Align2::LEFT_TOP, &info.name, ui_strong_font(13.0), TEXT);
    let line = format!("Version {} · by {}", info.version, info.author);
    ui.painter().text(pos2(r.left() + PAD, r.top() + 21.0), Align2::LEFT_TOP, line, ui_font(11.0), TEXT_MUTED);
    wrapped(ui, DIALOG_WIDTH, &info.description, 11.0, TEXT_DIM);
}

/// The yellow warning box (design 20d).
fn warning(ui: &mut Ui) {
    let text = "A plugin runs its own code inside md-editor, with your permissions. Install only plugins you trust.";
    let inner = DIALOG_WIDTH - 2.0 * PAD;
    let galley = ui.painter().layout(text.to_owned(), ui_font(11.0), TEXT, inner - 34.0);
    let (r, _) = ui.allocate_exact_size(vec2(DIALOG_WIDTH, galley.size().y + 20.0), Sense::hover());
    let boxed = Rect::from_min_size(pos2(r.left() + PAD, r.top()), vec2(inner, r.height()));
    let painter = ui.painter();
    painter.rect(boxed, 6, ACCENT.gamma_multiply(0.08), Stroke::new(1.0, ACCENT.gamma_multiply(0.33)), StrokeKind::Inside);
    painter.text(pos2(boxed.left() + 14.0, boxed.top() + 10.0), Align2::LEFT_TOP, "!", ui_strong_font(13.0), ACCENT);
    painter.galley(pos2(boxed.left() + 30.0, boxed.top() + 10.0), galley, TEXT);
}

/// A dialog's footer: a label and a value on the left, Cancel and the main
/// button on the right.
fn footer(ui: &mut Ui, label: &str, value: &str, button: &str, action: &mut Option<Action>) {
    let (r, _) = ui.allocate_exact_size(vec2(DIALOG_WIDTH, 56.0), Sense::hover());
    let clip = ui.painter().with_clip_rect(r.with_max_x(r.right() - 170.0));
    clip.text(pos2(r.left() + PAD, r.center().y - 8.0), Align2::LEFT_CENTER, label, ui_font(11.0), TEXT_MUTED);
    clip.text(pos2(r.left() + PAD, r.center().y + 8.0), Align2::LEFT_CENTER, value, ui_font(11.0), TEXT_DIM);
    let (main, clicked) = primary_button(ui, r.right() - PAD, r.center().y, button);
    if clicked {
        *action = Some(if button == "Install" { Action::Install } else { Action::Remove });
    }
    if text_button(ui, main.left() - 8.0, r.center().y, "Cancel").1 {
        *action = Some(Action::Cancel);
    }
}

/// An outlined text button whose right edge is at `right`; (rect, clicked).
fn text_button(ui: &mut Ui, right: f32, center_y: f32, label: &str) -> (Rect, bool) {
    let width = ui.painter().layout_no_wrap(label.to_owned(), ui_font(12.0), TEXT).size().x + 24.0;
    let r = Rect::from_min_size(pos2(right - width, center_y - 14.0), vec2(width, 28.0));
    let response = ui.interact(r, ui.scope_id().with(("button", label)), Sense::click());
    let fill = if response.hovered() { ROW_ACTIVE } else { Color32::TRANSPARENT };
    ui.painter().rect(r, 6, fill, Stroke::new(1.0, BUTTON_BORDER), StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, ui_font(12.0), TEXT);
    (r, response.clicked())
}

/// The yellow main button (design 20b, 20d); (rect, clicked).
fn primary_button(ui: &mut Ui, right: f32, center_y: f32, label: &str) -> (Rect, bool) {
    let width = ui.painter().layout_no_wrap(label.to_owned(), ui_strong_font(12.0), BG).size().x + 24.0;
    let r = Rect::from_min_size(pos2(right - width, center_y - 14.0), vec2(width, 28.0));
    let response = ui.interact(r, ui.scope_id().with(("primary", label)), Sense::click());
    let fill = if response.hovered() { ACCENT.gamma_multiply(0.9) } else { ACCENT };
    ui.painter().rect_filled(r, 6, fill);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, ui_strong_font(12.0), BG);
    (r, response.clicked())
}
