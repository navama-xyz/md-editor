//! Path bar above the editor and preview (design 8a/8b): where the open file
//! is, from the folder root. Clicking a folder shows it in the Files tab.
//! At its right end, the Split | Editor | Preview switch (RD v0.4 FR-29).

use std::path::PathBuf;

use eframe::egui::{Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::MdEditorApp;
use crate::layout::View;
use crate::theme::*;

/// Same as the sidebar tabs, so their bottom borders form one line (design 9a).
pub const HEIGHT: f32 = 37.0;
const LEFT: f32 = 10.0;
/// Space on each side of a segment's text, inside its hover highlight.
const PAD: f32 = 6.0;
const SEGMENT_HEIGHT: f32 = 22.0;
/// Room kept after the file name for the unsaved dot.
const DOT_ROOM: f32 = 16.0;

/// One piece of the path; `folder` is set for clickable folders.
struct Segment {
    label: String,
    folder: Option<PathBuf>,
}

pub fn show(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 0, BG);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, BORDER));
    app.mark("path_bar", rect);
    let switch_left = view_switch(ui, app, rect);
    let crumbs = Rect::from_x_y_ranges(rect.left()..=(switch_left - 8.0).max(rect.left()), rect.y_range());

    let (Some(folder), Some(doc)) = (&app.folder, app.active_doc()) else {
        return;
    };
    let parts = folder.breadcrumb(&doc.path);
    let full_path = doc.path.display().to_string();
    let dirty = doc.is_dirty();

    let text_width = |text: &str| painter.layout_no_wrap(text.to_owned(), ui_font(12.0), TEXT).size().x;
    let sep_width = text_width("/");
    let segments = fit(&parts, crumbs.width() - LEFT * 2.0 - DOT_ROOM, |s| text_width(s) + PAD * 2.0, sep_width);

    let mid_y = rect.center().y;
    let mut x = rect.left() + LEFT;
    let mut reveal = None;
    let last = segments.len().saturating_sub(1);
    for (i, segment) in segments.iter().enumerate() {
        if i > 0 {
            painter.text(pos2(x, mid_y), Align2::LEFT_CENTER, "/", ui_font(12.0), LINE_NUMBER);
            x += sep_width;
        }
        let width = text_width(&segment.label) + PAD * 2.0;
        let r = Rect::from_min_size(pos2(x, mid_y - SEGMENT_HEIGHT / 2.0), vec2(width, SEGMENT_HEIGHT));
        // Keep the last pieces inside the bar if the window is very narrow.
        let clip = painter.with_clip_rect(crumbs);
        let color = match &segment.folder {
            Some(dir) => {
                let response = ui
                    .interact(r, ui.scope_id().with(("crumb", i)), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(format!("Show {} in Files", segment.label));
                if response.clicked() {
                    reveal = Some(dir.clone());
                }
                if response.hovered() {
                    clip.rect_filled(r, 4, ROW_ACTIVE);
                    TEXT
                } else {
                    TEXT_MUTED
                }
            }
            None if i == last => {
                ui.interact(r, ui.scope_id().with("crumb_file"), Sense::hover())
                    .on_hover_text(full_path.as_str());
                TEXT
            }
            None => TEXT_MUTED, // the "…" for folders that didn't fit
        };
        clip.text(pos2(r.left() + PAD, mid_y), Align2::LEFT_CENTER, &segment.label, ui_font(12.0), color);
        x = r.right();
    }
    if dirty {
        painter.circle_filled(pos2(x + 2.0 + 3.5, mid_y), 3.5, ACCENT);
    }
    if let Some(dir) = reveal {
        app.reveal_in_files(dir);
    }
}

/// The Split | Editor | Preview switch at the bar's right end (FR-29,
/// design 18a); returns its left edge.
fn view_switch(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) -> f32 {
    const PAD_X: f32 = 10.0;
    const OUTER: f32 = 2.0;
    const SEGMENT: f32 = 21.0;
    let painter = ui.painter().clone();
    let widths: Vec<f32> = View::ALL
        .iter()
        .map(|v| painter.layout_no_wrap(v.label().to_owned(), ui_font(11.0), TEXT).size().x + PAD_X * 2.0)
        .collect();
    let total = widths.iter().sum::<f32>() + OUTER * 2.0 + 2.0 * (widths.len() - 1) as f32;
    let outer = Rect::from_min_size(
        pos2(rect.right() - 12.0 - total, rect.center().y - (SEGMENT + OUTER * 2.0) / 2.0),
        vec2(total, SEGMENT + OUTER * 2.0),
    );
    painter.rect(outer, 5, PANEL, Stroke::new(1.0, BORDER), StrokeKind::Inside);
    let mut x = outer.left() + OUTER;
    let mut chosen = None;
    for (i, (view, width)) in View::ALL.iter().zip(&widths).enumerate() {
        let r = Rect::from_min_size(pos2(x, outer.top() + OUTER), vec2(*width, SEGMENT));
        app.mark(["view_split", "view_editor", "view_preview"][i], r);
        let response = ui
            .interact(r, ui.scope_id().with(("view", i)), Sense::click())
            .on_hover_text(format!("{} (Ctrl+Alt+{})", view.label(), i + 1));
        let active = app.layout.saved.view == *view;
        if active {
            painter.rect_filled(r, 3, BORDER);
        }
        let color = if active {
            TEXT
        } else if response.hovered() {
            TEXT_DIM
        } else {
            TEXT_MUTED
        };
        painter.text(r.center(), Align2::CENTER_CENTER, view.label(), ui_font(11.0), color);
        if response.clicked() {
            chosen = Some(*view);
        }
        x += width + 2.0;
    }
    if let Some(view) = chosen {
        app.set_view(view);
    }
    outer.left()
}

/// The segments to draw in `max_width`: leading folders give way to a "…"
/// until the rest fits. The file name is always kept.
fn fit(
    parts: &[(String, PathBuf)],
    max_width: f32,
    segment_width: impl Fn(&str) -> f32,
    sep_width: f32,
) -> Vec<Segment> {
    let Some(((file, _), folders)) = parts.split_last() else {
        return Vec::new();
    };
    let file_segment = || Segment { label: file.clone(), folder: None };
    for skip in 0..=folders.len() {
        let mut segments: Vec<Segment> = Vec::new();
        if skip > 0 {
            segments.push(Segment { label: "…".into(), folder: None });
        }
        segments.extend(
            folders[skip..]
                .iter()
                .map(|(name, dir)| Segment { label: name.clone(), folder: Some(dir.clone()) }),
        );
        segments.push(file_segment());
        let width: f32 = segments.iter().map(|s| segment_width(&s.label)).sum::<f32>()
            + sep_width * (segments.len() - 1) as f32;
        if width <= max_width || skip == folders.len() {
            return segments;
        }
    }
    vec![file_segment()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(names: &[&str]) -> Vec<(String, PathBuf)> {
        let mut path = PathBuf::from("/");
        names
            .iter()
            .map(|n| {
                path.push(n);
                (n.to_string(), path.clone())
            })
            .collect()
    }

    fn labels(segments: &[Segment]) -> Vec<&str> {
        segments.iter().map(|s| s.label.as_str()).collect()
    }

    // Each character counts 1, separators 1.
    fn width(s: &str) -> f32 {
        s.chars().count() as f32
    }

    #[test]
    fn everything_fits() {
        let p = parts(&["notes", "docs", "guide.md"]);
        let s = fit(&p, 100.0, width, 1.0);
        assert_eq!(labels(&s), ["notes", "docs", "guide.md"]);
        assert_eq!(s[1].folder, Some(PathBuf::from("/notes/docs")));
        assert_eq!(s[2].folder, None);
    }

    #[test]
    fn leading_folders_give_way() {
        let p = parts(&["notes", "projects", "docs", "guide.md"]);
        // notes/projects/docs/guide.md = 5+8+4+8 + 3 = 28; …/docs/guide.md = 1+4+8 + 2 = 15
        assert_eq!(labels(&fit(&p, 20.0, width, 1.0)), ["…", "docs", "guide.md"]);
        assert_eq!(labels(&fit(&p, 5.0, width, 1.0)), ["…", "guide.md"]);
    }
}
