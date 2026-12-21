//! Left sidebar with Files / Outline tabs.

use eframe::egui::{self, Align2, Frame, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::app::{MdEditorApp, SidebarTab};
use crate::theme::*;

const ROW_HEIGHT: f32 = 26.0;
const TABS_HEIGHT: f32 = 37.0;

enum Entry {
    Folder { depth: usize, name: &'static str, open: bool },
    File { depth: usize, name: &'static str },
}

/// Placeholder tree until real folder browsing is built (FR-05).
const SAMPLE_TREE: &[Entry] = &[
    Entry::Folder { depth: 0, name: "my-notes", open: true },
    Entry::Folder { depth: 1, name: "assets", open: false },
    Entry::Folder { depth: 1, name: "docs", open: true },
    Entry::File { depth: 2, name: "guide.md" },
    Entry::File { depth: 2, name: "notes.md" },
    Entry::File { depth: 1, name: "README.md" },
    Entry::File { depth: 1, name: "CHANGELOG.md" },
];

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::Panel::left("sidebar")
        .exact_size(SIDEBAR_WIDTH)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(PANEL))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            tabs(ui, app, rect);
            let body = Rect::from_min_max(pos2(rect.left(), rect.top() + TABS_HEIGHT), rect.max);
            match app.sidebar_tab {
                SidebarTab::Files => files(ui, app, body),
                SidebarTab::Outline => outline_placeholder(ui, body),
            }
            ui.painter()
                .vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, BORDER));
        });
}

fn tabs(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) {
    let painter = ui.painter().clone();
    let mut x = rect.left() + 16.0;
    for (tab, label) in [(SidebarTab::Files, "FILES"), (SidebarTab::Outline, "OUTLINE")] {
        let active = app.sidebar_tab == tab;
        let galley = painter.layout_no_wrap(label.to_owned(), ui_strong_font(11.0), TEXT);
        let width = galley.size().x + label.len() as f32; // ~1px letter spacing
        let hit = Rect::from_min_size(pos2(x, rect.top()), vec2(width, TABS_HEIGHT));
        let response = ui.interact(hit, ui.scope_id().with(label), Sense::click());
        if response.clicked() {
            app.sidebar_tab = tab;
        }
        let color = if active {
            TEXT
        } else if response.hovered() {
            TEXT_DIM
        } else {
            TEXT_MUTED
        };
        draw_spaced(&painter, pos2(x, rect.top() + 21.0), label, color);
        if active {
            painter.rect_filled(
                Rect::from_min_size(pos2(x, rect.top() + 34.0), vec2(width, 2.0)),
                0,
                ACCENT,
            );
        }
        x += width + 20.0;
    }
    painter.hline(rect.x_range(), rect.top() + TABS_HEIGHT - 0.5, Stroke::new(1.0, BORDER));
}

/// Draws small caps-style tab labels with 1px letter spacing.
fn draw_spaced(painter: &egui::Painter, left_center: Pos2, text: &str, color: egui::Color32) {
    let mut x = left_center.x;
    for ch in text.chars() {
        let r = painter.text(
            pos2(x, left_center.y),
            Align2::LEFT_CENTER,
            ch,
            ui_strong_font(11.0),
            color,
        );
        x = r.right() + 1.0;
    }
}

fn files(ui: &mut Ui, app: &MdEditorApp, body: Rect) {
    let painter = ui.painter().clone();
    let mut y = body.top() + 7.0;
    for (i, entry) in SAMPLE_TREE.iter().enumerate() {
        let row = Rect::from_min_size(pos2(body.left(), y), vec2(body.width() - 1.0, ROW_HEIGHT));
        let response = ui.interact(row, ui.scope_id().with(("tree", i)), Sense::click());
        let (depth, name, is_folder, open) = match entry {
            Entry::Folder { depth, name, open } => (*depth, *name, true, *open),
            Entry::File { depth, name } => (*depth, *name, false, false),
        };
        let active = !is_folder && name == app.file_name;
        if active {
            painter.rect_filled(row, 0, ROW_ACTIVE);
            painter.rect_filled(Rect::from_min_size(row.min, vec2(2.0, ROW_HEIGHT)), 0, ACCENT);
        } else if response.hovered() {
            painter.rect_filled(row, 0, ACTIVE_LINE);
        }

        let indent = row.left() + 16.0 + depth as f32 * 16.0;
        let mid_y = row.center().y;
        if is_folder {
            chevron(&painter, pos2(indent + 3.0, mid_y), open);
        }
        let (font, color) = match (depth, is_folder, active) {
            (0, true, _) => (ui_strong_font(13.0), TEXT),
            (_, _, true) => (ui_font(13.0), TEXT),
            _ => (ui_font(13.0), TEXT_DIM),
        };
        painter.text(pos2(indent + 12.0, mid_y), Align2::LEFT_CENTER, name, font, color);
        y += ROW_HEIGHT;
    }
}

fn chevron(painter: &egui::Painter, center: Pos2, open: bool) {
    let points = if open {
        vec![pos2(center.x - 3.0, center.y - 1.5), pos2(center.x + 3.0, center.y - 1.5), pos2(center.x, center.y + 2.0)]
    } else {
        vec![pos2(center.x - 1.5, center.y - 3.0), pos2(center.x + 2.0, center.y), pos2(center.x - 1.5, center.y + 3.0)]
    };
    painter.add(Shape::convex_polygon(points, TEXT_DIM, Stroke::NONE));
}

fn outline_placeholder(ui: &mut Ui, body: Rect) {
    ui.painter().text(
        pos2(body.left() + 16.0, body.top() + 20.0),
        Align2::LEFT_CENTER,
        "Outline comes in a later phase.",
        ui_font(12.0),
        TEXT_MUTED,
    );
}
