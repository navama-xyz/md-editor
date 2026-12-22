//! Markdown source editor: line-number gutter, current-line highlight and light syntax colours.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Frame, Galley, Margin, Rect, Shape, TextBuffer, TextEdit, TextFormat, Ui, pos2,
    text::LayoutJob,
};

use crate::document::Document;
use crate::sync::PaneScroll;
use crate::theme::*;

const GUTTER_WIDTH: f32 = 56.0;
const GUTTER_GAP: f32 = 16.0;
const MARGIN_Y: i8 = 16;

/// What the editor reports for scroll sync.
pub struct EditorView {
    pub scroll: PaneScroll,
    /// Content y where each source line starts (index = 0-based line).
    pub line_tops: Vec<f32>,
    pub content_end: f32,
}

/// Draws the editor; `scroll_to` and `set_cursor` move the view and cursor first
/// (scroll sync and session restore).
pub fn show(
    ui: &mut Ui,
    doc: &mut Document,
    cursor_out: &mut usize,
    scroll_to: Option<f32>,
    set_cursor: Option<usize>,
) -> EditorView {
    let full_rect = ui.max_rect();
    let text_id = egui::Id::unique(("editor_text", &doc.path));
    if let Some(index) = set_cursor {
        let index = index.min(doc.text.chars().count());
        let mut state = egui::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
        let at = egui::text::CCursor::new(index);
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(at)));
        state.store(ui.ctx(), text_id);
        ui.memory_mut(|m| m.request_focus(text_id));
        *cursor_out = index;
    }
    let mut area = egui::ScrollArea::vertical()
        .id_salt(("editor_scroll", &doc.path))
        .auto_shrink(false);
    if let Some(offset) = scroll_to {
        area = area.vertical_scroll_offset(offset);
    }
    let output = area.show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(GUTTER_WIDTH);

                // Filled in after the text is laid out, but drawn underneath it.
                let background = ui.painter().add(Shape::Noop);

                let mut layouter = |ui: &Ui, buf: &dyn TextBuffer, wrap_width: f32| {
                    let mut job = highlight(buf.as_str());
                    job.wrap.max_width = wrap_width;
                    ui.fonts_mut(|f| f.layout_job(job))
                };
                let output = TextEdit::multiline(&mut doc.text)
                    .id(text_id)
                    .frame(Frame::NONE)
                    .margin(Margin { left: 0, right: 16, top: MARGIN_Y, bottom: MARGIN_Y })
                    .desired_width(f32::INFINITY)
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

                let line_tops = draw_line_numbers(ui, &output.galley, output.galley_pos, active_row_y);
                let margin = f32::from(MARGIN_Y);
                let tops: Vec<f32> = line_tops.into_iter().map(|y| y + margin).collect();
                (tops, output.galley.size().y + 2.0 * margin)
            })
            .inner
        });
    let (line_tops, content_end) = output.inner;
    EditorView {
        scroll: PaneScroll {
            offset: output.state.clamped_offset().y,
            max_offset: output.content_size.y - output.inner_rect.height(),
        },
        line_tops,
        content_end,
    }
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
fn draw_line_numbers(ui: &Ui, galley: &Arc<Galley>, galley_pos: egui::Pos2, active_y: Option<f32>) -> Vec<f32> {
    let mut tops = Vec::new();
    let painter = ui.painter();
    let right = galley_pos.x - GUTTER_GAP;
    let mut line = 1;
    let mut starts_line = true;
    for row in &galley.rows {
        let rect = row.rect();
        if starts_line {
            tops.push(rect.top());
            let active = active_y.is_some_and(|y| rect.y_range().contains(y));
            painter.text(
                pos2(right, galley_pos.y + rect.center().y),
                Align2::RIGHT_CENTER,
                line,
                mono_font(12.0),
                if active { TEXT_DIM } else { LINE_NUMBER },
            );
            line += 1;
        }
        starts_line = row.ends_with_newline;
    }
    tops
}

/// Line-based colouring: headings, quotes and fenced code blocks.
pub fn highlight(text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut in_code = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let (font_id, color) = if trimmed.starts_with("```") {
            in_code = !in_code;
            (mono_font(EDITOR_FONT_SIZE), TEXT_MUTED)
        } else if in_code {
            (mono_font(EDITOR_FONT_SIZE), TEXT_CODE)
        } else if is_heading(trimmed) {
            (mono_bold_font(EDITOR_FONT_SIZE), ACCENT)
        } else if trimmed.starts_with('>') {
            (mono_font(EDITOR_FONT_SIZE), TEXT_DIM)
        } else {
            (mono_font(EDITOR_FONT_SIZE), TEXT_EDITOR)
        };
        job.append(
            line,
            0.0,
            TextFormat {
                font_id,
                color,
                line_height: Some(EDITOR_LINE_HEIGHT),
                ..Default::default()
            },
        );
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
    fn highlight_keeps_all_text() {
        let text = "# a\n```\ncode\n```\n> q\nend";
        let job = highlight(text);
        assert_eq!(job.text, text);
        assert_eq!(job.sections.len(), 6);
    }

    #[test]
    fn code_block_is_not_a_heading() {
        let job = highlight("```\n# not heading\n```\n");
        assert_eq!(job.sections[1].format.color, TEXT_CODE);
    }
}
