//! Markdown source editor: line-number gutter, current-line highlight and light syntax colours.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, Align2, Color32, Frame, Galley, Margin, Rect, Shape, Stroke, StrokeKind, TextBuffer, TextEdit,
    TextFormat, Ui, pos2,
    text::{ByteIndex, CCursor, CCursorRange, LayoutJob},
    text_edit::TextEditState,
};

use crate::document::Document;
use crate::find;
use crate::sync::PaneScroll;
use crate::theme::*;
use crate::ui::text_layout::TextLayout;

/// Line number gutter at the default 13 pt; it grows with bigger fonts.
const GUTTER_WIDTH: f32 = 56.0;
const GUTTER_GAP: f32 = 16.0;
const MARGIN_Y: i8 = 16;

/// Search match colours (design 9a): every match, and the current one.
const MATCH_BG: Color32 = Color32::from_rgba_premultiplied(0x30, 0x28, 0x0F, 0x33);
const CURRENT_BG: Color32 = Color32::from_rgba_premultiplied(0x55, 0x46, 0x1B, 0x59);

/// A selection to put in the editor, as char indices.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub start: usize,
    pub end: usize,
    /// Move keyboard focus to the editor (not while typing in the find bar).
    pub focus: bool,
}

/// What the editor is told this frame.
#[derive(Default)]
pub struct EditorInput<'a> {
    /// Scroll offset to jump to (scroll sync, outline, search).
    pub scroll_to: Option<f32>,
    pub select: Option<Selection>,
    /// Search matches to highlight (byte ranges) and which one is current.
    pub matches: &'a [Range<usize>],
    pub current: Option<usize>,
    /// Word wrap (FR-14); long lines scroll sideways without it.
    pub wrap: bool,
    /// Font size in points (FR-24).
    pub font_size: f32,
    /// Misspelled words to underline (byte ranges, sorted).
    pub misspelled: &'a [Range<usize>],
}

/// What the editor reports.
pub struct EditorView {
    pub scroll: PaneScroll,
    /// Content y where each source line starts (index = 0-based line).
    pub line_tops: Vec<f32>,
    pub content_end: f32,
    /// Height of the visible text area.
    pub viewport_height: f32,
    /// Selected char range (start ≤ end; equal when nothing is selected).
    pub selection: (usize, usize),
    /// A right-click on the text this frame: the char index under the
    /// pointer and where to open a menu.
    pub context_click: Option<(usize, egui::Pos2)>,
}

/// The text box's id for a file, to reach its cursor and undo history.
pub fn text_id(doc: &Document) -> egui::Id {
    egui::Id::unique(("editor_text", &doc.path))
}

/// Replaces the whole text as one undo step (replace, formatting, list keys,
/// pasted images) and selects the char range `selection`.
pub fn replace_text(ctx: &egui::Context, doc: &mut Document, text: String, selection: (usize, usize)) {
    let id = text_id(doc);
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let before = state.cursor.char_range().unwrap_or(CCursorRange::one(CCursor::new(0)));
    let mut undoer = state.undoer();
    undoer.add_undo(&(before, doc.text.clone()));
    doc.text = text;
    doc.edited();
    let after = CCursorRange::two(CCursor::new(selection.0), CCursor::new(selection.1));
    undoer.add_undo(&(after, doc.text.clone()));
    state.set_undoer(undoer);
    state.cursor.set_char_range(Some(after));
    state.store(ctx, id);
}

/// Before Ctrl+Z reaches the text box: egui counts caret moves as undo steps of
/// their own, so this steps back over them and the undo changes the text.
/// Returns false when only caret moves are left to undo.
pub fn skip_caret_undo(ctx: &egui::Context, doc: &Document) -> bool {
    let id = text_id(doc);
    let Some(mut state) = TextEditState::load(ctx, id) else {
        return false;
    };
    let mut undoer = state.undoer();
    let mut now = (state.cursor.char_range().unwrap_or_default(), doc.text.clone());
    loop {
        // Tried on a copy: the text box itself does the step that changes the text.
        let mut next = undoer.clone();
        match next.undo(&now) {
            None => return false,
            Some((_, text)) if *text != doc.text => break,
            Some(caret_move) => now = caret_move.clone(),
        }
        undoer = next;
    }
    state.set_undoer(undoer);
    state.cursor.set_char_range(Some(now.0));
    state.store(ctx, id);
    true
}

/// How much text the undo steps of a closed note may hold.
const UNDO_KEPT: usize = 4 * 1024 * 1024;
/// The same for the open note (RD v0.15 D-101).
const UNDO_OPEN: usize = 50 * 1024 * 1024;
/// How many steps egui keeps when it isn't told otherwise.
const UNDO_STEPS: usize = 100;

/// For a note that was closed: every undo step is a copy of the whole text, so
/// for a big note only the newest ones are kept, as many as fit in `UNDO_KEPT`
/// (RD v0.13 NFR-17). A note that is gone from the disk keeps none.
pub fn shorten_undo(ctx: &egui::Context, doc: &Document) {
    let steps = if doc.path.exists() { UNDO_KEPT / doc.text.len().max(1) } else { 0 };
    ctx.data_mut(|d| d.remove::<UndoWatch>(text_id(doc)));
    // A small note's steps all fit.
    if steps < UNDO_STEPS {
        rebuild_undo(ctx, doc, steps, UNDO_STEPS, false);
    }
}

/// Keeps the newest `steps` undo steps and lets there be `limit` from now on.
/// Steps that only move the caret are dropped: undo skips them anyway.
fn rebuild_undo(ctx: &egui::Context, doc: &Document, steps: usize, limit: usize, keep_redo: bool) {
    let id = text_id(doc);
    let Some(mut state) = TextEditState::load(ctx, id) else {
        return;
    };
    let start = (state.cursor.char_range().unwrap_or_default(), doc.text.clone());
    let mut old = state.undoer();
    // Any other text shows whether there are steps at all.
    let empty = !old.has_undo(&(CCursorRange::default(), format!("{}.", doc.text)));
    let mut redo: Vec<(CCursorRange, String)> = Vec::new();
    if keep_redo {
        let mut ahead = old.clone();
        let mut now = start.clone();
        while let Some(step) = ahead.redo(&now).cloned() {
            redo.push(step.clone());
            now = step;
        }
    }
    let mut now = start.clone();
    let mut kept: Vec<(CCursorRange, String)> = Vec::new();
    while kept.len() < steps
        && let Some(step) = old.undo(&now).cloned()
    {
        if step.1 != now.1 {
            kept.push(step.clone());
        }
        now = step;
    }
    let settings = egui::util::undoer::Settings { max_undos: limit, ..Default::default() };
    let mut undoer = egui::util::undoer::Undoer::with_settings(settings);
    for step in kept.iter().rev() {
        undoer.add_undo(step);
    }
    // Without this the next edit would become one step with the last one. The
    // very first step is left to egui: it knows where the first click was.
    if !empty {
        undoer.add_undo(&start);
    }
    if !redo.is_empty() {
        // Done again and undone, so that they can be redone.
        redo.iter().for_each(|step| undoer.add_undo(step));
        let mut now = redo[redo.len() - 1].clone();
        for _ in 0..redo.len() {
            if let Some(step) = undoer.undo(&now).cloned() {
                now = step;
            }
        }
    }
    state.set_undoer(undoer);
    state.store(ctx, id);
}

/// Keeps the undo steps of the open note within `UNDO_OPEN`.
#[derive(Clone)]
struct UndoWatch {
    /// How many steps egui was told to keep.
    limit: usize,
    caret: Option<CCursorRange>,
    revision: u64,
    /// When the caret moved, until egui makes it a step.
    moved: Option<f64>,
    /// How many steps may only be caret moves.
    caret_steps: usize,
}

impl Default for UndoWatch {
    fn default() -> Self {
        Self { limit: UNDO_STEPS, caret: None, revision: 0, moved: None, caret_steps: 0 }
    }
}

fn watch_undo(ctx: &egui::Context, doc: &Document, caret: Option<CCursorRange>) {
    let id = text_id(doc);
    let mut watch: UndoWatch = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let fits = (UNDO_OPEN / doc.text.len().max(1)).clamp(3, UNDO_STEPS);
    if fits == UNDO_STEPS && watch.limit == UNDO_STEPS {
        return;
    }
    let now = ctx.input(|i| i.time);
    if caret.is_some() && caret != watch.caret {
        // Typing moves it too, but makes a step that changes the text.
        watch.moved = (doc.revision() == watch.revision).then_some(now);
        watch.caret = caret;
    }
    watch.revision = doc.revision();
    // egui makes a step after a second; a bit early is safe.
    if watch.moved.is_some_and(|t| now - t >= 0.9) {
        watch.moved = None;
        watch.caret_steps += 1;
    }
    // Room for the current text and for caret moves until they are dropped.
    let spare = fits / 20 + 1;
    // Not at every small change of the length: it copies every step.
    let too_many = fits * 10 < watch.limit * 9;
    let too_few = fits * 2 > watch.limit * 3;
    if too_many || too_few || watch.caret_steps >= spare {
        watch.limit = fits;
        watch.caret_steps = 0;
        rebuild_undo(ctx, doc, fits, fits + spare + 1, true);
    }
    ctx.data_mut(|d| d.insert_temp(id, watch));
}

/// Puts `sel` in the text box, and the focus if it asks for it. Returns the cursor.
fn select(ctx: &egui::Context, doc: &Document, sel: Selection) -> usize {
    let id = text_id(doc);
    let chars = doc.text.chars().count();
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let range = CCursorRange::two(CCursor::new(sel.start.min(chars)), CCursor::new(sel.end.min(chars)));
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
    if sel.focus {
        ctx.memory_mut(|m| m.request_focus(id));
    }
    sel.end.min(chars)
}

/// Draws the editor (see `EditorInput`).
pub fn show(ui: &mut Ui, doc: &mut Document, cursor_out: &mut usize, input: EditorInput) -> EditorView {
    let full_rect = ui.max_rect();
    let text_id = text_id(doc);
    if let Some(sel) = input.select {
        *cursor_out = select(ui.ctx(), doc, sel);
    }
    let mut area = if input.wrap { egui::ScrollArea::vertical() } else { egui::ScrollArea::both() };
    area = area.id_salt(("editor_scroll", &doc.path)).auto_shrink(false);
    let scroll_to = input.scroll_to;
    if let Some(offset) = scroll_to {
        area = area.vertical_scroll_offset(offset);
    }
    let output = area.show_viewport(ui, |ui, viewport| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let font_size = input.font_size;
                ui.add_space(gutter_width(font_size));

                // Filled in after the text is laid out, but drawn underneath it.
                let background = ui.painter().add(Shape::Noop);

                let (matches, current, wrap) = (input.matches, input.current, input.wrap);
                // The part of the text that is on screen.
                let visible = viewport.y_range();
                let layout =
                    ui.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<TextLayout>>>(egui::Id::unique("editor_layout")).clone());
                let mut layouter = |ui: &Ui, buf: &dyn TextBuffer, wrap_width: f32| {
                    let cursors: Vec<usize> = TextEditState::load(ui.ctx(), text_id)
                        .and_then(|state| state.cursor.char_range())
                        .map(|r| vec![r.primary.index.0, r.secondary.index.0])
                        .unwrap_or_default();
                    let width = if wrap { wrap_width } else { f32::INFINITY };
                    let mut layout = layout.lock().unwrap_or_else(|e| e.into_inner());
                    layout.galley(ui, buf.as_str(), (font_size, width), visible, &cursors, (matches, current))
                };
                let output = TextEdit::multiline(&mut doc.text)
                    .id(text_id)
                    // The padding goes on the frame: egui ignores `.margin()` with a custom frame.
                    .frame(Frame::NONE.inner_margin(Margin { left: 0, right: 16, top: MARGIN_Y, bottom: MARGIN_Y }))
                    .desired_width(f32::INFINITY)
                    // Fills the pane, so a click below a short text reaches it.
                    .min_size(egui::vec2(0.0, viewport.height()))
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui);

                if output.response.response.changed() {
                    doc.edited();
                }
                let cursor = output.cursor_range.map(|r| r.primary);
                if let Some(c) = cursor {
                    *cursor_out = c.index.0;
                }
                let selection = output
                    .cursor_range
                    .map(|r| {
                        let (a, b) = (r.primary.index.0, r.secondary.index.0);
                        (a.min(b), a.max(b))
                    })
                    .unwrap_or((*cursor_out, *cursor_out));

                // Red wavy underlines under misspelled words (design 12a).
                let chars = char_indices(&doc.text, input.misspelled);
                for (start, end) in chars {
                    let a = output.galley.pos_from_cursor(CCursor::new(start));
                    let b = output.galley.pos_from_cursor(CCursor::new(end));
                    // A word wrapped across rows is underlined on its first row.
                    let right = if (a.center().y - b.center().y).abs() < 1.0 { b.min.x } else { a.min.x + 8.0 };
                    let offset = output.galley_pos.to_vec2();
                    // Off screen it would only cost memory.
                    if !ui.clip_rect().y_range().intersects((a.min.y + offset.y..=a.max.y + offset.y).into()) {
                        continue;
                    }
                    wavy_line(ui.painter(), a.min.x + offset.x, right + offset.x, a.max.y + offset.y - 2.0);
                }
                let text_bottom = output.galley_pos.y + output.galley.size().y;
                let context_click = if output.response.response.secondary_clicked() {
                    output.response.response.interact_pointer_pos().filter(|p| p.y <= text_bottom).map(|p| {
                        let c = output.galley.cursor_from_pos(p - output.galley_pos);
                        (c.index.0, p)
                    })
                } else {
                    None
                };

                // Outline the current search match (design 9a).
                if let Some(range) = current.and_then(|i| matches.get(i)).filter(|r| fits(&doc.text, r)) {
                    let start = output.galley.pos_from_cursor(CCursor::new(find::char_index(&doc.text, range.start)));
                    let end = output.galley.pos_from_cursor(CCursor::new(find::char_index(&doc.text, range.end)));
                    let rect = if (start.center().y - end.center().y).abs() < 1.0 {
                        Rect::from_min_max(start.min, end.max)
                    } else {
                        start.with_max_x(start.min.x + 8.0)
                    };
                    ui.painter().rect_stroke(
                        rect.translate(output.galley_pos.to_vec2()).expand2(egui::vec2(1.0, 0.0)),
                        2,
                        Stroke::new(1.0, ACCENT),
                        StrokeKind::Inside,
                    );
                }
                let active_row_y = cursor.map(|c| output.galley.pos_from_cursor(c).center().y);

                let mut shapes = Vec::new();
                if let Some(row) = active_row_y.and_then(|y| row_at(&output.galley, y)) {
                    let r = row.translate(output.galley_pos.to_vec2());
                    shapes.push(Shape::rect_filled(
                        Rect::from_x_y_ranges(full_rect.x_range(), r.y_range()),
                        0,
                        ACTIVE_LINE,
                    ));
                }
                ui.painter().set(background, Shape::Vec(shapes));

                let line_tops = draw_line_numbers(ui, &output.galley, output.galley_pos, active_row_y, font_size);
                let margin = f32::from(MARGIN_Y);
                let tops: Vec<f32> = line_tops.into_iter().map(|y| y + margin).collect();
                (tops, output.galley.size().y + 2.0 * margin, selection, context_click)
            })
            .inner
        });
    // When the click that asked for the selection was outside the text box (on a
    // toolbar button), drawing the text box drops its focus and collapses the
    // selection, so both are put back. They show from the next frame.
    if let Some(sel) = input.select.filter(|sel| sel.focus)
        && !ui.memory(|m| m.has_focus(text_id))
    {
        *cursor_out = select(ui.ctx(), doc, sel);
        ui.ctx().request_repaint();
    }
    watch_undo(ui.ctx(), doc, TextEditState::load(ui.ctx(), text_id).and_then(|s| s.cursor.char_range()));
    let (line_tops, content_end, selection, context_click) = output.inner;
    EditorView {
        scroll: PaneScroll {
            offset: output.state.clamped_offset().y,
            max_offset: output.content_size.y - output.inner_rect.height(),
        },
        line_tops,
        content_end,
        viewport_height: output.inner_rect.height(),
        selection,
        context_click,
    }
}

/// Char ranges for sorted byte ranges, counting chars in one pass.
fn char_indices(text: &str, ranges: &[Range<usize>]) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(ranges.len());
    let (mut byte, mut chars) = (0, 0);
    for r in ranges {
        if r.start < byte || !fits(text, r) {
            continue;
        }
        chars += text[byte..r.start].chars().count();
        let len = text[r.clone()].chars().count();
        out.push((chars, chars + len));
        chars += len;
        byte = r.end;
    }
    out
}

/// A thin zigzag from `left` to `right` at `y`, like a spelling underline.
fn wavy_line(painter: &egui::Painter, left: f32, right: f32, y: f32) {
    let mut points = Vec::new();
    let mut x = left;
    let mut up = true;
    while x <= right {
        points.push(pos2(x, if up { y - 1.5 } else { y + 1.0 }));
        x += 2.0;
        up = !up;
    }
    if points.len() > 1 {
        painter.add(Shape::line(points, Stroke::new(1.0, ERROR)));
    }
}

/// True when `range` is a valid slice of `text` (matches can be a frame old).
fn fits(text: &str, range: &Range<usize>) -> bool {
    range.start <= range.end
        && range.end <= text.len()
        && text.is_char_boundary(range.start)
        && text.is_char_boundary(range.end)
}

/// Gives search matches a background by splitting the job's sections at
/// match edges. `matches` are sorted byte ranges.
pub fn mark_matches(job: &mut LayoutJob, matches: &[Range<usize>], current: Option<usize>) {
    if matches.is_empty() {
        return;
    }
    let mut sections = Vec::with_capacity(job.sections.len() + matches.len() * 2);
    let mut m = 0;
    for section in job.sections.drain(..) {
        let (mut start, end) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut first = true;
        while start < end {
            // One that no longer fits the text would never let `start` move on.
            while m < matches.len() && (matches[m].end <= start || !fits(&job.text, &matches[m])) {
                m += 1;
            }
            let (piece_end, background) = match matches.get(m) {
                Some(r) if r.start <= start => {
                    let bg = if current == Some(m) { CURRENT_BG } else { MATCH_BG };
                    (r.end.min(end), Some(bg))
                }
                Some(r) if r.start < end => (r.start, None),
                _ => (end, None),
            };
            let mut piece = section.clone();
            piece.byte_range = ByteIndex(start)..ByteIndex(piece_end);
            if !first {
                piece.leading_space = 0.0;
            }
            if let Some(bg) = background {
                piece.format.background = bg;
            }
            sections.push(piece);
            start = piece_end;
            first = false;
        }
    }
    job.sections = sections;
}

/// The rect (galley coordinates) of the row containing `y`.
fn row_at(galley: &Galley, y: f32) -> Option<Rect> {
    galley
        .rows
        .iter()
        .map(|r| r.rect())
        .find(|r| r.y_range().contains(y))
}

/// Numbers only the first row of each line, so wrapped rows stay unnumbered.
/// Returns the galley y of each line's first row.
fn gutter_width(font_size: f32) -> f32 {
    (font_size * 4.3).round().max(GUTTER_WIDTH)
}

fn draw_line_numbers(
    ui: &Ui,
    galley: &Arc<Galley>,
    galley_pos: egui::Pos2,
    active_y: Option<f32>,
    font_size: f32,
) -> Vec<f32> {
    let mut tops = Vec::new();
    let painter = ui.painter();
    let right = galley_pos.x - GUTTER_GAP;
    let clip = ui.clip_rect().y_range();
    let visible = egui::Rangef::new(clip.min - galley_pos.y, clip.max - galley_pos.y);
    let mut line = 1;
    let mut starts_line = true;
    for row in &galley.rows {
        let rect = row.rect();
        if starts_line {
            tops.push(rect.top());
            let active = active_y.is_some_and(|y| rect.y_range().contains(y));
            // A big note has tens of thousands of lines, few of them on screen.
            if visible.intersects(rect.y_range()) {
                painter.text(
                    pos2(right, galley_pos.y + rect.center().y),
                    Align2::RIGHT_CENTER,
                    line,
                    editor_font(font_size - 1.0),
                    if active { TEXT_DIM } else { LINE_NUMBER },
                );
            }
            line += 1;
        }
        starts_line = row.ends_with_newline;
    }
    tops
}

/// The look of a line: headings, quotes, fenced code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Text,
    Heading,
    Quote,
    Fence,
    Code,
}

impl Style {
    pub fn format(self, size: f32) -> TextFormat {
        let (font_id, color) = match self {
            Style::Text => (editor_font(size), TEXT_EDITOR),
            Style::Heading => (editor_bold_font(size), ACCENT),
            Style::Quote => (editor_font(size), TEXT_DIM),
            Style::Fence => (editor_font(size), TEXT_MUTED),
            Style::Code => (editor_font(size), TEXT_CODE),
        };
        TextFormat { font_id, color, line_height: Some((size * 1.7).round()), ..Default::default() }
    }
}

/// The style of every line of `text`.
pub fn line_styles(text: &str) -> impl Iterator<Item = Style> {
    let mut in_code = false;
    text.split('\n').map(move |line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            Style::Fence
        } else if in_code {
            Style::Code
        } else if is_heading(trimmed) {
            Style::Heading
        } else if trimmed.starts_with('>') {
            Style::Quote
        } else {
            Style::Text
        }
    })
}

/// The whole text in one job, as egui would lay it out.
#[cfg(test)]
pub fn highlight(text: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (line, style) in text.split_inclusive('\n').zip(line_styles(text)) {
        job.append(line, 0.0, style.format(size));
    }
    job
}

/// ATX heading: 1-6 `#` followed by a space or end of line.
fn is_heading(line: &str) -> bool {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    (1..=6).contains(&hashes)
        && line[hashes..]
            .chars()
            .next()
            .is_none_or(|c| c == ' ' || c == '\t' || c == '\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings() {
        assert!(is_heading("# Title"));
        assert!(is_heading("###### six"));
        assert!(is_heading("##\n"));
        assert!(!is_heading("####### seven"));
        assert!(!is_heading("#hashtag"));
        assert!(!is_heading("plain"));
    }

    #[test]
    fn a_closed_big_note_keeps_its_newest_undo_steps() {
        let ctx = egui::Context::default();
        let path = std::env::temp_dir().join(format!("md-editor-undo-{}.md", std::process::id()));
        let text = |n: usize| format!("{n}{}", "x".repeat(UNDO_KEPT / 3 - 10));
        std::fs::write(&path, text(0)).unwrap();
        let mut doc = Document::open(&path).unwrap();
        for n in 1..=9 {
            replace_text(&ctx, &mut doc, text(n), (n, n));
        }
        // The texts undo goes back to, newest first.
        let steps = |doc: &Document| {
            let state = TextEditState::load(&ctx, text_id(doc)).unwrap();
            let mut undoer = state.undoer();
            let mut now = (state.cursor.char_range().unwrap_or_default(), doc.text.clone());
            let mut out = Vec::new();
            while let Some(step) = undoer.undo(&now).cloned() {
                if step.1 != now.1 {
                    out.push(step.1[..1].to_owned());
                }
                now = step;
            }
            out
        };
        assert_eq!(steps(&doc).len(), 9);
        shorten_undo(&ctx, &doc);
        assert_eq!(steps(&doc), ["8", "7", "6"]);
        std::fs::remove_file(&path).unwrap();
        shorten_undo(&ctx, &doc);
        assert!(steps(&doc).is_empty());
    }

    #[test]
    fn the_open_note_keeps_what_fits_and_its_redo_steps() {
        let ctx = egui::Context::default();
        let path = crate::document::tests::temp_dir().join("open-undo.md");
        let text = |n: usize| format!("{n:02}{}", "x".repeat(UNDO_OPEN / 10 - 10));
        std::fs::write(&path, text(0)).unwrap();
        let mut doc = Document::open(&path).unwrap();
        let caret = |n: usize| Some(CCursorRange::one(CCursor::new(n)));
        let undo = |doc: &mut Document, redo: bool| {
            let mut state = TextEditState::load(&ctx, text_id(doc)).unwrap();
            let mut undoer = state.undoer();
            let now = (state.cursor.char_range().unwrap_or_default(), doc.text.clone());
            let step = if redo { undoer.redo(&now) } else { undoer.undo(&now) }.cloned();
            state.set_undoer(undoer);
            let Some((cursor, text)) = step else { return false };
            state.cursor.set_char_range(Some(cursor));
            state.store(&ctx, text_id(doc));
            doc.text = text;
            doc.edited();
            true
        };
        watch_undo(&ctx, &doc, caret(0));
        for n in 1..=14 {
            replace_text(&ctx, &mut doc, text(n), (n, n));
            watch_undo(&ctx, &doc, caret(n));
        }
        assert!(undo(&mut doc, false) && undo(&mut doc, false));
        assert_eq!(doc.text[..2], *"12");
        // A rebuild keeps both directions.
        rebuild_undo(&ctx, &doc, 10, 10, true);
        assert!(undo(&mut doc, true) && undo(&mut doc, true));
        assert_eq!(doc.text[..2], *"14");
        assert!(!undo(&mut doc, true));
        let mut steps = 0;
        while undo(&mut doc, false) {
            steps += 1;
        }
        // The current text is one of the ten.
        assert_eq!(steps, 9);
    }

    #[test]
    fn limiting_an_empty_history_adds_no_step() {
        let ctx = egui::Context::default();
        let path = crate::document::tests::temp_dir().join("first-click.md");
        std::fs::write(&path, "text").unwrap();
        let doc = Document::open(&path).unwrap();
        let id = text_id(&doc);
        TextEditState::default().store(&ctx, id);
        rebuild_undo(&ctx, &doc, 10, 12, true);
        let undoer = TextEditState::load(&ctx, id).unwrap().undoer();
        assert!(!undoer.has_undo(&(CCursorRange::default(), "other".into())));
    }

    /// Typing and clicking in turn, as egui sees it: every edit stays a step.
    #[test]
    fn dropped_caret_moves_do_not_join_edits() {
        let ctx = egui::Context::default();
        let path = crate::document::tests::temp_dir().join("clicks.md");
        std::fs::write(&path, "x".repeat(UNDO_OPEN / 10)).unwrap();
        let mut doc = Document::open(&path).unwrap();
        let id = text_id(&doc);
        for n in 0..6 {
            for typed in [true, false] {
                if typed {
                    doc.text.replace_range(..1, &n.to_string());
                    doc.edited();
                }
                let caret = CCursorRange::one(CCursor::new(if typed { 1 } else { 5 }));
                let mut state = TextEditState::load(&ctx, id).unwrap_or_default();
                state.cursor.set_char_range(Some(caret));
                let mut undoer = state.undoer();
                undoer.add_undo(&(caret, doc.text.clone()));
                state.set_undoer(undoer);
                state.store(&ctx, id);
                rebuild_undo(&ctx, &doc, 10, 12, true);
            }
        }
        let state = TextEditState::load(&ctx, id).unwrap();
        let (mut undoer, mut now) = (state.undoer(), (state.cursor.char_range().unwrap(), doc.text.clone()));
        let mut firsts = String::new();
        while let Some(step) = undoer.undo(&now).cloned() {
            firsts.push_str(&step.1[..1]);
            now = step;
        }
        assert_eq!(firsts, "43210");
    }

    #[test]
    fn highlight_keeps_all_text() {
        let text = "# a\n```\ncode\n```\n> q\nend";
        let job = highlight(text, 13.0);
        assert_eq!(job.text, text);
        assert_eq!(job.sections.len(), 6);
    }

    #[test]
    fn matches_split_sections_and_keep_text() {
        let text = "# md-editor\nan editor";
        let mut job = highlight(text, 13.0);
        mark_matches(&mut job, &[5..11, 15..21], Some(1));
        let pieces: Vec<(&str, Color32)> =
            job.sections.iter().map(|s| (&text[s.byte_range.start.0..s.byte_range.end.0], s.format.background)).collect();
        assert_eq!(
            pieces,
            [
                ("# md-", Color32::TRANSPARENT),
                ("editor", MATCH_BG),
                ("\n", Color32::TRANSPARENT),
                ("an ", Color32::TRANSPARENT),
                ("editor", CURRENT_BG),
            ]
        );
    }

    /// Matches are a frame old while the text changes. One that ran past the new
    /// end of the text used to loop forever, filling the memory.
    #[test]
    fn matches_past_the_end_of_the_text_are_skipped() {
        let text = "a cat, a ca";
        let mut job = highlight(text, 13.0);
        mark_matches(&mut job, &[2..5, 9..12, 20..23], Some(1));
        let pieces: Vec<&str> =
            job.sections.iter().map(|s| &text[s.byte_range.start.0..s.byte_range.end.0]).collect();
        assert_eq!(pieces, ["a ", "cat", ", a ca"]);
        assert_eq!(job.sections[2].format.background, Color32::TRANSPARENT);
    }

    #[test]
    fn replace_text_is_one_undo_step() {
        let path = crate::document::tests::temp_dir().join("a.md");
        std::fs::write(&path, "old text").unwrap();
        let mut doc = Document::open(&path).unwrap();
        let ctx = egui::Context::default();
        replace_text(&ctx, &mut doc, "new text".into(), (3, 3));
        assert_eq!(doc.text, "new text");
        assert!(doc.is_dirty());

        let mut undoer = TextEditState::load(&ctx, text_id(&doc)).unwrap().undoer();
        let now = (CCursorRange::two(CCursor::new(3), CCursor::new(3)), "new text".to_owned());
        let back = undoer.undo(&now).map(|(_, text)| text.clone());
        assert_eq!(back.as_deref(), Some("old text"));
    }

    /// A toolbar click lands outside the text box, which makes egui take focus
    /// away from it in the same frame (issue #9).
    #[test]
    fn select_keeps_focus_after_a_click_elsewhere() {
        let path = crate::document::tests::temp_dir().join("focus.md");
        std::fs::write(&path, "make this bold").unwrap();
        let mut doc = Document::open(&path).unwrap();
        let id = text_id(&doc);
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let outside = pos2(20.0, 20.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut frame = |events: Vec<egui::Event>, select: Option<Selection>| {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut view = None;
            let mut output = ctx.run_ui(raw, |ui| {
                let rect = ui.max_rect().with_min_y(100.0);
                ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                    let input = EditorInput { select, wrap: true, font_size: 13.0, ..Default::default() };
                    view = Some(show(ui, &mut doc, &mut 0, input));
                });
            });
            output.textures_delta.clear();
            (ctx.memory(|m| m.has_focus(id)), view.unwrap().selection)
        };
        let word = Some(Selection { start: 10, end: 14, focus: true });
        frame(vec![], word);
        assert_eq!(frame(vec![], None), (true, (10, 14)));

        frame(vec![egui::Event::PointerMoved(outside), button(true)], None);
        // The button acts when the mouse is released, in the frame egui counts as the click.
        frame(vec![button(false)], word);
        assert_eq!(frame(vec![], None), (true, (10, 14)));

        // Also when something else (the find bar) had the focus.
        ctx.memory_mut(|m| m.surrender_focus(id));
        assert!(!frame(vec![], None).0);
        frame(vec![button(true)], None);
        frame(vec![button(false)], word);
        assert_eq!(frame(vec![], None), (true, (10, 14)));
    }

    /// Clicking into the text after an edit doesn't cost an extra Ctrl+Z (issue #23).
    #[test]
    fn undo_skips_caret_moves() {
        let path = crate::document::tests::temp_dir().join("undo.md");
        std::fs::write(&path, "one 1").unwrap();
        let mut doc = Document::open(&path).unwrap();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut time = 0.0;
        let mut frame = |doc: &mut Document, events: Vec<egui::Event>, caret: Option<usize>| {
            time += 2.0;
            let raw = egui::RawInput { time: Some(time), events, ..Default::default() };
            let select = caret.map(|c| Selection { start: c, end: c, focus: true });
            let mut output = ctx.run_ui(raw, |ui| {
                show(ui, doc, &mut 0, EditorInput { select, wrap: true, font_size: 13.0, ..Default::default() });
            });
            output.textures_delta.clear();
        };
        let key = |modifiers| egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let (undo, redo) = (key(egui::Modifiers::COMMAND), key(egui::Modifiers::COMMAND.plus(egui::Modifiers::SHIFT)));
        frame(&mut doc, vec![], Some(0));
        frame(&mut doc, vec![], None);
        replace_text(&ctx, &mut doc, "one N".into(), (0, 0));
        // The caret moves a few times, and rests long enough for egui to note it.
        for caret in [1, 3, 5] {
            frame(&mut doc, vec![], Some(caret));
            frame(&mut doc, vec![], None);
            frame(&mut doc, vec![], None);
        }
        assert!(skip_caret_undo(&ctx, &doc));
        frame(&mut doc, vec![undo], None);
        assert_eq!(doc.text, "one 1", "one Ctrl+Z is enough");
        frame(&mut doc, vec![redo], None);
        assert_eq!(doc.text, "one N", "and it can be redone");
        assert!(skip_caret_undo(&ctx, &doc));
        frame(&mut doc, vec![key(egui::Modifiers::COMMAND)], None);
        assert_eq!(doc.text, "one 1");
        assert!(!skip_caret_undo(&ctx, &doc), "nothing left to undo");
    }

    /// The empty space below a short text belongs to the text box (issue #10).
    #[test]
    fn a_click_below_the_text_puts_the_caret_at_its_end() {
        for wrap in [true, false] {
            let path = crate::document::tests::temp_dir().join("short.md");
            std::fs::write(&path, "one\ntwo").unwrap();
            let mut doc = Document::open(&path).unwrap();
            let id = text_id(&doc);
            let ctx = egui::Context::default();
            crate::theme::apply(&ctx);
            let below = pos2(400.0, 500.0);
            let press = |button, pressed| egui::Event::PointerButton {
                pos: below,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            // A second between frames, so two clicks aren't a double-click.
            let mut time = 0.0;
            let mut frame = |events: Vec<egui::Event>| {
                time += 1.0;
                let raw = egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(800.0, 600.0))),
                    events,
                    ..Default::default()
                };
                let mut view = None;
                let mut output = ctx.run_ui(raw, |ui| {
                    let input = EditorInput { wrap, font_size: 13.0, ..Default::default() };
                    view = Some(show(ui, &mut doc, &mut 0, input));
                });
                output.textures_delta.clear();
                view.unwrap()
            };
            frame(vec![]);
            let view = frame(vec![egui::Event::PointerMoved(below)]);
            assert_eq!(view.line_tops[0], f32::from(MARGIN_Y), "the text stays at the top");
            assert!(view.scroll.max_offset <= 0.0, "a short text doesn't scroll");

            // A right-click there isn't on a word.
            frame(vec![press(egui::PointerButton::Secondary, true)]);
            assert!(frame(vec![press(egui::PointerButton::Secondary, false)]).context_click.is_none());

            frame(vec![press(egui::PointerButton::Primary, true)]);
            frame(vec![press(egui::PointerButton::Primary, false)]);
            assert!(ctx.memory(|m| m.has_focus(id)));
            frame(vec![egui::Event::Text("!".to_owned())]);
            assert_eq!(doc.text, "one\ntwo!");
        }
    }

    #[test]
    fn code_block_is_not_a_heading() {
        let job = highlight("```\n# not heading\n```\n", 13.0);
        assert_eq!(job.sections[1].format.color, TEXT_CODE);
    }
}
