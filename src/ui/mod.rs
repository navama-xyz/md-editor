pub mod about_window;
pub mod banner;
pub mod editor;
pub mod file_menu;
pub mod find_bar;
pub mod panes;
pub mod path_bar;
pub mod plugins_window;
pub mod preview;
pub mod settings_window;
pub mod sidebar;
pub mod spell_menu;
pub mod status_bar;
pub mod text_layout;
pub mod top_bar;
pub mod workspace;

use eframe::egui::{Pos2, Rect, Sense, Ui, text::LayoutJob, text::TextWrapping, vec2};

use crate::theme::{TEXT_DIM, ui_font};

/// A path in a window's footer, on one line from `left` (its left centre) to
/// at most `right`. One that doesn't fit ends in "…" and shows in full on
/// hover. Returns where it was drawn.
fn path_line(ui: &Ui, left: Pos2, right: f32, path: &str) -> Rect {
    let mut job = LayoutJob::simple_singleline(path.to_owned(), ui_font(11.0), TEXT_DIM);
    job.wrap = TextWrapping::truncate_at_width(right - left.x);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let rect = Rect::from_min_size(left - vec2(0.0, galley.size().y / 2.0), galley.size());
    let shortened = galley.elided;
    ui.painter().galley(rect.min, galley, TEXT_DIM);
    if shortened {
        ui.interact(rect, ui.scope_id().with("footer_path"), Sense::hover()).on_hover_text(path);
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, pos2};

    /// A long path stops before the footer's buttons (issue #12).
    #[test]
    fn a_long_path_stops_before_the_buttons() {
        let ctx = Context::default();
        crate::theme::apply(&ctx);
        let long = format!("/run/user/1000/{}/settings", "a-long-folder-name/".repeat(10));
        let mut widths = Vec::new();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for path in ["~/.config/settings", &long] {
                widths.push(path_line(ui, pos2(20.0, 50.0), 220.0, path).width());
            }
        });
        output.textures_delta.clear();
        assert!(widths[0] > 50.0 && widths[0] < 150.0, "a short path keeps its own width: {}", widths[0]);
        assert!(widths[1] > 150.0 && widths[1] <= 200.0, "a long one fills the room and no more: {}", widths[1]);
    }
}
