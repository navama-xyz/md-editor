//! Central area: source editor on the left, preview on the right, split 50/50.

use eframe::egui::{self, Align2, Frame, Rect, Stroke, Ui, UiBuilder, pos2};

use crate::app::MdEditorApp;
use crate::theme::*;
use crate::ui::editor;

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let split_x = (rect.left() + rect.width() / 2.0).round();
            let editor_rect = Rect::from_min_max(rect.min, pos2(split_x, rect.bottom()));
            let preview_rect = Rect::from_min_max(pos2(split_x + 1.0, rect.top()), rect.max);

            ui.scope_builder(UiBuilder::new().max_rect(editor_rect).id_salt("editor"), |ui| {
                editor::show(ui, app);
            });

            let painter = ui.painter();
            painter.vline(split_x + 0.5, rect.y_range(), Stroke::new(1.0, BORDER));
            painter.rect_filled(preview_rect, 0, PREVIEW_BG);
            // Rendering Markdown is a later phase.
            painter.text(
                preview_rect.center(),
                Align2::CENTER_CENTER,
                "Preview comes in a later phase.",
                ui_font(13.0),
                TEXT_MUTED,
            );
        });
}
