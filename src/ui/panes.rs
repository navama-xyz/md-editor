//! Handles of the window layout (RD v0.4, design 18a–18j): the sidebar edge,
//! the editor/preview divider, the grips that stand in for a closed pane, and
//! the hints shown while a drag is about to close one. The rules are in
//! `layout`; this draws them and turns pointer input into drags.
//!
//! Handles are small areas above the panels, so they win over the editor's
//! and preview's own pointer handling at their edges.

use eframe::egui::{
    self, Color32, Context, CursorIcon, Id, LayerId, Order, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, pos2, vec2,
};

use crate::layout::{Drag, Grip, Layout};
use crate::theme::*;

/// Width of the line a closed pane leaves at the window edge.
pub const EDGE: f32 = 2.0;
/// The grip's pill and the area that picks it up.
const GRIP_SIZE: egui::Vec2 = vec2(6.0, 40.0);
const GRIP_HIT: egui::Vec2 = vec2(8.0, 64.0);
/// Half the width of the strip that picks up an edge or the divider.
const HANDLE_REACH: f32 = 3.0;
const TOOLTIP_BG: Color32 = ROW_ACTIVE;

/// Seconds since the app started, the clock grips fade by.
pub fn now(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}

/// Runs first each frame: follows the pointer while a drag is on, and ends
/// the drag when the button is let go (wherever the pointer is by then).
pub fn update_drag(ctx: &Context, layout: &mut Layout) {
    if layout.drag().is_none() {
        return;
    }
    let (pos, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
    if let Some(pos) = pos {
        layout.drag_to(pos.x);
    }
    if down {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    } else {
        layout.end_drag(ctx.content_rect().left(), now(ctx));
    }
    ctx.request_repaint();
}

/// An invisible strip above the panels that can be clicked and dragged.
fn handle_area(ctx: &Context, id: Id, rect: Rect, paint: impl FnOnce(&egui::Painter, &Response)) -> Response {
    egui::Area::new(id)
        .fixed_pos(rect.min)
        .order(Order::Middle)
        .constrain(false)
        .movable(false)
        .show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(rect.size(), Sense::click_and_drag());
            let response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
            paint(ui.painter(), &response);
            response
        })
        .inner
}

/// The sidebar's right edge while it is shown (FR-31): yellow on hover and
/// while dragged; dragging it starts a sidebar drag.
pub fn sidebar_edge(ctx: &Context, layout: &mut Layout, right: f32, y: egui::Rangef) {
    let dragging = matches!(layout.drag(), Some(Drag::Sidebar));
    let rect = Rect::from_x_y_ranges((right - HANDLE_REACH)..=(right + HANDLE_REACH), y);
    let response = handle_area(ctx, Id::unique("sidebar_edge_handle"), rect, |painter, response| {
        if dragging || response.hovered() {
            let line = Rect::from_x_y_ranges((right - 2.0)..=right, y);
            painter.rect_filled(line, 0, ACCENT);
        }
    });
    if response.drag_started()
        && let Some(pos) = response.interact_pointer_pos()
    {
        layout.start_drag(Drag::Sidebar, pos.x);
    }
}

/// The divider between the editor and the preview (FR-30): yellow with a grip
/// on hover and while dragged; double-click goes back to 50 / 50.
pub fn divider(ctx: &Context, layout: &mut Layout, x: f32, area: Rect) {
    let dragging = matches!(layout.drag(), Some(Drag::Split { .. }));
    let rect = Rect::from_x_y_ranges((x - HANDLE_REACH)..=(x + HANDLE_REACH + 1.0), area.y_range());
    let response = handle_area(ctx, Id::unique("split_divider_handle"), rect, |painter, response| {
        if dragging || response.hovered() {
            let line = Rect::from_x_y_ranges((x - 1.0)..=(x + 2.0), area.y_range());
            painter.rect_filled(line, 0, ACCENT);
            let grip = Rect::from_center_size(pos2(x + 0.5, area.center().y), vec2(7.0, 32.0));
            painter.rect_filled(grip, 3.5, ACCENT);
        }
    });
    if response.double_clicked() {
        layout.saved.ratio = 0.5;
    } else if response.drag_started()
        && let Some(pos) = response.interact_pointer_pos()
    {
        layout.start_drag(Drag::Split { left: area.left(), right: area.right() }, pos.x);
    }
    if !dragging && response.hovered() {
        response.on_hover_text("Drag to resize · double-click for 50 / 50\nDrag to an edge to close that side");
    }
}

/// Where a grip sits on a closed pane's edge line: on its right (`inward`
/// true, for a line on the left of the window or work area) or on its left.
pub struct GripPlace {
    pub line: Rect,
    pub inward: bool,
}

/// What happened to a grip this frame.
pub enum GripAction {
    None,
    Click,
    /// Drag started at this x.
    Drag(f32),
}

/// A closed pane's grip (FR-30, FR-32, FR-35): dims when not in use, lights
/// up on hover with its tooltip, and is clicked or dragged on its own.
pub fn grip(ctx: &Context, layout: &mut Layout, which: Grip, place: GripPlace, tooltip: &str) -> GripAction {
    let mid = place.line.center().y;
    let (pill_x, hit_x) = if place.inward {
        (place.line.left() + 1.0, place.line.left())
    } else {
        (place.line.right() - 1.0 - GRIP_SIZE.x, place.line.right() - GRIP_HIT.x)
    };
    let pill = Rect::from_min_size(pos2(pill_x, mid - GRIP_SIZE.y / 2.0), GRIP_SIZE);
    let hit = Rect::from_min_size(pos2(hit_x, mid - GRIP_HIT.y / 2.0), GRIP_HIT);
    let now = now(ctx);
    let alpha = layout.fade(which).alpha(now);
    let response = handle_area(ctx, Id::unique(("grip", which as u8)), hit, |painter, _| {
        painter.rect_filled(pill, 3.0, ACCENT.gamma_multiply(alpha));
    });
    let fade = layout.fade(which);
    fade.hover(response.hovered() || response.dragged(), now);
    if let Some(wait) = fade.changing_in(now) {
        ctx.request_repaint_after_secs(wait as f32);
    }
    let action = if response.drag_started() {
        response.interact_pointer_pos().map_or(GripAction::None, |p| GripAction::Drag(p.x))
    } else if response.clicked() {
        GripAction::Click
    } else {
        GripAction::None
    };
    if response.hovered() {
        response.on_hover_text(tooltip);
    }
    action
}

/// A faded veil over a pane that closes if the drag ends now (design 18h).
pub fn veil(ctx: &Context, rect: Rect) {
    let painter = ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("layout_veil")));
    painter.rect_filled(rect, 0, BG.gamma_multiply(0.7));
}

/// A tooltip-like hint next to the pointer while dragging (design 18h).
pub fn hint(ctx: &Context, anchor: Pos2, right_of: bool, text: &str) {
    let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("layout_hint")));
    let galley = painter.layout_no_wrap(text.to_owned(), ui_font(11.0), TEXT);
    let size = galley.size() + vec2(20.0, 12.0);
    let min = if right_of {
        pos2(anchor.x + 10.0, anchor.y - size.y / 2.0)
    } else {
        pos2(anchor.x - 10.0 - size.x, anchor.y - size.y / 2.0)
    };
    let rect = Rect::from_min_size(min, size);
    painter.rect(rect, 4, TOOLTIP_BG, Stroke::new(1.0, BUTTON_BORDER), StrokeKind::Inside);
    painter.galley(rect.min + vec2(10.0, 6.0), galley, TEXT);
}
