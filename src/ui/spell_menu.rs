//! The suggestions menu for a right-clicked misspelled word (design 12a).

use eframe::egui::{self, Align2, Color32, CursorIcon, Frame, Sense, Stroke, Ui, pos2, vec2};

use crate::app::{MdEditorApp, SpellAction};
use crate::theme::*;

const WIDTH: f32 = 220.0;
const ROW: f32 = 30.0;

pub fn show(ctx: &egui::Context, app: &mut MdEditorApp) {
    let Some(menu) = &app.spell_menu else {
        return;
    };
    let mut action = None;
    let area = egui::Area::new(egui::Id::unique("spell_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.pos + vec2(0.0, 6.0))
        .constrain(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(8)
                .inner_margin(4)
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(102) })
                .show(ui, |ui| {
                    ui.set_width(WIDTH - 8.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let (h, _) = ui.allocate_exact_size(vec2(WIDTH - 8.0, 26.0), Sense::hover());
                    ui.painter().text(pos2(h.left() + 12.0, h.center().y), Align2::LEFT_CENTER, "SUGGESTIONS", ui_strong_font(11.0), TEXT_MUTED);
                    if menu.suggestions.is_empty() {
                        row(ui, "No suggestions", false, false);
                    }
                    for (i, suggestion) in menu.suggestions.iter().enumerate() {
                        // The best match is in semi-bold.
                        if row(ui, suggestion, i == 0, true) {
                            action = Some(SpellAction::Replace(suggestion.clone()));
                        }
                    }
                    let (d, _) = ui.allocate_exact_size(vec2(WIDTH - 8.0, 9.0), Sense::hover());
                    ui.painter().hline((d.left() + 8.0)..=(d.right() - 8.0), d.center().y, Stroke::new(1.0, BORDER));
                    if row(ui, &format!("Add “{}” to dictionary", menu.word), false, true) {
                        action = Some(SpellAction::AddToDictionary);
                    }
                    if row(ui, "Ignore", false, true) {
                        action = Some(SpellAction::Ignore);
                    }
                });
        });

    if let Some(action) = action {
        app.spell_action(action, ctx);
        return;
    }
    // A click anywhere else closes the menu.
    let outside = ctx.input(|i| i.pointer.any_pressed())
        && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p));
    if outside {
        app.spell_menu = None;
    }
}

/// One menu row; true when clicked.
fn row(ui: &mut Ui, label: &str, strong: bool, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, response) = ui.allocate_exact_size(vec2(WIDTH - 8.0, ROW), sense);
    let painter = ui.painter().with_clip_rect(r);
    if enabled && response.hovered() {
        painter.rect_filled(r, 6, ROW_ACTIVE);
    }
    let font = if strong { ui_strong_font(13.0) } else { ui_font(13.0) };
    let color = if enabled { TEXT } else { TEXT_MUTED };
    painter.text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, label, font, color);
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
