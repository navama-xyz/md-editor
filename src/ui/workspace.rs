//! Central area: welcome screen, or the editor and preview (split 50/50) with an optional banner.

use eframe::egui::{self, Align2, Frame, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::app::{MdEditorApp, Pending, PendingChoice};
use crate::theme::*;
use crate::ui::banner::{self, Button};
use crate::sync::{Leader, Pairs};
use crate::ui::{editor, preview};

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ui, |ui| {
            let mut rect = ui.max_rect();
            if let Some(height) = banner(ui, app, rect) {
                rect.min.y += height;
            }

            if app.folder.is_none() {
                welcome(ui, app, rect);
                return;
            }
            if app.active_doc().is_none() {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Select a Markdown file in the sidebar.",
                    ui_font(13.0),
                    TEXT_MUTED,
                );
                return;
            }

            let split_x = (rect.left() + rect.width() / 2.0).round();
            let editor_rect = Rect::from_min_max(rect.min, pos2(split_x, rect.bottom()));
            let preview_rect = Rect::from_min_max(pos2(split_x + 1.0, rect.top()), rect.max);

            let editor_view = ui
                .scope_builder(UiBuilder::new().max_rect(editor_rect).id_salt("editor"), |ui| {
                    let MdEditorApp { docs, active, cursor, scroll_sync, .. } = app;
                    let doc = active.and_then(|i| docs.get_mut(i))?;
                    Some(editor::show(ui, doc, cursor, scroll_sync.set_editor.take()))
                })
                .inner;

            ui.painter()
                .vline(split_x + 0.5, rect.y_range(), Stroke::new(1.0, BORDER));
            let preview_view = {
                let MdEditorApp { docs, active, preview, scroll_sync, .. } = app;
                active.and_then(|i| docs.get(i)).map(|doc| {
                    preview::show(ui, preview_rect, preview, doc, scroll_sync.set_preview.take())
                })
            };

            let (Some(editor_view), Some(preview_view)) = (editor_view, preview_view) else {
                return;
            };
            if let Some(href) = &preview_view.clicked {
                app.follow_link(href);
            }
            sync_scroll(ui, app, preview_rect, &editor_view, &preview_view);
        });
}

/// Keeps the two panes at the same place in the document (FR-02).
fn sync_scroll(
    ui: &Ui,
    app: &mut MdEditorApp,
    preview_rect: Rect,
    editor: &editor::EditorView,
    preview: &preview::PreviewView,
) {
    let Some(path) = app.active_doc().map(|d| d.path.clone()) else {
        return;
    };
    // The pane under the pointer is the one being scrolled; typing leads from the editor.
    // While a button is held (dragging a scrollbar), the pane where the drag started
    // keeps leading, even if the pointer drifts into the other pane or out of the window.
    let pointer = ui.input(|i| {
        if i.pointer.any_down() {
            i.pointer.press_origin()
        } else {
            i.pointer.hover_pos()
        }
    });
    let over_preview = pointer.is_some_and(|p| preview_rect.contains(p));
    let leader = if over_preview { Leader::Preview } else { Leader::Editor };

    let line_y = |line: usize| editor.line_tops.get(line).copied();
    let pairs = Pairs::new(
        preview
            .blocks
            .iter()
            .filter_map(|&(line, preview_y)| Some((line_y(line)?, preview_y))),
        editor.content_end,
        preview.content_end,
    );
    app.scroll_sync.update(&path, editor.scroll, preview.scroll, leader, &pairs);
    if app.scroll_sync.set_editor.is_some() || app.scroll_sync.set_preview.is_some() {
        ui.ctx().request_repaint();
    }
}

/// Shows the banner for a pending decision or an outside change; returns its height.
fn banner(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) -> Option<f32> {
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), banner::HEIGHT));

    if app.pending.is_some() {
        let count = app.dirty_count();
        let what = match app.pending {
            Some(Pending::Quit) => "before quitting",
            _ => "before opening another folder",
        };
        let files = if count == 1 { "1 file".to_owned() } else { format!("{count} files") };
        let message = format!("You have unsaved changes in {files}. Save them {what}?");
        let buttons = [
            Button { label: "Cancel", primary: false },
            Button { label: "Don't save", primary: false },
            Button { label: "Save all", primary: true },
        ];
        let choice = match banner::show(ui, bar, &message, &buttons) {
            Some(0) => Some(PendingChoice::Cancel),
            Some(1) => Some(PendingChoice::Discard),
            Some(2) => Some(PendingChoice::SaveAll),
            _ => None,
        };
        if let Some(choice) = choice {
            app.resolve_pending(choice, ui.ctx());
        }
        return Some(banner::HEIGHT);
    }

    let doc = app.active_doc_mut().filter(|d| d.has_conflict())?;
    let message = format!(
        "{} was changed outside md-editor. You have unsaved changes.",
        doc.file_name()
    );
    let buttons = [
        Button { label: "Reload from disk", primary: false },
        Button { label: "Keep my version", primary: true },
    ];
    match banner::show(ui, bar, &message, &buttons) {
        Some(0) => doc.reload_from_disk(),
        Some(1) => doc.keep_mine(),
        _ => {}
    }
    Some(banner::HEIGHT)
}

/// Screen 2a: no folder open yet.
fn welcome(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) {
    let painter = ui.painter().clone();
    let cx = rect.center().x;
    let top = rect.center().y - 132.0;

    let logo = Rect::from_center_size(pos2(cx, top + 24.0), vec2(48.0, 48.0));
    painter.rect_filled(logo, 12, ACCENT);
    painter.text(logo.center(), Align2::CENTER_CENTER, "M↓", ui_strong_font(20.0), BG);
    painter.text(
        pos2(cx, top + 82.0),
        Align2::CENTER_CENTER,
        "Open a folder to start",
        ui_strong_font(20.0),
        TEXT,
    );
    painter.text(
        pos2(cx, top + 112.0),
        Align2::CENTER_CENTER,
        "Its Markdown files will appear in the sidebar.",
        ui_font(13.0),
        TEXT_DIM,
    );

    let button = Rect::from_center_size(pos2(cx, top + 162.0), vec2(160.0, 36.0));
    let response = ui.interact(button, ui.scope_id().with("open_folder"), Sense::click());
    let fill = if response.hovered() { ACCENT.gamma_multiply(0.9) } else { ACCENT };
    painter.rect_filled(button, 6, fill);
    painter.text(button.center(), Align2::CENTER_CENTER, "Open Folder…", ui_strong_font(13.0), BG);
    painter.text(
        pos2(cx, top + 202.0),
        Align2::CENTER_CENTER,
        "or press Ctrl+O",
        ui_font(11.0),
        TEXT_MUTED,
    );
    if response.clicked() {
        app.open_folder_dialog(ui.ctx());
    }
}
