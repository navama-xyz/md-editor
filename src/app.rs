use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ViewportCommand};

use crate::document::{DiskChange, Document};
use crate::folder::{self, FolderTree};
use crate::markdown::{self, Doc, LinkTarget};
use crate::outline::{self, Heading};
use crate::picker::{Picked, Picker};
use crate::session::{self, Recent, Session};
use crate::sync::ScrollSync;
use crate::watch::FolderWatcher;
use crate::ui::preview::PreviewState;
use crate::{text_stats, theme, ui};

const OPEN_FOLDER: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const OPEN_FILE: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Files,
    Outline,
}

/// Something waiting for the user to decide about unsaved changes.
pub enum Pending {
    Quit,
    /// A folder to open, and a file in it to open next (from the recent list).
    OpenFolder(PathBuf, Option<PathBuf>),
}

/// Space left above a heading the outline jumps to.
const JUMP_MARGIN: f32 = 12.0;

/// How long the session must stay unchanged before it is written.
const SESSION_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub enum PendingChoice {
    SaveAll,
    Discard,
    Cancel,
}

pub struct MdEditorApp {
    pub folder: Option<FolderTree>,
    watcher: Option<FolderWatcher>,
    picker: Picker,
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
    /// Where the session and recent files are kept; `None` disables both.
    state_dir: Option<PathBuf>,
    /// Recently opened files, newest first (FR-08).
    pub recent: Vec<Recent>,
    /// The ☰ menu is open (design 8c).
    pub menu_open: bool,
    /// Cursor to put in the editor on the next frame (session restore, outline jumps).
    pub set_cursor: Option<usize>,
    /// Editor scroll offset, reported by the workspace each frame.
    pub editor_scroll: f32,
    /// Content y of each editor line, from the last frame.
    pub editor_line_tops: Vec<f32>,
    /// The line whose section the outline highlights (see `outline::focus_line`).
    pub editor_focus_line: usize,
    /// Collapsed outline sections of the open file (heading keys).
    pub outline_collapsed: HashSet<String>,
    /// A folder to scroll into view in the Files tab on the next frame.
    pub reveal_row: Option<PathBuf>,
    /// A folder row to flash in the Files tab, and since when (path bar clicks).
    pub flash_row: Option<(PathBuf, Instant)>,
    /// Headings of the parsed document they were taken from, reused until it changes.
    pub outline_cache: Option<(Arc<Doc>, Arc<Vec<Heading>>)>,
    /// Window size and state, as of the last frame.
    window: Option<[f32; 2]>,
    maximized: bool,
    was_focused: bool,
    /// The session as last written, and since when it differs from that.
    session_written: Session,
    session_changed: Option<Instant>,
}

impl MdEditorApp {
    pub fn new(cc: &eframe::CreationContext<'_>, state_dir: Option<PathBuf>, session: Session) -> Self {
        theme::apply(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let recent = state_dir.as_deref().map(session::load_recent).unwrap_or_default();
        Self {
            folder: None,
            watcher: None,
            picker: Picker::default(),
            docs: Vec::new(),
            active: None,
            sidebar_tab: if session.outline { SidebarTab::Outline } else { SidebarTab::Files },
            cursor: 0,
            notice: None,
            pending: None,
            preview: PreviewState::default(),
            scroll_sync: ScrollSync::default(),
            allow_close: false,
            state_dir,
            recent,
            menu_open: false,
            set_cursor: None,
            editor_scroll: 0.0,
            editor_line_tops: Vec::new(),
            editor_focus_line: 0,
            outline_collapsed: HashSet::new(),
            outline_cache: None,
            reveal_row: None,
            flash_row: None,
            window: session.window,
            maximized: session.maximized,
            was_focused: true,
            session_written: session,
            session_changed: None,
        }
    }

    /// Reopens the folder and file from the last session (FR-07).
    /// Anything that no longer exists is skipped.
    pub fn restore(&mut self, session: &Session, ctx: &egui::Context) {
        let Some(root) = session.folder.clone().filter(|f| f.is_dir()) else {
            return;
        };
        self.set_folder(root.clone(), None, ctx);
        if let Some(tree) = &mut self.folder {
            tree.expand(&session.expanded);
        }
        if let Some(file) = session.file.as_ref().filter(|f| f.is_file() && f.starts_with(&root)) {
            self.open_file(file);
            if self.active_doc().is_some() {
                self.set_cursor = Some(session.cursor);
                self.scroll_sync.set_editor = Some(session.scroll);
            }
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
        self.menu_open = false;
        if self.pending.is_none() {
            self.picker.open_folder(ctx);
        }
    }

    pub fn open_file_dialog(&mut self, ctx: &egui::Context) {
        self.menu_open = false;
        if self.pending.is_none() {
            self.picker.open_file(ctx);
        }
    }

    /// Opens a file picked with Open File: in the open folder when it is
    /// inside it, otherwise in its own folder.
    fn open_picked_file(&mut self, file: PathBuf, ctx: &egui::Context) {
        let inside = self.folder.as_ref().is_some_and(|f| file.starts_with(&f.root));
        if inside {
            if let (Some(tree), Some(parent)) = (&mut self.folder, file.parent()) {
                tree.reveal(parent);
            }
            self.open_file(&file);
        } else if let Some(parent) = file.parent() {
            self.set_folder(parent.to_owned(), Some(file.clone()), ctx);
        }
    }

    pub fn open_folder(&mut self, root: PathBuf, ctx: &egui::Context) {
        self.set_folder(root, None, ctx);
    }

    /// Opens a file from the recent list, switching folders if needed.
    pub fn open_recent(&mut self, entry: Recent, ctx: &egui::Context) {
        self.menu_open = false;
        if !entry.file.is_file() {
            self.recent.retain(|r| r.file != entry.file);
            self.save_recent();
            self.notice = Some(format!("{} no longer exists", entry.file.display()));
            return;
        }
        if self.folder.as_ref().is_some_and(|f| f.root == entry.folder) {
            self.open_file(&entry.file);
        } else {
            self.set_folder(entry.folder, Some(entry.file), ctx);
        }
    }

    fn set_folder(&mut self, root: PathBuf, then_open: Option<PathBuf>, ctx: &egui::Context) {
        self.flush_saves();
        if self.dirty_count() > 0 {
            self.pending = Some(Pending::OpenFolder(root, then_open));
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
        if let Some(file) = then_open {
            // Show the file's folders expanded in the sidebar.
            if let (Some(tree), Some(parent)) = (&mut self.folder, file.parent()) {
                let dirs: Vec<PathBuf> = parent.ancestors().map(Path::to_owned).collect();
                tree.expand(&dirs);
            }
            self.open_file(&file);
        }
    }

    pub fn open_file(&mut self, path: &Path) {
        if self.active_doc().is_some_and(|d| d.path == path) {
            return;
        }
        // Switching files saves the one being left (FR-06).
        if let Some(i) = self.active {
            self.autosave_doc(i);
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
        self.outline_collapsed.clear();
        self.editor_line_tops.clear();
        self.editor_focus_line = 0;
        // Images that failed earlier get another try (FR-26).
        self.preview.remote.forget_failures();
        if let Some(folder) = &self.folder {
            let entry = Recent { folder: folder.root.clone(), file: path.to_owned() };
            session::add_recent(&mut self.recent, entry);
            self.save_recent();
        }
    }

    fn save_recent(&mut self) {
        if let Some(dir) = &self.state_dir
            && let Err(e) = session::save_recent(dir, &self.recent)
        {
            self.notice = Some(format!("Can't save the recent files list: {e}"));
        }
    }

    /// Saves document `i` if it has edits waiting for autosave.
    /// A failed save is shown and not retried until the next edit.
    fn autosave_doc(&mut self, i: usize) {
        let Some(doc) = self.docs.get_mut(i).filter(|d| d.autosave_at().is_some()) else {
            return;
        };
        match doc.save() {
            Ok(()) => {
                if self.notice.as_deref().is_some_and(|n| n.starts_with("Can't save")) {
                    self.notice = None;
                }
            }
            Err(e) => {
                doc.cancel_autosave();
                self.notice = Some(format!("Can't save {}: {e}", doc.file_name()));
            }
        }
    }

    /// Saves every file with edits waiting, now (file switch, focus loss, quit).
    /// Files in conflict with the disk, or deleted outside the app, are left alone.
    fn flush_saves(&mut self) {
        for i in 0..self.docs.len() {
            self.autosave_doc(i);
        }
    }

    /// Saves files whose autosave time has come, and wakes up for the next one.
    fn autosave(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let mut next: Option<Instant> = None;
        for i in 0..self.docs.len() {
            match self.docs[i].autosave_at() {
                Some(at) if at <= now => self.autosave_doc(i),
                Some(at) => next = Some(next.map_or(at, |n| n.min(at))),
                None => {}
            }
        }
        if let Some(at) = next {
            ctx.request_repaint_after(at - now);
        }
    }

    /// The session as it stands now.
    fn snapshot(&self) -> Session {
        let doc = self.active_doc();
        Session {
            folder: self.folder.as_ref().map(|f| f.root.clone()),
            expanded: self.folder.as_ref().map(FolderTree::expanded).unwrap_or_default(),
            file: doc.map(|d| d.path.clone()),
            cursor: if doc.is_some() { self.cursor } else { 0 },
            scroll: if doc.is_some() { self.editor_scroll.max(0.0).round() } else { 0.0 },
            window: self.window,
            maximized: self.maximized,
            outline: self.sidebar_tab == SidebarTab::Outline,
        }
    }

    /// Writes the session once it has been stable for a moment (FR-07).
    fn track_session(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let viewport = i.viewport();
            self.maximized = viewport.maximized.unwrap_or(false);
            // Keep the normal size while maximized, so it comes back unmaximized.
            if !self.maximized && let Some(rect) = viewport.inner_rect {
                self.window = Some([rect.width(), rect.height()]);
            }
        });
        if self.set_cursor.is_some() || self.scroll_sync.set_editor.is_some() {
            return;
        }
        let snapshot = self.snapshot();
        if snapshot == self.session_written {
            self.session_changed = None;
            return;
        }
        let since = *self.session_changed.get_or_insert_with(Instant::now);
        let wait = SESSION_DELAY.saturating_sub(since.elapsed());
        if wait.is_zero() {
            self.write_session(snapshot);
        } else {
            ctx.request_repaint_after(wait);
        }
    }

    fn write_session(&mut self, snapshot: Session) {
        if let Some(dir) = &self.state_dir {
            // Losing the session is harmless, so a failed write isn't reported.
            let _ = snapshot.save(dir);
        }
        self.session_written = snapshot;
        self.session_changed = None;
    }

    /// Shows `dir` in the Files tab: expanded, with the folders above it, and
    /// scrolled into view (path bar clicks).
    pub fn reveal_in_files(&mut self, dir: PathBuf) {
        let Some(tree) = &mut self.folder else {
            return;
        };
        tree.reveal(&dir);
        self.sidebar_tab = SidebarTab::Files;
        self.flash_row = Some((dir.clone(), Instant::now()));
        self.reveal_row = Some(dir);
    }

    /// Headings of the open file, from the preview's parse (FR-16).
    pub fn outline(&mut self) -> Option<Arc<Vec<Heading>>> {
        let path = self.active_doc()?.path.clone();
        let doc = self.preview.doc_for(&path)?;
        match &self.outline_cache {
            Some((cached, headings)) if Arc::ptr_eq(cached, &doc) => Some(headings.clone()),
            _ => {
                let headings = Arc::new(outline::headings(&doc));
                self.outline_cache = Some((doc, headings.clone()));
                Some(headings)
            }
        }
    }

    /// Puts the cursor at the start of `line` (0-based) and scrolls the editor
    /// so the line is near the top; the preview follows (outline clicks).
    pub fn jump_to_line(&mut self, line: usize) {
        let Some(doc) = self.active_doc() else {
            return;
        };
        let mut index = 0;
        let mut current = 0;
        for ch in doc.text.chars() {
            if current == line {
                break;
            }
            if ch == '\n' {
                current += 1;
            }
            index += 1;
        }
        self.set_cursor = Some(index);
        if let Some(&y) = self.editor_line_tops.get(line) {
            self.scroll_sync.set_editor = Some((y - JUMP_MARGIN).max(0.0));
        }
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
            Pending::OpenFolder(root, file) => {
                self.docs.clear();
                self.set_folder(root, file, ctx);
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
        // Checked first: Ctrl+O would also match Ctrl+Shift+O.
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN_FILE)) {
            self.open_file_dialog(ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&OPEN_FOLDER)) {
            self.open_folder_dialog(ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&SAVE)) {
            self.save_active();
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.menu_open = false;
        }
        // Leaving the window saves waiting edits (FR-06).
        let focused = ctx.input(|i| i.focused);
        if self.was_focused && !focused {
            self.flush_saves();
        }
        self.was_focused = focused;
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            self.flush_saves();
            // Only files that couldn't be saved need a decision.
            if self.dirty_count() > 0 {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.pending = Some(Pending::Quit);
            }
        }
    }
}

impl eframe::App for MdEditorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        match self.picker.poll() {
            Some(Picked::Folder(root)) => self.set_folder(root, None, &ctx),
            Some(Picked::File(file)) => self.open_picked_file(file, &ctx),
            None => {}
        }
        self.handle_disk_changes();
        self.handle_input(&ctx);

        ui::top_bar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::workspace::show(ui, self);

        self.autosave(&ctx);
        self.track_session(&ctx);
    }

    fn on_exit(&mut self) {
        self.flush_saves();
        self.set_cursor = None;
        self.write_session(self.snapshot());
    }
}
