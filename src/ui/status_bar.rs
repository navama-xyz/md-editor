//! Bottom status bar: save state on the left, cursor and document info on the right.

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

            // Save state is static until autosave is built (FR-06).
            painter.circle_filled(pos2(rect.left() + 17.0, mid_y), 3.0, ACCENT);
            painter.text(pos2(rect.left() + 26.0, mid_y), Align2::LEFT_CENTER, "Saved", ui_font(11.0), TEXT_DIM);

            let (line, col) = app.cursor_line_col();
            let items = [
                format!("Ln {line}, Col {col}"),
                format!("{} words", app.word_count()),
                "UTF-8".to_owned(),
                "LF".to_owned(),
                "Markdown".to_owned(),
            ];
            let mut x = rect.right() - 16.0;
            for item in items.iter().rev() {
                let r = painter.text(pos2(x, mid_y), Align2::RIGHT_CENTER, item, ui_font(11.0), TEXT_DIM);
                x = r.left() - 16.0;
            }
        });
}
