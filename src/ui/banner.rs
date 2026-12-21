//! The yellow-tinted bar above the editor that asks the user to decide something.

use eframe::egui::{
    Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};

use crate::theme::*;

pub const HEIGHT: f32 = 40.0;

const FILL: Color32 = Color32::from_rgb(0x2A, 0x26, 0x18);
const EDGE: Color32 = Color32::from_rgb(0x4A, 0x40, 0x20);
const OUTLINE: Color32 = Color32::from_rgb(0x5A, 0x50, 0x30);

pub struct Button {
    pub label: &'static str,
    pub primary: bool,
}

/// Draws the banner in `rect` and returns the index of the clicked button.
pub fn show(ui: &mut Ui, rect: Rect, message: &str, buttons: &[Button]) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 0, FILL);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, EDGE));

    let mid_y = rect.center().y;
    let icon = pos2(rect.left() + 25.0, mid_y);
    painter.circle_filled(icon, 9.0, ACCENT);
    painter.text(icon, Align2::CENTER_CENTER, "!", ui_strong_font(12.0), BG);
    painter.text(pos2(rect.left() + 44.0, mid_y), Align2::LEFT_CENTER, message, ui_font(13.0), TEXT);

    // Buttons are laid out from the right edge.
    let mut clicked = None;
    let mut right = rect.right() - 16.0;
    for (i, button) in buttons.iter().enumerate().rev() {
        let font = if button.primary { ui_strong_font(12.0) } else { ui_font(12.0) };
        let width = painter.layout_no_wrap(button.label.to_owned(), font.clone(), TEXT).size().x + 32.0;
        let r = Rect::from_min_size(pos2(right - width, mid_y - 13.0), vec2(width, 26.0));
        let response = ui.interact(r, ui.scope_id().with(("banner", i)), Sense::click());
        let hovered = response.hovered();
        if button.primary {
            let fill = if hovered { ACCENT.gamma_multiply(0.9) } else { ACCENT };
            painter.rect_filled(r, 6, fill);
            painter.text(r.center(), Align2::CENTER_CENTER, button.label, font, BG);
        } else {
            let fill = if hovered { EDGE } else { Color32::TRANSPARENT };
            painter.rect(r, CornerRadius::same(6), fill, Stroke::new(1.0, OUTLINE), StrokeKind::Inside);
            painter.text(r.center(), Align2::CENTER_CENTER, button.label, font, TEXT);
        }
        if response.clicked() {
            clicked = Some(i);
        }
        right = r.left() - 8.0;
    }
    clicked
}
