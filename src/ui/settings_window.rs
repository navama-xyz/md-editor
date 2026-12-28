//! The settings window (FR-23, FR-24; design 10a/10b): editor font, font size,
//! word wrap and preview text size. Changes apply and save immediately.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Frame, Id, Modal, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};

use crate::app::MdEditorApp;
use crate::session;
use crate::settings::{EDITOR_SIZES, PREVIEW_SIZES, Settings};
use crate::theme::*;
use crate::ui::path_line;

const WIDTH: f32 = 480.0;
const PAD: f32 = 20.0;
const ROW: f32 = 44.0;
const DROPDOWN_WIDTH: f32 = 220.0;
const BUILT_IN: &str = "Hack (built-in)";

enum Action {
    Close,
    OpenFile,
    Reset,
}

pub fn show(ctx: &egui::Context, app: &mut MdEditorApp) {
    if !app.settings_open {
        return;
    }
    let dropdown_id = Id::unique("settings_dropdown");
    let mut open = ctx.data(|d| d.get_temp::<Dropdown>(dropdown_id).unwrap_or_default());
    // Escape closes a list first, then the window.
    if open != Dropdown::None && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        open = Dropdown::None;
    }

    let mut settings = app.settings.clone();
    let mut action = None;
    let mut font_rect = Rect::NOTHING;
    let mut language_rect = Rect::NOTHING;
    let language_label = crate::spell::label(&settings.spell_language);
    let path = app.settings_file_path().map(|p| session::tilde(&p)).unwrap_or_default();

    let frame = Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(egui::Margin { left: 0, right: 0, top: 0, bottom: 4 })
        .shadow(egui::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(128) });
    let modal = Modal::new(Id::unique("settings_window"))
        .backdrop_color(Color32::from_black_alpha(140))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;

            // Header
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 52.0), Sense::hover());
            ui.painter().text(pos2(r.left() + PAD, r.center().y), Align2::LEFT_CENTER, "Settings", ui_strong_font(16.0), TEXT);
            let close = Rect::from_center_size(pos2(r.right() - 26.0, r.center().y), vec2(28.0, 28.0));
            if icon_button(ui, close, "settings_close", "Close (Escape)") {
                action = Some(Action::Close);
            }
            let c = close.center();
            let stroke = Stroke::new(1.5, TEXT_DIM);
            ui.painter().line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], stroke);
            ui.painter().line_segment([c + vec2(4.0, -4.0), c + vec2(-4.0, 4.0)], stroke);
            divider(ui);

            section(ui, "EDITOR");
            let control = row(ui, "Font", Some("Monospace fonts on this system"), DROPDOWN_WIDTH);
            font_rect = control;
            if dropdown(ui, control, "font", font_label(&settings.editor_font), open == Dropdown::Font) {
                open = if open == Dropdown::Font { Dropdown::None } else { Dropdown::Font };
            }
            let control = row(ui, "Font size", None, 94.0);
            stepper(ui, control, "editor_size", &mut settings.editor_font_size, EDITOR_SIZES);
            let control = row(ui, "Word wrap", Some("Alt+Z"), 34.0);
            switch(ui, control, "wrap", &mut settings.word_wrap);

            section(ui, "PREVIEW");
            let control = row(ui, "Text size", None, 94.0);
            stepper(ui, control, "preview_size", &mut settings.preview_text_size, PREVIEW_SIZES);

            section(ui, "SPELL CHECK");
            let control = row(ui, "Spell check", Some("Underline misspelled words"), 34.0);
            switch(ui, control, "spell", &mut settings.spell_check);
            let control = row(ui, "Language", Some("Dictionaries on this system"), DROPDOWN_WIDTH);
            language_rect = control;
            if dropdown(ui, control, "language", &language_label, open == Dropdown::Language) {
                open = if open == Dropdown::Language { Dropdown::None } else { Dropdown::Language };
            }
            divider(ui);

            // Footer: where the file is, open it, reset.
            let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 56.0), Sense::hover());
            let painter = ui.painter();
            painter.text(pos2(r.left() + PAD, r.center().y - 8.0), Align2::LEFT_CENTER, "Saved automatically to", ui_font(11.0), TEXT_MUTED);
            let reset = text_button(ui, r.right() - PAD, r.center().y, "Reset to defaults");
            let open = text_button(ui, reset.0.left() - 8.0, r.center().y, "Open file");
            path_line(ui, pos2(r.left() + PAD, r.center().y + 8.0), open.0.left() - 12.0, &path);
            if reset.1 {
                action = Some(Action::Reset);
            }
            if open.1 {
                action = Some(Action::OpenFile);
            }
        });

    let list = match open {
        Dropdown::None => None,
        Dropdown::Font => {
            let entries: Vec<(String, String)> = std::iter::once(String::new())
                .chain(app.monospace_fonts().iter().cloned())
                .map(|f| (f.clone(), font_label(&f).to_owned()))
                .collect();
            Some((list(ctx, "font_list", font_rect, &entries, &settings.editor_font), font_rect))
        }
        Dropdown::Language => {
            let entries = app.spell_languages().to_vec();
            Some((list(ctx, "language_list", language_rect, &entries, &settings.spell_language), language_rect))
        }
    };
    if let Some(((chosen, list_rect), button)) = list {
        let clicked_outside = ctx.input(|i| i.pointer.any_click())
            && ctx
                .input(|i| i.pointer.interact_pos())
                .is_some_and(|p| !list_rect.contains(p) && !button.contains(p));
        if let Some(chosen) = chosen {
            match open {
                Dropdown::Font => settings.editor_font = chosen,
                Dropdown::Language => settings.spell_language = chosen,
                Dropdown::None => {}
            }
            open = Dropdown::None;
        } else if clicked_outside {
            open = Dropdown::None;
        }
    }

    if modal.should_close() && open == Dropdown::None {
        action = Some(Action::Close);
    }
    ctx.data_mut(|d| d.insert_temp(dropdown_id, if app.settings_open { open } else { Dropdown::None }));

    app.change_settings(ctx, |s| *s = settings);
    match action {
        Some(Action::Close) => {
            app.settings_open = false;
            ctx.data_mut(|d| d.insert_temp(dropdown_id, Dropdown::None));
        }
        Some(Action::OpenFile) => app.open_settings_file(),
        Some(Action::Reset) => app.change_settings(ctx, |s| *s = Settings::default()),
        None => {}
    }
}

fn divider(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 17.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, BORDER));
}

fn section(ui: &mut Ui, title: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(WIDTH, 28.0), Sense::hover());
    ui.painter().text(pos2(r.left() + PAD, r.bottom() - 4.0), Align2::LEFT_BOTTOM, title, ui_strong_font(11.0), TEXT_MUTED);
}

/// A setting row: label (and hint) on the left. Returns the rect for its control.
fn row(ui: &mut Ui, label: &str, hint: Option<&str>, control_width: f32) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(WIDTH, ROW), Sense::hover());
    let painter = ui.painter();
    let x = r.left() + PAD;
    match hint {
        Some(hint) => {
            painter.text(pos2(x, r.center().y - 8.0), Align2::LEFT_CENTER, label, ui_font(13.0), TEXT);
            painter.text(pos2(x, r.center().y + 9.0), Align2::LEFT_CENTER, hint, ui_font(11.0), TEXT_MUTED);
        }
        None => {
            painter.text(pos2(x, r.center().y), Align2::LEFT_CENTER, label, ui_font(13.0), TEXT);
        }
    }
    let height = if control_width == 34.0 { 20.0 } else { 28.0 };
    Rect::from_min_size(pos2(r.right() - PAD - control_width, r.center().y - height / 2.0), vec2(control_width, height))
}

fn font_label(font: &str) -> &str {
    if font.is_empty() { BUILT_IN } else { font }
}

/// Which dropdown list is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Dropdown {
    #[default]
    None,
    Font,
    Language,
}

/// A dropdown's button showing `label`; true when clicked.
fn dropdown(ui: &mut Ui, rect: Rect, id: &str, label: &str, open: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(("dropdown", id)), Sense::click());
    let painter = ui.painter();
    let border = if open { ACCENT } else { BUTTON_BORDER };
    painter.rect(rect, 6, BG, Stroke::new(1.0, border), StrokeKind::Inside);
    let clip = painter.with_clip_rect(rect.shrink2(vec2(10.0, 0.0)).with_max_x(rect.right() - 24.0));
    clip.text(pos2(rect.left() + 10.0, rect.center().y), Align2::LEFT_CENTER, label, ui_font(13.0), TEXT);
    let c = pos2(rect.right() - 14.0, rect.center().y);
    let dy = if open { -2.0 } else { 2.0 };
    let points = vec![c + vec2(-4.0, -dy), c + vec2(0.0, dy), c + vec2(4.0, -dy)];
    painter.add(egui::Shape::line(points, Stroke::new(1.5, TEXT_DIM)));
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The list under a dropdown (design 10b): `entries` are (value, label).
/// Returns the chosen value when one is clicked, and the list's rect.
fn list(ctx: &egui::Context, id: &str, below: Rect, entries: &[(String, String)], current: &str) -> (Option<String>, Rect) {
    let mut chosen = None;
    let area = egui::Area::new(Id::unique(("settings_list", id)))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos2(below.left(), below.bottom() + 4.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(8)
                .inner_margin(4)
                .shadow(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(102) })
                .show(ui, |ui| {
                    ui.set_width(DROPDOWN_WIDTH - 8.0);
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (value, label) in entries {
                            let (r, response) = ui.allocate_exact_size(vec2(DROPDOWN_WIDTH - 8.0, 30.0), Sense::click());
                            let selected = value == current;
                            let painter = ui.painter().with_clip_rect(r);
                            if response.hovered() {
                                painter.rect_filled(r, 6, ROW_ACTIVE);
                            }
                            let color = if selected { ACCENT } else { TEXT };
                            painter.text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, label, ui_font(13.0), color);
                            if selected {
                                let c = pos2(r.right() - 16.0, r.center().y);
                                let check = vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.0), c + vec2(4.5, -3.5)];
                                painter.add(egui::Shape::line(check, Stroke::new(1.5, ACCENT)));
                            }
                            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                chosen = Some(value.clone());
                            }
                        }
                    });
                });
        });
    (chosen, area.response.rect)
}

/// − value + ; keeps `value` in `range`.
fn stepper(ui: &mut Ui, rect: Rect, id: &str, value: &mut f32, range: (f32, f32)) {
    let painter = ui.painter().clone();
    painter.rect(rect, 6, BG, Stroke::new(1.0, BUTTON_BORDER), StrokeKind::Inside);
    let minus = Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(26.0, 26.0));
    let plus = Rect::from_min_size(pos2(rect.right() - 27.0, rect.top() + 1.0), vec2(26.0, 26.0));
    for (r, label, step) in [(minus, "−", -1.0), (plus, "+", 1.0)] {
        let enabled = if step < 0.0 { *value > range.0 } else { *value < range.1 };
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let response = ui.interact(r, ui.scope_id().with((id, label)), sense);
        if enabled && response.hovered() {
            painter.rect_filled(r, 4, ROW_ACTIVE);
        }
        let color = if enabled { TEXT_DIM } else { TEXT_MUTED.gamma_multiply(0.5) };
        painter.text(r.center(), Align2::CENTER_CENTER, label, ui_font(14.0), color);
        if response.clicked() {
            *value = (*value + step).clamp(range.0, range.1);
        }
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, format!("{}", *value as i32), ui_font(13.0), TEXT);
}

/// An on/off switch (design 10a).
fn switch(ui: &mut Ui, rect: Rect, id: &str, on: &mut bool) {
    let response: Response = ui.interact(rect, ui.scope_id().with(("switch", id)), Sense::click());
    if response.clicked() {
        *on = !*on;
    }
    let painter = ui.painter();
    let (track, knob_x) = if *on { (ACCENT, rect.right() - 10.0) } else { (BUTTON_BORDER, rect.left() + 10.0) };
    painter.rect_filled(rect, 10, track);
    painter.circle_filled(pos2(knob_x, rect.center().y), 8.0, if *on { BG } else { TEXT_DIM });
    response.on_hover_cursor(CursorIcon::PointingHand);
}

/// An outlined text button whose right edge is at `right`; (rect, clicked).
fn text_button(ui: &mut Ui, right: f32, center_y: f32, label: &str) -> (Rect, bool) {
    let width = ui.painter().layout_no_wrap(label.to_owned(), ui_font(12.0), TEXT).size().x + 24.0;
    let r = Rect::from_min_size(pos2(right - width, center_y - 14.0), vec2(width, 28.0));
    let response = ui.interact(r, ui.scope_id().with(label), Sense::click());
    let fill = if response.hovered() { ROW_ACTIVE } else { Color32::TRANSPARENT };
    ui.painter().rect(r, 6, fill, Stroke::new(1.0, BUTTON_BORDER), StrokeKind::Inside);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, ui_font(12.0), TEXT);
    (r, response.clicked())
}

fn icon_button(ui: &mut Ui, rect: Rect, id: &str, tip: &str) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_text(tip);
    if response.hovered() {
        ui.painter().rect_filled(rect, 6, ROW_ACTIVE);
    }
    response.clicked()
}
