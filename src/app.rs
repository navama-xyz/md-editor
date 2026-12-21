use eframe::egui;

use crate::{text_stats, theme, ui};

/// Placeholder document until opening files is built in a later phase.
const SAMPLE_DOCUMENT: &str = "\
# md-editor

A **lightweight** Markdown editor for Linux,
built with Rust and egui.

## Features

- Live preview with synced scrolling
- Folder sidebar and outline
- [x] Autosave
- [ ] Export to DOCX

> Minimal, clean, dark.

```rust
fn main() {
    md_editor::run();
}
```

See [the guide](docs/guide.md).
";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Files,
    Outline,
}

pub struct MdEditorApp {
    pub folder_name: String,
    pub file_name: String,
    pub text: String,
    pub sidebar_tab: SidebarTab,
    /// Cursor as a char index into `text`, updated by the editor each frame.
    pub cursor: usize,
}

impl MdEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        Self {
            folder_name: "my-notes".to_owned(),
            file_name: "README.md".to_owned(),
            text: SAMPLE_DOCUMENT.to_owned(),
            sidebar_tab: SidebarTab::Files,
            cursor: 0,
        }
    }

    pub fn cursor_line_col(&self) -> (usize, usize) {
        text_stats::line_col(&self.text, self.cursor)
    }

    pub fn word_count(&self) -> usize {
        text_stats::word_count(&self.text)
    }
}

impl eframe::App for MdEditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui::top_bar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::workspace::show(ui, self);
    }
}
