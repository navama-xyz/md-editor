//! Handles of the window layout (RD v0.5, design 19a–19g): the shown
//! sidebar's edge, and the line along the left window edge that stands in for
//! the hidden sidebar. The rules are in `layout`; this draws them and turns
//! pointer input into drags.
//!
//! Handles are areas above the panels, so they win over the editor's and the
//! preview's own pointer handling at their edges.

use eframe::egui::{self, Context, CursorIcon, Id, Order, Rect, Response, Sense};

use crate::layout::{Drag, Layout};
use crate::theme::*;

/// Width of the hidden sidebar's line at the window edge (FR-32).
pub const EDGE: f32 = 2.0;
/// Width of that line while hovered or dragged (design 19c).
const EDGE_LIT: f32 = 3.0;
/// How far the line can be picked up from the window edge.
const EDGE_REACH: f32 = 6.0;
/// Half the width of the strip that picks up the shown sidebar's edge.
const HANDLE_REACH: f32 = 3.0;

/// Seconds since the app started, the clock the edge line fades by.
pub fn now(ctx: &Context) -> f64 {
    ctx.input(|i| i.time)
}

/// Runs first each frame: follows the pointer while a drag is on, and ends
/// the drag when the button is let go (wherever the pointer is by then).
pub fn update_drag(ctx: &Context, layout: &mut Layout) {
    if layout.drag().is_none() {
        return;
    }
    let origin = ctx.content_rect().left();
    let (pos, down) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
    if let Some(pos) = pos {
        layout.drag_to(pos.x, origin, now(ctx));
    }
    if layout.drag().is_none() {
        // Dragged left of the minimum: the sidebar just hid (FR-31).
    } else if down {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    } else {
        layout.end_drag(origin);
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
/// while dragged; dragging it resizes the sidebar.
pub fn sidebar_edge(ctx: &Context, layout: &mut Layout, right: f32, y: egui::Rangef) {
    let dragging = layout.drag().is_some();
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
        layout.start_drag(Drag::Resize, pos.x, right);
    }
}

/// The hidden sidebar's line along the left window edge, full height (FR-32,
/// FR-35, design 19b, 19c, 19g): dims when not in use; anywhere on it, hover
/// lights the whole line, a click opens the sidebar at its last width and a
/// drag opens it to where it is let go.
pub fn edge_line(ctx: &Context, layout: &mut Layout, left: f32, y: egui::Rangef) {
    let now = now(ctx);
    let alpha = layout.fade().alpha(now);
    let lit = layout.fade().hovered();
    let rect = Rect::from_x_y_ranges(left..=(left + EDGE_REACH), y);
    let response = handle_area(ctx, Id::unique("sidebar_edge_line"), rect, |painter, _| {
        let width = if lit { EDGE_LIT } else { EDGE };
        let line = Rect::from_x_y_ranges(left..=(left + width), y);
        painter.rect_filled(line, 0, ACCENT.gamma_multiply(alpha));
    });
    let fade = layout.fade();
    fade.hover(response.hovered() || response.dragged(), now);
    if fade.hovered() != lit {
        ctx.request_repaint();
    }
    if let Some(wait) = fade.changing_in(now) {
        ctx.request_repaint_after_secs(wait as f32);
    }
    if response.drag_started() {
        if let Some(pos) = response.interact_pointer_pos() {
            layout.start_drag(Drag::Open, pos.x, left);
        }
    } else if response.clicked() {
        layout.show_sidebar();
    }
    if response.hovered() {
        response.on_hover_text("Click or drag to open the sidebar   Ctrl+\\");
    }
}
