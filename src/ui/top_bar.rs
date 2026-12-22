//! Top bar: ☰ menu (open, recent, export), logo, app name and the formatting toolbar.
//! The file path is in the path bar above the editor (`path_bar`).

use eframe::egui::{
    self, Align2, Color32, FontId, Frame, Painter, Rect, Sense, Stroke, Ui, pos2,
    text::LayoutJob, vec2,
};

use crate::app::MdEditorApp;
use crate::editing::{Format, ListKind};
use crate::session::{self, Recent};
use crate::theme::{self, *};

enum Tool {
    Button {
        label: &'static str,
        tip: &'static str,
        width: f32,
        style: Glyph,
        format: Format,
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

/// Formatting buttons (FR-17); the tooltips name their shortcuts (FR-19).
const TOOLBAR: &[Tool] = &[
    Tool::Button { label: "H", tip: "Heading (Ctrl+1…6, Ctrl+0 to remove)", width: 28.0, style: Glyph::Bold, format: Format::CycleHeading },
    Tool::Button { label: "B", tip: "Bold (Ctrl+B)", width: 28.0, style: Glyph::Bold, format: Format::Bold },
    Tool::Button { label: "I", tip: "Italic (Ctrl+I)", width: 28.0, style: Glyph::Italic, format: Format::Italic },
    Tool::Button { label: "S", tip: "Strikethrough (Ctrl+Shift+X)", width: 28.0, style: Glyph::Regular, format: Format::Strike },
    Tool::Separator,
    Tool::Button { label: "•", tip: "Bullet list (Ctrl+Shift+8)", width: 28.0, style: Glyph::Bold, format: Format::List(ListKind::Bullet) },
    Tool::Button { label: "1.", tip: "Numbered list (Ctrl+Shift+7)", width: 28.0, style: Glyph::Regular, format: Format::List(ListKind::Numbered) },
    Tool::Button { label: "[ ]", tip: "Task list, unchecked (Ctrl+Shift+9)", width: 32.0, style: Glyph::Mono, format: Format::List(ListKind::Task { checked: false }) },
    Tool::Button { label: "[x]", tip: "Task list, checked (Ctrl+Shift+0)", width: 32.0, style: Glyph::Mono, format: Format::List(ListKind::Task { checked: true }) },
    Tool::Separator,
    Tool::Button { label: "</>", tip: "Code (Ctrl+E)", width: 32.0, style: Glyph::Mono, format: Format::Code },
    Tool::Button { label: "[]()", tip: "Link (Ctrl+K)", width: 36.0, style: Glyph::Mono, format: Format::Link },
    Tool::Button { label: "![]", tip: "Image", width: 32.0, style: Glyph::Mono, format: Format::Image },
];

/// Where the toolbar starts, from the bar's left edge: just past the divider
/// on the sidebar's edge (design 9a).
const TOOLBAR_LEFT: f32 = SIDEBAR_WIDTH + 16.0;
/// Room kept on the right for the search button.
const SEARCH_ROOM: f32 = 12.0 + 28.0 + GAP;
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

/// Toolbar left edge and how many groups fit before `max_right`: in a narrow
/// window, whole groups are dropped from the right.
fn toolbar_layout(bar_left: f32, max_right: f32) -> (f32, usize) {
    let x = bar_left + TOOLBAR_LEFT;
    let groups = TOOLBAR.split(|t| matches!(t, Tool::Separator)).count();
    let shown = (0..=groups).rev().find(|&g| x + toolbar_width(g) <= max_right).unwrap_or(0);
    (x, shown)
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

            // ☰ menu button (design 8a/8c)
            let menu_button = Rect::from_min_size(pos2(rect.left() + 12.0, mid_y - 14.0), vec2(28.0, 28.0));
            let response = ui
                .interact(menu_button, ui.scope_id().with("menu"), Sense::click())
                .on_hover_text("Menu");
            let lit = app.menu_open || response.hovered();
            if lit {
                painter.rect_filled(menu_button, 6, ROW_ACTIVE);
            }
            for dy in [-4.25, 0.0, 4.25] {
                let line = Rect::from_center_size(menu_button.center() + vec2(0.0, dy), vec2(12.0, 1.5));
                painter.rect_filled(line, 1, if lit { TEXT } else { TEXT_DIM });
            }
            if response.clicked() {
                app.menu_open = !app.menu_open;
                ui.ctx().data_mut(|d| d.insert_temp(submenu_id(), false));
            }

            // Logo
            let logo = Rect::from_min_size(pos2(rect.left() + 52.0, mid_y - 12.0), vec2(24.0, 24.0));
            painter.rect_filled(logo, 6, ACCENT);
            painter.text(logo.center(), Align2::CENTER_CENTER, "M↓", ui_strong_font(11.0), BG);
            painter.text(
                pos2(rect.left() + 86.0, mid_y),
                Align2::LEFT_CENTER,
                "md-editor",
                ui_strong_font(14.0),
                TEXT,
            );
            // On the sidebar's edge, full height, so it continues the sidebar border.
            painter.vline(rect.left() + SIDEBAR_WIDTH - 0.5, rect.y_range(), Stroke::new(1.0, BORDER));

            let (toolbar_x, shown) = toolbar_layout(rect.left(), rect.right() - SEARCH_ROOM);

            // The toolbar only makes sense with a file open.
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
                    let Tool::Button { label, tip, width, style, format } = tool else { continue };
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
                    if response.clicked() {
                        app.format(*format, ui.ctx());
                    }
                    x += width + BUTTON_GAP;
                }
            }

            // Search button (design 9a): opens and closes the find bar.
            let search = Rect::from_min_size(pos2(rect.right() - 40.0, mid_y - 14.0), vec2(28.0, 28.0));
            let sense = if enabled { Sense::click() } else { Sense::hover() };
            let response = ui
                .interact(search, ui.scope_id().with("search"), sense)
                .on_hover_text("Find (Ctrl+F)");
            let lit = enabled && (app.find.open || response.hovered());
            if lit {
                painter.rect_filled(search, 6, ROW_ACTIVE);
            }
            let color = if !enabled { TEXT_DIM.gamma_multiply(0.35) } else if lit { TEXT } else { TEXT_DIM };
            let lens = search.center() + vec2(-1.5, -1.5);
            painter.circle_stroke(lens, 4.5, Stroke::new(1.5, color));
            painter.line_segment([lens + vec2(3.3, 3.3), lens + vec2(6.5, 6.5)], Stroke::new(1.5, color));
            if response.clicked() {
                app.toggle_find();
            }

            if app.menu_open {
                main_menu(ui, app, menu_button);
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

const MENU_WIDTH: f32 = 260.0;
const MENU_ITEM: f32 = 32.0;
const SUBMENU_WIDTH: f32 = 340.0;
const RECENT_ROW: f32 = 40.0;

/// Whether the Recent side menu is open, kept between frames.
fn submenu_id() -> egui::Id {
    egui::Id::unique("menu_recent_open")
}

enum MenuAction {
    OpenFile,
    OpenFolder,
    Recent(Recent),
    Find,
    Replace,
    Export,
    Settings,
}

fn menu_frame() -> Frame {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .inner_margin(4)
        .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(102) })
}

fn divider(ui: &mut Ui) {
    let (d, _) = ui.allocate_exact_size(vec2(MENU_WIDTH - 8.0, 9.0), Sense::hover());
    ui.painter().hline((d.left() + 8.0)..=(d.right() - 8.0), d.center().y, Stroke::new(1.0, BORDER));
}

/// One menu row: label on the left, an optional shortcut on the right.
fn menu_item(ui: &mut Ui, label: &str, shortcut: Option<&str>, enabled: bool) -> egui::Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, response) = ui.allocate_exact_size(vec2(MENU_WIDTH - 8.0, MENU_ITEM), sense);
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.rect_filled(r, 6, ROW_ACTIVE);
    }
    let color = if enabled { TEXT } else { TEXT_MUTED };
    painter.text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, label, ui_font(13.0), color);
    if let Some(keys) = shortcut {
        painter.text(pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, keys, ui_font(11.0), TEXT_MUTED);
    }
    response
}

/// The ☰ menu under `button` (design 8c): open file or folder, recent files
/// in a side menu, export. Closes on a choice, a click outside it or Escape.
fn main_menu(ui: &Ui, app: &mut MdEditorApp, button: Rect) {
    let ctx = ui.ctx().clone();
    let has_doc = app.active_doc().is_some();
    let mut submenu = ctx.data(|d| d.get_temp::<bool>(submenu_id()).unwrap_or(false));
    let mut action = None;
    let mut recent_row = None;

    let main = egui::Area::new(egui::Id::unique("main_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(button.left(), button.bottom() + 4.0))
        .show(&ctx, |ui| {
            menu_frame().show(ui, |ui| {
                ui.set_width(MENU_WIDTH - 8.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let r = menu_item(ui, "Open File…", Some("Ctrl+Shift+O"), true);
                if r.hovered() {
                    submenu = false;
                }
                if r.clicked() {
                    action = Some(MenuAction::OpenFile);
                }
                let r = menu_item(ui, "Open Folder…", Some("Ctrl+O"), true);
                if r.hovered() {
                    submenu = false;
                }
                if r.clicked() {
                    action = Some(MenuAction::OpenFolder);
                }
                // Recent: hovering (or clicking) opens the side menu.
                let r = menu_item(ui, "Recent", None, true);
                if r.hovered() || r.clicked() {
                    submenu = true;
                }
                if submenu {
                    ui.painter().rect_filled(r.rect, 6, ROW_ACTIVE);
                    ui.painter().text(
                        pos2(r.rect.left() + 12.0, r.rect.center().y),
                        Align2::LEFT_CENTER,
                        "Recent",
                        ui_font(13.0),
                        TEXT,
                    );
                }
                let c = pos2(r.rect.right() - 14.0, r.rect.center().y);
                let arrow = vec![pos2(c.x - 2.0, c.y - 4.0), pos2(c.x + 2.0, c.y), pos2(c.x - 2.0, c.y + 4.0)];
                ui.painter().add(egui::Shape::line(arrow, Stroke::new(1.5, TEXT_DIM)));
                recent_row = Some(r.rect);

                divider(ui);
                for (label, keys, act) in [
                    ("Find…", "Ctrl+F", MenuAction::Find),
                    ("Replace…", "Ctrl+H", MenuAction::Replace),
                ] {
                    let r = menu_item(ui, label, Some(keys), has_doc);
                    if r.hovered() {
                        submenu = false;
                    }
                    if r.clicked() {
                        action = Some(act);
                    }
                }
                divider(ui);
                let r = menu_item(ui, "Export DOCX…", None, has_doc);
                if r.hovered() {
                    submenu = false;
                }
                if r.clicked() {
                    action = Some(MenuAction::Export);
                }
                divider(ui);
                let r = menu_item(ui, "Settings…", Some("Ctrl+,"), true);
                if r.hovered() {
                    submenu = false;
                }
                if r.clicked() {
                    action = Some(MenuAction::Settings);
                }
            });
        });

    let mut sub_rect = None;
    if submenu && let Some(row) = recent_row {
        let current = app.active_doc().map(|d| d.path.clone());
        let area = egui::Area::new(egui::Id::unique("recent_submenu"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos2(main.response.rect.right() - 4.0, row.top() - 4.0))
            .show(&ctx, |ui| {
                menu_frame().show(ui, |ui| {
                    ui.set_width(SUBMENU_WIDTH - 8.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    if app.recent.is_empty() {
                        menu_item(ui, "No recent files yet", None, false);
                    }
                    for entry in &app.recent {
                        let (r, response) = ui.allocate_exact_size(vec2(SUBMENU_WIDTH - 8.0, RECENT_ROW), Sense::click());
                        let folder = entry.file.parent().map(session::tilde).unwrap_or_default();
                        let folder_width =
                            ui.painter().layout_no_wrap(folder.clone(), ui_font(11.0), TEXT_MUTED).size().x;
                        let mut response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                        // The full path only when the folder line is cut off.
                        if folder_width > r.width() - 24.0 {
                            response = response.on_hover_text(entry.file.display().to_string());
                        }
                        let painter = ui.painter().with_clip_rect(r);
                        if response.hovered() {
                            painter.rect_filled(r, 6, ROW_ACTIVE);
                        }
                        let is_current = current.as_ref() == Some(&entry.file);
                        let name = entry.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        let (font, color) = if is_current { (ui_strong_font(13.0), ACCENT) } else { (ui_font(13.0), TEXT) };
                        painter.text(pos2(r.left() + 12.0, r.top() + 13.0), Align2::LEFT_CENTER, name, font, color);
                        painter.text(pos2(r.left() + 12.0, r.top() + 28.0), Align2::LEFT_CENTER, folder, ui_font(11.0), TEXT_MUTED);
                        if response.clicked() {
                            action = Some(MenuAction::Recent(entry.clone()));
                        }
                    }
                });
            });
        sub_rect = Some(area.response.rect);
    }
    ctx.data_mut(|d| d.insert_temp(submenu_id(), submenu));

    match action {
        Some(MenuAction::OpenFile) => app.open_file_dialog(&ctx),
        Some(MenuAction::OpenFolder) => app.open_folder_dialog(&ctx),
        Some(MenuAction::Recent(entry)) => app.open_recent(entry, &ctx),
        Some(MenuAction::Settings) => app.open_settings(),
        Some(MenuAction::Find) => app.open_find(false),
        Some(MenuAction::Replace) => app.open_find(true),
        Some(MenuAction::Export) => {
            app.menu_open = false;
            app.notice = Some("DOCX export comes in a later phase.".into());
        }
        None => {
            // A click anywhere else closes the menu (the ☰ button toggles it itself).
            let outside = ctx.input(|i| i.pointer.any_click())
                && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
                    !button.contains(p)
                        && !main.response.rect.contains(p)
                        && !sub_rect.is_some_and(|r| r.contains(p))
                });
            if outside {
                app.menu_open = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_toolbar_fits_even_at_minimum_width() {
        assert_eq!(toolbar_layout(0.0, 1280.0 - SEARCH_ROOM), (TOOLBAR_LEFT, 3));
        assert_eq!(toolbar_layout(0.0, 800.0 - SEARCH_ROOM).1, 3);
    }

    #[test]
    fn narrow_space_drops_groups_from_the_right() {
        let all = toolbar_width(3);
        assert_eq!(toolbar_layout(0.0, TOOLBAR_LEFT + all).1, 3);
        assert_eq!(toolbar_layout(0.0, TOOLBAR_LEFT + all - 1.0).1, 2);
        assert_eq!(toolbar_layout(0.0, TOOLBAR_LEFT + 10.0).1, 0);
    }
}
