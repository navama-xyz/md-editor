//! Bottom status bar: save state (or the latest notice) on the left, document info on the right.

use eframe::egui::{self, Align2, Frame, Stroke, Ui, pos2};

use crate::app::MdEditorApp;
use crate::theme::*;

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::Panel::bottom("status_bar")
        .exact_size(STATUS_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::new().fill(PANEL))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let painter = ui.painter();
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
            if let Some((dot, text)) = left {
                painter.circle_filled(pos2(rect.left() + 17.0, mid_y), 3.0, dot);
                painter.text(pos2(rect.left() + 26.0, mid_y), Align2::LEFT_CENTER, text, ui_font(11.0), TEXT_DIM);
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
            let mut x = rect.right() - 16.0;
            for item in items.iter().rev() {
                let r = painter.text(pos2(x, mid_y), Align2::RIGHT_CENTER, item, ui_font(11.0), TEXT_DIM);
                x = r.left() - 16.0;
            }
        });
}
