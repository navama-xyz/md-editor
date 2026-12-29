//! Left sidebar with Files / Outline tabs.

use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::{
    self, Align2, Frame, Key, Margin, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, pos2,
    vec2,
};

use crate::app::{FileMenu, MdEditorApp, SidebarTab};
use crate::layout;
use crate::new_file::{self, NewFile};
use crate::outline;
use crate::theme::*;
use crate::ui::panes;

const ROW_HEIGHT: f32 = 26.0;
/// The path bar's folder flash: held, then faded out (seconds).
const FLASH_HOLD: f32 = 0.35;
const FLASH_FADE: f32 = 0.9;
const TABS_HEIGHT: f32 = 37.0;

enum Click {
    Toggle(PathBuf),
    Open(PathBuf),
}

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    let ctx = ui.ctx().clone();
    let window_left = ctx.content_rect().left();
    let drag_width = app.layout.sidebar_drag_width(window_left);
    let shown = app.layout.saved.sidebar_shown;
    // While dragged it follows the pointer; otherwise it slides to where it
    // belongs: open at its width, or closed (RD v0.6 FR-37, D-067).
    let target = match drag_width {
        Some(width) => width,
        None if shown => app.layout.saved.sidebar_width,
        None => 0.0,
    };
    let slide = if drag_width.is_some() { 0.0 } else { layout::SIDEBAR_SLIDE };
    let width = ctx.animate_value_with_time(egui::Id::unique("sidebar_width"), target, slide).round();
    if !shown && drag_width.is_none() && width < 1.0 {
        hidden(ui, app);
        return;
    }
    // The contents keep their full width and slide out of view to the left,
    // instead of squeezing.
    let full = width.max(if drag_width.is_some() { layout::SIDEBAR_MIN } else { app.layout.saved.sidebar_width });
    let response = egui::Panel::left("sidebar")
        .exact_size(width.max(1.0))
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(PANEL))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let (mut inner, content) = slid_contents(ui, full);
            tabs(&mut inner, app, content);
            let body = Rect::from_min_max(pos2(content.left(), content.top() + TABS_HEIGHT), content.max);
            inner.scope_builder(UiBuilder::new().max_rect(body).id_salt("sidebar_body"), |ui| {
                match app.sidebar_tab {
                    SidebarTab::Files => files(ui, app, body),
                    SidebarTab::Outline => outline(ui, app, body),
                }
            });
            ui.painter()
                .vline(rect.right() - 0.5, rect.y_range(), Stroke::new(1.0, BORDER));
            rect
        });
    let rect = response.inner;
    app.mark("sidebar", rect);
    app.mark("sidebar_edge", Rect::from_x_y_ranges((rect.right() - 3.0)..=(rect.right() + 3.0), rect.y_range()));
    // The edge is a handle once the sidebar has settled, or while dragged.
    if drag_width.is_some() || (shown && (width - target).abs() < 0.5) {
        panes::sidebar_edge(&ctx, &mut app.layout, rect.right(), rect.y_range());
    }
}

/// Where the sidebar's contents go while the panel is narrower than they are
/// (dragged below 240, or sliding): `full` wide, right-aligned on the panel
/// and clipped to it, so they slide out of view instead of squeezing.
///
/// It is a child that doesn't report its size back to the panel. Otherwise
/// the panel would grow to fit them and then trim itself from the right, and
/// the editor would start left of the sidebar's edge.
fn slid_contents(ui: &mut Ui, full: f32) -> (Ui, Rect) {
    let rect = ui.max_rect();
    let content = Rect::from_min_max(pos2(rect.right() - full, rect.top()), rect.max);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(content).id_salt("sidebar_content"));
    inner.set_clip_rect(rect.intersect(ui.clip_rect()));
    (inner, content)
}

/// The hidden sidebar (FR-32, design 19b): a full-height line at the window
/// edge, the handle that opens it.
fn hidden(ui: &mut Ui, app: &mut MdEditorApp) {
    let line = egui::Panel::left("sidebar_hidden")
        .exact_size(panes::EDGE)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(BG))
        .show(ui, |ui| ui.max_rect())
        .inner;
    let ctx = ui.ctx().clone();
    app.mark("sidebar_edge_line", line);
    panes::edge_line(&ctx, &mut app.layout, line.left(), line.y_range());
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
    // A marked folder that is gone gives the mark back to the open note.
    if app.marked_folder.as_ref().is_some_and(|dir| !rows.iter().any(|r| r.entry.path == *dir)) {
        app.marked_folder = None;
    }
    let marked = app.marked_folder.clone().or_else(|| app.active_doc().map(|d| d.path.clone()));
    let mut click = None;
    // Taken out while drawing; it stays out when its folder is gone.
    let mut new_file = app.new_file.take();
    let place = new_file.as_ref().and_then(|new| match new.renames() {
        // Over the row it renames.
        Some(path) => rows.iter().position(|r| r.entry.path == path).map(|at| (at, rows[at].depth)),
        None => new_file::place(&rows, &new.dir),
    });
    if place.is_none() {
        new_file = None;
    }
    let mut asked = None;
    let mut menu = None;

    egui::ScrollArea::vertical()
        .id_salt("file_tree")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(7.0);
            let width = body.width() - 1.0;
            for (i, row) in rows.iter().enumerate() {
                if let (Some(new), Some((at, depth))) = (&mut new_file, place)
                    && at == i
                {
                    asked = name_box(ui, new, depth, width);
                    if new.renames().is_some() {
                        continue;
                    }
                }
                let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
                let entry = &row.entry;
                if app.reveal_row.as_ref() == Some(&entry.path) {
                    ui.scroll_to_rect(rect, Some(egui::Align::Center));
                    app.reveal_row = None;
                }
                let painter = ui.painter();
                let active = marked.as_ref() == Some(&entry.path);
                if active {
                    painter.rect_filled(rect, 0, ROW_ACTIVE);
                    painter.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, ROW_HEIGHT)), 0, ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(rect, 0, ACTIVE_LINE);
                }
                if let Some(strength) = flash_strength(app.flash_row.as_ref(), &entry.path) {
                    painter.rect_filled(rect, 0, ACCENT.gamma_multiply(0.22 * strength));
                    ui.ctx().request_repaint();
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
                // What the open menu is about is outlined.
                if app.file_menu.as_ref().is_some_and(|m| m.path == entry.path && !m.is_root) {
                    ui.painter().rect_stroke(rect.shrink2(vec2(1.0, 0.0)), 3, Stroke::new(1.0, ACCENT), StrokeKind::Inside);
                }
                if response.secondary_clicked() {
                    let pos = response.interact_pointer_pos().unwrap_or(rect.center());
                    menu = Some(FileMenu { path: entry.path.clone(), is_dir: entry.is_dir, is_root: i == 0, pos });
                }
                if response.clicked() {
                    click = Some(if entry.is_dir {
                        Click::Toggle(entry.path.clone())
                    } else {
                        Click::Open(entry.path.clone())
                    });
                }
            }
            if let (Some(new), Some((at, depth))) = (&mut new_file, place)
                && at == rows.len()
            {
                asked = name_box(ui, new, depth, width);
            }
            // The empty space below stands for the open folder.
            let empty = Rect::from_min_max(ui.cursor().min, body.max);
            if empty.is_positive() {
                let response = ui.interact(empty, ui.scope_id().with("empty"), Sense::click());
                if response.secondary_clicked() {
                    let pos = response.interact_pointer_pos().unwrap_or(empty.min);
                    menu = Some(FileMenu { path: rows[0].entry.path.clone(), is_dir: true, is_root: true, pos });
                }
            }
        });
    app.new_file = new_file;
    if menu.is_some() {
        app.file_menu = menu;
    }

    match asked {
        Some(Asked::Create) => app.use_name(ui.ctx()),
        Some(Asked::Leave) => app.new_file = None,
        None => {}
    }
    match click {
        Some(Click::Toggle(path)) => {
            if let Some(folder) = app.folder.as_mut() {
                folder.toggle(&path);
            }
            app.marked_folder = Some(path);
        }
        Some(Click::Open(path)) => app.open_file(&path),
        None => {}
    }
}

/// What the user did in the name box.
enum Asked {
    Create,
    /// Clicked somewhere else.
    Leave,
}

/// The box for naming a note or folder, as a row of the file list `depth` deep,
/// with what is wrong with the name below it.
fn name_box(ui: &mut Ui, new: &mut NewFile, depth: usize, width: f32) -> Option<Asked> {
    const BOX_HEIGHT: f32 = 26.0;
    let problem = new.failed.clone().or_else(|| new.path().err());
    let height = BOX_HEIGHT + 4.0 + if problem.is_some() { 20.0 } else { 0.0 };
    let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // Its text lines up with the names above; deep down, it keeps room to type.
    let left = (22.0 + depth as f32 * 16.0 - 8.0).min(width - 140.0);
    let rect = Rect::from_min_max(pos2(row.left() + left, row.top() + 2.0), pos2(row.right() - 8.0, row.top() + 2.0 + BOX_HEIGHT));
    let border = if problem.is_some() { ERROR } else { ACCENT };
    ui.painter().rect(rect, 4, BG, Stroke::new(1.0, border), StrokeKind::Inside);

    // ".md" follows the name while there is room for both.
    let font = ui_font(13.0);
    let hint = ui.painter().layout_no_wrap(".md".into(), font.clone(), TEXT_MUTED);
    let room = if new.adds_extension() { hint.size().x + 8.0 } else { 0.0 };
    let field = Rect::from_min_max(rect.min, pos2(rect.right() - room, rect.bottom()));
    let id = egui::Id::unique("new_file_name");
    let before = new.name.clone();
    // A child that doesn't report back, so the rows below stay clear of the
    // whole box (a scope would move them up to the text's bottom).
    let response = ui.new_child(UiBuilder::new().max_rect(field.shrink2(vec2(0.0, 1.0)))).add(
        TextEdit::singleline(&mut new.name)
            .id(id)
            .frame(Frame::NONE.inner_margin(Margin { left: 7, right: 3, top: 4, bottom: 4 }))
            .font(font.clone())
            .text_color(TEXT)
            .desired_width(field.width()),
    );
    if new.name != before {
        new.failed = None;
    }
    if room > 0.0 {
        let typed = ui.painter().layout_no_wrap(new.name.clone(), font, TEXT).size();
        let x = (rect.left() + 7.0 + typed.x + 2.0).min(field.right());
        ui.painter().galley(pos2(x, rect.center().y - hint.size().y / 2.0), hint, TEXT_MUTED);
    }
    if let Some(problem) = &problem {
        ui.painter().with_clip_rect(row.intersect(ui.clip_rect())).text(
            pos2(rect.left() + 2.0, rect.bottom() + 11.0),
            Align2::LEFT_CENTER,
            problem,
            ui_font(11.0),
            ERROR,
        );
    }

    if new.focus {
        new.focus = false;
        response.request_focus();
        // Opened for a rename, it has the name selected, ready to be replaced.
        if new.renames().is_some() && new.failed.is_none() && problem.is_none() {
            let end = egui::text::CCursor::new(new.selected());
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
            state.store(ui.ctx(), id);
        }
        ui.scroll_to_rect(row, None);
        return None;
    }
    if !response.lost_focus() {
        return None;
    }
    // Enter is used up here: the editor, drawn next with the focus, would
    // start the new note with an empty line.
    let enter = ui.input_mut(|i| {
        let before = i.events.len();
        i.events.retain(|e| !matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, .. }));
        i.events.len() != before
    });
    Some(if enter { Asked::Create } else { Asked::Leave })
}

/// The Outline tab (design 7a/7b): headings nested by level, collapsible,
/// with the section in view highlighted. A click jumps the editor there.
fn outline(ui: &mut Ui, app: &mut MdEditorApp, body: Rect) {
    if app.active_doc().is_none() {
        message(ui, body, "Open a file to see its outline.");
        return;
    }
    let Some(headings) = app.outline() else {
        return; // Parsed on the next frame.
    };
    if headings.is_empty() {
        message(ui, body, "No headings in this file.");
        return;
    }
    let rows = outline::rows(&headings, &app.outline_collapsed);
    let current = outline::current(&headings, &rows, app.editor_focus_line);
    let mut toggle = None;
    let mut jump = None;

    egui::ScrollArea::vertical()
        .id_salt("outline")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(7.0);
            let width = body.width() - 1.0;
            for row in &rows {
                let heading = &headings[row.index];
                let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
                let painter = ui.painter();
                let active = current == Some(row.index);
                if active {
                    painter.rect_filled(rect, 0, ROW_ACTIVE);
                    painter.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, ROW_HEIGHT)), 0, ACCENT);
                } else if response.hovered() {
                    painter.rect_filled(rect, 0, ACTIVE_LINE);
                }

                let indent = rect.left() + 16.0 + row.depth as f32 * 16.0;
                let mid_y = rect.center().y;
                // The arrow has its own click target: it only folds the section.
                let arrow = Rect::from_x_y_ranges((indent - 4.0)..=(indent + 10.0), rect.y_range());
                let on_arrow = row.has_children
                    && response.interact_pointer_pos().or(response.hover_pos()).is_some_and(|p| arrow.contains(p));
                if row.has_children {
                    chevron(painter, pos2(indent + 3.0, mid_y), !row.collapsed);
                }
                let (font, color) = match row.depth {
                    0 => (ui_strong_font(13.0), TEXT),
                    _ if active => (ui_font(13.0), TEXT),
                    1 => (ui_font(13.0), TEXT_EDITOR),
                    _ => (ui_font(13.0), TEXT_DIM),
                };
                let text_left = indent + 12.0;
                let text_right = rect.right() - 12.0;
                // One line, ending in "…" when it doesn't fit.
                let mut job = egui::text::LayoutJob::simple_singleline(heading.text.clone(), font, color);
                job.wrap = egui::text::TextWrapping::truncate_at_width(text_right - text_left);
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                let truncated = galley.elided;
                painter.galley(pos2(text_left, mid_y - galley.size().y / 2.0), galley, color);

                let response = if truncated {
                    response.on_hover_text_at_pointer(heading.text.as_str())
                } else {
                    response
                };
                if response.clicked() {
                    if on_arrow {
                        toggle = Some(heading.key.clone());
                    } else {
                        jump = Some(heading.line);
                    }
                }
            }
        });

    if let Some(key) = toggle
        && !app.outline_collapsed.remove(&key)
    {
        app.outline_collapsed.insert(key);
    }
    if let Some(line) = jump {
        app.jump_to_line(line);
    }
}

/// How strongly to flash the row for `path` (1 → 0), or `None` when it isn't
/// flashing: full for a moment, then fading out.
fn flash_strength(flash: Option<&(PathBuf, Instant)>, path: &Path) -> Option<f32> {
    let (_, since) = flash.filter(|(dir, _)| dir == path)?;
    let t = since.elapsed().as_secs_f32();
    let strength = if t < FLASH_HOLD { 1.0 } else { 1.0 - (t - FLASH_HOLD) / FLASH_FADE };
    (strength > 0.0).then_some(strength)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Dragged to 165 points, with contents laid out 240 wide: the area next
    /// to the sidebar starts at its edge (the bug: it started ~75 points
    /// further left, under the sidebar's edge).
    #[test]
    fn a_narrow_sidebar_with_wider_contents_keeps_its_width() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let mut central_left = None;
        for _ in 0..2 {
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                egui::Panel::left("sidebar").exact_size(165.0).resizable(false).frame(Frame::new()).show(ui, |ui| {
                    let (mut inner, content) = slid_contents(ui, 240.0);
                    assert_eq!(content.left(), ui.max_rect().right() - 240.0);
                    // Contents use their whole width, as the file tree's rows do.
                    inner.allocate_rect(content, Sense::hover());
                });
                egui::CentralPanel::default().frame(Frame::new()).show(ui, |ui| central_left = Some(ui.max_rect().left()));
            });
            output.textures_delta.clear();
        }
        let left = central_left.unwrap();
        assert!((left - 165.0).abs() < 1.0, "the editor starts at {left}, not at the sidebar's edge");
    }

    /// Enter asks for the note and isn't seen by the editor (the bug: the new
    /// note started with an empty line), and what is wrong with a name has
    /// room above the next row.
    #[test]
    fn the_name_box_uses_up_enter_and_makes_room_for_a_problem() {
        let ctx = egui::Context::default();
        let mut new = NewFile::new(new_file::Kind::File, std::env::temp_dir());
        let frame = |new: &mut NewFile, events: Vec<egui::Event>| {
            let mut seen = None;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(240.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let top = ui.cursor().top();
                let asked = name_box(ui, new, 1, 240.0);
                let enter_left = ui.input(|i| i.key_pressed(Key::Enter) || !i.events.is_empty());
                seen = Some((asked, ui.cursor().top() - top, enter_left));
            });
            output.textures_delta.clear();
            seen.unwrap()
        };
        frame(&mut new, Vec::new());
        assert_eq!(frame(&mut new, vec![egui::Event::Text("a/b".into())]).1, 30.0);
        assert_eq!(new.name, "a/b");
        assert_eq!(frame(&mut new, Vec::new()).1, 50.0);
        let enter = egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let (asked, _, enter_left) = frame(&mut new, vec![enter]);
        assert!(matches!(asked, Some(Asked::Create)));
        assert!(!enter_left);
    }

    #[test]
    fn flash_holds_then_fades_out() {
        let dir = PathBuf::from("/notes/docs");
        let now = Instant::now();
        let flash = (dir.clone(), now);
        assert_eq!(flash_strength(Some(&flash), &dir), Some(1.0));
        assert_eq!(flash_strength(Some(&flash), Path::new("/notes")), None);
        assert_eq!(flash_strength(None, &dir), None);

        let halfway = (dir.clone(), now - Duration::from_secs_f32(FLASH_HOLD + FLASH_FADE / 2.0));
        let s = flash_strength(Some(&halfway), &dir).unwrap();
        assert!((s - 0.5).abs() < 0.05);

        let done = (dir.clone(), now - Duration::from_secs(5));
        assert_eq!(flash_strength(Some(&done), &dir), None);
    }
}
