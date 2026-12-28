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

/// Starts a drag of the edge at `edge`, in the frame egui reports it. That is
/// only once the pointer has moved a few points, so the edge is picked up where
/// the button was pressed, not where the pointer is by then.
fn start_drag(ctx: &Context, layout: &mut Layout, drag: Drag, edge: f32) {
    let (pressed, now) = ctx.input(|i| (i.pointer.press_origin(), i.pointer.latest_pos()));
    let Some(now) = now else {
        return;
    };
    layout.start_drag(drag, pressed.unwrap_or(now).x, edge);
    layout.drag_to(now.x);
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
    if response.drag_started() {
        start_drag(ctx, layout, Drag::Resize, right);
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
        start_drag(ctx, layout, Drag::Open, left);
    } else if response.clicked() {
        layout.show_sidebar();
    }
    if response.hovered() {
        // At the pointer: the line is as tall as the window.
        response.on_hover_text_at_pointer("Click or drag to open the sidebar   Ctrl+\\");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Saved;
    use eframe::egui::{Event, Modifiers, PointerButton, RawInput, pos2, vec2};

    /// Drags the sidebar's edge (or, when it is hidden, its line) from `from`
    /// to `to` in steps of `step` points. Returns the width while still
    /// dragging and the width it is let go at.
    fn drag(shown: bool, from: f32, to: f32, step: f32) -> (Option<f32>, f32) {
        let ctx = Context::default();
        let mut layout = Layout::new(Saved { sidebar_width: 300.0, sidebar_shown: shown, ..Default::default() });
        let mut frame = |events: Vec<Event>| {
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(raw, |ui| {
                let ctx = ui.ctx().clone();
                update_drag(&ctx, &mut layout);
                let y = egui::Rangef::new(0.0, 600.0);
                if shown {
                    let right = layout.sidebar_drag_width(0.0).unwrap_or(layout.saved.sidebar_width);
                    sidebar_edge(&ctx, &mut layout, right, y);
                } else {
                    edge_line(&ctx, &mut layout, 0.0, y);
                }
            });
            output.textures_delta.clear();
            (layout.sidebar_drag_width(0.0), layout.saved.sidebar_width)
        };
        let at = |x: f32| pos2(x, 300.0);
        let button = |x, pressed| Event::PointerButton {
            pos: at(x),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![]);
        frame(vec![Event::PointerMoved(at(from))]);
        frame(vec![button(from, true)]);
        let mut x = from;
        while x != to {
            x = if to > x { (x + step).min(to) } else { (x - step).max(to) };
            frame(vec![Event::PointerMoved(at(x))]);
        }
        let dragging = frame(vec![]).0;
        (dragging, frame(vec![button(to, false)]).1)
    }

    /// The distance moved before egui calls it a drag counts too (issue #11).
    #[test]
    fn the_edge_follows_the_pointer_from_where_it_was_pressed() {
        for step in [1.0, 5.0, 12.0, 100.0] {
            assert_eq!(drag(true, 300.0, 400.0, step), (Some(400.0), 400.0), "wider, {step} points a step");
            assert_eq!(drag(true, 300.0, 260.0, step), (Some(260.0), 260.0), "narrower, {step} points a step");
            // Picked up 2 points beside the edge: it keeps that distance.
            assert_eq!(drag(true, 302.0, 402.0, step), (Some(400.0), 400.0), "beside it, {step} points a step");
            assert_eq!(drag(false, 1.0, 351.0, step), (Some(350.0), 350.0), "opening, {step} points a step");
        }
    }
}
