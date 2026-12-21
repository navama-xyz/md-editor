//! Markdown source editor: line-number gutter, current-line highlight and light syntax colours.

use std::sync::Arc;

use eframe::egui::{
    self, Align2, Frame, Galley, Margin, Rect, Shape, TextBuffer, TextEdit, TextFormat, Ui, pos2,
    text::LayoutJob,
};

use crate::document::Document;
use crate::theme::*;

const GUTTER_WIDTH: f32 = 56.0;
const GUTTER_GAP: f32 = 16.0;

pub fn show(ui: &mut Ui, doc: &mut Document, cursor_out: &mut usize) {
    let full_rect = ui.max_rect();
    egui::ScrollArea::vertical()
        .id_salt(("editor_scroll", &doc.path))
        .auto_shrink(false)
        .show(ui, |ui| {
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
                    .id_salt(("editor_text", &doc.path))
                    .frame(Frame::NONE)
                    .margin(Margin { left: 0, right: 16, top: 16, bottom: 16 })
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

                draw_line_numbers(ui, &output.galley, output.galley_pos, active_row_y);
            });
        });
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
fn draw_line_numbers(ui: &Ui, galley: &Arc<Galley>, galley_pos: egui::Pos2, active_y: Option<f32>) {
    let painter = ui.painter();
    let right = galley_pos.x - GUTTER_GAP;
    let mut line = 1;
    let mut starts_line = true;
    for row in &galley.rows {
        let rect = row.rect();
        if starts_line {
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
