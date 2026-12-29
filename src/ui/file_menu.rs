//! The file list's right-click menu, and the question before something is
//! deleted for good (design phase 22) or links are updated (phase 25).

use eframe::egui::{self, Align2, Color32, CursorIcon, Frame, Id, Modal, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::app::{MdEditorApp, counted};
use crate::new_file::Kind;
use crate::theme::*;
use crate::ui::plugins_window::{primary_button, text_button, window_frame};

const WIDTH: f32 = 176.0;
const ROW: f32 = 30.0;
const DIALOG_WIDTH: f32 = 380.0;
const PAD: f32 = 20.0;

#[derive(Clone, Copy)]
enum Action {
    NewFile,
    NewFolder,
    Rename,
    Trash,
    Delete,
}

pub fn show(ctx: &egui::Context, app: &mut MdEditorApp) {
    menu(ctx, app);
    confirm(ctx, app);
    update_links(ctx, app);
}

fn menu(ctx: &egui::Context, app: &mut MdEditorApp) {
    let Some(menu) = &app.file_menu else {
        return;
    };
    let mut action = None;
    let area = egui::Area::new(Id::unique("file_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.pos + vec2(2.0, 2.0))
        .constrain(true)
        .show(ctx, |ui| {
            Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0, BUTTON_BORDER))
                .corner_radius(8)
                .inner_margin(4)
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(102) })
                .show(ui, |ui| {
                    ui.set_width(WIDTH - 8.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let mut item = |ui: &mut Ui, label, keys, color, enabled, does| {
                        if row(ui, label, keys, color, enabled) {
                            action = Some(does);
                        }
                    };
                    if menu.is_dir {
                        item(ui, "New File", "Ctrl+N", TEXT, true, Action::NewFile);
                        item(ui, "New Folder", "", TEXT, true, Action::NewFolder);
                        divider(ui);
                    }
                    let enabled = !menu.is_root;
                    item(ui, "Rename", "", TEXT, enabled, Action::Rename);
                    divider(ui);
                    item(ui, "Trash", "", TEXT, enabled, Action::Trash);
                    item(ui, "Delete", "", ERROR, enabled, Action::Delete);
                });
        });

    if let Some(action) = action {
        let Some(menu) = app.file_menu.take() else {
            return;
        };
        match action {
            Action::NewFile => app.new_in(Kind::File, menu.path),
            Action::NewFolder => app.new_in(Kind::Folder, menu.path),
            Action::Rename => app.rename_in_list(&menu.path, menu.is_dir),
            Action::Trash => app.trash(&menu.path),
            Action::Delete => app.ask_delete(&menu.path, menu.is_dir),
        }
        ctx.request_repaint();
        return;
    }
    // A click anywhere else closes the menu.
    let outside = ctx.input(|i| i.pointer.any_pressed())
        && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| !area.response.rect.contains(p));
    if outside {
        app.file_menu = None;
    }
}

/// One menu row; true when clicked.
fn row(ui: &mut Ui, label: &str, keys: &str, color: Color32, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, response) = ui.allocate_exact_size(vec2(WIDTH - 8.0, ROW), sense);
    if enabled && response.hovered() {
        ui.painter().rect_filled(r, 6, ROW_ACTIVE);
    }
    let color = if enabled { color } else { TEXT_MUTED.gamma_multiply(0.7) };
    ui.painter().text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, label, ui_font(13.0), color);
    ui.painter().text(pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, keys, ui_font(11.0), TEXT_MUTED);
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn divider(ui: &mut Ui) {
    let (d, _) = ui.allocate_exact_size(vec2(WIDTH - 8.0, 9.0), Sense::hover());
    ui.painter().hline((d.left() + 8.0)..=(d.right() - 8.0), d.center().y, Stroke::new(1.0, BORDER));
}

/// "Delete …?" Only the red button deletes: Enter, Escape and a click outside
/// mean Cancel.
fn confirm(ctx: &egui::Context, app: &mut MdEditorApp) {
    let Some(question) = &app.confirm_delete else {
        return;
    };
    let (mut cancel, mut delete) = (false, false);
    let modal = Modal::new(Id::unique("confirm_delete"))
        .backdrop_color(Color32::from_black_alpha(140))
        .frame(window_frame())
        .show(ctx, |ui| {
            ui.set_width(DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(18.0);
            wrapped(ui, &question.title, ui_strong_font(15.0), TEXT);
            ui.add_space(8.0);
            for line in &question.loss {
                wrapped(ui, line, ui_font(12.5), TEXT_DIM);
            }
            let (r, _) = ui.allocate_exact_size(vec2(DIALOG_WIDTH, 60.0), Sense::hover());
            let button = danger_button(ui, r.right() - PAD, r.center().y + 2.0, "Delete", &mut delete);
            cancel = text_button(ui, button.left() - 8.0, r.center().y + 2.0, "Cancel").1;
        });
    if delete {
        app.delete_confirmed();
        ctx.request_repaint();
    } else if cancel || modal.should_close() {
        app.confirm_delete = None;
    }
}

/// How many notes the question names.
const NAMED: usize = 3;

/// "Update … links …?" after a rename. Enter means Update; Escape and a click
/// outside leave the links.
fn update_links(ctx: &egui::Context, app: &mut MdEditorApp) {
    let Some(question) = &app.update_links else {
        return;
    };
    let root = app.folder.as_ref().map(|f| f.root.clone()).unwrap_or_default();
    let (mut update, mut leave) = (false, false);
    let modal = Modal::new(Id::unique("update_links"))
        .backdrop_color(Color32::from_black_alpha(140))
        .frame(window_frame())
        .show(ctx, |ui| {
            ui.set_width(DIALOG_WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(18.0);
            wrapped(ui, &question.title(), ui_strong_font(15.0), TEXT);
            ui.add_space(8.0);
            let count = question.notes.len();
            let verb = if count == 1 { "links" } else { "link" };
            wrapped(ui, &format!("{} {verb} to it by its old name:", counted(count, "note")), ui_font(12.5), TEXT_DIM);
            for (path, _) in question.notes.iter().take(NAMED) {
                let name = path.strip_prefix(&root).unwrap_or(path).display().to_string();
                wrapped(ui, &name, ui_font(12.5), TEXT);
            }
            if count > NAMED {
                wrapped(ui, &format!("and {} more", count - NAMED), ui_font(12.5), TEXT_DIM);
            }
            let (r, _) = ui.allocate_exact_size(vec2(DIALOG_WIDTH, 60.0), Sense::hover());
            let (button, clicked) = primary_button(ui, r.right() - PAD, r.center().y + 2.0, "Update");
            update = clicked;
            leave = text_button(ui, button.left() - 8.0, r.center().y + 2.0, "Leave them").1;
        });
    if update {
        app.change_links(ctx);
        ctx.request_repaint();
    } else if leave || modal.should_close() {
        app.leave_links();
    }
}

fn wrapped(ui: &mut Ui, text: &str, font: egui::FontId, color: Color32) {
    let galley = ui.painter().layout(text.to_owned(), font, color, DIALOG_WIDTH - 2.0 * PAD);
    let (r, _) = ui.allocate_exact_size(vec2(DIALOG_WIDTH, galley.size().y + 4.0), Sense::hover());
    ui.painter().galley(pos2(r.left() + PAD, r.top()), galley, color);
}

/// The red button, its right edge at `right`.
fn danger_button(ui: &mut Ui, right: f32, center_y: f32, label: &str, clicked: &mut bool) -> Rect {
    let width = ui.painter().layout_no_wrap(label.to_owned(), ui_strong_font(12.0), TEXT).size().x + 24.0;
    let r = Rect::from_min_size(pos2(right - width, center_y - 14.0), vec2(width, 28.0));
    let response = ui.interact(r, ui.scope_id().with(("danger", label)), Sense::click());
    let fill = if response.hovered() { ERROR.gamma_multiply(0.9) } else { ERROR };
    ui.painter().rect_filled(r, 6, fill);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, ui_strong_font(12.0), Color32::WHITE);
    *clicked = response.clicked();
    r
}
