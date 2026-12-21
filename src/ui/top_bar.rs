//! Top bar: logo, app name, current file path, formatting toolbar, export button.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Frame, Painter, Rect, Sense, Stroke, Ui, pos2,
    text::LayoutJob, vec2,
};

use crate::app::MdEditorApp;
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

const TOOLBAR_LEFT: f32 = 400.0;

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

            // Current file path
            let path_rect = painter.text(
                pos2(rect.left() + 152.0, mid_y),
                Align2::LEFT_CENTER,
                format!("{} / ", app.folder_name),
                ui_font(13.0),
                TEXT_MUTED,
            );
            painter.text(
                pos2(path_rect.right(), mid_y),
                Align2::LEFT_CENTER,
                &app.file_name,
                ui_font(13.0),
                TEXT,
            );

            // Formatting toolbar
            let mut x = rect.left() + TOOLBAR_LEFT;
            for tool in TOOLBAR {
                match tool {
                    Tool::Separator => {
                        painter.vline(x + 2.5, (mid_y - 8.0)..=(mid_y + 8.0), Stroke::new(1.0, BORDER));
                        x += 9.0;
                    }
                    Tool::Button { label, tip, width, style } => {
                        let r = Rect::from_min_size(pos2(x, mid_y - 14.0), vec2(*width, 28.0));
                        let response = ui
                            .interact(r, ui.scope_id().with(("tool", *label)), Sense::click())
                            .on_hover_text(*tip);
                        let color = if response.hovered() {
                            painter.rect_filled(r, 4, ROW_ACTIVE);
                            TEXT
                        } else {
                            TEXT_DIM
                        };
                        draw_glyph(ui, &painter, r, label, *style, color);
                        x += width + 4.0;
                    }
                }
            }

            // Export button (action comes with the DOCX export phase)
            let export = Rect::from_min_size(pos2(rect.right() - 124.0, mid_y - 14.0), vec2(108.0, 28.0));
            let response = ui
                .interact(export, ui.scope_id().with("export"), Sense::click())
                .on_hover_text("Export to DOCX");
            let fill = if response.hovered() { ROW_ACTIVE } else { Color32::TRANSPARENT };
            painter.rect(
                export,
                CornerRadius::same(6),
                fill,
                Stroke::new(1.0, BUTTON_BORDER),
                egui::StrokeKind::Inside,
            );
            painter.text(export.center(), Align2::CENTER_CENTER, "Export DOCX", ui_font(12.0), TEXT);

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
