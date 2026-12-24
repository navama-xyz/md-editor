//! Bottom status bar: save state (or the latest notice) on the left, document info on the right.

use eframe::egui::{self, Align2, CursorIcon, Frame, Sense, Stroke, Ui, pos2};

use crate::app::MdEditorApp;
use crate::theme::*;
use crate::version::version;

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::Panel::bottom("status_bar")
        .exact_size(STATUS_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::new().fill(PANEL))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            app.mark("status_bar", rect);
            // The version at the right end opens the About window (FR-28, design 16b).
            let version_left = version_button(ui, app, rect);
            let painter = ui.painter().clone();
            let mid_y = rect.center().y;
            painter.hline(rect.x_range(), rect.top() + 0.5, Stroke::new(1.0, BORDER));

            let left = if let Some(notice) = &app.notice {
                Some((ACCENT, notice.clone()))
            } else {
                app.active_doc().map(|doc| {
                    if doc.autosave_at().is_some() {
                        // Autosave will take care of it in a moment (FR-06).
                        (ACCENT, "Unsaved changes".to_owned())
                    } else if doc.is_dirty() {
                        (ACCENT, "Unsaved changes · Ctrl+S to save".to_owned())
                    } else {
                        (TEXT_MUTED, "Saved".to_owned())
                    }
                })
            };
            let mut left_end = rect.left() + 12.0;
            if let Some((dot, text)) = left {
                painter.circle_filled(pos2(rect.left() + 17.0, mid_y), 3.0, dot);
                let r = painter.text(pos2(rect.left() + 26.0, mid_y), Align2::LEFT_CENTER, text, ui_font(11.0), TEXT_DIM);
                left_end = r.right();
            }
            // An AI agent is connected (RD v0.7 FR-44, design 20e); hidden while recording.
            if app.automation.as_ref().is_some_and(|a| a.badge()) {
                mcp_badge(ui, pos2(left_end + 12.0, mid_y));
            }

            let Some(doc) = app.active_doc() else {
                return;
            };
            let (line, col) = app.cursor_line_col();
            let items = [
                format!("Ln {line}, Col {col}"),
                format!("{} words", app.word_count()),
                "UTF-8".to_owned(),
                doc.line_ending.label().to_owned(),
                "Markdown".to_owned(),
            ];
            let mut x = version_left - 16.0;
            for item in items.iter().rev() {
                let r = painter.text(pos2(x, mid_y), Align2::RIGHT_CENTER, item, ui_font(11.0), TEXT_DIM);
                x = r.left() - 16.0;
            }
        });
}

/// Draws "v0.1.0" at the right end; a click opens About. Returns the left
/// edge of its divider, where the document info ends.
fn version_button(ui: &mut Ui, app: &mut MdEditorApp, rect: egui::Rect) -> f32 {
    let mid_y = rect.center().y;
    let galley = ui.painter().layout_no_wrap(format!("v{}", version()), ui_font(11.0), TEXT_MUTED);
    let text = Align2::RIGHT_CENTER.anchor_size(pos2(rect.right() - 16.0, mid_y), galley.size());
    let response = ui
        .interact(text.expand2(egui::vec2(6.0, 4.0)), ui.scope_id().with("version"), Sense::click())
        .on_hover_text("About md-editor");
    let color = if response.hovered() { TEXT } else { TEXT_MUTED };
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    ui.painter().galley(text.min, galley, color);
    if response.clicked() {
        app.open_about();
    }
    let divider_x = text.left() - 11.0;
    ui.painter().vline(divider_x, (mid_y - 6.0)..=(mid_y + 6.0), Stroke::new(1.0, BORDER));
    divider_x
}

/// The MCP badge (design 20e): a yellow dot and "MCP" in a yellow outline.
fn mcp_badge(ui: &mut Ui, left_center: egui::Pos2) {
    let painter = ui.painter();
    let label = painter.layout_no_wrap("MCP".to_owned(), ui_strong_font(10.0), ACCENT);
    let size = egui::vec2(6.0 + 6.0 + 5.0 + label.size().x + 7.0, 16.0);
    let r = egui::Rect::from_min_size(pos2(left_center.x, left_center.y - size.y / 2.0), size);
    painter.rect_stroke(r, 8, Stroke::new(1.0, ACCENT.gamma_multiply(0.5)), egui::StrokeKind::Inside);
    painter.circle_filled(pos2(r.left() + 9.0, r.center().y), 3.0, ACCENT);
    painter.galley(pos2(r.left() + 17.0, r.center().y - label.size().y / 2.0), label, ACCENT);
    ui.interact(r, ui.scope_id().with("mcp_badge"), Sense::hover())
        .on_hover_text("An AI agent is connected (md-editor --mcp)");
}
