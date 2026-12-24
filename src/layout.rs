//! Layout of the window's panes (RD v0.5, phase 19): which of the editor and
//! preview are shown (FR-29), the fixed 50 / 50 split (FR-30), the sidebar's
//! width and whether it is shown (FR-31, FR-32), and the line along the left
//! window edge that stands in for the hidden sidebar and dims when not in use
//! (FR-35).
//!
//! The rules live here as plain functions on widths, so they can be tested;
//! `ui::panes` draws the handles and feeds pointer positions in.

/// Sidebar width limits in points (FR-31). The minimum is the default, where
/// the top bar's divider is, so the two lines always match (D-064).
pub const SIDEBAR_DEFAULT: f32 = 240.0;
pub const SIDEBAR_MIN: f32 = SIDEBAR_DEFAULT;
pub const SIDEBAR_MAX: f32 = 480.0;

/// The edge line's opacity just after the sidebar hid, when dimmed, and how
/// long before and over how long it dims (FR-35).
pub const LINE_FRESH: f32 = 0.6;
pub const LINE_DIM: f32 = 0.05;
pub const LINE_HOLD: f64 = 3.0;
pub const LINE_FADE: f64 = 0.3;

/// What the work area shows (FR-29).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Split,
    Editor,
    Preview,
}

impl View {
    pub const ALL: [View; 3] = [View::Split, View::Editor, View::Preview];

    pub fn label(self) -> &'static str {
        match self {
            View::Split => "Split",
            View::Editor => "Editor",
            View::Preview => "Preview",
        }
    }

    /// Its name in the session file.
    pub fn key(self) -> &'static str {
        match self {
            View::Split => "split",
            View::Editor => "editor",
            View::Preview => "preview",
        }
    }

    pub fn from_key(key: &str) -> Option<View> {
        View::ALL.into_iter().find(|v| v.key() == key)
    }

    pub fn shows_editor(self) -> bool {
        self != View::Preview
    }
}

/// The part of the layout kept in the session (FR-33). The split is always
/// 50 / 50, so it is not kept (D-066).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved {
    pub sidebar_width: f32,
    pub sidebar_shown: bool,
    pub view: View,
}

impl Default for Saved {
    fn default() -> Self {
        Self { sidebar_width: SIDEBAR_DEFAULT, sidebar_shown: true, view: View::Split }
    }
}

impl Saved {
    /// Values read from a file, brought into range: a width under 240 (from
    /// an older version) becomes 240.
    pub fn sanitized(self) -> Self {
        Self { sidebar_width: clamp_width(self.sidebar_width), ..self }
    }
}

/// A sidebar width in range, in whole points.
pub fn clamp_width(width: f32) -> f32 {
    let width = if width.is_finite() { width } else { SIDEBAR_DEFAULT };
    width.clamp(SIDEBAR_MIN, SIDEBAR_MAX).round()
}

/// The editor's width in Split view: half the work area (FR-30).
pub fn editor_width(total: f32) -> f32 {
    (total / 2.0).round()
}

/// How bright the hidden sidebar's edge line is (FR-35): `level` from
/// `since`, dimming after a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    level: f32,
    since: f64,
    hovered: bool,
}

impl Default for Fade {
    fn default() -> Self {
        Self { level: LINE_DIM, since: f64::NEG_INFINITY, hovered: false }
    }
}

impl Fade {
    /// The sidebar just hid: the line shows at 60 % for a moment.
    pub fn fresh(now: f64) -> Self {
        Self { level: LINE_FRESH, since: now, hovered: false }
    }

    /// Records whether the pointer is over the line; leaving it keeps it
    /// bright for a moment before it dims again.
    pub fn hover(&mut self, hovered: bool, now: f64) {
        if self.hovered && !hovered {
            self.level = 1.0;
            self.since = now;
        }
        self.hovered = hovered;
    }

    pub fn hovered(&self) -> bool {
        self.hovered
    }

    /// Opacity at `now`.
    pub fn alpha(&self, now: f64) -> f32 {
        if self.hovered {
            return 1.0;
        }
        let t = now - self.since;
        if t < LINE_HOLD {
            self.level
        } else if t < LINE_HOLD + LINE_FADE {
            let k = ((t - LINE_HOLD) / LINE_FADE) as f32;
            self.level + (LINE_DIM - self.level) * k
        } else {
            LINE_DIM.min(self.level)
        }
    }

    /// Seconds until the opacity next changes, while it is still changing.
    pub fn changing_in(&self, now: f64) -> Option<f64> {
        if self.hovered || self.level <= LINE_DIM {
            return None;
        }
        let t = now - self.since;
        if t < LINE_HOLD {
            Some(LINE_HOLD - t)
        } else if t < LINE_HOLD + LINE_FADE {
            Some(0.0)
        } else {
            None
        }
    }
}

/// A sidebar drag in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    /// The shown sidebar's edge: resizes it, and hides it once the pointer
    /// goes left of the minimum (FR-31).
    Resize,
    /// The hidden sidebar's edge line: opens it to where it is let go, at
    /// least at the minimum (FR-32).
    Open,
}

/// The window layout: what is saved, plus a drag in progress and the edge
/// line's fade.
#[derive(Debug, Default)]
pub struct Layout {
    pub saved: Saved,
    drag: Option<Drag>,
    /// Pointer x during the drag.
    drag_x: f32,
    /// How far right of the edge the drag was picked up, so the edge doesn't
    /// jump to the pointer (the handle reaches a few points either side).
    grab: f32,
    fade: Fade,
}

impl Layout {
    pub fn new(saved: Saved) -> Self {
        Self { saved: saved.sanitized(), ..Self::default() }
    }

    pub fn drag(&self) -> Option<Drag> {
        self.drag
    }

    /// Starts a drag picked up at `x`, with the edge being dragged at `edge`
    /// (the window's left edge for the hidden sidebar's line).
    pub fn start_drag(&mut self, drag: Drag, x: f32, edge: f32) {
        self.drag = Some(drag);
        self.drag_x = x;
        self.grab = x - edge;
    }

    /// The width the pointer asks for.
    fn wanted(&self, origin: f32) -> f32 {
        self.drag_x - self.grab - origin
    }

    /// Follows the pointer (the window's left edge is at `origin`). Resizing
    /// left of the minimum hides the sidebar at once and ends the drag (D-064).
    pub fn drag_to(&mut self, x: f32, origin: f32, now: f64) {
        self.drag_x = x;
        if self.drag == Some(Drag::Resize) && self.wanted(origin) < SIDEBAR_MIN {
            self.drag = None;
            self.hide_sidebar(now);
        }
    }

    /// The sidebar width while it is dragged.
    pub fn sidebar_drag_width(&self, origin: f32) -> Option<f32> {
        self.drag.map(|_| self.wanted(origin).clamp(SIDEBAR_MIN, SIDEBAR_MAX))
    }

    /// Ends the drag: the sidebar keeps the width it was let go at.
    pub fn end_drag(&mut self, origin: f32) {
        if self.drag.take().is_some() {
            self.saved.sidebar_width = clamp_width(self.wanted(origin));
            self.saved.sidebar_shown = true;
        }
    }

    /// Where the top bar's divider is, from the window's left edge at
    /// `origin`: on the sidebar's edge, or at the default width, which the
    /// app name needs, while the sidebar is hidden.
    pub fn top_bar_divider(&self, origin: f32) -> f32 {
        match self.sidebar_drag_width(origin) {
            Some(width) => width,
            None if self.saved.sidebar_shown => self.saved.sidebar_width,
            None => SIDEBAR_DEFAULT,
        }
    }

    fn hide_sidebar(&mut self, now: f64) {
        self.saved.sidebar_shown = false;
        self.fade = Fade::fresh(now);
    }

    /// Ctrl+\ (FR-32).
    pub fn toggle_sidebar(&mut self, now: f64) {
        if self.saved.sidebar_shown {
            self.hide_sidebar(now);
        } else {
            self.saved.sidebar_shown = true;
        }
    }

    /// Opens the sidebar at the width it had (a click on the edge line).
    pub fn show_sidebar(&mut self) {
        self.saved.sidebar_shown = true;
    }

    /// Switches the view (the switch or its shortcuts).
    pub fn set_view(&mut self, view: View) {
        self.saved.view = view;
    }

    /// The hidden sidebar's edge line.
    pub fn fade(&mut self) -> &mut Fade {
        &mut self.fade
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_keys_round_trip() {
        for view in View::ALL {
            assert_eq!(View::from_key(view.key()), Some(view));
        }
        assert_eq!(View::from_key("both"), None);
        assert!(View::Split.shows_editor() && View::Editor.shows_editor());
        assert!(!View::Preview.shows_editor());
    }

    #[test]
    fn saved_widths_are_brought_into_240_to_480() {
        let s = Saved { sidebar_width: 2000.0, sidebar_shown: false, view: View::Editor };
        let s = s.sanitized();
        assert_eq!((s.sidebar_width, s.view, s.sidebar_shown), (480.0, View::Editor, false));
        // A width saved by 0.1.1 (180-239) becomes 240 (D-066).
        assert_eq!(Saved { sidebar_width: 180.0, ..Saved::default() }.sanitized().sidebar_width, 240.0);
        assert_eq!(Saved { sidebar_width: f32::NAN, ..Saved::default() }.sanitized().sidebar_width, 240.0);
        assert_eq!(clamp_width(300.4), 300.0);
    }

    #[test]
    fn split_is_half_and_half() {
        assert_eq!(editor_width(1040.0), 520.0);
        assert_eq!(editor_width(1041.0), 521.0);
        assert_eq!(editor_width(0.0), 0.0);
    }

    #[test]
    fn resizing_keeps_240_to_480() {
        let mut layout = Layout::default();
        layout.start_drag(Drag::Resize, 240.0, 240.0);
        layout.drag_to(330.0, 0.0, 1.0);
        assert_eq!(layout.sidebar_drag_width(0.0), Some(330.0));
        assert_eq!(layout.top_bar_divider(0.0), 330.0, "the top bar's divider follows the edge");
        layout.drag_to(900.0, 0.0, 1.1);
        assert_eq!(layout.sidebar_drag_width(0.0), Some(480.0));
        layout.drag_to(330.0, 0.0, 1.2);
        layout.end_drag(0.0);
        assert_eq!((layout.saved.sidebar_width, layout.saved.sidebar_shown), (330.0, true));
        assert_eq!(layout.drag(), None);
    }

    #[test]
    fn resizing_left_of_240_hides_at_once() {
        let mut layout = Layout::default();
        layout.saved.sidebar_width = 330.0;
        layout.start_drag(Drag::Resize, 330.0, 330.0);
        layout.drag_to(240.0, 0.0, 2.0);
        assert!(layout.saved.sidebar_shown, "240 itself still shows");
        layout.drag_to(239.0, 0.0, 2.1);
        assert!(!layout.saved.sidebar_shown, "hidden while the button is still down");
        assert_eq!(layout.drag(), None, "the drag is over");
        assert_eq!(layout.saved.sidebar_width, 330.0, "the width is kept for reopening");
        assert_eq!(layout.fade().alpha(2.1), LINE_FRESH);
        assert_eq!(layout.top_bar_divider(0.0), 240.0);
        // Letting go afterwards changes nothing.
        layout.end_drag(0.0);
        assert!(!layout.saved.sidebar_shown);
        // The window's left edge is not always at 0.
        layout.saved.sidebar_shown = true;
        layout.start_drag(Drag::Resize, 400.0, 400.0);
        layout.drag_to(339.0, 100.0, 3.0);
        assert!(!layout.saved.sidebar_shown);
    }

    #[test]
    fn a_drag_picked_up_inside_the_edge_does_not_hide_it() {
        // The handle reaches 3 points into the sidebar: picked up at 237 on a
        // 240-wide sidebar, the edge stays at 240 and the sidebar stays.
        let mut layout = Layout::default();
        layout.start_drag(Drag::Resize, 237.0, 240.0);
        layout.drag_to(237.0, 0.0, 1.0);
        assert!(layout.saved.sidebar_shown);
        layout.drag_to(297.0, 0.0, 1.1);
        assert_eq!(layout.sidebar_drag_width(0.0), Some(300.0));
        layout.drag_to(236.0, 0.0, 1.2);
        assert!(!layout.saved.sidebar_shown, "4 points left of the edge's start hides it");
    }

    #[test]
    fn opening_from_the_edge_line() {
        let mut layout = Layout::default();
        layout.saved.sidebar_shown = false;
        layout.saved.sidebar_width = 300.0;
        // Pressed at the window edge: it opens at the minimum straight away.
        layout.start_drag(Drag::Open, 1.0, 0.0);
        layout.drag_to(1.0, 0.0, 1.0);
        assert_eq!(layout.sidebar_drag_width(0.0), Some(240.0));
        // Left of 240 does not hide an opening drag.
        layout.drag_to(100.0, 0.0, 1.1);
        assert_eq!(layout.drag(), Some(Drag::Open));
        layout.drag_to(361.0, 0.0, 1.2);
        layout.end_drag(0.0);
        assert_eq!((layout.saved.sidebar_width, layout.saved.sidebar_shown), (360.0, true));

        // Let go left of 240: it opens at 240.
        layout.saved.sidebar_shown = false;
        layout.start_drag(Drag::Open, 1.0, 0.0);
        layout.drag_to(50.0, 0.0, 2.0);
        layout.end_drag(0.0);
        assert_eq!((layout.saved.sidebar_width, layout.saved.sidebar_shown), (240.0, true));
    }

    #[test]
    fn click_and_shortcut_reopen_at_the_last_width() {
        let mut layout = Layout::default();
        layout.saved.sidebar_width = 320.0;
        layout.toggle_sidebar(1.0);
        assert!(!layout.saved.sidebar_shown);
        layout.show_sidebar();
        assert_eq!((layout.saved.sidebar_width, layout.saved.sidebar_shown), (320.0, true));
        layout.toggle_sidebar(2.0);
        layout.toggle_sidebar(3.0);
        assert!(layout.saved.sidebar_shown);
    }

    #[test]
    fn edge_line_dims_after_three_seconds_and_lights_up_on_hover() {
        let mut fade = Fade::fresh(100.0);
        assert_eq!(fade.alpha(100.0), 0.6);
        assert_eq!(fade.alpha(102.9), 0.6);
        assert!((fade.alpha(103.15) - 0.325).abs() < 1e-3);
        assert_eq!(fade.alpha(103.31), LINE_DIM);
        assert_eq!(fade.alpha(200.0), LINE_DIM);
        assert_eq!(fade.changing_in(101.0), Some(2.0));
        assert_eq!(fade.changing_in(200.0), None);

        fade.hover(true, 200.0);
        assert!(fade.hovered());
        assert_eq!(fade.alpha(200.0), 1.0);
        fade.hover(false, 201.0);
        assert_eq!(fade.alpha(203.9), 1.0);
        assert_eq!(fade.alpha(204.3), LINE_DIM);
        // A line never shown yet is dim.
        assert_eq!(Fade::default().alpha(0.0), LINE_DIM);
    }
}
