//! Top bar: logo, app name, current file path, formatting toolbar, Recent menu, export button.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Painter, Rect, Sense, Stroke, Ui, pos2,
    text::LayoutJob, vec2,
};

use crate::app::MdEditorApp;
use crate::session;
use crate::theme::{self, *};

enum Tool {
    Button {
        label: &'static str,
        tip: &'static str,
        width: f32,
        style: Glyph,
    },
    Separator,
}

#[derive(Clone, Copy)]
enum Glyph {
    Bold,
    Italic,
    Regular,
    Mono,
}

/// Formatting buttons. They have no action yet: editing commands come in a later phase.
const TOOLBAR: &[Tool] = &[
    Tool::Button { label: "H", tip: "Heading", width: 28.0, style: Glyph::Bold },
    Tool::Button { label: "B", tip: "Bold", width: 28.0, style: Glyph::Bold },
    Tool::Button { label: "I", tip: "Italic", width: 28.0, style: Glyph::Italic },
    Tool::Button { label: "S", tip: "Strikethrough", width: 28.0, style: Glyph::Regular },
    Tool::Separator,
    Tool::Button { label: "•", tip: "Bullet list", width: 28.0, style: Glyph::Bold },
    Tool::Button { label: "1.", tip: "Numbered list", width: 28.0, style: Glyph::Regular },
    Tool::Button { label: "[x]", tip: "Task list", width: 32.0, style: Glyph::Mono },
    Tool::Separator,
    Tool::Button { label: "</>", tip: "Code", width: 32.0, style: Glyph::Mono },
    Tool::Button { label: "[]()", tip: "Link", width: 36.0, style: Glyph::Mono },
    Tool::Button { label: "![]", tip: "Image", width: 32.0, style: Glyph::Mono },
];

/// Where the toolbar starts when there is room (design), from the bar's left edge.
const TOOLBAR_LEFT: f32 = 400.0;
/// Where the file path starts, and the least room it keeps before the toolbar.
const PATH_LEFT: f32 = 152.0;
const PATH_MIN: f32 = 160.0;
const GAP: f32 = 16.0;
const BUTTON_GAP: f32 = 4.0;
const SEPARATOR_WIDTH: f32 = 9.0;

/// Width of the first `groups` toolbar groups, separators included.
fn toolbar_width(groups: usize) -> f32 {
    TOOLBAR
        .split(|t| matches!(t, Tool::Separator))
        .take(groups)
        .enumerate()
        .map(|(i, group)| {
            let buttons: f32 = group
                .iter()
                .map(|t| match t {
                    Tool::Button { width, .. } => width + BUTTON_GAP,
                    Tool::Separator => 0.0,
                })
                .sum();
            buttons + if i > 0 { SEPARATOR_WIDTH } else { 0.0 }
        })
        .sum::<f32>()
        - if groups > 0 { BUTTON_GAP } else { 0.0 }
}

/// Toolbar left edge and how many groups fit between the file path's minimum
/// room and `max_right`. It sits at its design position when there is room,
/// moves left when the window narrows, then drops groups from the right.
fn toolbar_layout(bar_left: f32, max_right: f32) -> (f32, usize) {
    let min_left = bar_left + PATH_LEFT + PATH_MIN + GAP;
    let groups = TOOLBAR.split(|t| matches!(t, Tool::Separator)).count();
    let shown = (0..=groups).rev().find(|&g| min_left + toolbar_width(g) <= max_right).unwrap_or(0);
    let x = (bar_left + TOOLBAR_LEFT).min(max_right - toolbar_width(shown)).max(min_left);
    (x, shown)
}

/// The breadcrumb as (muted prefix, file name), dropping leading folders as
/// "… / " until it fits in `max_width`. The file name itself is never dropped.
fn fit_breadcrumb(ui: &Ui, parts: &[String], max_width: f32) -> (String, String) {
    let (file, folders) = parts.split_last().map_or((String::new(), &[][..]), |(f, rest)| (f.clone(), rest));
    let width = |text: &str| ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), ui_font(13.0), TEXT).size().x);
    let file_width = width(&file);
    for skip in 0..=folders.len() {
        let mut prefix = if skip > 0 { "… / ".to_owned() } else { String::new() };
        for part in &folders[skip..] {
            prefix.push_str(part);
            prefix.push_str(" / ");
        }
        if skip == folders.len() || width(&prefix) + file_width <= max_width {
            return (prefix, file);
        }
    }
    (String::new(), file)
}

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::Panel::top("top_bar")
        .exact_size(TOP_BAR_HEIGHT)
        .show_separator_line(false)
        .frame(Frame::new().fill(PANEL))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let painter = ui.painter().clone();
            let mid_y = rect.center().y;

            // Logo
            let logo = Rect::from_min_size(pos2(rect.left() + 16.0, mid_y - 12.0), vec2(24.0, 24.0));
            painter.rect_filled(logo, 6, ACCENT);
            painter.text(logo.center(), Align2::CENTER_CENTER, "M↓", ui_strong_font(11.0), BG);

            painter.text(
                pos2(rect.left() + 50.0, mid_y),
                Align2::LEFT_CENTER,
                "md-editor",
                ui_strong_font(14.0),
                TEXT,
            );
            painter.vline(rect.left() + 136.5, (mid_y - 10.0)..=(mid_y + 10.0), Stroke::new(1.0, BORDER));

            // Right-hand buttons are fixed; the toolbar fits in what is left (see `toolbar_layout`).
            let export = Rect::from_min_size(pos2(rect.right() - 124.0, mid_y - 14.0), vec2(108.0, 28.0));
            let recent = Rect::from_min_size(pos2(export.left() - 96.0, mid_y - 14.0), vec2(84.0, 28.0));
            let (toolbar_x, shown) = toolbar_layout(rect.left(), recent.left() - GAP);
            let path_right = if shown > 0 { toolbar_x - GAP } else { recent.left() - GAP };

            // Current file path: folder / sub / file.md, then a dot when unsaved.
            if let (Some(folder), Some(doc)) = (&app.folder, app.active_doc()) {
                let parts = folder.breadcrumb(&doc.path);
                let left = rect.left() + PATH_LEFT;
                // Room for the dot after the file name.
                let max_width = path_right - left - 16.0;
                let (prefix, file) = fit_breadcrumb(ui, &parts, max_width);
                let clip = painter.with_clip_rect(Rect::from_x_y_ranges(left..=path_right, rect.y_range()));
                let x = clip.text(pos2(left, mid_y), Align2::LEFT_CENTER, prefix, ui_font(13.0), TEXT_MUTED).right();
                let file_rect = clip.text(pos2(x, mid_y), Align2::LEFT_CENTER, file, ui_font(13.0), TEXT);
                if doc.is_dirty() {
                    clip.circle_filled(pos2(file_rect.right() + 9.0, mid_y), 3.5, ACCENT);
                }
            }
            // Toolbar and export only make sense with a file open.
            let enabled = app.active_doc().is_some();
            let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.35) };

            // Formatting toolbar: the first `shown` groups.
            let mut x = toolbar_x;
            for (i, group) in TOOLBAR.split(|t| matches!(t, Tool::Separator)).take(shown).enumerate() {
                if i > 0 {
                    painter.vline(x + 2.5, (mid_y - 8.0)..=(mid_y + 8.0), Stroke::new(1.0, BORDER));
                    x += SEPARATOR_WIDTH;
                }
                for tool in group {
                    let Tool::Button { label, tip, width, style } = tool else { continue };
                    let r = Rect::from_min_size(pos2(x, mid_y - 14.0), vec2(*width, 28.0));
                    let sense = if enabled { Sense::click() } else { Sense::hover() };
                    let response = ui
                        .interact(r, ui.scope_id().with(("tool", *label)), sense)
                        .on_hover_text(*tip);
                    let color = if enabled && response.hovered() {
                        painter.rect_filled(r, 4, ROW_ACTIVE);
                        TEXT
                    } else {
                        TEXT_DIM
                    };
                    draw_glyph(ui, &painter, r, label, *style, dim(color));
                    x += width + BUTTON_GAP;
                }
            }

            // Export button (action comes with the DOCX export phase)
            let sense = if enabled { Sense::click() } else { Sense::hover() };
            let response = ui
                .interact(export, ui.scope_id().with("export"), sense)
                .on_hover_text("Export to DOCX");
            let fill = if enabled && response.hovered() { ROW_ACTIVE } else { Color32::TRANSPARENT };
            painter.rect(
                export,
                CornerRadius::same(6),
                fill,
                Stroke::new(1.0, dim(BUTTON_BORDER)),
                egui::StrokeKind::Inside,
            );
            painter.text(export.center(), Align2::CENTER_CENTER, "Export DOCX", ui_font(12.0), dim(TEXT));

            // Recent files button; always active (design 6a/6b).
            let button = recent;
            let response = ui
                .interact(button, ui.scope_id().with("recent"), Sense::click())
                .on_hover_text("Recent files");
            let fill = if app.recent_open || response.hovered() { ROW_ACTIVE } else { Color32::TRANSPARENT };
            painter.rect(button, CornerRadius::same(6), fill, Stroke::new(1.0, BUTTON_BORDER), egui::StrokeKind::Inside);
            painter.text(pos2(button.left() + 15.0, mid_y), Align2::LEFT_CENTER, "Recent", ui_font(12.0), TEXT);
            chevron(&painter, pos2(button.right() - 19.0, mid_y), app.recent_open);
            if response.clicked() {
                app.recent_open = !app.recent_open;
            }
            if app.recent_open {
                recent_menu(ui, app, button, response.id);
            }

            painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, BORDER));
        });
}

fn draw_glyph(ui: &Ui, painter: &Painter, rect: Rect, label: &str, style: Glyph, color: Color32) {
    let (font, italics): (FontId, bool) = match style {
        Glyph::Bold => (theme::ui_strong_font(13.0), false),
        Glyph::Italic => (theme::ui_font(13.0), true),
        Glyph::Regular => (theme::ui_font(13.0), false),
        Glyph::Mono => (theme::mono_font(11.0), false),
    };
    let mut job = LayoutJob::default();
    job.append(
        label,
        0.0,
        egui::TextFormat { font_id: font, color, italics, ..Default::default() },
    );
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, color);
}

/// A small open chevron: pointing down, or up while the menu is open.
fn chevron(painter: &Painter, center: egui::Pos2, up: bool) {
    let dy = if up { -2.0 } else { 2.0 };
    let points = vec![
        pos2(center.x - 4.0, center.y - dy),
        pos2(center.x, center.y + dy),
        pos2(center.x + 4.0, center.y - dy),
    ];
    painter.add(egui::Shape::line(points, Stroke::new(1.5, TEXT_DIM)));
}

const MENU_WIDTH: f32 = 380.0;
const MENU_ROW: f32 = 40.0;

/// The Recent dropdown under `button` (design 6b). Closes on a choice,
/// a click outside it or Escape.
fn recent_menu(ui: &Ui, app: &mut MdEditorApp, button: Rect, button_id: egui::Id) {
    let ctx = ui.ctx().clone();
    let current = app.active_doc().map(|d| d.path.clone());
    let pos = pos2(button.right() - MENU_WIDTH, button.bottom() + 4.0);
    let mut chosen = None;
    let area = egui::Area::new(egui::Id::unique("recent_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(&ctx, |ui| {
            Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(8)
                .inner_margin(4)
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(102) })
                .show(ui, |ui| {
                    ui.set_width(MENU_WIDTH - 8.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let (header, _) = ui.allocate_exact_size(vec2(MENU_WIDTH - 8.0, 28.0), Sense::hover());
                    ui.painter().text(
                        pos2(header.left() + 12.0, header.center().y),
                        Align2::LEFT_CENTER,
                        "RECENT FILES",
                        ui_strong_font(11.0),
                        TEXT_MUTED,
                    );
                    if app.recent.is_empty() {
                        let (r, _) = ui.allocate_exact_size(vec2(MENU_WIDTH - 8.0, MENU_ROW), Sense::hover());
                        ui.painter().text(
                            pos2(r.left() + 12.0, r.center().y),
                            Align2::LEFT_CENTER,
                            "No recent files yet",
                            ui_font(13.0),
                            TEXT_MUTED,
                        );
                    }
                    for entry in &app.recent {
                        let (r, response) = ui.allocate_exact_size(vec2(MENU_WIDTH - 8.0, MENU_ROW), Sense::click());
                        let response = response
                            .on_hover_text(entry.file.display().to_string())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        let painter = ui.painter().with_clip_rect(r);
                        if response.hovered() {
                            painter.rect_filled(r, 6, ROW_ACTIVE);
                        }
                        let is_current = current.as_ref() == Some(&entry.file);
                        let name = entry.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let (font, color) = if is_current { (ui_strong_font(13.0), ACCENT) } else { (ui_font(13.0), TEXT) };
                        painter.text(pos2(r.left() + 12.0, r.top() + 13.0), Align2::LEFT_CENTER, name, font, color);
                        let folder = entry.file.parent().map(session::tilde).unwrap_or_default();
                        painter.text(pos2(r.left() + 12.0, r.top() + 28.0), Align2::LEFT_CENTER, folder, ui_font(11.0), TEXT_MUTED);
                        if response.clicked() {
                            chosen = Some(entry.clone());
                        }
                    }
                });
        });
    if let Some(entry) = chosen {
        app.open_recent(entry, &ctx);
        return;
    }
    // A click anywhere else closes the menu (the button toggles it itself).
    let clicked_outside = ctx.input(|i| i.pointer.any_click())
        && !area.response.hovered()
        && !ctx.is_being_dragged(button_id)
        && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !button.contains(p) && !area.response.rect.contains(p));
    if clicked_outside {
        app.recent_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_keeps_design_position_when_wide() {
        // 1280 px window: Recent starts at 1060.
        let (x, shown) = toolbar_layout(0.0, 1060.0 - GAP);
        assert_eq!((x, shown), (TOOLBAR_LEFT, 3));
    }

    #[test]
    fn toolbar_moves_left_then_drops_groups() {
        let full = toolbar_width(3);
        let min_left = PATH_LEFT + PATH_MIN + GAP;
        // Just enough room for everything: shifted left, all groups shown.
        let (x, shown) = toolbar_layout(0.0, min_left + full);
        assert_eq!((x, shown), (min_left, 3));
        // 800 px window (minimum size): not everything fits, nothing overlaps.
        let max_right = 800.0 - 220.0 - GAP;
        let (x, shown) = toolbar_layout(0.0, max_right);
        assert!(shown < 3 && shown > 0);
        assert!(x >= min_left && x + toolbar_width(shown) <= max_right);
        // No room at all.
        assert_eq!(toolbar_layout(0.0, min_left + 10.0).1, 0);
    }
}
