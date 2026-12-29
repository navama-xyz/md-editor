//! The system Open Folder / Open File dialogs, run on their own thread so the
//! window keeps drawing.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;

/// What the user picked.
pub enum Picked {
    Folder(PathBuf),
    File(PathBuf),
    /// Where to create a new note.
    NewFile(PathBuf),
    /// Where to save a DOCX export.
    ExportTo(PathBuf),
    /// A plugin file to install (RD v0.7 FR-39).
    Plugin(PathBuf),
}

#[derive(Default)]
pub struct Picker {
    pending: Option<Receiver<Option<Picked>>>,
}

impl Picker {
    pub fn open_folder(&mut self, ctx: &egui::Context) {
        self.run(ctx, || {
            rfd::FileDialog::new().set_title("Open Folder").pick_folder().map(Picked::Folder)
        });
    }

    pub fn open_file(&mut self, ctx: &egui::Context) {
        self.run(ctx, || {
            rfd::FileDialog::new()
                .set_title("Open File")
                .add_filter("Markdown", &["md", "markdown"])
                .pick_file()
                .map(Picked::File)
        });
    }

    /// The save dialog for a new note, when no folder is open.
    pub fn new_file(&mut self, ctx: &egui::Context) {
        self.run(ctx, || {
            rfd::FileDialog::new()
                .set_title("New File")
                .add_filter("Markdown", &["md", "markdown"])
                .set_file_name("untitled.md")
                .save_file()
                .map(Picked::NewFile)
        });
    }

    /// Install from file… in the Plugins window: a plugin .so.
    pub fn open_plugin(&mut self, ctx: &egui::Context) {
        self.run(ctx, || {
            rfd::FileDialog::new()
                .set_title("Install plugin")
                .add_filter("Plugin", &["so"])
                .pick_file()
                .map(Picked::Plugin)
        });
    }

    /// The save dialog for a DOCX export, starting at `suggested`.
    pub fn save_docx(&mut self, ctx: &egui::Context, suggested: &std::path::Path) {
        let dir = suggested.parent().map(std::path::Path::to_owned);
        let name = suggested.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.run(ctx, move || {
            let mut dialog = rfd::FileDialog::new()
                .set_title("Export to DOCX")
                .add_filter("Word document", &["docx"])
                .set_file_name(name);
            if let Some(dir) = dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.save_file().map(Picked::ExportTo)
        });
    }

    fn run(&mut self, ctx: &egui::Context, dialog: impl FnOnce() -> Option<Picked> + Send + 'static) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(dialog());
            ctx.request_repaint();
        });
        self.pending = Some(rx);
    }

    /// What the user picked, once the dialog has closed.
    pub fn poll(&mut self) -> Option<Picked> {
        let rx = self.pending.as_ref()?;
        match rx.try_recv() {
            Ok(picked) => {
                self.pending = None;
                picked
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                None
            }
        }
    }
}
