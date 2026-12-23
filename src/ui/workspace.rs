//! Central area: welcome screen, or the editor and preview with an optional
//! banner. Split view puts them side by side at the saved ratio; Editor or
//! Preview view shows one, with a grip for the other (RD v0.4 FR-29, FR-30).

use eframe::egui::{self, Align2, Frame, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::app::{MdEditorApp, Pending, PendingChoice};
use crate::layout::{self, Drag, Grip, View};
use crate::{outline, session};
use crate::theme::*;
use crate::ui::banner::{self, Button};
use crate::sync::{Leader, Pairs};
use crate::ui::{editor, find_bar, panes, path_bar, preview};

pub fn show(ui: &mut Ui, app: &mut MdEditorApp) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(BG))
        .show(ui, |ui| {
            let mut rect = ui.max_rect();
            if let Some(height) = banner(ui, app, rect) {
                rect.min.y += height;
            }

            if app.folder.is_none() {
                welcome(ui, app, rect);
                return;
            }
            if app.active_doc().is_some() {
                let bar = Rect::from_min_size(rect.min, vec2(rect.width(), path_bar::HEIGHT));
                path_bar::show(ui, app, bar);
                rect.min.y += path_bar::HEIGHT;
            }
            if app.active_doc().is_none() {
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "Select a Markdown file in the sidebar.",
                    ui_font(13.0),
                    TEXT_MUTED,
                );
                return;
            }

            let ctx = ui.ctx().clone();
            let panes = panes_layout(app, rect);
            let mut editor_rect = panes.editor;
            app.layout.set_split_area(panes.area.left(), panes.area.right());

            // Find bar over the editor column (design 9a); its actions apply
            // before the editor draws, so highlights and selection are current.
            let mut find_action = app.find_action.take();
            if let (true, Some(editor_rect)) = (app.find.open, editor_rect.as_mut()) {
                let bar = Rect::from_min_size(editor_rect.min, vec2(editor_rect.width(), app.find.height()));
                let action = ui
                    .scope_builder(UiBuilder::new().max_rect(bar).id_salt("find_bar"), |ui| {
                        find_bar::show(ui, &mut app.find, bar)
                    })
                    .inner;
                find_action = action.or(find_action);
                editor_rect.min.y = bar.bottom();
            }
            if let Some(action) = find_action {
                app.handle_find(action, ui.ctx());
            }
            if let (true, Some(i)) = (app.find.open, app.active) {
                app.find.refresh(&app.docs[i]);
            }

            let misspelled = app.misspelled_in_view();
            let editor_view = match editor_rect {
                Some(editor_rect) => {
                    ui.scope_builder(UiBuilder::new().max_rect(editor_rect).id_salt("editor"), |ui| {
                        let MdEditorApp { docs, active, cursor, scroll_sync, set_selection, find, settings, .. } = app;
                        let doc = active.and_then(|i| docs.get_mut(i))?;
                        let (matches, current) =
                            if find.open { (&find.matches[..], find.current) } else { (&[][..], None) };
                        let input = editor::EditorInput {
                            scroll_to: scroll_sync.set_editor.take(),
                            select: set_selection.take(),
                            matches,
                            current,
                            wrap: settings.word_wrap,
                            font_size: settings.editor_font_size,
                            misspelled: &misspelled,
                        };
                        Some(editor::show(ui, doc, cursor, input))
                    })
                    .inner
                }
                None => {
                    // The editor is closed: what was waiting for it applies now,
                    // so it doesn't hold up the session (FR-07).
                    app.scroll_sync.set_editor = None;
                    if let Some(sel) = app.set_selection.take() {
                        app.cursor = sel.start;
                    }
                    None
                }
            };

            app.preview.text_size = app.settings.preview_text_size;
            let preview_view = {
                let MdEditorApp { docs, active, preview, scroll_sync, .. } = app;
                let doc = active.and_then(|i| docs.get(i));
                match (panes.preview, doc) {
                    (Some(preview_rect), Some(doc)) => {
                        Some(preview::show(ui, preview_rect, preview, doc, scroll_sync.set_preview.take()))
                    }
                    (None, Some(doc)) => {
                        // Closed, but still parsed: the outline comes from it.
                        preview.update(doc, ui.ctx());
                        scroll_sync.set_preview = None;
                        None
                    }
                    _ => None,
                }
            };
            divider_and_grips(ui, &ctx, app, &panes);

            if let Some(preview_view) = &preview_view {
                if let Some(href) = &preview_view.clicked {
                    app.follow_link(href);
                }
                app.preview_blocks = preview_view.blocks.clone();
            }
            let Some(editor_view) = editor_view else {
                return;
            };
            if let (Some(preview_rect), Some(preview_view)) = (panes.preview, &preview_view) {
                sync_scroll(ui, app, preview_rect, &editor_view, preview_view);
            }
            app.editor_scroll = editor_view.scroll.offset;
            if let Some((index, pos)) = editor_view.context_click {
                app.editor_context_click(index, pos, &misspelled);
            }
            app.editor_viewport = editor_view.viewport_height;
            app.selection = editor_view.selection;
            // Lines in view, for the outline's current section. The top is taken a
            // little below the edge, so a heading the outline jumped to counts as in view.
            let scroll = editor_view.scroll;
            let tops = &editor_view.line_tops;
            let line_at = |y: f32| tops.partition_point(|&t| t <= y).saturating_sub(1);
            let viewport = editor_view.content_end - scroll.max_offset;
            let top_line = line_at(scroll.offset + 16.0);
            let bottom_line = line_at(scroll.offset + viewport);
            let at_end = scroll.offset >= scroll.max_offset - 1.0;
            let cursor_line = app.cursor_line_col().0 - 1;
            app.editor_focus_line = outline::focus_line(top_line, bottom_line, cursor_line, at_end);
            app.editor_line_tops = editor_view.line_tops;
        });
}

/// Where the editor, the divider and the preview go (RD v0.4, design 18a–18i).
struct Panes {
    /// The space the divider moves in: `rect` without a closed pane's line.
    area: Rect,
    editor: Option<Rect>,
    preview: Option<Rect>,
    /// The divider's 1-point line, in Split view.
    divider: Option<f32>,
    /// The line a closed editor (left) or preview (right) leaves, with its grip.
    closed: Option<(Grip, Rect)>,
}

fn panes_layout(app: &MdEditorApp, rect: Rect) -> Panes {
    let dragged = app.layout.split_drag_editor();
    // While the divider (or a grip) is dragged, both sides show.
    let view = if dragged.is_some() { View::Split } else { app.layout.saved.view };
    let mut area = rect;
    let mut closed = None;
    match view {
        View::Preview => {
            // Beside the hidden sidebar's grip, the editor's line sits further
            // in, so the two grips don't touch (design 18i).
            let left = rect.left() + if app.layout.sidebar_shown() { 0.0 } else { 8.0 };
            let line = Rect::from_x_y_ranges(left..=(left + panes::EDGE), rect.y_range());
            area.min.x = line.right();
            closed = Some((Grip::Editor, line));
        }
        View::Editor => {
            let line = Rect::from_x_y_ranges((rect.right() - panes::EDGE)..=rect.right(), rect.y_range());
            area.max.x = line.left();
            closed = Some((Grip::Preview, line));
        }
        View::Split => {}
    }
    let (editor, preview, divider) = match view {
        View::Split => {
            let total = area.width();
            let width = dragged.unwrap_or_else(|| layout::editor_width(app.layout.saved.ratio, total));
            let x = (area.left() + width.clamp(1.0, (total - 2.0).max(1.0))).round();
            (
                Some(Rect::from_min_max(area.min, pos2(x, area.bottom()))),
                Some(Rect::from_min_max(pos2(x + 1.0, area.top()), area.max)),
                Some(x),
            )
        }
        View::Editor => (Some(area), None, None),
        View::Preview => (None, Some(area), None),
    };
    Panes { area, editor, preview, divider, closed }
}

/// The divider with its handle, the veil and hint while a drag would close a
/// side, and a closed pane's line and grip (FR-30, FR-35).
fn divider_and_grips(ui: &Ui, ctx: &egui::Context, app: &mut MdEditorApp, panes: &Panes) {
    if let Some(x) = panes.divider {
        ui.painter().vline(x + 0.5, panes.area.y_range(), Stroke::new(1.0, BORDER));
        panes::divider(ctx, &mut app.layout, x, panes.area);
        let closing = app
            .layout
            .split_drag_editor()
            .and_then(|editor| layout::split_closing(editor, panes.area.width()));
        let target = match closing {
            Some(View::Preview) => panes.editor.map(|r| (r, "Release to close the editor", true)),
            Some(View::Editor) => panes.preview.map(|r| (r, "Release to close the preview", false)),
            _ => None,
        };
        if let Some((rect, text, right_of)) = target {
            panes::veil(ctx, rect);
            let y = ctx.input(|i| i.pointer.latest_pos()).map_or(panes.area.center().y, |p| p.y);
            panes::hint(ctx, pos2(x, y), right_of, text);
        }
    }
    if let Some((grip, line)) = panes.closed {
        ui.painter().rect_filled(line, 0, BORDER);
        let (tooltip, inward) = match grip {
            Grip::Editor => ("Drag to open the editor", true),
            _ => ("Drag to open the preview", false),
        };
        match panes::grip(ctx, &mut app.layout, grip, panes::GripPlace { line, inward }, tooltip) {
            panes::GripAction::Click => app.set_view(View::Split, ctx),
            panes::GripAction::Drag(x) => {
                let area = Drag::Split { left: panes.area.left(), right: panes.area.right() };
                app.layout.start_drag(area, x);
            }
            panes::GripAction::None => {}
        }
    }
}

/// Keeps the two panes at the same place in the document (FR-02).
fn sync_scroll(
    ui: &Ui,
    app: &mut MdEditorApp,
    preview_rect: Rect,
    editor: &editor::EditorView,
    preview: &preview::PreviewView,
) {
    let Some(path) = app.active_doc().map(|d| d.path.clone()) else {
        return;
    };
    // The pane under the pointer is the one being scrolled; typing leads from the editor.
    // While a button is held (dragging a scrollbar), the pane where the drag started
    // keeps leading, even if the pointer drifts into the other pane or out of the window.
    let pointer = ui.input(|i| {
        if i.pointer.any_down() {
            i.pointer.press_origin()
        } else {
            i.pointer.hover_pos()
        }
    });
    let over_preview = pointer.is_some_and(|p| preview_rect.contains(p));
    let leader = if over_preview { Leader::Preview } else { Leader::Editor };

    let line_y = |line: usize| editor.line_tops.get(line).copied();
    let pairs = Pairs::new(
        preview
            .blocks
            .iter()
            .filter_map(|&(line, preview_y)| Some((line_y(line)?, preview_y))),
        editor.content_end,
        preview.content_end,
    );
    app.scroll_sync.update(&path, editor.scroll, preview.scroll, leader, &pairs);
    if app.scroll_sync.set_editor.is_some() || app.scroll_sync.set_preview.is_some() {
        ui.ctx().request_repaint();
    }
}

/// Shows the banner for a pending decision or an outside change; returns its height.
fn banner(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) -> Option<f32> {
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), banner::HEIGHT));

    if app.pending.is_some() {
        let count = app.dirty_count();
        let what = match app.pending {
            Some(Pending::Quit) => "before quitting",
            _ => "before opening another folder",
        };
        let files = if count == 1 { "1 file".to_owned() } else { format!("{count} files") };
        let message = format!("You have unsaved changes in {files}. Save them {what}?");
        let buttons = [
            Button { label: "Cancel", primary: false },
            Button { label: "Don't save", primary: false },
            Button { label: "Save all", primary: true },
        ];
        let choice = match banner::show(ui, bar, &message, &buttons) {
            Some(0) => Some(PendingChoice::Cancel),
            Some(1) => Some(PendingChoice::Discard),
            Some(2) => Some(PendingChoice::SaveAll),
            _ => None,
        };
        if let Some(choice) = choice {
            app.resolve_pending(choice, ui.ctx());
        }
        return Some(banner::HEIGHT);
    }

    let doc = app.active_doc_mut().filter(|d| d.has_conflict())?;
    let message = format!(
        "{} was changed outside md-editor. You have unsaved changes.",
        doc.file_name()
    );
    let buttons = [
        Button { label: "Reload from disk", primary: false },
        Button { label: "Keep my version", primary: true },
    ];
    match banner::show(ui, bar, &message, &buttons) {
        Some(0) => doc.reload_from_disk(),
        Some(1) => doc.keep_mine(),
        _ => {}
    }
    Some(banner::HEIGHT)
}

/// Screens 2a / 6a: no folder open yet, with the recent files below when there are any.
fn welcome(ui: &mut Ui, app: &mut MdEditorApp, rect: Rect) {
    let painter = ui.painter().clone();
    let cx = rect.center().x;
    let rows = app.recent.len();
    // With recent files the block moves up to make room for the list (design 6a).
    let list_height = if rows == 0 { 0.0 } else { 21.0 + rows as f32 * ROW_HEIGHT + 8.0 };
    let top = (rect.center().y - 132.0 - list_height / 2.0).max(rect.top() + 24.0);

    let logo = Rect::from_center_size(pos2(cx, top + 24.0), vec2(48.0, 48.0));
    paint_logo(ui, logo);
    painter.text(
        pos2(cx, top + 82.0),
        Align2::CENTER_CENTER,
        "Open a folder to start",
        ui_strong_font(20.0),
        TEXT,
    );
    painter.text(
        pos2(cx, top + 112.0),
        Align2::CENTER_CENTER,
        "Its Markdown files will appear in the sidebar.",
        ui_font(13.0),
        TEXT_DIM,
    );

    let button = Rect::from_center_size(pos2(cx, top + 162.0), vec2(160.0, 36.0));
    let response = ui.interact(button, ui.scope_id().with("open_folder"), Sense::click());
    let fill = if response.hovered() { ACCENT.gamma_multiply(0.9) } else { ACCENT };
    painter.rect_filled(button, 6, fill);
    painter.text(button.center(), Align2::CENTER_CENTER, "Open Folder…", ui_strong_font(13.0), BG);
    painter.text(
        pos2(cx, top + 202.0),
        Align2::CENTER_CENTER,
        "Ctrl+O opens a folder · Ctrl+Shift+O opens a file",
        ui_font(11.0),
        TEXT_MUTED,
    );
    if response.clicked() {
        app.open_folder_dialog(ui.ctx());
    }
    if rows == 0 {
        return;
    }

    // Recent files (FR-08)
    let width = 480.0_f32.min(rect.width() - 48.0);
    let left = cx - width / 2.0;
    let label_y = top + 248.0;
    painter.text(pos2(left, label_y), Align2::LEFT_TOP, "RECENT", ui_strong_font(11.0), TEXT_MUTED);
    let list = Rect::from_min_size(pos2(left, label_y + 21.0), vec2(width, rows as f32 * ROW_HEIGHT + 8.0));
    painter.rect(list, 8, PANEL, Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);

    let mut clicked = None;
    for (i, entry) in app.recent.iter().enumerate() {
        let row = Rect::from_min_size(
            pos2(list.left() + 4.0, list.top() + 4.0 + i as f32 * ROW_HEIGHT),
            vec2(list.width() - 8.0, ROW_HEIGHT),
        );
        let response = ui
            .interact(row, ui.scope_id().with(("recent", i)), Sense::click())
            .on_hover_text(entry.file.display().to_string())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.hovered() {
            painter.rect_filled(row, 6, ROW_ACTIVE);
        }
        let name = entry.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let folder = entry.file.parent().map(session::tilde).unwrap_or_default();
        let clip = painter.with_clip_rect(row.shrink2(vec2(12.0, 0.0)));
        let name_rect = clip.text(pos2(row.left() + 12.0, row.center().y), Align2::LEFT_CENTER, name, ui_font(13.0), TEXT);
        // The folder gives way to the name when space is short.
        let folder_clip = painter.with_clip_rect(Rect::from_x_y_ranges(
            (name_rect.right() + 16.0)..=(row.right() - 12.0),
            row.y_range(),
        ));
        folder_clip.text(pos2(row.right() - 12.0, row.center().y), Align2::RIGHT_CENTER, folder, ui_font(12.0), TEXT_MUTED);
        if response.clicked() {
            clicked = Some(entry.clone());
        }
    }
    if let Some(entry) = clicked {
        app.open_recent(entry, ui.ctx());
    }
}

const ROW_HEIGHT: f32 = 36.0;
