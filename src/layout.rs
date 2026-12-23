//! Layout of the window's panes (RD v0.4, phase 18): which of the editor and
//! preview are shown (FR-29), where the divider between them is (FR-30), the
//! sidebar's width and whether it is shown (FR-31, FR-32), and the grips that
//! stand in for a closed pane and dim when not in use (FR-35).
//!
//! The rules live here as plain functions on widths, so they can be tested;
//! `ui::panes` draws the handles and feeds pointer positions in.

/// Sidebar width limits in points (FR-31).
pub const SIDEBAR_DEFAULT: f32 = 240.0;
pub const SIDEBAR_MIN: f32 = 180.0;
pub const SIDEBAR_MAX: f32 = 480.0;
/// Released narrower than this, the sidebar hides.
pub const SIDEBAR_HIDE_BELOW: f32 = 120.0;
/// The smallest width the editor or the preview keeps (FR-30).
pub const PANE_MIN: f32 = 240.0;

/// Grip opacity just after its pane closed, when dimmed, and how long before
/// and over how long it dims (FR-35).
pub const GRIP_FRESH: f32 = 0.6;
pub const GRIP_DIM: f32 = 0.05;
pub const GRIP_HOLD: f64 = 3.0;
pub const GRIP_FADE: f64 = 0.3;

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

/// The part of the layout kept in the session (FR-33).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved {
    pub sidebar_width: f32,
    pub sidebar_shown: bool,
    /// The editor's share of the work area in Split view.
    pub ratio: f32,
    pub view: View,
}

impl Default for Saved {
    fn default() -> Self {
        Self { sidebar_width: SIDEBAR_DEFAULT, sidebar_shown: true, ratio: 0.5, view: View::Split }
    }
}

impl Saved {
    /// Values read from a file, brought into range.
    pub fn sanitized(self) -> Self {
        let width = if self.sidebar_width.is_finite() { self.sidebar_width } else { SIDEBAR_DEFAULT };
        let ratio = if self.ratio.is_finite() { self.ratio } else { 0.5 };
        Self {
            sidebar_width: width.clamp(SIDEBAR_MIN, SIDEBAR_MAX).round(),
            ratio: ratio.clamp(0.05, 0.95),
            ..self
        }
    }
}

/// Where a sidebar edge drag ends up: `None` hides the sidebar.
pub fn sidebar_release(width: f32) -> Option<f32> {
    (width >= SIDEBAR_HIDE_BELOW).then(|| width.clamp(SIDEBAR_MIN, SIDEBAR_MAX).round())
}

/// The smallest width of a pane in a work area `total` wide: 240 points, or a
/// quarter of a very narrow window.
pub fn pane_min(total: f32) -> f32 {
    PANE_MIN.min(total / 4.0)
}

/// The editor's width in Split view.
pub fn editor_width(ratio: f32, total: f32) -> f32 {
    let min = pane_min(total);
    (ratio * total).clamp(min, (total - min).max(min)).round()
}

/// The side that closes if the divider is let go here, if any (FR-30).
pub fn split_closing(editor: f32, total: f32) -> Option<View> {
    let min = pane_min(total);
    if editor < min {
        Some(View::Preview) // the editor closes
    } else if total - editor < min {
        Some(View::Editor) // the preview closes
    } else {
        None
    }
}

/// The view and split ratio after letting go of the divider at `editor`.
/// A closed side keeps the ratio it had, for a click on its grip.
pub fn split_release(editor: f32, total: f32, ratio: f32) -> (View, f32) {
    match split_closing(editor, total) {
        Some(view) => (view, ratio),
        None if total > 0.0 => (View::Split, editor / total),
        None => (View::Split, ratio),
    }
}

/// A closed pane's grip (FR-30, FR-32).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Sidebar,
    Editor,
    Preview,
}

/// How bright a grip is (FR-35): `level` from `since`, dimming after a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    level: f32,
    since: f64,
    hovered: bool,
}

impl Default for Fade {
    fn default() -> Self {
        Self { level: GRIP_DIM, since: f64::NEG_INFINITY, hovered: false }
    }
}

impl Fade {
    /// The pane just closed: shown at 60 % for a moment.
    pub fn fresh(now: f64) -> Self {
        Self { level: GRIP_FRESH, since: now, hovered: false }
    }

    /// Records whether the pointer is over the grip; leaving it keeps it
    /// bright for a moment before it dims again.
    pub fn hover(&mut self, hovered: bool, now: f64) {
        if self.hovered && !hovered {
            self.level = 1.0;
            self.since = now;
        }
        self.hovered = hovered;
    }

    /// Opacity at `now`.
    pub fn alpha(&self, now: f64) -> f32 {
        if self.hovered {
            return 1.0;
        }
        let t = now - self.since;
        if t < GRIP_HOLD {
            self.level
        } else if t < GRIP_HOLD + GRIP_FADE {
            let k = ((t - GRIP_HOLD) / GRIP_FADE) as f32;
            self.level + (GRIP_DIM - self.level) * k
        } else {
            GRIP_DIM.min(self.level)
        }
    }

    /// Seconds until the opacity next changes, while it is still changing.
    pub fn changing_in(&self, now: f64) -> Option<f64> {
        if self.hovered || self.level <= GRIP_DIM {
            return None;
        }
        let t = now - self.since;
        if t < GRIP_HOLD {
            Some(GRIP_HOLD - t)
        } else if t < GRIP_HOLD + GRIP_FADE {
            Some(0.0)
        } else {
            None
        }
    }
}

/// A drag in progress: the sidebar edge or the editor/preview divider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    Sidebar,
    /// `left`/`right`: the work area the divider moves in, as of the last frame.
    Split { left: f32, right: f32 },
}

/// The window layout: what is saved, plus drags and grips in progress.
#[derive(Debug, Default)]
pub struct Layout {
    pub saved: Saved,
    drag: Option<Drag>,
    /// Pointer x during the drag.
    drag_x: f32,
    fades: [Fade; 3],
}

impl Layout {
    pub fn new(saved: Saved) -> Self {
        Self { saved: saved.sanitized(), ..Self::default() }
    }

    pub fn drag(&self) -> Option<Drag> {
        self.drag
    }

    pub fn start_drag(&mut self, drag: Drag, x: f32) {
        self.drag = Some(drag);
        self.drag_x = x;
    }

    /// Follows the pointer; the work area is updated each frame for a split drag.
    pub fn drag_to(&mut self, x: f32) {
        self.drag_x = x;
    }

    pub fn set_split_area(&mut self, left: f32, right: f32) {
        if let Some(Drag::Split { .. }) = self.drag {
            self.drag = Some(Drag::Split { left, right });
        }
    }

    /// The sidebar width while its edge is dragged (it follows the pointer
    /// from the window's left edge at `origin`).
    pub fn sidebar_drag_width(&self, origin: f32) -> Option<f32> {
        matches!(self.drag, Some(Drag::Sidebar)).then(|| (self.drag_x - origin).clamp(0.0, SIDEBAR_MAX))
    }

    /// The editor width while the divider is dragged.
    pub fn split_drag_editor(&self) -> Option<f32> {
        match self.drag {
            Some(Drag::Split { left, right }) => Some((self.drag_x - left).clamp(0.0, (right - left).max(0.0))),
            _ => None,
        }
    }

    /// Ends the drag: the sidebar hides or keeps its new width; the divider
    /// closes a side or keeps its new place.
    pub fn end_drag(&mut self, origin: f32, now: f64) {
        match self.drag.take() {
            Some(Drag::Sidebar) => match sidebar_release(self.drag_x - origin) {
                Some(width) => {
                    self.saved.sidebar_width = width;
                    self.saved.sidebar_shown = true;
                }
                None => self.hide_sidebar(now),
            },
            Some(Drag::Split { left, right }) => {
                let total = right - left;
                let editor = (self.drag_x - left).clamp(0.0, total.max(0.0));
                let (view, ratio) = split_release(editor, total, self.saved.ratio);
                self.saved.ratio = ratio;
                self.set_view(view, now);
            }
            None => {}
        }
    }

    /// Shown, or being dragged open.
    pub fn sidebar_shown(&self) -> bool {
        self.saved.sidebar_shown || matches!(self.drag, Some(Drag::Sidebar))
    }

    /// Where the top bar's divider is, from the window's left edge at
    /// `origin`: on the sidebar's edge, but never left of the default width,
    /// which the app name needs (design 18b, 18c).
    pub fn top_bar_divider(&self, origin: f32) -> f32 {
        let width = match self.sidebar_drag_width(origin) {
            Some(width) => width,
            None if self.saved.sidebar_shown => self.saved.sidebar_width,
            None => 0.0,
        };
        width.max(SIDEBAR_DEFAULT)
    }

    fn hide_sidebar(&mut self, now: f64) {
        self.saved.sidebar_shown = false;
        self.fades[Grip::Sidebar as usize] = Fade::fresh(now);
    }

    /// Ctrl+\ (FR-32).
    pub fn toggle_sidebar(&mut self, now: f64) {
        if self.saved.sidebar_shown {
            self.hide_sidebar(now);
        } else {
            self.saved.sidebar_shown = true;
        }
    }

    /// Opens the sidebar at the width it had (a click on its grip).
    pub fn show_sidebar(&mut self) {
        self.saved.sidebar_shown = true;
    }

    /// Switches the view (the switch, its shortcuts, or a released divider).
    pub fn set_view(&mut self, view: View, now: f64) {
        if view == self.saved.view {
            return;
        }
        self.saved.view = view;
        match view {
            View::Editor => self.fades[Grip::Preview as usize] = Fade::fresh(now),
            View::Preview => self.fades[Grip::Editor as usize] = Fade::fresh(now),
            View::Split => {}
        }
    }

    pub fn fade(&mut self, grip: Grip) -> &mut Fade {
        &mut self.fades[grip as usize]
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
    fn saved_values_are_brought_into_range() {
        let s = Saved { sidebar_width: 2000.0, sidebar_shown: false, ratio: f32::NAN, view: View::Editor };
        let s = s.sanitized();
        assert_eq!((s.sidebar_width, s.ratio, s.view, s.sidebar_shown), (480.0, 0.5, View::Editor, false));
        assert_eq!(Saved { sidebar_width: 10.0, ratio: -1.0, ..Saved::default() }.sanitized().sidebar_width, 180.0);
    }

    #[test]
    fn sidebar_release_hides_below_120_and_snaps_into_range() {
        assert_eq!(sidebar_release(60.0), None);
        assert_eq!(sidebar_release(119.0), None);
        assert_eq!(sidebar_release(120.0), Some(180.0));
        assert_eq!(sidebar_release(300.4), Some(300.0));
        assert_eq!(sidebar_release(900.0), Some(480.0));
    }

    #[test]
    fn split_keeps_240_a_side_and_closes_past_it() {
        let total = 1040.0;
        assert_eq!(editor_width(0.5, total), 520.0);
        assert_eq!(editor_width(0.05, total), 240.0);
        assert_eq!(editor_width(0.99, total), 800.0);
        assert_eq!(split_closing(239.0, total), Some(View::Preview));
        assert_eq!(split_closing(240.0, total), None);
        assert_eq!(split_closing(801.0, total), Some(View::Editor));
        assert_eq!(split_release(624.0, total, 0.5), (View::Split, 0.6));
        // A closed side keeps the old ratio for reopening.
        assert_eq!(split_release(1000.0, total, 0.45), (View::Editor, 0.45));
        // A very narrow window: a quarter each.
        assert_eq!(pane_min(400.0), 100.0);
    }

    #[test]
    fn dragging_the_divider_closes_and_reopens() {
        let mut layout = Layout::default();
        layout.start_drag(Drag::Split { left: 240.0, right: 1280.0 }, 760.0);
        layout.drag_to(1250.0);
        assert_eq!(layout.split_drag_editor(), Some(1010.0));
        layout.end_drag(0.0, 10.0);
        assert_eq!(layout.saved.view, View::Editor);
        assert_eq!(layout.saved.ratio, 0.5);
        assert_eq!(layout.fade(Grip::Preview).alpha(10.0), GRIP_FRESH);

        // From the grip: dragged back to 70 %.
        layout.set_view(View::Split, 20.0);
        layout.start_drag(Drag::Split { left: 240.0, right: 1280.0 }, 1280.0);
        layout.drag_to(240.0 + 728.0);
        layout.end_drag(0.0, 21.0);
        assert_eq!(layout.saved.view, View::Split);
        assert!((layout.saved.ratio - 0.7).abs() < 1e-6);
    }

    #[test]
    fn dragging_the_sidebar_edge() {
        let mut layout = Layout::default();
        layout.start_drag(Drag::Sidebar, 240.0);
        layout.drag_to(330.0);
        assert_eq!(layout.sidebar_drag_width(0.0), Some(330.0));
        layout.end_drag(0.0, 1.0);
        assert_eq!((layout.saved.sidebar_width, layout.saved.sidebar_shown), (330.0, true));

        layout.start_drag(Drag::Sidebar, 330.0);
        layout.drag_to(80.0);
        layout.end_drag(0.0, 2.0);
        assert!(!layout.saved.sidebar_shown);
        assert_eq!(layout.saved.sidebar_width, 330.0, "the width is kept for reopening");
        layout.toggle_sidebar(3.0);
        assert!(layout.saved.sidebar_shown);
    }

    #[test]
    fn grips_dim_after_three_seconds_and_light_up_on_hover() {
        let mut fade = Fade::fresh(100.0);
        assert_eq!(fade.alpha(100.0), 0.6);
        assert_eq!(fade.alpha(102.9), 0.6);
        assert!((fade.alpha(103.15) - 0.325).abs() < 1e-3);
        assert_eq!(fade.alpha(103.31), GRIP_DIM);
        assert_eq!(fade.alpha(200.0), GRIP_DIM);
        assert_eq!(fade.changing_in(101.0), Some(2.0));
        assert_eq!(fade.changing_in(200.0), None);

        fade.hover(true, 200.0);
        assert_eq!(fade.alpha(200.0), 1.0);
        fade.hover(false, 201.0);
        assert_eq!(fade.alpha(203.9), 1.0);
        assert_eq!(fade.alpha(204.3), GRIP_DIM);
        // A grip never shown yet is dim.
        assert_eq!(Fade::default().alpha(0.0), GRIP_DIM);
    }
}
