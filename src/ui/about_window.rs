//! The About window (FR-27; design 16a): app icon, name, version,
//! description, who made it, links and the copyright line.

use eframe::egui::{self, Align2, Color32, CursorIcon, Frame, Id, Modal, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::app::MdEditorApp;
use crate::theme::*;
use crate::version::version;

const WIDTH: f32 = 400.0;
const WEBSITE: &str = "https://navama.xyz";
const SOURCE: &str = "https://github.com/navama-xyz/md-editor";

enum Action {
    Close,
    Open(&'static str),
}

pub fn show(ctx: &egui::Context, app: &mut MdEditorApp) {
    if !app.about_open {
        return;
    }
    let mut action = None;
    let frame = Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .shadow(egui::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(128) });
    let modal = Modal::new(Id::unique("about_window"))
        .backdrop_color(Color32::from_black_alpha(140))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;

            // Icon, name, version and description.
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 260.0), Sense::hover());
            let close = Rect::from_center_size(pos2(r.right() - 26.0, r.top() + 26.0), vec2(28.0, 28.0));
            if close_button(ui, close) {
                action = Some(Action::Close);
            }
            let cx = r.center().x;
            paint_logo(ui, Rect::from_min_size(pos2(cx - 56.0, r.top() + 36.0), vec2(112.0, 112.0)));
            let painter = ui.painter();
            painter.text(pos2(cx, r.top() + 176.0), Align2::CENTER_CENTER, "md-editor", ui_strong_font(20.0), TEXT);
            painter.text(pos2(cx, r.top() + 202.0), Align2::CENTER_CENTER, format!("Version {}", version()), ui_font(13.0), TEXT_DIM);
            painter.text(
                pos2(cx, r.top() + 230.0),
                Align2::CENTER_CENTER,
                "A lightweight Markdown editor for Linux.",
                ui_font(13.0),
                TEXT,
            );
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, BORDER));

            // Who made it, and links.
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 168.0), Sense::hover());
            let cx = r.center().x;
            ui.painter().text(pos2(cx, r.top() + 26.0), Align2::CENTER_CENTER, "MADE BY", ui_strong_font(11.0), TEXT_MUTED);
            let logo = Rect::from_center_size(pos2(cx, r.top() + 77.0), vec2(204.0, 71.0));
            egui::Image::from_bytes("bytes://navama-xyz.png", include_bytes!("../../assets/icons/navama-xyz.png"))
                .corner_radius(8)
                .paint_at(ui, logo);
            let y = r.top() + 140.0;
            if link(ui, pos2(cx - 24.0, y), Align2::RIGHT_CENTER, "navama.xyz", WEBSITE) {
                action = Some(Action::Open(WEBSITE));
            }
            ui.painter().text(pos2(cx, y), Align2::CENTER_CENTER, "·", ui_font(13.0), TEXT_MUTED);
            if link(ui, pos2(cx + 24.0, y), Align2::LEFT_CENTER, "Source code", SOURCE) {
                action = Some(Action::Open(SOURCE));
            }
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0, BORDER));

            // Copyright and licence.
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 50.0), Sense::hover());
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "© 2026 NAVAMA.xyz  ·  MIT License", ui_font(11.0), TEXT_MUTED);
        });

    if modal.should_close() {
        action = Some(Action::Close);
    }
    match action {
        Some(Action::Close) => app.about_open = false,
        Some(Action::Open(url)) => app.open_url(url),
        None => {}
    }
}

/// The ✕ button; true when clicked.
fn close_button(ui: &mut Ui, rect: Rect) -> bool {
    let response = ui.interact(rect, ui.scope_id().with("about_close"), Sense::click()).on_hover_text("Close (Escape)");
    if response.hovered() {
        ui.painter().rect_filled(rect, 6, ROW_ACTIVE);
    }
    let c = rect.center();
    let stroke = Stroke::new(1.5, TEXT_DIM);
    ui.painter().line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
    ui.painter().line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], stroke);
    response.clicked()
}

/// A yellow text link, underlined on hover; true when clicked.
fn link(ui: &mut Ui, pos: egui::Pos2, align: Align2, text: &str, url: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), ui_font(13.0), ACCENT);
    let rect = align.anchor_size(pos, galley.size());
    let response = ui.interact(rect, ui.scope_id().with(text), Sense::click()).on_hover_text(url);
    ui.painter().galley(rect.min, galley, ACCENT);
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, ACCENT));
    }
    response.clicked()
}
