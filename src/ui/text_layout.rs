//! Lays out the editor's text without keeping all of it (RD v0.14 NFR-18).
//!
//! egui keeps about 180 bytes for every character it has laid out. Only the
//! rows on screen and around the cursor need that. Every other row only has to
//! have the right height and number of characters, so rows of the same length
//! share one stand-in.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use eframe::egui::text::{ByteIndex, LayoutJob, LayoutSection};
use eframe::egui::{Context, Galley, Id, Rangef, Rect, Ui, Vec2, epaint};
use eframe::emath::GuiRounding as _;
use epaint::text::{Fonts, FontsView, PlacedRow, Row};

use super::editor::{Style, line_styles, mark_matches};

/// Lines around the screen and the cursor that are laid out for real: enough
/// for several key presses in one frame.
const AROUND: usize = 40;
/// Up to this many new lines are laid out with egui's own cache; more are
/// measured one by one without keeping any.
const FEW: usize = 200;

/// What the layout depends on besides the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub size: f32,
    pub wrap_width: f32,
    pixels_per_point: f32,
    /// Other fonts, other rows.
    fonts_set: u64,
}

#[derive(Clone, Copy, Debug)]
struct Line {
    byte: u32,
    char: u32,
    row: u32,
    style: Style,
    /// Of its widest row. A stand-in's own width is another row's.
    width: f32,
}

#[derive(Default)]
pub struct TextLayout {
    look: Option<Look>,
    lines: Vec<Line>,
    /// Every row a stand-in.
    base: Option<Arc<Galley>>,
    stand_ins: HashMap<(usize, u32), Arc<Row>>,
}

fn fonts_id() -> Id {
    Id::unique("editor_fonts_set")
}

/// Call when egui is given other fonts. It uses them from the next frame.
pub fn fonts_changed(ctx: &Context) {
    let next = ctx.cumulative_pass_nr() + 1;
    ctx.data_mut(|d| d.insert_temp(fonts_id(), next));
}

fn u32_of(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// One line as egui lays it out. `at` is where it starts in the text.
fn line_job(text: &str, at: usize, style: Style, look: Look, matches: &[Range<usize>], current: Option<usize>) -> LayoutJob {
    let mut job = LayoutJob {
        text: text.to_owned(),
        sections: vec![LayoutSection {
            leading_space: 0.0,
            wrap_indent: 0.0,
            byte_range: ByteIndex(0)..ByteIndex(text.len()),
            format: style.format(look.size),
        }],
        ..Default::default()
    };
    job.wrap.max_width = look.wrap_width;
    let end = at + text.len();
    let first = matches.partition_point(|m| m.end <= at);
    let here: Vec<Range<usize>> = matches[first..]
        .iter()
        .take_while(|m| m.start < end)
        .map(|m| m.start.saturating_sub(at)..m.end.min(end) - at)
        .collect();
    mark_matches(&mut job, &here, current.and_then(|c| c.checked_sub(first)));
    job
}

impl TextLayout {
    /// The text laid out, with real rows for the lines in the range `visible`
    /// (galley y) and around the chars in `cursors`.
    pub fn galley(
        &mut self,
        ui: &Ui,
        text: &str,
        (size, wrap_width): (f32, f32),
        visible: Rangef,
        cursors: &[usize],
        (matches, current): (&[Range<usize>], Option<usize>),
    ) -> Arc<Galley> {
        // As egui does it, against rounding errors.
        let look = Look {
            size,
            wrap_width: wrap_width.round(),
            pixels_per_point: ui.pixels_per_point(),
            fonts_set: ui.data(|d| d.get_temp(fonts_id())).unwrap_or(0).min(ui.ctx().cumulative_pass_nr()),
        };
        ui.fonts_mut(|fonts| {
            self.update(fonts, text, look);
            self.with_real_rows(fonts, visible, cursors, matches, current)
        })
    }

    fn line_text<'a>(&self, text: &'a str, i: usize) -> &'a str {
        let end = self.lines.get(i + 1).map_or(text.len(), |next| next.byte as usize - 1);
        &text[self.lines[i].byte as usize..end]
    }

    fn update(&mut self, fonts: &mut FontsView<'_>, text: &str, look: Look) {
        let same_look = self.look == Some(look);
        if same_look && self.base.as_ref().is_some_and(|g| g.job.text == text) {
            return;
        }
        let old_lines = std::mem::take(&mut self.lines);
        let old = self.base.take().filter(|_| same_look);
        self.look = Some(look);
        if !same_look {
            self.stand_ins.clear();
        }

        let (mut byte, mut char) = (0, 0);
        for (line, style) in text.split('\n').zip(line_styles(text)) {
            self.lines.push(Line { byte: u32_of(byte), char: u32_of(char), row: 0, style, width: 0.0 });
            byte += line.len() + 1;
            char += line.chars().count() + 1;
        }
        // The lines before and after the change keep their rows.
        let (before, after) = match &old {
            Some(old) => same_ends(old.job.text.as_bytes(), text.as_bytes()),
            None => (0, 0),
        };
        let count = self.lines.len();
        let old_line = |i: usize, line: &Line, end: usize| {
            old.as_ref()?;
            let j = if end <= before {
                i
            } else if text.len() - (line.byte as usize) < after {
                // With the line break before it, or the old line may start earlier.
                (i + old_lines.len()).checked_sub(count)?
            } else {
                return None;
            };
            old_lines.get(j).filter(|l| l.style == line.style).map(|_| j)
        };
        let from: Vec<Option<usize>> = (0..count)
            .map(|i| {
                let line = &self.lines[i];
                old_line(i, line, line.byte as usize + self.line_text(text, i).len() + 1)
            })
            .collect();
        let new = from.iter().filter(|j| j.is_none()).count();
        // Its own fonts: egui's would keep every line until the next frame.
        let mut own = (new > FEW).then(|| Fonts::new(*fonts.options(), fonts.definitions().clone()));

        let mut rows: Vec<PlacedRow> = Vec::with_capacity(old.as_ref().map_or(count, |g| g.rows.len() + new));
        let mut rect = Rect::ZERO;
        for (i, from) in from.iter().enumerate() {
            self.lines[i].row = u32_of(rows.len());
            let top = rect.height();
            let last = i + 1 == count;
            if let (Some(j), Some(old)) = (*from, &old) {
                let end = old_lines.get(j + 1).map_or(old.rows.len(), |l| l.row as usize);
                let line = &old.rows[old_lines[j].row as usize..end];
                let old_top = line[0].pos.y;
                self.lines[i].width = old_lines[j].width;
                rect.max.x = rect.max.x.max(old_lines[j].width);
                for (k, row) in line.iter().enumerate() {
                    let pos = row.pos + Vec2::Y * (top - old_top);
                    let ends_with_newline = !last && k + 1 == line.len();
                    push(&mut rows, &mut rect, pos, row.row.clone(), ends_with_newline, look);
                }
                continue;
            }
            let job = line_job(self.line_text(text, i), 0, self.lines[i].style, look, &[], None);
            let galley = match &mut own {
                Some(own) => Arc::new(own.layout_uncached(look.pixels_per_point, Arc::new(job))),
                None => fonts.layout_job(job),
            };
            for (k, row) in galley.rows.iter().enumerate() {
                let stand_in = self
                    .stand_ins
                    .entry((row.glyphs.len(), row.size.y.to_bits()))
                    .or_insert_with(|| stand_in(&row.row))
                    .clone();
                let pos = row.pos + Vec2::Y * top;
                self.lines[i].width = self.lines[i].width.max(row.rect().right());
                push(&mut rows, &mut rect, pos, stand_in, !last && k + 1 == galley.rows.len(), look);
            }
            rect.max.x = rect.max.x.max(self.lines[i].width);
        }
        // egui draws nothing for a job without sections; one is enough.
        let job = line_job(text, 0, Style::Text, look, &[], None);
        let mut galley = Galley::concat(Arc::new(job), &[], look.pixels_per_point);
        galley.rows = rows;
        galley.rect = rect.round_ui();
        galley.mesh_bounds = galley.rect;
        self.base = Some(Arc::new(galley));
    }

    fn with_real_rows(
        &self,
        fonts: &mut FontsView<'_>,
        visible: Rangef,
        cursors: &[usize],
        matches: &[Range<usize>],
        current: Option<usize>,
    ) -> Arc<Galley> {
        let (Some(base), Some(look)) = (&self.base, self.look) else {
            return fonts.layout_job(LayoutJob::default());
        };
        let around = |line: usize| line.saturating_sub(AROUND)..(line + AROUND).min(self.lines.len());
        let line_at = |y: f32| {
            let row = base.rows.partition_point(|r| r.rect().bottom() < y);
            self.lines.partition_point(|l| l.row as usize <= row).saturating_sub(1)
        };
        let mut real: Vec<Range<usize>> = vec![around(line_at(visible.min)).start..around(line_at(visible.max)).end];
        for &c in cursors {
            real.push(around(self.lines.partition_point(|l| l.char as usize <= c).saturating_sub(1)));
        }
        let mut galley = Galley::clone(base);
        for i in real.into_iter().flatten() {
            let first = self.lines[i].row as usize;
            let line = self.line_text(&base.job.text, i);
            let job = line_job(line, self.lines[i].byte as usize, self.lines[i].style, look, matches, current);
            let laid = fonts.layout_job(job);
            for (k, row) in laid.rows.iter().enumerate() {
                // A line around the cursor can be on screen too.
                if let Some(place) = galley.rows.get_mut(first + k)
                    && !Arc::ptr_eq(&place.row, &row.row)
                {
                    place.row = row.row.clone();
                    galley.num_vertices += row.visuals.mesh.vertices.len();
                    galley.num_indices += row.visuals.mesh.indices.len();
                }
            }
        }
        Arc::new(galley)
    }
}

fn push(rows: &mut Vec<PlacedRow>, rect: &mut Rect, pos: epaint::Pos2, row: Arc<Row>, ends_with_newline: bool, look: Look) {
    let pos = pos.round_to_pixels(look.pixels_per_point);
    rect.max.y = rect.max.y.max(pos.y + row.size.y);
    rows.push(PlacedRow { pos, row, ends_with_newline });
}

/// A row with the same number of characters, but nothing to draw.
fn stand_in(row: &Row) -> Arc<Row> {
    let mut row = row.clone();
    row.visuals = Default::default();
    row.glyphs.shrink_to_fit();
    for glyph in &mut row.glyphs {
        glyph.chr = ' ';
        // Selected text is coloured by these.
        glyph.first_vertex = 0;
    }
    Arc::new(row)
}

/// How many bytes are the same at the start and at the end, never both.
fn same_ends(a: &[u8], b: &[u8]) -> (usize, usize) {
    let most = a.len().min(b.len());
    let before = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let after = a.iter().rev().zip(b.iter().rev()).take(most - before).take_while(|(a, b)| a == b).count();
    (before, after)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::editor::highlight;
    use eframe::egui;

    fn check(layout: &mut TextLayout, fonts: &mut FontsView<'_>, text: &str, width: f32, ppp: f32) {
        let mut job = highlight(text, 13.0);
        job.wrap.max_width = width;
        let egui = fonts.layout_job(job);
        layout.update(fonts, text, Look { size: 13.0, wrap_width: width, pixels_per_point: ppp, fonts_set: 0 });
        let ours = layout.with_real_rows(fonts, Rangef::new(0.0, 100.0), &[text.chars().count()], &[], None);
        assert_eq!(ours.rows.len(), egui.rows.len(), "{text:?}");
        for (i, (a, b)) in ours.rows.iter().zip(&egui.rows).enumerate() {
            assert_eq!((a.pos, a.size.y, a.ends_with_newline), (b.pos, b.size.y, b.ends_with_newline), "row {i} of {text:?}");
            assert_eq!(a.glyphs.len(), b.glyphs.len());
            if i < 5 {
                assert_eq!(a.row.visuals, b.row.visuals);
            }
        }
        assert_eq!(ours.is_empty(), egui.is_empty());
        assert_eq!((ours.rect, ours.end()), (egui.rect, egui.end()));
    }

    #[test]
    fn the_same_rows_as_egui() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let ctx = egui::Context::default();
            crate::theme::apply(&ctx);
            ctx.set_pixels_per_point(ppp);
            let run = |f: &mut dyn FnMut(&mut FontsView<'_>)| {
                let mut output = ctx.run_ui(Default::default(), |ui| ui.fonts_mut(|fonts| f(fonts)));
                output.textures_delta.clear();
            };
            run(&mut |_| {});
            for width in [200.0, f32::INFINITY] {
                let long: String = (0..600)
                    .map(|i| format!("## Part {i}\n\nSome *words* to wrap, and a long line {}é.\n> q\n", "x ".repeat(i % 50)))
                    .collect();
                let mut layout = TextLayout::default();
                let edited = long.replacen("Part 300", "Part 300\nnew\n```", 1);
                let shorter = edited.replacen("\n```", "", 1);
                for text in ["\n", "a", "a\n", "a\n\nb", &long, &edited, &shorter, "end\n\n"] {
                    run(&mut |fonts| check(&mut layout, fonts, text, width, ppp));
                }
            }
        }
    }

    /// Small edits anywhere, which reuse the lines around them.
    #[test]
    fn the_same_rows_as_egui_after_every_edit() {
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let run = |f: &mut dyn FnMut(&mut FontsView<'_>)| {
            let mut output = ctx.run_ui(Default::default(), |ui| ui.fonts_mut(|fonts| f(fonts)));
            output.textures_delta.clear();
        };
        run(&mut |_| {});
        let mut seed = 7u64;
        let mut random = move |below: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        let mut layout = TextLayout::default();
        let mut text: String = (0..12).map(|i| format!("# Part {i}\n\nwords é {}\n- item\n", "to wrap ".repeat(i))).collect();
        let mut undo = Vec::new();
        for _ in 0..600 {
            if random(4) == 0 && let Some(old) = undo.pop() {
                text = old;
            } else {
                undo.push(text.clone());
                let mut at = random(text.len() + 1);
                if random(3) == 0 {
                    // The start of a line.
                    at = text[..text.floor_char_boundary(at)].rfind('\n').map_or(0, |n| n + 1);
                }
                let start = text.floor_char_boundary(at);
                let end = text.ceil_char_boundary((start + random(4) * random(12)).min(text.len()));
                let new = ["", "word ", "\n", "é", "```\n", "\n\n# x", "a long piece of text that wraps "][random(7)];
                text.replace_range(start..end, new);
            }
            run(&mut |fonts| {
                if !text.is_empty() {
                    check(&mut layout, fonts, &text, 200.0, 1.0);
                }
            });
        }
    }
}
