use std::path::{Path, PathBuf};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ViewportCommand};

use crate::document::{DiskChange, Document};
use crate::folder::{self, FolderTree};
use crate::markdown::{self, LinkTarget};
use crate::picker::FolderPicker;
use crate::sync::ScrollSync;
use crate::watch::FolderWatcher;
use crate::ui::preview::PreviewState;
use crate::{text_stats, theme, ui};

const OPEN_FOLDER: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Files,
    Outline,
}

/// Something waiting for the user to decide about unsaved changes.
pub enum Pending {
    Quit,
    OpenFolder(PathBuf),
}

#[derive(Clone, Copy)]
pub enum PendingChoice {
    SaveAll,
    Discard,
    Cancel,
}

pub struct MdEditorApp {
    pub folder: Option<FolderTree>,
    watcher: Option<FolderWatcher>,
    picker: FolderPicker,
    /// The open file plus any other files with unsaved edits.
    pub docs: Vec<Document>,
    pub active: Option<usize>,
    pub sidebar_tab: SidebarTab,
    /// Cursor of the active document as a char index, updated by the editor.
    pub cursor: usize,
    /// Last error or warning, shown in the status bar.
    pub notice: Option<String>,
    pub pending: Option<Pending>,
    pub preview: PreviewState,
    pub scroll_sync: ScrollSync,
    allow_close: bool,
}

impl MdEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        Self {
            folder: None,
            watcher: None,
            picker: FolderPicker::default(),
            docs: Vec::new(),
            active: None,
            sidebar_tab: SidebarTab::Files,
            cursor: 0,
            notice: None,
            pending: None,
            preview: PreviewState::default(),
            scroll_sync: ScrollSync::default(),
            allow_close: false,
        }
    }

    pub fn active_doc(&self) -> Option<&Document> {
        self.active.and_then(|i| self.docs.get(i))
    }

    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
        self.active.and_then(|i| self.docs.get_mut(i))
    }

    pub fn is_dirty(&self, path: &Path) -> bool {
        self.docs.iter().any(|d| d.path == path && d.is_dirty())
    }

    pub fn dirty_count(&self) -> usize {
        self.docs.iter().filter(|d| d.is_dirty()).count()
    }

    pub fn cursor_line_col(&self) -> (usize, usize) {
        self.active_doc()
            .map(|d| text_stats::line_col(&d.text, self.cursor))
            .unwrap_or((1, 1))
    }

    pub fn word_count(&self) -> usize {
        self.active_doc()
            .map(|d| text_stats::word_count(&d.text))
            .unwrap_or(0)
    }

    pub fn open_folder_dialog(&mut self, ctx: &egui::Context) {
        if self.pending.is_none() {
            self.picker.open(ctx);
        }
    }

    pub fn open_folder(&mut self, root: PathBuf, ctx: &egui::Context) {
        self.set_folder(root, ctx);
    }

    fn set_folder(&mut self, root: PathBuf, ctx: &egui::Context) {
        if self.dirty_count() > 0 {
            self.pending = Some(Pending::OpenFolder(root));
            return;
        }
        self.docs.clear();
        self.active = None;
        self.cursor = 0;
        self.notice = None;
        self.watcher = match FolderWatcher::new(&root, ctx) {
            Ok(w) => Some(w),
            Err(e) => {
                self.notice = Some(format!("Not watching for outside changes: {e}"));
                None
            }
        };
        self.folder = Some(FolderTree::new(root));
    }

    pub fn open_file(&mut self, path: &Path) {
        if self.active_doc().is_some_and(|d| d.path == path) {
            return;
        }
        // Keep only files with unsaved edits besides the one being opened.
        self.docs.retain(|d| d.is_dirty() || d.path == path);
        let index = match self.docs.iter().position(|d| d.path == path) {
            Some(i) => i,
            None => match Document::open(path) {
                Ok(doc) => {
                    self.docs.push(doc);
                    self.docs.len() - 1
                }
                Err(e) => {
                    self.active = None;
                    self.notice = Some(format!("Can't open {}: {e}", path.display()));
                    return;
                }
            },
        };
        self.active = Some(index);
        self.cursor = 0;
        self.notice = None;
        // Images that failed earlier get another try (FR-26).
        self.preview.remote.forget_failures();
    }

    /// Follows a link clicked in the preview.
    pub fn follow_link(&mut self, href: &str) {
        let Some(doc_path) = self.active_doc().map(|d| d.path.clone()) else {
            return;
        };
        match markdown::resolve_link(href, &doc_path) {
            Some(LinkTarget::Web(url)) => self.open_externally(&url),
            Some(LinkTarget::Anchor(anchor)) => self.preview.scroll_to = Some(anchor),
            Some(LinkTarget::File { path, anchor }) => {
                if path.is_file() && folder::is_markdown(&path) {
                    self.open_file(&path);
                    self.preview.scroll_to = anchor;
                } else if path.exists() {
                    self.open_externally(&path.to_string_lossy());
                } else {
                    self.notice = Some(format!("Link target not found: {}", path.display()));
                }
            }
            None => {}
        }
    }

    /// Opens a URL or file with the desktop's default app.
    fn open_externally(&mut self, target: &str) {
        match std::process::Command::new("xdg-open").arg(target).spawn() {
            Ok(mut child) => {
                // Reap the helper process when it exits.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => self.notice = Some(format!("Can't open {target}: {e}")),
        }
    }

    pub fn save_active(&mut self) {
        let Some(doc) = self.active_doc_mut() else {
            return;
        };
        let result = doc.save();
        let name = doc.file_name();
        self.notice = result.err().map(|e| format!("Can't save {name}: {e}"));
    }

    /// Saves every file with unsaved edits; false if any save failed.
    fn save_all(&mut self) -> bool {
        for doc in self.docs.iter_mut().filter(|d| d.is_dirty()) {
            if let Err(e) = doc.save() {
                self.notice = Some(format!("Can't save {}: {e}", doc.file_name()));
                return false;
            }
        }
        true
    }

    pub fn resolve_pending(&mut self, choice: PendingChoice, ctx: &egui::Context) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let proceed = match choice {
            PendingChoice::Cancel => false,
            PendingChoice::Discard => true,
            PendingChoice::SaveAll => self.save_all(),
        };
        if !proceed {
            return;
        }
        match pending {
            Pending::Quit => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Pending::OpenFolder(root) => {
                self.docs.clear();
                self.set_folder(root, ctx);
            }
        }
    }

    /// Reacts to changes on disk: refreshes the tree and checks open files.
    fn handle_disk_changes(&mut self) {
        let Some(paths) = self.watcher.as_ref().and_then(|w| w.changes()) else {
            return;
        };
        if let Some(folder) = &mut self.folder {
            folder.refresh();
        }
        for doc in &mut self.docs {
            if !paths.is_empty() && !paths.contains(&doc.path) {
                continue;
            }
            if doc.check_disk() == DiskChange::Missing {
                self.notice = Some(format!(
                    "{} was deleted or moved outside md-editor. Ctrl+S saves it again.",
                    doc.file_name()
                ));
            }
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN_FOLDER)) {
            self.open_folder_dialog(ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&SAVE)) {
            self.save_active();
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.dirty_count() > 0 {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending = Some(Pending::Quit);
        }
    }
}

impl eframe::App for MdEditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(root) = self.picker.poll() {
            self.set_folder(root, &ctx);
        }
        self.handle_disk_changes();
        self.handle_input(&ctx);

        ui::top_bar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::workspace::show(ui, self);
    }
}
