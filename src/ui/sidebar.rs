//! Left sidebar with Files / Outline tabs.

use std::path::PathBuf;

use eframe::egui::{
    self, Align2, Frame, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, pos2, vec2,
};

use crate::app::{MdEditorApp, SidebarTab};
use crate::theme::*;

const ROW_HEIGHT: f32 = 26.0;
const TABS_HEIGHT: f32 = 37.0;

enum Click {
    Toggle(PathBuf),
    Open(PathBuf),
}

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
            ui.scope_builder(UiBuilder::new().max_rect(body).id_salt("sidebar_body"), |ui| {
                match app.sidebar_tab {
                    SidebarTab::Files => files(ui, app, body),
                    SidebarTab::Outline => message(ui, body, "Outline comes in a later phase."),
                }
            });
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

/// Draws tab labels with 1px letter spacing.
fn draw_spaced(painter: &egui::Painter, left_center: Pos2, text: &str, color: egui::Color32) {
    let mut x = left_center.x;
    for ch in text.chars() {
        let r = painter.text(pos2(x, left_center.y), Align2::LEFT_CENTER, ch, ui_strong_font(11.0), color);
        x = r.right() + 1.0;
    }
}

fn message(ui: &Ui, body: Rect, text: &str) {
    ui.painter().text(
        pos2(body.left() + 16.0, body.top() + 20.0),
        Align2::LEFT_CENTER,
        text,
        ui_font(13.0),
        TEXT_DIM,
    );
}

fn files(ui: &mut Ui, app: &mut MdEditorApp, body: Rect) {
    let Some(folder) = app.folder.as_mut() else {
        message(ui, body, "No folder open");
        return;
    };
    let rows = folder.rows();
    let active_path = app.active_doc().map(|d| d.path.clone());
    let mut click = None;

    egui::ScrollArea::vertical()
        .id_salt("file_tree")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(7.0);
            let width = body.width() - 1.0;
            for row in &rows {
                let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
                let entry = &row.entry;
                let painter = ui.painter();
                let active = !entry.is_dir && active_path.as_ref() == Some(&entry.path);
                if active {
                    painter.rect_filled(rect, 0, ROW_ACTIVE);
                    painter.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, ROW_HEIGHT)), 0, ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(rect, 0, ACTIVE_LINE);
                }

                let indent = rect.left() + 16.0 + row.depth as f32 * 16.0;
                let mid_y = rect.center().y;
                if entry.is_dir {
                    chevron(painter, pos2(indent + 3.0, mid_y), row.expanded);
                }
                let (font, color) = if row.depth == 0 {
                    (ui_strong_font(13.0), TEXT)
                } else if active {
                    (ui_font(13.0), TEXT)
                } else {
                    (ui_font(13.0), TEXT_DIM)
                };
                let text_right = rect.right() - 24.0;
                let name = painter.layout(entry.name.clone(), font, color, f32::INFINITY);
                let truncated = indent + 12.0 + name.size().x > text_right;
                let clip = Rect::from_x_y_ranges((indent + 12.0)..=text_right, rect.y_range());
                painter.with_clip_rect(clip).galley(
                    pos2(indent + 12.0, mid_y - name.size().y / 2.0),
                    name,
                    color,
                );
                if !entry.is_dir && app.is_dirty(&entry.path) {
                    painter.circle_filled(pos2(rect.right() - 18.0, mid_y), 3.5, ACCENT);
                }

                // Long names are cut at the row's edge; show them in full on hover.
                let response = if truncated {
                    response.on_hover_text_at_pointer(entry.name.as_str())
                } else {
                    response
                };
                if response.clicked() {
                    click = Some(if entry.is_dir {
                        Click::Toggle(entry.path.clone())
                    } else {
                        Click::Open(entry.path.clone())
                    });
                }
            }
        });

    match click {
        Some(Click::Toggle(path)) => {
            if let Some(folder) = app.folder.as_mut() {
                folder.toggle(&path);
            }
        }
        Some(Click::Open(path)) => app.open_file(&path),
        None => {}
    }
}

fn chevron(painter: &egui::Painter, center: Pos2, open: bool) {
    let points = if open {
        vec![
            pos2(center.x - 3.0, center.y - 1.5),
            pos2(center.x + 3.0, center.y - 1.5),
            pos2(center.x, center.y + 2.0),
        ]
    } else {
        vec![
            pos2(center.x - 1.5, center.y - 3.0),
            pos2(center.x + 2.0, center.y),
            pos2(center.x - 1.5, center.y + 3.0),
        ]
    };
    painter.add(Shape::convex_polygon(points, TEXT_DIM, Stroke::NONE));
}
