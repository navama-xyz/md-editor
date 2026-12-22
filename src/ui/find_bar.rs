//! Find / replace bar at the top of the editor pane (FR-11, design 9a).

use std::ops::Range;
use std::path::PathBuf;

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Frame, Key, Margin, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui,
    UiBuilder, pos2, vec2,
};

use crate::document::Document;
use crate::find::{Options, Search};
use crate::theme::*;

const ROW: f32 = 30.0;
const PAD_X: f32 = 12.0;
/// The boxes start after the find / replace mode toggle.
const INPUT_LEFT: f32 = 32.0;
const INPUT_WIDTH: f32 = 278.0;
const INPUT_HEIGHT: f32 = 24.0;
const ERROR: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);

/// What the user asked the bar to do this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// The query or an option changed: jump to the first match from the cursor.
    Search,
    Next,
    Previous,
    Replace,
    ReplaceAll,
    Close,
}

#[derive(Default)]
pub struct FindBar {
    pub open: bool,
    /// Show the replace row (Ctrl+H).
    pub replace: bool,
    pub query: String,
    pub replacement: String,
    pub options: Options,
    /// Index of the current match.
    pub current: Option<usize>,
    pub matches: Vec<Range<usize>>,
    pub invalid: bool,
    /// Put keyboard focus in the search box on the next frame.
    pub focus_query: bool,
    /// Matches are for this file, revision, query and options.
    key: Option<(PathBuf, u64, String, Options)>,
}

impl FindBar {
    pub fn height(&self) -> f32 {
        if self.replace { 2.0 * ROW + 8.0 } else { ROW + 10.0 }
    }

    /// Opens the bar, optionally with the replace row and a starting query.
    pub fn open(&mut self, replace: bool, query: Option<String>) {
        self.open = true;
        self.replace = replace;
        if let Some(q) = query.filter(|q| !q.is_empty() && !q.contains('\n')) {
            self.query = q;
            self.key = None;
        }
        self.focus_query = true;
    }

    /// Searches again when the text, query or options changed.
    pub fn refresh(&mut self, doc: &Document) {
        let key = (doc.path.clone(), doc.revision(), self.query.clone(), self.options);
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.key = Some(key);
        self.invalid = false;
        self.matches = match Search::new(&self.query, self.options) {
            None => Vec::new(),
            Some(Err(())) => {
                self.invalid = true;
                Vec::new()
            }
            Some(Ok(search)) => search.find_all(&doc.text),
        };
        if self.current.is_some_and(|i| i >= self.matches.len()) {
            self.current = (!self.matches.is_empty()).then_some(0);
        }
    }

    /// Makes the first match at or after byte `from` current (wrapping around).
    pub fn select_from(&mut self, from: usize) {
        self.current = if self.matches.is_empty() {
            None
        } else {
            Some(self.matches.iter().position(|r| r.start >= from).unwrap_or(0))
        };
    }

    pub fn step(&mut self, forward: bool) {
        let n = self.matches.len();
        if n == 0 {
            self.current = None;
            return;
        }
        self.current = Some(match self.current {
            None => 0,
            Some(i) if forward => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
        });
    }

    pub fn current_range(&self) -> Option<Range<usize>> {
        self.current.and_then(|i| self.matches.get(i)).cloned()
    }

    fn count_label(&self) -> (String, Color32) {
        if self.invalid {
            ("Invalid pattern".into(), ERROR)
        } else if self.query.is_empty() {
            (String::new(), TEXT_DIM)
        } else if self.matches.is_empty() {
            ("No results".into(), TEXT_DIM)
        } else {
            let more = if self.matches.len() >= crate::find::MAX_MATCHES { "+" } else { "" };
            let current = self.current.map_or(0, |i| i + 1);
            (format!("{current} of {}{more}", self.matches.len()), TEXT_DIM)
        }
    }
}

/// Draws the bar in `rect` and returns what the user asked for.
pub fn show(ui: &mut Ui, bar: &mut FindBar, rect: Rect) -> Option<Action> {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 0, PANEL);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, BORDER));
    let mut action = None;

    // Row 1: search box with toggles, count, previous / next / close.
    let top = rect.top() + 8.0;

    // Mode toggle on the left (design 9a): ⌄ shows the replace row, › hides it.
    let toggle = Rect::from_min_max(pos2(rect.left() + 6.0, top), pos2(rect.left() + 26.0, rect.bottom() - 7.0));
    let tip = if bar.replace { "Hide replace" } else { "Show replace (Ctrl+H)" };
    let response = ui.interact(toggle, ui.scope_id().with("find_mode"), Sense::click()).on_hover_text(tip);
    if response.hovered() {
        painter.rect_filled(toggle, 4, ROW_ACTIVE);
    }
    let color = if response.hovered() { TEXT } else { TEXT_DIM };
    let c = pos2(toggle.center().x, top + INPUT_HEIGHT / 2.0);
    let points = if bar.replace {
        vec![c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(2.0, 0.0), c + vec2(-2.0, 4.0)]
    };
    painter.add(egui::Shape::line(points, Stroke::new(1.5, color)));
    if response.clicked() {
        bar.replace = !bar.replace;
    }
    let input = Rect::from_min_size(pos2(rect.left() + INPUT_LEFT, top), vec2(INPUT_WIDTH, INPUT_HEIGHT));
    let query_id = ui.scope_id().with("find_query");
    let focused = ui.memory(|m| m.has_focus(query_id));
    let border = if bar.invalid { ERROR } else if focused { ACCENT } else { BUTTON_BORDER };
    painter.rect(input, 4, BG, Stroke::new(1.0, border), StrokeKind::Inside);

    let toggles_width = 3.0 * 23.0;
    let text_rect = Rect::from_min_max(input.min, pos2(input.right() - toggles_width - 4.0, input.bottom()));
    let before = bar.query.clone();
    let response = text_field(ui, &mut bar.query, text_rect, query_id, "Find");
    if bar.focus_query {
        bar.focus_query = false;
        response.request_focus();
        select_all(ui, query_id, &bar.query);
    }
    if bar.query != before {
        action = Some(Action::Search);
    }
    // Enter / Shift+Enter in the search box step through matches and keep focus there.
    if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        let back = ui.input(|i| i.modifiers.shift);
        action = Some(if back { Action::Previous } else { Action::Next });
        response.request_focus();
    }

    let mut x = input.right() - toggles_width - 1.0;
    let toggles: [(&str, &str, bool, bool); 3] = [
        ("Aa", "Match case", bar.options.match_case, false),
        ("W", "Whole word", bar.options.whole_word, false),
        (".*", "Regular expression", bar.options.regex, true),
    ];
    for (i, (label, tip, on, mono)) in toggles.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, input.top() + 3.0), vec2(22.0, 18.0));
        let response = ui
            .interact(r, ui.scope_id().with(("find_toggle", i)), Sense::click())
            .on_hover_text(tip);
        if on {
            painter.rect_filled(r, 3, ACCENT.gamma_multiply(0.2));
        } else if response.hovered() {
            painter.rect_filled(r, 3, ROW_ACTIVE);
        }
        let font = if mono { mono_font(11.0) } else if label == "W" { ui_strong_font(11.0) } else { ui_font(11.0) };
        painter.text(r.center(), Align2::CENTER_CENTER, label, font, if on { ACCENT } else { TEXT_DIM });
        if response.clicked() {
            match i {
                0 => bar.options.match_case = !bar.options.match_case,
                1 => bar.options.whole_word = !bar.options.whole_word,
                _ => bar.options.regex = !bar.options.regex,
            }
            action = Some(Action::Search);
        }
        x += 23.0;
    }

    let (count, color) = bar.count_label();
    painter.text(pos2(input.right() + 10.0, input.center().y), Align2::LEFT_CENTER, count, ui_font(11.0), color);

    let icon = |ui: &Ui, right: f32, id: &str, tip: &str| {
        let r = Rect::from_min_size(pos2(right - 24.0, top), vec2(24.0, 24.0));
        let response = ui
            .interact(r, ui.scope_id().with(id), Sense::click())
            .on_hover_text(tip)
            .on_hover_cursor(CursorIcon::PointingHand);
        if response.hovered() {
            painter.rect_filled(r, 4, ROW_ACTIVE);
        }
        (r, response.clicked())
    };
    let stroke = Stroke::new(1.5, TEXT_DIM);
    let (close, close_clicked) = icon(ui, rect.right() - PAD_X, "find_close", "Close (Escape)");
    let c = close.center();
    painter.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
    painter.line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], stroke);
    let (next, next_clicked) = icon(ui, close.left() - 6.0, "find_next", "Next match (Enter, F3)");
    let c = next.center();
    painter.add(egui::Shape::line(vec![c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)], stroke));
    let (prev, prev_clicked) = icon(ui, next.left() - 2.0, "find_prev", "Previous match (Shift+Enter, Shift+F3)");
    let c = prev.center();
    painter.add(egui::Shape::line(vec![c + vec2(-4.0, 2.0), c + vec2(0.0, -2.0), c + vec2(4.0, 2.0)], stroke));
    if close_clicked {
        action = Some(Action::Close);
    }
    if next_clicked {
        action = Some(Action::Next);
    }
    if prev_clicked {
        action = Some(Action::Previous);
    }

    // Row 2: replacement box, Replace, Replace all.
    if bar.replace {
        let top = input.bottom() + 6.0;
        let input = Rect::from_min_size(pos2(rect.left() + INPUT_LEFT, top), vec2(INPUT_WIDTH, INPUT_HEIGHT));
        let id = ui.scope_id().with("find_replacement");
        let focused = ui.memory(|m| m.has_focus(id));
        painter.rect(input, 4, BG, Stroke::new(1.0, if focused { ACCENT } else { BUTTON_BORDER }), StrokeKind::Inside);
        let response = text_field(ui, &mut bar.replacement, input, id, "Replace");
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            action = Some(Action::Replace);
            response.request_focus();
        }
        let has_matches = !bar.matches.is_empty();
        let mut x = input.right() + 10.0;
        for (label, width, act) in [("Replace", 64.0, Action::Replace), ("Replace all", 82.0, Action::ReplaceAll)] {
            let r = Rect::from_min_size(pos2(x, top), vec2(width, INPUT_HEIGHT));
            let sense = if has_matches { Sense::click() } else { Sense::hover() };
            let response = ui.interact(r, ui.scope_id().with(label), sense);
            let fill = if has_matches && response.hovered() { ROW_ACTIVE } else { Color32::TRANSPARENT };
            painter.rect(r, 4, fill, Stroke::new(1.0, BUTTON_BORDER), StrokeKind::Inside);
            let color = if has_matches { TEXT } else { TEXT_MUTED };
            painter.text(r.center(), Align2::CENTER_CENTER, label, ui_font(12.0), color);
            if response.clicked() {
                action = Some(act);
            }
            x += width + 6.0;
        }
    }
    action
}

/// A frameless one-line text box placed in `rect`.
fn text_field(ui: &mut Ui, text: &mut String, rect: Rect, id: egui::Id, hint: &str) -> egui::Response {
    let inner = rect.shrink2(vec2(0.0, 1.0));
    ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
        ui.add(
            TextEdit::singleline(text)
                .id(id)
                // Padding on the frame: egui ignores `.margin()` with a custom frame.
                .frame(Frame::NONE.inner_margin(Margin { left: 8, right: 4, top: 4, bottom: 4 }))
                .font(ui_font(12.0))
                .text_color(TEXT)
                .hint_text(egui::RichText::new(hint).color(TEXT_MUTED))
                .desired_width(inner.width()),
        )
    })
    .inner
}

/// Selects everything in a text box, so typing replaces the old query.
fn select_all(ui: &Ui, id: egui::Id, text: &str) {
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let range = egui::text::CCursorRange::two(
        egui::text::CCursor::new(0),
        egui::text::CCursor::new(text.chars().count()),
    );
    state.cursor.set_char_range(Some(range));
    state.store(ui.ctx(), id);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar_with(matches: &[Range<usize>]) -> FindBar {
        FindBar { matches: matches.to_vec(), ..Default::default() }
    }

    #[test]
    fn stepping_wraps_around() {
        let mut bar = bar_with(&[0..1, 5..6, 9..10]);
        bar.select_from(6);
        assert_eq!(bar.current, Some(2));
        bar.step(true);
        assert_eq!(bar.current, Some(0));
        bar.step(false);
        assert_eq!(bar.current, Some(2));
        // Past the last match: back to the first.
        bar.select_from(50);
        assert_eq!(bar.current, Some(0));
        assert_eq!(bar_with(&[]).current_range(), None);
    }

    #[test]
    fn count_label_states() {
        let mut bar = bar_with(&[0..1, 5..6]);
        bar.query = "a".into();
        bar.current = Some(1);
        assert_eq!(bar.count_label().0, "2 of 2");
        bar.matches.clear();
        assert_eq!(bar.count_label().0, "No results");
        bar.invalid = true;
        assert_eq!(bar.count_label(), ("Invalid pattern".into(), ERROR));
    }
}
