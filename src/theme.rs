//! Colours, fonts and egui style for the dark theme (design/main-window.figcraft).

use std::sync::Arc;

use crate::fonts;

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals,
};

// Surfaces
pub const BG: Color32 = Color32::from_rgb(0x16, 0x17, 0x1B);
pub const PANEL: Color32 = Color32::from_rgb(0x1C, 0x1D, 0x22);
pub const PREVIEW_BG: Color32 = Color32::from_rgb(0x1A, 0x1B, 0x20);
pub const ACTIVE_LINE: Color32 = Color32::from_rgb(0x1D, 0x1E, 0x24);
pub const ROW_ACTIVE: Color32 = Color32::from_rgb(0x26, 0x27, 0x2D);
pub const BORDER: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x33);
pub const BUTTON_BORDER: Color32 = Color32::from_rgb(0x3A, 0x3C, 0x44);

// Text
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE6, 0xE6);
pub const TEXT_EDITOR: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD8);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x9A, 0x9C, 0xA5);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x6B, 0x6E, 0x78);
pub const LINE_NUMBER: Color32 = Color32::from_rgb(0x4A, 0x4D, 0x57);
pub const TEXT_CODE: Color32 = Color32::from_rgb(0xB8, 0xBA, 0xC2);

// Preview (design page "Phase 3 – Preview")
pub const PREVIEW_TEXT: Color32 = Color32::from_rgb(0xC9, 0xCA, 0xD0);
pub const PREVIEW_HEADING: Color32 = Color32::from_rgb(0xF0, 0xF0, 0xF2);
pub const CODE_BLOCK_BG: Color32 = Color32::from_rgb(0x22, 0x23, 0x2A);
pub const INLINE_CODE_BG: Color32 = Color32::from_rgb(0x2A, 0x2B, 0x32);
pub const PLACEHOLDER_BG: Color32 = Color32::from_rgb(0x1E, 0x1F, 0x25);

// Accent (Markdown-icon yellow)
/// Errors: invalid patterns, misspelled words.
pub const ERROR: Color32 = Color32::from_rgb(0xE5, 0x48, 0x4D);
pub const ACCENT: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);

// Sizes from the design
pub const TOP_BAR_HEIGHT: f32 = 44.0;
pub const STATUS_BAR_HEIGHT: f32 = 24.0;

/// Font family for semi-bold UI text (Inter SemiBold).
pub fn ui_strong() -> FontFamily {
    FontFamily::Name("ui-strong".into())
}

/// Font family for bold monospace text (Hack Bold).
pub fn mono_bold() -> FontFamily {
    FontFamily::Name("mono-bold".into())
}

pub fn ui_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn ui_strong_font(size: f32) -> FontId {
    FontId::new(size, ui_strong())
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// The editor's font, from the settings (FR-24); Hack unless changed.
pub fn editor_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("editor".into()))
}

pub fn editor_bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("editor-bold".into()))
}

/// Bundled fonts (Inter for the UI, Hack for code), the editor font from the
/// settings and a system CJK font as the last fallback everywhere (D-025).
fn font_definitions(editor: Option<&(fonts::Face, fonts::Face)>, cjk: Option<&fonts::Face>) -> FontDefinitions {
    let mut defs = FontDefinitions::empty();
    let mut add = |name: &str, data: FontData| {
        defs.font_data.insert(name.to_owned(), Arc::new(data));
    };
    add("inter", FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")));
    add("inter-semibold", FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf")));
    add("hack", FontData::from_static(include_bytes!("../assets/fonts/Hack-Regular.ttf")));
    add("hack-bold", FontData::from_static(include_bytes!("../assets/fonts/Hack-Bold.ttf")));
    if let Some((regular, bold)) = editor {
        add("user", regular.data(false));
        add("user-bold", bold.data(true));
    }
    if let Some(face) = cjk {
        add("cjk", face.data(false));
    }

    let user: &[&str] = if editor.is_some() { &["user"] } else { &[] };
    let user_bold: &[&str] = if editor.is_some() { &["user-bold"] } else { &[] };
    // Each family falls back to the next fonts for missing glyphs.
    let families: [(FontFamily, Vec<&str>); 6] = [
        (FontFamily::Proportional, vec!["inter", "hack"]),
        (ui_strong(), vec!["inter-semibold", "inter"]),
        (FontFamily::Monospace, vec!["hack", "inter"]),
        (mono_bold(), vec!["hack-bold", "hack"]),
        (FontFamily::Name("editor".into()), [user, &["hack", "inter"]].concat()),
        (FontFamily::Name("editor-bold".into()), [user_bold, &["hack-bold", "hack"]].concat()),
    ];
    for (family, mut names) in families {
        if cjk.is_some() {
            names.push("cjk");
        }
        defs.families.insert(family, names.into_iter().map(str::to_owned).collect());
    }
    defs
}

/// Sets the fonts for an editor font family ("" for the built-in Hack).
/// Returns a warning when that font isn't installed.
pub fn set_fonts(ctx: &egui::Context, editor_font: &str) -> Option<String> {
    let mut warning = None;
    let editor = if editor_font.is_empty() {
        None
    } else {
        let face = |bold| fonts::find(editor_font, bold).and_then(|(file, index)| fonts::load(&file, index));
        let regular = face(false);
        if regular.is_none() {
            warning = Some(format!("Font \"{editor_font}\" isn't installed; using Hack"));
        }
        // Without a bold face, headings use the regular one.
        regular.map(|r| (r.clone(), face(true).unwrap_or(r)))
    };
    ctx.set_fonts(font_definitions(editor.as_ref(), fonts::cjk().as_ref()));
    crate::ui::text_layout::fonts_changed(ctx);
    warning
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = BG;
    visuals.hyperlink_color = ACCENT;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT.linear_multiply(0.28);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.text_cursor.stroke = Stroke::new(2.0, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.hovered.weak_bg_fill = ROW_ACTIVE;
    visuals.widgets.hovered.bg_fill = ROW_ACTIVE;
    visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    visuals.widgets.active.weak_bg_fill = BORDER;
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.style_mut_of(egui::Theme::Dark, |style| {
        style.text_styles = [
            (TextStyle::Small, ui_font(11.0)),
            (TextStyle::Body, ui_font(13.0)),
            (TextStyle::Button, ui_font(13.0)),
            (TextStyle::Heading, ui_strong_font(14.0)),
            (TextStyle::Monospace, mono_font(13.0)),
        ]
        .into();
    });
}

/// Draws the app logo (the app icon without the band, design 14b; RD D-055)
/// so its tile fills `rect`.
/// The icon images have a transparent margin of 32/448 of the tile's size.
pub fn paint_logo(ui: &egui::Ui, rect: egui::Rect) {
    let pixels = rect.width() * ui.ctx().pixels_per_point();
    let (uri, bytes): (&str, &'static [u8]) = if pixels <= 56.0 {
        ("bytes://md-editor-logo-64.png", include_bytes!("../assets/icons/logo-64.png"))
    } else if pixels <= 112.0 {
        ("bytes://md-editor-logo-128.png", include_bytes!("../assets/icons/logo-128.png"))
    } else {
        ("bytes://md-editor-logo-256.png", include_bytes!("../assets/icons/md-editor.png"))
    };
    let margin = rect.width() * 32.0 / 448.0;
    egui::Image::from_bytes(uri, bytes).paint_at(ui, rect.expand(margin));
}
