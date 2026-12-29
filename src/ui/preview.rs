//! Live preview: draws the parsed Markdown (design page "Phase 3 – Preview").
//!
//! Only items near the visible area are laid out; the rest take their height
//! from the last time they were drawn (or an estimate), so long files stay fast.

use std::collections::HashSet;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect, Sense,
    Stroke, StrokeKind, TextFormat, Ui, pos2, text::LayoutJob, vec2,
};

use crate::document::Document;
use crate::markdown::{self, Block, Doc, Footnote, Inline, ListItem};
use crate::remote::{self, RemoteImages, Status};
use crate::sync::PaneScroll;
use crate::theme::*;

const ITEM_GAP: f32 = 14.0;
const PAD_TOP: f32 = 24.0;
/// Files larger than this are re-parsed only after typing pauses.
const LARGE_FILE: usize = 200_000;
const DEBOUNCE: Duration = Duration::from_millis(200);
/// Extra distance around the viewport that is still drawn.
const OVERSCAN: f32 = 600.0;

pub struct PreviewState {
    key: Option<(PathBuf, u64)>,
    doc: Arc<Doc>,
    heights: Vec<Option<f32>>,
    /// A hash of every item, to see which ones an edit changed.
    hashes: Vec<u64>,
    width: f32,
    /// A revision seen but not parsed yet (large files), and since when.
    waiting: Option<(u64, Instant)>,
    /// Anchor to scroll to on the next frame (heading slug or footnote id).
    pub scroll_to: Option<String>,
    pub remote: RemoteImages,
    /// The images loaded for the open file, by URI. egui keeps a loaded image
    /// until it is told to forget it.
    images: HashSet<String>,
    /// Body text size from the settings; the scale the heights were measured at.
    pub text_size: f32,
    scale: f32,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            key: None,
            doc: Arc::new(Doc::default()),
            heights: Vec::new(),
            hashes: Vec::new(),
            width: 0.0,
            waiting: None,
            scroll_to: None,
            remote: RemoteImages::default(),
            images: HashSet::new(),
            text_size: BODY_SIZE,
            scale: 1.0,
        }
    }
}

/// One drawable entry: a top-level block, the footnote rule, or a footnote.
#[derive(Hash)]
enum Item<'a> {
    Block(&'a Block),
    FootnoteRule,
    Footnote(&'a Footnote),
}

fn item(doc: &Doc, index: usize) -> Item<'_> {
    let n = doc.blocks.len();
    if index < n {
        Item::Block(&doc.blocks[index])
    } else if index == n {
        Item::FootnoteRule
    } else {
        Item::Footnote(&doc.footnotes[index - n - 1])
    }
}

impl PreviewState {
    /// The parsed document, if it belongs to the file at `path`
    /// (it is updated while the preview draws, so it can be a frame behind).
    pub fn doc_for(&self, path: &Path) -> Option<Arc<Doc>> {
        self.key.as_ref().is_some_and(|(p, _)| p == path).then(|| self.doc.clone())
    }

    pub fn update(&mut self, doc: &Document, ctx: &egui::Context) {
        let key = (doc.path.clone(), doc.revision());
        if self.key.as_ref() == Some(&key) {
            return;
        }
        let same_file = self.key.as_ref().is_some_and(|(p, _)| *p == doc.path);
        if same_file && doc.text.len() > LARGE_FILE {
            let now = Instant::now();
            match self.waiting {
                Some((rev, since)) if rev == key.1 => {
                    if now - since < DEBOUNCE {
                        ctx.request_repaint_after(DEBOUNCE - (now - since));
                        return;
                    }
                }
                _ => {
                    self.waiting = Some((key.1, now));
                    ctx.request_repaint_after(DEBOUNCE);
                    return;
                }
            }
        }
        self.waiting = None;
        if !same_file {
            for uri in self.images.drain() {
                ctx.forget_image(&uri);
            }
        }

        // Freed first, so the new one takes its place in memory. Next to the old
        // one, a big note would leave more holes with every edit.
        self.doc = Arc::default();
        let new = markdown::parse(&doc.text);
        let hasher = BuildHasherDefault::<DefaultHasher>::default();
        let hashes: Vec<u64> = (0..new.item_count()).map(|i| hasher.hash_one(item(&new, i))).collect();
        let mut heights = vec![None; hashes.len()];
        if same_file {
            // Keep measured heights of items that did not change.
            for (i, h) in heights.iter_mut().enumerate().take(self.hashes.len()) {
                if self.hashes[i] == hashes[i] {
                    *h = self.heights[i];
                }
            }
        }
        self.doc = Arc::new(new);
        self.heights = heights;
        self.hashes = hashes;
        self.key = Some(key);
    }

    /// Content y of an item, from measured heights or estimates. The gap
    /// counts after every item, drawn or not.
    fn item_top(&self, index: usize) -> f32 {
        self.tops().nth(index).unwrap_or(PAD_TOP)
    }

    /// Content y of every item.
    fn tops(&self) -> impl Iterator<Item = f32> {
        self.heights.iter().enumerate().scan(f64::from(PAD_TOP), |y, (i, height)| {
            let top = *y as f32;
            *y += f64::from(height.unwrap_or_else(|| estimate(&item(&self.doc, i))) + ITEM_GAP);
            Some(top)
        })
    }

    fn anchor_index(&self, anchor: &str) -> Option<usize> {
        let anchors = &self.doc.anchors;
        anchors
            .get(anchor)
            .or_else(|| anchors.get(&markdown::slug(anchor)))
            .copied()
    }
}

/// Rough height of an item that has not been drawn yet.
fn estimate(item: &Item) -> f32 {
    fn block(b: &Block) -> f32 {
        match b {
            Block::Heading { level: 1, .. } => 48.0,
            Block::Heading { .. } => 26.0,
            Block::Paragraph(inlines) => {
                let chars: usize = markdown::plain_text(inlines).chars().count();
                22.0 * (1 + chars / 60) as f32
            }
            Block::List { items, .. } => items.iter().map(|i| i.blocks.iter().map(block).sum::<f32>() + 2.0).sum(),
            Block::Quote(blocks) => blocks.iter().map(block).sum(),
            Block::Code { text, .. } => 24.0 + 22.0 * text.lines().count().max(1) as f32,
            Block::Table { rows, .. } => 35.0 * (rows.len() + 1) as f32,
            Block::Rule => 1.0,
            Block::Html(text) => 18.0 * text.lines().count().max(1) as f32,
        }
    }
    match item {
        Item::Block(b) => block(b),
        Item::FootnoteRule => 1.0,
        Item::Footnote(f) => f.blocks.iter().map(block).sum(),
    }
}

/// Text settings inherited by nested blocks (quotes dim and italicise, footnotes shrink).
#[derive(Clone, Copy)]
struct Base {
    size: f32,
    color: Color32,
    italic: bool,
}

/// Body text size the design uses; the setting scales everything from it.
const BODY_SIZE: f32 = 14.0;
const BODY: Base = Base { size: BODY_SIZE, color: PREVIEW_TEXT, italic: false };

thread_local! {
    /// Text scale for this frame's preview (the preview text size setting).
    static SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// A design size scaled by the preview text size setting.
fn px(size: f32) -> f32 {
    (size * SCALE.get()).round()
}

// The preview's fonts, scaled. These shadow the theme's helpers in this file.
fn ui_font(size: f32) -> FontId {
    crate::theme::ui_font(px(size))
}

fn ui_strong_font(size: f32) -> FontId {
    crate::theme::ui_strong_font(px(size))
}

fn mono_font(size: f32) -> FontId {
    crate::theme::mono_font(px(size))
}

/// Char ranges of links in a laid-out job, with their hrefs.
type Links = Vec<(Range<usize>, String)>;

/// A table row laid out at its final column widths.
struct LaidRow {
    head: bool,
    cells: Vec<(Arc<egui::Galley>, Links)>,
    height: f32,
}

struct Ctx<'a> {
    doc_path: &'a Path,
    remote: &'a RemoteImages,
    images: &'a mut HashSet<String>,
    clicked: &'a mut Option<String>,
}

/// What the preview reports after drawing.
pub struct PreviewView {
    /// Href of a link clicked this frame.
    pub clicked: Option<String>,
    pub scroll: PaneScroll,
    /// Source line and content y of each top-level block, for scroll sync.
    pub blocks: Vec<(usize, f32)>,
    pub content_end: f32,
}

/// Draws the preview in `rect`, scrolled to `scroll_to` if given.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    state: &mut PreviewState,
    document: &Document,
    scroll_to: Option<f32>,
) -> PreviewView {
    state.update(document, ui.ctx());
    ui.painter().rect_filled(rect, 0, PREVIEW_BG);

    let mut clicked = None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt("preview"));
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt(("preview_scroll", &document.path))
        .auto_shrink(false);
    // Jump to an anchor once every item above it has a measured height;
    // until then, draw those items (even off-screen) so they get measured.
    let mut measure_until = 0;
    if let Some(offset) = scroll_to {
        scroll = scroll.vertical_scroll_offset(offset);
    }
    if let Some(anchor) = state.scroll_to.clone() {
        match state.anchor_index(&anchor) {
            Some(index) if state.heights.iter().take(index).all(Option::is_some) => {
                scroll = scroll.vertical_scroll_offset((state.item_top(index) - 12.0).max(0.0));
                state.scroll_to = None;
            }
            Some(index) => {
                measure_until = index;
                ui.ctx().request_repaint();
            }
            None => state.scroll_to = None,
        }
    }

    let doc = state.doc.clone();
    let output = scroll.show_viewport(&mut child, |ui, viewport| {
        Frame::new()
            .inner_margin(Margin { left: 32, right: 32, top: PAD_TOP as i8, bottom: 40 })
            .show(ui, |ui| {
                let width = ui.available_width();
                let scale = state.text_size / BODY_SIZE;
                if (width - state.width).abs() > 0.5 || scale != state.scale {
                    state.width = width;
                    state.scale = scale;
                    state.heights.iter_mut().for_each(|h| *h = None);
                }
                SCALE.set(scale);
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = ITEM_GAP;

                let mut ctx = Ctx {
                    doc_path: &document.path,
                    remote: &state.remote,
                    images: &mut state.images,
                    clicked: &mut clicked,
                };
                // Added up as f64: over thousands of items f32 is off by pages.
                let mut y = f64::from(PAD_TOP);
                // Room for the items since the last drawn one.
                let mut skipped = 0.0;
                for (i, height) in state.heights.iter_mut().enumerate() {
                    let entry = item(&doc, i);
                    let h = height.unwrap_or_else(|| estimate(&entry));
                    let top = y as f32;
                    let visible = i < measure_until
                        || (top + h >= viewport.top() - OVERSCAN && top <= viewport.bottom() + OVERSCAN);
                    if !visible {
                        skipped += f64::from(h + ITEM_GAP);
                        y += f64::from(h + ITEM_GAP);
                        continue;
                    }
                    if skipped > 0.0 {
                        ui.add_space(skipped as f32);
                        skipped = 0.0;
                    }
                    let top = ui.cursor().top();
                    ui.scope(|ui| draw_item(ui, &mut ctx, &entry));
                    let h = ui.min_rect().bottom() - top;
                    *height = Some(h);
                    y += f64::from(h + ITEM_GAP);
                }
                if skipped > 0.0 {
                    // No gap after the last item.
                    ui.add_space(skipped as f32 - ITEM_GAP);
                }
            });
    });
    let blocks = doc.block_lines.iter().copied().zip(state.tops()).collect();
    PreviewView {
        clicked,
        scroll: PaneScroll {
            offset: output.state.clamped_offset().y,
            max_offset: output.content_size.y - output.inner_rect.height(),
        },
        blocks,
        content_end: output.content_size.y,
    }
}

fn draw_item(ui: &mut Ui, ctx: &mut Ctx, entry: &Item) {
    match entry {
        Item::Block(b) => block(ui, ctx, b, BODY, 0),
        Item::FootnoteRule => rule(ui),
        Item::Footnote(f) => footnote(ui, ctx, f),
    }
}

fn block(ui: &mut Ui, ctx: &mut Ctx, b: &Block, base: Base, depth: usize) {
    match b {
        Block::Heading { level, content } => heading(ui, ctx, *level, content),
        Block::Paragraph(inlines) => paragraph(ui, ctx, inlines, base),
        Block::List { start, items } => list(ui, ctx, *start, items, base, depth),
        Block::Quote(blocks) => quote(ui, ctx, blocks),
        Block::Code { lang, text } => code_block(ui, lang, text),
        Block::Table { aligns, head, rows } => table(ui, ctx, aligns, head, rows),
        Block::Rule => rule(ui),
        Block::Html(html) => {
            let mut job = LayoutJob::single_section(
                html.clone(),
                TextFormat { font_id: mono_font(12.0), color: TEXT_MUTED, ..Default::default() },
            );
            job.wrap.max_width = ui.available_width();
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            let (r, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(r.min, galley, TEXT_MUTED);
        }
    }
}

fn heading(ui: &mut Ui, ctx: &mut Ctx, level: u8, content: &[Inline]) {
    let (size, color) = match level {
        1 => (26.0, PREVIEW_HEADING),
        2 => (19.0, PREVIEW_HEADING),
        3 => (16.0, PREVIEW_HEADING),
        4 => (14.0, PREVIEW_HEADING),
        5 => (13.0, PREVIEW_HEADING),
        _ => (13.0, TEXT_DIM),
    };
    let base = Base { size, color, italic: false };
    let (job, links) = inline_job(content, base, true);
    rich_text(ui, ctx, job, &links);
    if level == 1 {
        ui.add_space(10.0 - ITEM_GAP);
        rule(ui);
    }
}

/// A paragraph; images inside it are drawn as blocks between its text runs.
fn paragraph(ui: &mut Ui, ctx: &mut Ctx, inlines: &[Inline], base: Base) {
    let mut run: Vec<Inline> = Vec::new();
    let flush = |ui: &mut Ui, ctx: &mut Ctx, run: &mut Vec<Inline>| {
        let text = markdown::plain_text(run);
        if !text.trim().is_empty() || run.iter().any(|i| matches!(i, Inline::FootnoteRef { .. })) {
            let (job, links) = inline_job(run, base, false);
            rich_text(ui, ctx, job, &links);
        }
        run.clear();
    };
    for inline in inlines {
        match inline {
            Inline::Image { url, alt } => {
                flush(ui, ctx, &mut run);
                image(ui, ctx, url, alt);
            }
            other => run.push(other.clone()),
        }
    }
    flush(ui, ctx, &mut run);
}

/// Lays out inline content as one job; returns it with the char ranges of links.
fn inline_job(inlines: &[Inline], base: Base, strong: bool) -> (LayoutJob, Links) {
    let mut job = LayoutJob::default();
    let mut links = Vec::new();
    let mut chars = 0;
    let line_height = (px(base.size) * 1.57).round();
    let mut append = |job: &mut LayoutJob, text: &str, format: TextFormat, link: Option<&str>| {
        let n = text.chars().count();
        if let Some(href) = link {
            links.push((chars..chars + n, href.to_owned()));
        }
        chars += n;
        job.append(text, 0.0, format);
    };

    for inline in inlines {
        match inline {
            Inline::Text { text, style } => {
                let bold = strong || style.bold;
                let font_id = if style.code {
                    mono_font(base.size - 1.0)
                } else if bold {
                    ui_strong_font(base.size)
                } else {
                    ui_font(base.size)
                };
                let mut color = base.color;
                if style.bold && base.color == PREVIEW_TEXT {
                    color = TEXT;
                }
                if style.code && base.color == PREVIEW_TEXT {
                    color = TEXT;
                }
                if style.strike {
                    color = TEXT_DIM;
                }
                if style.link.is_some() {
                    color = ACCENT;
                }
                let format = TextFormat {
                    font_id,
                    color,
                    italics: style.italic || base.italic,
                    underline: if style.link.is_some() { Stroke::new(1.0, ACCENT) } else { Stroke::NONE },
                    strikethrough: if style.strike { Stroke::new(1.0, color) } else { Stroke::NONE },
                    background: if style.code { INLINE_CODE_BG } else { Color32::TRANSPARENT },
                    line_height: Some(line_height),
                    ..Default::default()
                };
                append(&mut job, text, format, style.link.as_deref());
            }
            Inline::FootnoteRef { number } => {
                let format = TextFormat {
                    font_id: ui_font((base.size * 0.72).round()),
                    color: ACCENT,
                    valign: Align::TOP,
                    line_height: Some(line_height),
                    ..Default::default()
                };
                let href = format!("#{}", markdown::footnote_anchor(*number));
                append(&mut job, &number.to_string(), format, Some(&href));
            }
            Inline::LineBreak => {
                let format = TextFormat {
                    font_id: ui_font(base.size),
                    line_height: Some(line_height),
                    ..Default::default()
                };
                append(&mut job, "\n", format, None);
            }
            Inline::Image { alt, .. } => {
                // Images inside headings or table cells show their alt text.
                let format = TextFormat {
                    font_id: ui_font(base.size),
                    color: TEXT_DIM,
                    line_height: Some(line_height),
                    ..Default::default()
                };
                append(&mut job, alt, format, None);
            }
        }
    }
    (job, links)
}

/// Draws a laid-out job at the cursor; clicking a link records its href.
fn rich_text(ui: &mut Ui, ctx: &mut Ctx, mut job: LayoutJob, links: &[(Range<usize>, String)]) {
    job.wrap.max_width = ui.available_width();
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let sense = if links.is_empty() { Sense::hover() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), sense);
    link_hits(ui, ctx, &response, &galley, rect.min, links);
    ui.painter().galley(rect.min, galley, PREVIEW_TEXT);
}

fn link_hits(
    ui: &Ui,
    ctx: &mut Ctx,
    response: &egui::Response,
    galley: &egui::Galley,
    origin: egui::Pos2,
    links: &[(Range<usize>, String)],
) {
    let Some(pointer) = response.hover_pos() else { return };
    let local = pointer - origin;
    if !galley.rect.expand(2.0).contains(local.to_pos2()) {
        return;
    }
    let index = galley.cursor_from_pos(local).index.0;
    // The cursor lands between characters: check the one on either side.
    let hit = links.iter().find(|(r, _)| r.contains(&index) || (index > 0 && r.contains(&(index - 1)) && r.end == index));
    if let Some((_, href)) = hit {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        if response.clicked() {
            *ctx.clicked = Some(href.clone());
        }
    }
}

fn list(ui: &mut Ui, ctx: &mut Ctx, start: Option<u64>, items: &[ListItem], base: Base, depth: usize) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for (k, li) in items.iter().enumerate() {
            let line_h = (px(base.size) * 1.57).round();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let number = start.map(|s| format!("{}.", s + k as u64));
                let marker_w = match (&number, li.task) {
                    (_, Some(_)) => 24.0,
                    (Some(n), None) => (8.0 * n.len() as f32 + 10.0).max(22.0),
                    (None, None) => 20.0,
                };
                let (m, _) = ui.allocate_exact_size(vec2(marker_w, line_h), Sense::hover());
                let painter = ui.painter();
                let cy = m.center().y;
                match (li.task, &number) {
                    (Some(done), _) => checkbox(painter, pos2(m.left() + 2.0, cy - 7.0), done),
                    (None, Some(n)) => {
                        painter.text(pos2(m.left(), cy), Align2::LEFT_CENTER, n, ui_font(base.size), TEXT_DIM);
                    }
                    (None, None) if depth == 0 => {
                        painter.circle_filled(pos2(m.left() + 4.0, cy), 2.5, ACCENT);
                    }
                    (None, None) => {
                        painter.circle_stroke(pos2(m.left() + 4.0, cy), 2.5, Stroke::new(1.0, TEXT_DIM));
                    }
                }
                let item_base = if li.task == Some(true) { Base { color: TEXT_DIM, ..base } } else { base };
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for b in &li.blocks {
                        block(ui, ctx, b, item_base, depth + 1);
                    }
                });
            });
        }
    });
}

fn checkbox(painter: &egui::Painter, min: egui::Pos2, done: bool) {
    let r = Rect::from_min_size(min, vec2(14.0, 14.0));
    if done {
        painter.rect_filled(r, 3, ACCENT);
        let stroke = Stroke::new(2.0, BG);
        let a = pos2(r.left() + 3.0, r.top() + 7.5);
        let b = pos2(r.left() + 6.0, r.top() + 10.5);
        let c = pos2(r.left() + 11.0, r.top() + 4.0);
        painter.line_segment([a, b], stroke);
        painter.line_segment([b, c], stroke);
    } else {
        painter.rect(r, 3, Color32::TRANSPARENT, Stroke::new(1.5, LINE_NUMBER), StrokeKind::Inside);
    }
}

fn quote(ui: &mut Ui, ctx: &mut Ctx, blocks: &[Block]) {
    let base = Base { color: TEXT_DIM, italic: true, ..BODY };
    let response = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(16.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for b in blocks {
                block(ui, ctx, b, base, 0);
            }
        });
    });
    let r = response.response.rect;
    ui.painter()
        .rect_filled(Rect::from_min_size(r.min, vec2(3.0, r.height())), 0, ACCENT);
}

fn code_block(ui: &mut Ui, lang: &str, text: &str) {
    let response = Frame::new()
        .fill(CODE_BLOCK_BG)
        .corner_radius(6)
        .inner_margin(Margin { left: 16, right: 16, top: 12, bottom: 12 })
        .show(ui, |ui| {
            let width = ui.available_width();
            ui.set_width(width);
            let mut job = LayoutJob::single_section(
                text.to_owned(),
                TextFormat {
                    font_id: mono_font(13.0),
                    color: TEXT_EDITOR,
                    line_height: Some(px(22.0)),
                    ..Default::default()
                },
            );
            job.wrap.max_width = width;
            job.wrap.break_anywhere = true;
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            let (r, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(r.min, galley, TEXT_EDITOR);
        });
    if !lang.is_empty() {
        let r = response.response.rect;
        ui.painter().text(
            pos2(r.right() - 12.0, r.top() + 8.0),
            Align2::RIGHT_TOP,
            lang,
            mono_font(10.0),
            TEXT_MUTED,
        );
    }
}

fn table(
    ui: &mut Ui,
    ctx: &mut Ctx,
    aligns: &[markdown::Align],
    head: &[Vec<Inline>],
    rows: &[Vec<Vec<Inline>>],
) {
    const PAD_X: f32 = 12.0;
    const PAD_Y: f32 = 9.0;
    const MIN_ROW: f32 = 34.0;
    let cols = head.len().max(rows.iter().map(Vec::len).max().unwrap_or(0));
    if cols == 0 {
        return;
    }
    let available = ui.available_width();
    let cell_base = Base { size: 13.0, ..BODY };

    let mut table_rows: Vec<(bool, &[Vec<Inline>])> = vec![(true, head)];
    table_rows.extend(rows.iter().map(|r| (false, r.as_slice())));

    // Natural column widths, then scaled so the table fills the pane.
    let mut natural = vec![48.0_f32; cols];
    for (is_head, row) in &table_rows {
        for (c, cell) in row.iter().enumerate().take(cols) {
            let (job, _) = inline_job(cell, cell_base, *is_head);
            let w = ui.fonts_mut(|f| f.layout_job(job)).size().x + 2.0 * PAD_X;
            natural[c] = natural[c].max(w);
        }
    }
    let total: f32 = natural.iter().sum();
    let widths: Vec<f32> = natural.iter().map(|w| w * available / total).collect();

    // Lay out every cell at its final width.
    let mut laid: Vec<LaidRow> = Vec::new();
    for (is_head, row) in &table_rows {
        let mut cells = Vec::new();
        let mut height = MIN_ROW;
        for (c, width) in widths.iter().enumerate() {
            let empty = Vec::new();
            let cell = row.get(c).unwrap_or(&empty);
            let (mut job, links) = inline_job(cell, cell_base, *is_head);
            job.wrap.max_width = (width - 2.0 * PAD_X).max(10.0);
            let galley = ui.fonts_mut(|f| f.layout_job(job));
            height = height.max(galley.size().y + 2.0 * PAD_Y);
            cells.push((galley, links));
        }
        laid.push(LaidRow { head: *is_head, cells, height });
    }

    let total_h: f32 = laid.iter().map(|r| r.height).sum::<f32>() + (laid.len() - 1) as f32;
    let (rect, response) = ui.allocate_exact_size(vec2(available, total_h), Sense::click());
    let painter = ui.painter().clone();
    let mut y = rect.top();
    for (row_index, LaidRow { head: is_head, cells, height }) in laid.iter().enumerate() {
        let row_rect = Rect::from_min_size(pos2(rect.left(), y), vec2(available, *height));
        if *is_head {
            painter.rect_filled(row_rect, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, CODE_BLOCK_BG);
        }
        let mut x = rect.left();
        for (c, (galley, links)) in cells.iter().enumerate() {
            let inner_w = widths[c] - 2.0 * PAD_X;
            let gx = match aligns.get(c).copied().unwrap_or(markdown::Align::Left) {
                markdown::Align::Left => x + PAD_X,
                markdown::Align::Center => x + PAD_X + (inner_w - galley.size().x) / 2.0,
                markdown::Align::Right => x + widths[c] - PAD_X - galley.size().x,
            };
            let origin = pos2(gx, row_rect.center().y - galley.size().y / 2.0);
            link_hits(ui, ctx, &response, galley, origin, links);
            painter.galley(origin, galley.clone(), PREVIEW_TEXT);
            x += widths[c];
        }
        y += height;
        if row_index + 1 < laid.len() {
            painter.hline(rect.x_range(), y + 0.5, Stroke::new(1.0, BORDER));
            y += 1.0;
        }
    }
    painter.rect(rect, 6, Color32::TRANSPARENT, Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, BORDER));
}

fn image(ui: &mut Ui, ctx: &mut Ctx, url: &str, alt: &str) {
    let label = if alt.is_empty() { url } else { alt };
    let path = if remote::is_remote(url) {
        match ctx.remote.get(url, ui.ctx()) {
            Status::Ready(path) => path,
            Status::Loading => {
                placeholder(ui, "Loading image…", url);
                return;
            }
            Status::Failed(reason) => {
                placeholder(ui, &format!("Couldn't load image: {label}"), url).on_hover_text(reason);
                return;
            }
        }
    } else {
        match markdown::local_image_path(url, ctx.doc_path) {
            Some(path) => path,
            None => {
                placeholder(ui, &format!("Can't show this image: {label}"), url)
                    .on_hover_text("Only http, https and local images are supported");
                return;
            }
        }
    };
    let supported = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| ["png", "jpg", "jpeg", "gif", "webp"].contains(&e.to_ascii_lowercase().as_str()));
    if !path.is_file() {
        placeholder(ui, &format!("Couldn't load image: {label}"), url);
        return;
    }
    if !supported {
        placeholder(ui, &format!("Can't show this image type: {label}"), url);
        return;
    }
    let uri = format!("file://{}", path.display());
    if !ctx.images.contains(&uri) {
        ctx.images.insert(uri.clone());
    }
    let width = ui.available_width();
    let img = egui::Image::new(uri).fit_to_original_size(1.0).max_width(width).corner_radius(6);
    match img.load_for_size(ui.ctx(), vec2(width, f32::INFINITY)) {
        Err(_) => {
            placeholder(ui, &format!("Couldn't load image: {label}"), url);
        }
        Ok(_) => {
            ui.add(img).on_hover_text(label);
        }
    }
}

/// The boxed placeholder for images that are loading or can't be shown
/// (design: Remote Loading / Remote Failed).
fn placeholder(ui: &mut Ui, message: &str, detail: &str) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(r, 6, PLACEHOLDER_BG, Stroke::new(1.0, BUTTON_BORDER), StrokeKind::Inside);
    let clipped = painter.with_clip_rect(r.shrink(8.0));
    clipped.text(pos2(r.center().x, r.center().y - 8.0), Align2::CENTER_CENTER, message, ui_font(12.0), TEXT_DIM);
    clipped.text(pos2(r.center().x, r.center().y + 9.0), Align2::CENTER_CENTER, detail, ui_font(11.0), TEXT_MUTED);
    response
}

fn footnote(ui: &mut Ui, ctx: &mut Ctx, f: &Footnote) {
    let base = Base { size: 12.0, color: TEXT_DIM, italic: false };
    // The back-link "↩" goes at the end of the note's last paragraph.
    let back = Inline::Text {
        text: " ↩".into(),
        style: markdown::Style { link: Some(format!("#{}", markdown::footnote_ref_anchor(f.number))), ..Default::default() },
    };
    let mut blocks = f.blocks.clone();
    match blocks.last_mut() {
        Some(Block::Paragraph(inlines)) => inlines.push(back),
        _ => blocks.push(Block::Paragraph(vec![back])),
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (m, _) = ui.allocate_exact_size(vec2(24.0, 20.0), Sense::hover());
        ui.painter().text(
            pos2(m.left(), m.center().y),
            Align2::LEFT_CENTER,
            format!("{}.", f.number),
            ui_font(12.0),
            TEXT_DIM,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for b in &blocks {
                block(ui, ctx, b, base, 1);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::tests::temp_dir;

    /// Opening file after file must not pile up their images (issue #32), but
    /// the open file's images stay loaded, also when it is edited.
    #[test]
    fn images_are_released_when_another_file_opens() {
        let dir = temp_dir();
        let open = |name: &str, size: u32| {
            image::RgbaImage::new(size, size).save(dir.join(format!("{name}.png"))).unwrap();
            let path = dir.join(format!("{name}.md"));
            std::fs::write(&path, format!("![]({name}.png)")).unwrap();
            Document::open(&path).unwrap()
        };
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        egui_extras::install_image_loaders(&ctx);
        let mut state = PreviewState::default();
        let loaded = || -> usize { ctx.loaders().image.lock().iter().map(|l| l.byte_size()).sum() };
        // Draws until `bytes` of decoded images are loaded, for at most 5 s.
        let mut draw = |doc: &Document, bytes: usize| {
            for _ in 0..500 {
                let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
                let raw = egui::RawInput { screen_rect: Some(rect), ..Default::default() };
                let mut output = ctx.run_ui(raw, |ui| {
                    show(ui, rect, &mut state, doc, None);
                });
                // No GPU here: drop the texture uploads on purpose.
                output.textures_delta.clear();
                if loaded() == bytes {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            loaded()
        };
        let mut first = open("first", 40);
        assert_eq!(draw(&first, 40 * 40 * 4), 40 * 40 * 4);
        first.text.push_str("\n\nedited");
        first.edited();
        assert_eq!(draw(&first, 40 * 40 * 4), 40 * 40 * 4);
        assert_eq!(draw(&open("second", 30), 30 * 30 * 4), 30 * 30 * 4);
        // And back again: it is loaded anew.
        assert_eq!(draw(&first, 40 * 40 * 4), 40 * 40 * 4);
    }

    /// Loads a PNG through the same `file://` loaders the preview uses, headless.
    #[test]
    fn local_png_loads_through_egui_loaders() {
        let path = std::fs::canonicalize("design/main-window.png").unwrap();
        let uri = format!("file://{}", path.display());
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut size = None;
        for _ in 0..200 {
            let mut output = ctx.run_ui(Default::default(), |ui| {
                if let Ok(egui::load::TexturePoll::Ready { texture }) =
                    ui.ctx().try_load_texture(&uri, Default::default(), Default::default())
                {
                    size = Some(texture.size);
                }
            });
            // No GPU here: drop the texture uploads on purpose.
            output.textures_delta.clear();
            if size.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(size, Some(egui::vec2(1280.0, 800.0)));
    }

    /// Scroll sync takes the blocks' places from the preview, so they have to be
    /// where the blocks are drawn, also with thousands of blocks that aren't
    /// drawn (FR-02).
    #[test]
    fn blocks_are_where_the_preview_says() {
        let path = temp_dir().join("places.md");
        let text: String = (0..11_000).map(|i| format!("## Part {i}\n\nSome words.\n\n- item\n\n")).collect();
        std::fs::write(&path, text).unwrap();
        let doc = Document::open(&path).unwrap();
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut state = PreviewState { text_size: BODY_SIZE, ..Default::default() };
        for offset in [None, Some(400_000.0), None, Some(1_200_000.0), None, Some(0.0), None] {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 700.0))),
                ..Default::default()
            };
            let mut view = None;
            let mut output = ctx.run_ui(raw, |ui| view = Some(show(ui, ui.max_rect(), &mut state, &doc, offset)));
            output.textures_delta.clear();
            let view = view.unwrap();
            let last = state.doc.item_count() - 1;
            let height = state.heights[last].unwrap_or_else(|| estimate(&item(&state.doc, last)));
            let end = view.blocks[last].1 + height + 40.0;
            assert!((end - view.content_end).abs() < 1.0, "the last block ends at {end}, the text at {}", view.content_end);
        }
    }
}
