use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ViewportCommand};

use crate::document::{DiskChange, Document};
use crate::folder::{self, FolderTree};
use crate::layout::{Layout, View};
use crate::markdown::{self, Doc, LinkTarget};
use crate::new_file::{self, NewFile};
use crate::outline::{self, Heading};
use crate::picker::{Picked, Picker};
use crate::session::{self, Recent, Session};
use crate::settings::{self, Settings};
use crate::spell::Speller;
use crate::sync::ScrollSync;
use crate::watch::FolderWatcher;
use crate::ui::editor::{self, Selection};
use crate::ui::find_bar::{self, FindBar};
use crate::ui::preview::PreviewState;
use crate::editing::{self, Format, ListKind};
use crate::{find, paste, text_stats, theme, ui};

// The automation hooks a plugin uses (RD v0.7 FR-43); a child module so it
// can reach the app's own fields.
#[path = "automation.rs"]
mod automation;
pub use automation::Automation;

const NEW_FILE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const OPEN_FOLDER: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const OPEN_FILE: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::O);
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const FIND: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
const REPLACE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::H);
const FIND_NEXT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F3);
const FIND_PREVIOUS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::SHIFT, Key::F3);
const TOGGLE_WRAP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::ALT, Key::Z);
const SETTINGS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma);
const EXPORT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::E);
/// Ctrl+Alt+1/2/3: Split, Editor only, Preview only (RD v0.4 FR-29).
const VIEW_KEYS: [(Key, View); 3] = [(Key::Num1, View::Split), (Key::Num2, View::Editor), (Key::Num3, View::Preview)];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarTab {
    Files,
    Outline,
}

/// The suggestions menu for one misspelled word.
pub struct SpellMenu {
    /// The word's byte range in the file, as of `revision`.
    pub range: std::ops::Range<usize>,
    pub word: String,
    pub suggestions: Vec<String>,
    /// Where it was right-clicked.
    pub pos: egui::Pos2,
    path: PathBuf,
    revision: u64,
}

pub enum SpellAction {
    Replace(String),
    AddToDictionary,
    Ignore,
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
/// How long the status bar shows that something was done, e.g. an export.
const PASSING_NOTICE: Duration = Duration::from_secs(10);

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
    /// The notice that goes away by itself, and when (see `tell`).
    passing_notice: Option<(String, Instant)>,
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
    /// Selection to put in the editor on the next frame (session restore,
    /// outline jumps, search).
    pub set_selection: Option<Selection>,
    /// Selected char range in the editor, from the last frame.
    pub selection: (usize, usize),
    /// Height of the editor's visible area, from the last frame.
    pub editor_viewport: f32,
    /// User settings (FR-23) and where they are stored.
    pub settings: Settings,
    settings_path: Option<PathBuf>,
    /// The file's modification time when last read or written.
    settings_modified: Option<SystemTime>,
    /// The settings window is open (design 10a).
    pub settings_open: bool,
    /// The About window is open (FR-27).
    pub about_open: bool,
    /// The Plugins window, while open (RD v0.7 FR-38).
    pub plugins: Option<ui::plugins_window::PluginsWindow>,
    /// A running plugin and its requests (--mcp, RD v0.7 FR-42).
    pub automation: Option<Automation>,
    /// Main UI parts drawn this frame, and as of the last one, for
    /// `layout.get` (FR-43).
    pub ui_rects: Vec<(&'static str, egui::Rect)>,
    pub ui_rects_last: Vec<(&'static str, egui::Rect)>,
    /// Monospace fonts on the system, listed the first time they are needed.
    mono_fonts: Option<Vec<String>>,
    /// The spell checker (phase 12) and which lines of the open file are code.
    pub speller: Speller,
    spell_code_lines: Option<(PathBuf, u64, Arc<Vec<bool>>)>,
    /// Dictionaries found on the system, listed the first time they are needed.
    spell_languages: Option<Vec<(String, String)>>,
    /// The suggestions menu for a right-clicked misspelled word (design 12a).
    pub spell_menu: Option<SpellMenu>,
    /// A DOCX export waiting for the save dialog: the file and the page size.
    export_pending: Option<(PathBuf, md2docx::PageSize)>,
    /// The find / replace bar (FR-11).
    pub find: FindBar,
    /// A find action from the keyboard (F3, Escape), handled with the bar's own.
    pub find_action: Option<find_bar::Action>,
    /// Editor scroll offset, reported by the workspace each frame.
    pub editor_scroll: f32,
    /// Content y of each editor line, from the last frame.
    pub editor_line_tops: Vec<f32>,
    /// The line whose section the outline highlights (see `outline::focus_line`).
    pub editor_focus_line: usize,
    /// Collapsed outline sections of the open file (heading keys).
    pub outline_collapsed: HashSet<String>,
    /// Sidebar, editor and preview sizes and which are shown (RD v0.4 phase 18).
    pub layout: Layout,
    /// Source line and y of the preview's blocks, from the last frame it was
    /// drawn (outline jumps while the editor is closed).
    pub preview_blocks: Vec<(usize, f32)>,
    /// The box in the Files tab for naming a new note, while it is open.
    pub new_file: Option<NewFile>,
    /// A row to scroll into view in the Files tab on the next frame.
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
        let settings_path = settings::path();
        let (settings, mut notice) =
            settings_path.as_deref().map(Settings::load).unwrap_or_else(|| (Settings::default(), None));
        let settings_modified = settings_path.as_deref().and_then(settings::modified);
        if let Some(warning) = theme::set_fonts(&cc.egui_ctx, &settings.editor_font) {
            notice = Some(warning);
        }
        Self {
            folder: None,
            watcher: None,
            picker: Picker::default(),
            docs: Vec::new(),
            active: None,
            sidebar_tab: if session.outline { SidebarTab::Outline } else { SidebarTab::Files },
            cursor: 0,
            notice,
            passing_notice: None,
            pending: None,
            preview: PreviewState::default(),
            scroll_sync: ScrollSync::default(),
            allow_close: false,
            state_dir,
            recent,
            menu_open: false,
            set_selection: None,
            selection: (0, 0),
            editor_viewport: 0.0,
            settings,
            settings_path,
            settings_modified,
            settings_open: false,
            about_open: false,
            plugins: None,
            automation: None,
            ui_rects: Vec::new(),
            ui_rects_last: Vec::new(),
            mono_fonts: None,
            export_pending: None,
            speller: Speller::new(settings::path().and_then(|p| p.parent().map(|d| d.join("dictionary.txt")))),
            spell_code_lines: None,
            spell_menu: None,
            spell_languages: None,
            find: FindBar::default(),
            find_action: None,
            editor_scroll: 0.0,
            editor_line_tops: Vec::new(),
            editor_focus_line: 0,
            outline_collapsed: HashSet::new(),
            layout: Layout::new(session.layout),
            preview_blocks: Vec::new(),
            outline_cache: None,
            new_file: None,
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
                self.set_selection = Some(Selection { start: session.cursor, end: session.cursor, focus: true });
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

    /// New file (Ctrl+N, the ☰ menu, the + next to the tabs): opens the name
    /// box in the folder of the open note. With no folder open, the system's
    /// save dialog asks where the note goes.
    pub fn new_file(&mut self, ctx: &egui::Context) {
        self.menu_open = false;
        if self.pending.is_some() {
            return;
        }
        let Some(root) = self.folder.as_ref().map(|f| f.root.clone()) else {
            self.picker.new_file(ctx);
            return;
        };
        let beside = self.active_doc().and_then(|d| d.path.parent()).filter(|dir| dir.starts_with(&root) && dir.is_dir());
        let dir = beside.map_or(root, Path::to_owned);
        self.new_file_in(dir);
    }

    /// Opens the name box for a new note in `dir` (the + on a folder's row).
    pub fn new_file_in(&mut self, dir: PathBuf) {
        let Some(tree) = &mut self.folder else {
            return;
        };
        tree.reveal(&dir);
        self.sidebar_tab = SidebarTab::Files;
        self.layout.show_sidebar();
        match &mut self.new_file {
            // Ctrl+N again: back to the box, with the name kept.
            Some(open) if open.dir == dir => open.focus = true,
            _ => self.new_file = Some(NewFile::new(dir)),
        }
    }

    /// Enter in the name box: creates the note and opens it. The box stays
    /// open when the name can't be used.
    pub fn create_new_file(&mut self) {
        let Some(new) = &mut self.new_file else {
            return;
        };
        new.focus = true;
        let Ok(Some(path)) = new.path() else {
            return;
        };
        if let Err(e) = new_file::create(&path) {
            new.failed = Some(new_file::explain(&e));
            return;
        }
        self.new_file = None;
        if let Some(tree) = &mut self.folder {
            tree.refresh();
        }
        self.open_file(&path);
        self.start_writing(path);
    }

    /// Leaves the name box without creating anything (Escape), back to the editor.
    fn cancel_new_file(&mut self) {
        self.new_file = None;
        if self.active_doc().is_some() {
            let (start, end) = self.selection;
            self.set_selection = Some(Selection { start, end, focus: true });
        }
    }

    /// The save dialog's answer for a new note, when no folder was open.
    fn create_picked_file(&mut self, picked: &Path, ctx: &egui::Context) {
        let path = new_file::markdown_path(picked);
        let existed = match new_file::create(&path) {
            Ok(()) => false,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && path.is_file() => true,
            Err(e) => {
                self.notice = Some(format!("Can't create {}: {e}", path.display()));
                return;
            }
        };
        self.open_picked_file(path.clone(), ctx);
        if existed {
            // Whatever the dialog said about replacing it, its text stays.
            self.notice = Some(format!("{} already exists, so it was opened", session::tilde(&path)));
        } else {
            self.start_writing(path);
        }
    }

    /// Puts the cursor in the note just created at `path`.
    fn start_writing(&mut self, path: PathBuf) {
        if self.active_doc().is_none_or(|d| d.path != path) {
            return;
        }
        self.show_editor();
        self.set_selection = Some(Selection { start: 0, end: 0, focus: true });
        self.reveal_row = Some(path);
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
        self.new_file = None;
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
            layout: self.layout.saved,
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
        if self.set_selection.is_some() || self.scroll_sync.set_editor.is_some() {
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

    /// Loads the dictionary for the settings (when spell check is on) and
    /// takes finished loads.
    fn update_speller(&mut self, ctx: &egui::Context) {
        if self.settings.spell_check {
            self.speller.set_language(&self.settings.spell_language, ctx);
        }
        self.speller.poll();
        if let Some(error) = self.speller.error.take() {
            self.notice = Some(error);
        }
    }

    /// Misspelled words on the lines around the editor's view (from the last
    /// frame's layout), as byte ranges.
    pub fn misspelled_in_view(&mut self) -> Vec<std::ops::Range<usize>> {
        if !self.settings.spell_check || !self.speller.ready() {
            return Vec::new();
        }
        let Some(doc) = self.active.and_then(|i| self.docs.get(i)) else {
            return Vec::new();
        };
        let key = (doc.path.clone(), doc.revision());
        let code = match &self.spell_code_lines {
            Some((p, r, lines)) if (p, r) == (&key.0, &key.1) => lines.clone(),
            _ => {
                let lines = Arc::new(crate::spell::code_lines(&doc.text));
                self.spell_code_lines = Some((key.0, key.1, lines.clone()));
                lines
            }
        };
        // Lines in view, with a margin; everything on the first frame of a file.
        const MARGIN: usize = 40;
        let tops = &self.editor_line_tops;
        let (first, last) = if tops.is_empty() {
            (0, 200)
        } else {
            let line_at = |y: f32| tops.partition_point(|&t| t <= y).saturating_sub(1);
            (
                line_at(self.editor_scroll).saturating_sub(MARGIN),
                line_at(self.editor_scroll + self.editor_viewport) + MARGIN,
            )
        };
        let text = doc.text.clone();
        self.speller.misspelled(&text, first..last, &code)
    }

    /// A right-click in the editor: opens the suggestions menu when it is on
    /// a misspelled word.
    pub fn editor_context_click(&mut self, char_index: usize, pos: egui::Pos2, misspelled: &[std::ops::Range<usize>]) {
        let Some(doc) = self.active_doc() else {
            return;
        };
        let at = byte_index(&doc.text, char_index);
        // The pointer may be just past the word's last letter.
        let Some(range) = misspelled.iter().find(|r| r.start <= at && at <= r.end).cloned() else {
            self.spell_menu = None;
            return;
        };
        let word = doc.text[range.clone()].to_owned();
        let suggestions = self.speller.suggest(&word);
        self.spell_menu = Some(SpellMenu { range, word, suggestions, pos, path: doc.path.clone(), revision: doc.revision() });
    }

    /// Carries out a choice from the suggestions menu.
    pub fn spell_action(&mut self, action: SpellAction, ctx: &egui::Context) {
        let Some(menu) = self.spell_menu.take() else {
            return;
        };
        match action {
            SpellAction::Replace(with) => {
                // Only if the text hasn't changed under the menu.
                let Some(doc) = self.active_doc().filter(|d| d.path == menu.path && d.revision() == menu.revision) else {
                    return;
                };
                let edit = editing::insert(&doc.text, menu.range.start, menu.range.end, &with);
                self.apply_edit(edit, ctx);
            }
            SpellAction::AddToDictionary => {
                if let Err(e) = self.speller.add_to_dictionary(&menu.word) {
                    self.notice = Some(e);
                }
            }
            SpellAction::Ignore => self.speller.ignore(&menu.word),
        }
    }

    /// Exports the open file as DOCX at `page` (FR-22): asks where to save,
    /// suggesting the same name next to it. The page size is remembered.
    pub fn export_docx(&mut self, page: md2docx::PageSize, ctx: &egui::Context) {
        self.menu_open = false;
        let Some(path) = self.active_doc().map(|d| d.path.clone()) else {
            return;
        };
        self.change_settings(ctx, |s| s.export_page = page);
        self.export_pending = Some((path.clone(), page));
        self.picker.save_docx(ctx, &path.with_extension("docx"));
    }

    fn finish_export(&mut self, mut out: PathBuf, ctx: &egui::Context) {
        let Some((path, page)) = self.export_pending.take() else {
            return;
        };
        if out.extension().is_none() {
            out.set_extension("docx");
        }
        let Some(doc) = self.docs.iter().find(|d| d.path == path) else {
            self.notice = Some("The file to export is no longer open".into());
            return;
        };
        match crate::export::export(doc, page, &out, &self.preview.remote, ctx) {
            Ok(()) => self.tell(format!("Exported to {}", session::tilde(&out))),
            Err(e) => self.notice = Some(format!("Can't export: {e}")),
        }
    }

    /// Shows `text` in the status bar for a while: something was done.
    /// Errors and warnings go in `notice` directly, and stay.
    fn tell(&mut self, text: String) {
        self.passing_notice = Some((text.clone(), Instant::now() + PASSING_NOTICE));
        self.notice = Some(text);
    }

    /// Takes a passing notice away when its time is over, unless another one
    /// has replaced it.
    fn clear_passing_notice(&mut self, ctx: &egui::Context, now: Instant) {
        let Some((text, until)) = &self.passing_notice else {
            return;
        };
        if self.notice.as_ref() != Some(text) {
            self.passing_notice = None;
        } else if now >= *until {
            self.notice = None;
            self.passing_notice = None;
        } else {
            ctx.request_repaint_after(*until - now);
        }
    }

    pub fn open_settings(&mut self) {
        self.menu_open = false;
        self.settings_open = true;
    }

    /// ☰ menu → Plugins… (RD v0.7 FR-38, design 20a).
    pub fn open_plugins(&mut self) {
        self.menu_open = false;
        self.plugins = Some(ui::plugins_window::PluginsWindow::new());
    }

    /// Install from file… in the Plugins window.
    pub fn pick_plugin(&mut self, ctx: &egui::Context) {
        self.picker.open_plugin(ctx);
    }

    /// Loads the installed plugin at `path` for `feature` and starts it
    /// (`--mcp`, FR-42). Its requests are answered once a frame.
    pub fn start_plugin(&mut self, path: &Path, feature: &str, ctx: &egui::Context) -> Result<(), String> {
        self.automation = Some(Automation::start(path, feature, ctx)?);
        Ok(())
    }

    /// Notes where a main UI part was drawn this frame (`layout.get`).
    pub fn mark(&mut self, part: &'static str, rect: egui::Rect) {
        self.ui_rects.push((part, rect));
    }

    pub fn open_about(&mut self) {
        self.menu_open = false;
        self.about_open = true;
    }

    /// Opens a web page in the default browser.
    pub fn open_url(&mut self, url: &str) {
        self.open_externally(url);
    }

    /// Changes the settings, applies them (fonts only when the font changed)
    /// and saves the file (FR-23).
    pub fn change_settings(&mut self, ctx: &egui::Context, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.clone();
        change(&mut self.settings);
        if self.settings == before {
            return;
        }
        if self.settings.editor_font != before.editor_font {
            self.notice = theme::set_fonts(ctx, &self.settings.editor_font);
        }
        if let Some(path) = &self.settings_path {
            match self.settings.save(path) {
                Ok(()) => self.settings_modified = settings::modified(path),
                Err(e) => self.notice = Some(format!("Can't save settings: {e}")),
            }
        }
    }

    /// Picks up edits made to the settings file outside the app.
    fn reload_settings_if_changed(&mut self, ctx: &egui::Context) {
        let Some(path) = &self.settings_path else {
            return;
        };
        let modified = settings::modified(path);
        if modified == self.settings_modified {
            return;
        }
        self.settings_modified = modified;
        let (loaded, warning) = Settings::load(path);
        if loaded.editor_font != self.settings.editor_font {
            self.notice = theme::set_fonts(ctx, &loaded.editor_font);
        }
        if warning.is_some() {
            self.notice = warning;
        }
        self.settings = loaded;
    }

    pub fn settings_file_path(&self) -> Option<PathBuf> {
        self.settings_path.clone()
    }

    /// Spell check dictionaries for the settings window (cached).
    pub fn spell_languages(&mut self) -> &[(String, String)] {
        self.spell_languages.get_or_insert_with(crate::spell::available_languages)
    }

        /// Monospace font families for the settings window (fontconfig, cached).
    pub fn monospace_fonts(&mut self) -> &[String] {
        self.mono_fonts.get_or_insert_with(crate::fonts::monospace_families)
    }

    /// The settings file, created with the current values if it doesn't exist.
    pub fn settings_file(&mut self) -> Option<PathBuf> {
        let path = self.settings_path.clone()?;
        if !path.exists()
            && let Err(e) = self.settings.save(&path)
        {
            self.notice = Some(format!("Can't create the settings file: {e}"));
            return None;
        }
        self.settings_modified = settings::modified(&path);
        Some(path)
    }

    /// Opens the settings file in the desktop's text editor.
    pub fn open_settings_file(&mut self) {
        if let Some(path) = self.settings_file() {
            self.open_externally(&path.to_string_lossy());
        }
    }

    /// Applies a formatting command to the selection (toolbar, shortcuts) and
    /// puts focus back in the editor.
    pub fn format(&mut self, format: Format, ctx: &egui::Context) {
        let Some(doc) = self.active_doc() else {
            return;
        };
        let (start, end) = self.editor_selection(ctx, doc);
        let edit = editing::apply(format, &doc.text, start, end);
        self.apply_edit(edit, ctx);
    }

    /// The editor's selection as byte offsets (start ≤ end), read from the
    /// text box itself so it is current even within a frame.
    fn editor_selection(&self, ctx: &egui::Context, doc: &Document) -> (usize, usize) {
        let state = egui::text_edit::TextEditState::load(ctx, editor::text_id(doc));
        let (a, b) = state
            .and_then(|s| s.cursor.char_range())
            .map(|r| (r.primary.index.0, r.secondary.index.0))
            .unwrap_or(self.selection);
        (byte_index(&doc.text, a.min(b)), byte_index(&doc.text, a.max(b)))
    }

    /// Writes an edit into the open file as one undo step, keeps the editor focused.
    fn apply_edit(&mut self, edit: editing::Edit, ctx: &egui::Context) {
        let Some(doc) = self.active_doc_mut() else {
            return;
        };
        let start = find::char_index(&edit.text, edit.start);
        let end = find::char_index(&edit.text, edit.end);
        editor::replace_text(ctx, doc, edit.text, (start, end));
        self.set_selection = Some(Selection { start, end, focus: true });
    }

    /// Editing keys while the editor has focus: formatting shortcuts (FR-19),
    /// Enter / Tab on lists (FR-20) and pasted images (FR-21).
    fn handle_editor_keys(&mut self, ctx: &egui::Context) {
        let Some(doc) = self.active_doc() else {
            return;
        };
        if !ctx.memory(|m| m.has_focus(editor::text_id(doc))) {
            return;
        }
        let ctrl = Modifiers::COMMAND;
        let ctrl_shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
        // The text box undoes by itself, and reads the key as typed on the layout.
        let is_undo = |e: &egui::Event| {
            matches!(e, egui::Event::Key { key: Key::Z, pressed: true, modifiers: m, .. } if m.matches_exact(ctrl))
        };
        if ctx.input(|i| i.events.iter().any(is_undo)) && !editor::skip_caret_undo(ctx, doc) {
            ctx.input_mut(|i| i.events.retain(|e| !is_undo(e)));
        }
        let mut shortcuts = vec![
            (ctrl, Key::B, Format::Bold),
            (ctrl, Key::I, Format::Italic),
            (ctrl_shift, Key::X, Format::Strike),
            (ctrl, Key::E, Format::Code),
            (ctrl, Key::K, Format::Link),
            (ctrl_shift, Key::Num7, Format::List(ListKind::Numbered)),
            (ctrl_shift, Key::Num8, Format::List(ListKind::Bullet)),
            (ctrl_shift, Key::Num9, Format::List(ListKind::Task { checked: false })),
            (ctrl_shift, Key::Num0, Format::List(ListKind::Task { checked: true })),
            (ctrl, Key::Num0, Format::Heading(0)),
        ];
        let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6];
        shortcuts.extend(digits.into_iter().zip(1..).map(|(key, level)| (ctrl, key, Format::Heading(level))));
        for (modifiers, key, format) in shortcuts {
            if take_key(ctx, modifiers, key) {
                self.format(format, ctx);
                return;
            }
        }

        let (start, end) = self.editor_selection(ctx, doc);
        let list_edit = if key_down(ctx, Modifiers::NONE, Key::Enter) && start == end {
            editing::enter(&doc.text, start).map(|e| (Modifiers::NONE, Key::Enter, e))
        } else if key_down(ctx, Modifiers::NONE, Key::Tab) {
            editing::indent(&doc.text, start, end, false).map(|e| (Modifiers::NONE, Key::Tab, e))
        } else if key_down(ctx, Modifiers::SHIFT, Key::Tab) {
            editing::indent(&doc.text, start, end, true).map(|e| (Modifiers::SHIFT, Key::Tab, e))
        } else {
            None
        };
        if let Some((modifiers, key, edit)) = list_edit {
            take_key(ctx, modifiers, key);
            self.apply_edit(edit, ctx);
            return;
        }

        // An image on the clipboard (with no text) arrives as PasteImage.
        let image = ctx.input_mut(|i| {
            let at = i.events.iter().position(|e| matches!(e, egui::Event::PasteImage(_)))?;
            match i.events.remove(at) {
                egui::Event::PasteImage(image) => Some(image),
                _ => None,
            }
        });
        if let Some(image) = image {
            self.paste_image(&image, ctx);
        }
    }

    /// Saves a pasted image under `assets/` and links it at the cursor (FR-21).
    fn paste_image(&mut self, image: &egui::ColorImage, ctx: &egui::Context) {
        let Some(doc) = self.active_doc() else {
            return;
        };
        let dir = doc.path.parent().unwrap_or(Path::new(".")).to_owned();
        match paste::save_image(&dir, image) {
            Ok(relative) => {
                let (start, end) = self.editor_selection(ctx, doc);
                let edit = editing::insert(&doc.text, start, end, &format!("![]({relative})"));
                self.apply_edit(edit, ctx);
                self.tell(format!("Saved pasted image as {relative}"));
            }
            Err(e) => self.notice = Some(format!("Can't save the pasted image: {e}")),
        }
    }

    /// Opens the find bar (Ctrl+F) or find and replace (Ctrl+H), starting from
    /// the selected text when there is any.
    pub fn open_find(&mut self, replace: bool) {
        self.menu_open = false;
        self.show_editor();
        let selected = self.active_doc().and_then(|doc| {
            let (start, end) = self.selection;
            (start < end).then(|| doc.text.chars().skip(start).take(end - start).collect::<String>())
        });
        let replace = replace || (self.find.open && self.find.replace && selected.is_none());
        self.find.open(replace, selected);
        self.find_action = Some(find_bar::Action::Search);
    }

    /// Switches the view (FR-29): the path bar's switch and Ctrl+Alt+1/2/3.
    pub fn set_view(&mut self, view: View) {
        self.layout.set_view(view);
    }

    /// Find works in the editor: with the editor closed, back to Split.
    fn show_editor(&mut self) {
        if !self.layout.saved.view.shows_editor() {
            self.layout.saved.view = View::Split;
        }
    }

    /// F3 / Shift+F3: the next or previous match, opening the bar if needed.
    fn find_step(&mut self, forward: bool) {
        self.show_editor();
        if !self.find.open {
            self.find.open(false, None);
        }
        self.find_action = Some(if forward { find_bar::Action::Next } else { find_bar::Action::Previous });
    }

    /// Carries out a find bar action on the open file.
    pub fn handle_find(&mut self, action: find_bar::Action, ctx: &egui::Context) {
        use find_bar::Action;
        let Some(i) = self.active else {
            return;
        };
        if action == Action::Close {
            self.find.open = false;
            // Back to the editor, with the current match selected.
            let doc = &self.docs[i];
            let selection = match self.find.current_range() {
                Some(r) if r.end <= doc.text.len() => (
                    find::char_index(&doc.text, r.start),
                    find::char_index(&doc.text, r.end),
                ),
                _ => self.selection,
            };
            self.set_selection = Some(Selection { start: selection.0, end: selection.1, focus: true });
            return;
        }
        self.find.refresh(&self.docs[i]);
        match action {
            Action::Search => {
                let from = byte_index(&self.docs[i].text, self.selection.0);
                self.find.select_from(from);
            }
            Action::Next | Action::Previous => {
                if self.find.current.is_none() {
                    let from = byte_index(&self.docs[i].text, self.selection.1);
                    self.find.select_from(from);
                } else {
                    self.find.step(action == Action::Next);
                }
            }
            Action::Replace => {
                let Some(range) = self.find.current_range() else {
                    // None is current, e.g. after undoing Replace all: go to the
                    // next one, so it shows what the next press replaces.
                    let from = byte_index(&self.docs[i].text, self.selection.1);
                    self.find.select_from(from);
                    self.show_current_match();
                    self.focus_editor_after_click(self.selection.0, ctx);
                    return;
                };
                let Some(Ok(search)) = find::Search::new(&self.find.query, self.find.options) else {
                    return;
                };
                let doc = &mut self.docs[i];
                let with = search.replacement_for(&doc.text, range.clone(), &self.find.replacement);
                let mut text = doc.text.clone();
                text.replace_range(range.clone(), &with);
                let after = range.start + with.len();
                let cursor = find::char_index(&text, after);
                editor::replace_text(ctx, doc, text, (cursor, cursor));
                self.find.refresh(&self.docs[i]);
                self.find.select_from(after);
                self.show_current_match();
                self.focus_editor_after_click(cursor, ctx);
                return;
            }
            Action::ReplaceAll => {
                let Some(Ok(search)) = find::Search::new(&self.find.query, self.find.options) else {
                    return;
                };
                let doc = &mut self.docs[i];
                let (text, count) = search.replace_all(&doc.text, &self.find.replacement);
                if count > 0 {
                    let cursor = self.selection.0.min(text.chars().count());
                    editor::replace_text(ctx, doc, text, (cursor, cursor));
                    // So Ctrl+Z works right after the click.
                    self.set_selection = Some(Selection { start: cursor, end: cursor, focus: true });
                    self.tell(format!("Replaced {count} {}", if count == 1 { "match" } else { "matches" }));
                }
                self.find.refresh(&self.docs[i]);
                self.find.current = None;
                return;
            }
            Action::Close => unreachable!(),
        }
        self.show_current_match();
    }

    /// After a click on Replace the editor gets the focus, so Ctrl+Z works at
    /// once: on the match about to be selected, or else at `cursor`. Enter in
    /// the replacement box keeps the focus there.
    fn focus_editor_after_click(&mut self, cursor: usize, ctx: &egui::Context) {
        // The editor itself may still have it here, and lose it to the click when drawn.
        let editor = self.active_doc().map(editor::text_id);
        if ctx.memory(|m| m.focused().is_none_or(|id| Some(id) == editor)) {
            let sel = self.set_selection.unwrap_or(Selection { start: cursor, end: cursor, focus: true });
            self.set_selection = Some(Selection { focus: true, ..sel });
        }
    }

    /// Selects the current match in the editor (keeping focus in the find bar)
    /// and scrolls it into view when it isn't.
    fn show_current_match(&mut self) {
        let (Some(range), Some(doc)) = (self.find.current_range(), self.active_doc()) else {
            return;
        };
        if range.end > doc.text.len() {
            return;
        }
        let start = find::char_index(&doc.text, range.start);
        let end = start + doc.text[range.clone()].chars().count();
        let line = doc.text[..range.start].matches('\n').count();
        self.set_selection = Some(Selection { start, end, focus: false });
        if let Some(&y) = self.editor_line_tops.get(line) {
            let (top, height) = (self.editor_scroll, self.editor_viewport);
            let visible = y >= top && y + self.settings.editor_line_height() <= top + height;
            if !visible {
                self.scroll_sync.set_editor = Some((y - height / 3.0).max(0.0));
            }
        }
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
        self.set_selection = Some(Selection { start: index, end: index, focus: true });
        if !self.layout.saved.view.shows_editor() {
            // Preview only: scroll the preview to the heading's block instead.
            let block = self.preview_blocks.iter().take_while(|&&(l, _)| l <= line).last();
            if let Some(&(_, y)) = block {
                self.scroll_sync.set_preview = Some((y - JUMP_MARGIN).max(0.0));
            }
        } else if let Some(&y) = self.editor_line_tops.get(line) {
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
        // Not under a settings, About or Plugins window, where the box would be out of reach.
        let window_open = self.settings_open || self.about_open || self.plugins.is_some();
        if ctx.input_mut(|i| i.consume_shortcut(&NEW_FILE)) && !window_open {
            self.new_file(ctx);
        }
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
        if self.active_doc().is_some() {
            if ctx.input_mut(|i| i.consume_shortcut(&FIND)) {
                self.open_find(false);
            }
            if ctx.input_mut(|i| i.consume_shortcut(&REPLACE)) {
                self.open_find(true);
            }
            // Checked first: F3 would also match Shift+F3.
            if ctx.input_mut(|i| i.consume_shortcut(&FIND_PREVIOUS)) {
                self.find_step(false);
            }
            if ctx.input_mut(|i| i.consume_shortcut(&FIND_NEXT)) {
                self.find_step(true);
            }
        }
        // Layout (RD v0.5 FR-29, FR-32); by physical key, so they work on any layout.
        if take_key(ctx, Modifiers::COMMAND, Key::Backslash) {
            self.layout.toggle_sidebar(ctx.input(|i| i.time));
        }
        for (key, view) in VIEW_KEYS {
            if take_key(ctx, Modifiers::COMMAND.plus(Modifiers::ALT), key) {
                self.set_view(view);
            }
        }
        self.handle_editor_keys(ctx);
        if ctx.input_mut(|i| i.consume_shortcut(&TOGGLE_WRAP)) {
            self.change_settings(ctx, |s| s.word_wrap = !s.word_wrap);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&SETTINGS)) {
            self.open_settings();
        }
        if self.active_doc().is_some() && ctx.input_mut(|i| i.consume_shortcut(&EXPORT)) {
            self.export_docx(self.settings.export_page, ctx);
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.spell_menu.is_some() {
                self.spell_menu = None;
            } else if self.menu_open {
                self.menu_open = false;
            } else if self.new_file.is_some() {
                self.cancel_new_file();
            } else if self.find.open {
                self.find_action = Some(find_bar::Action::Close);
            }
        }
        // Leaving the window saves waiting edits (FR-06).
        let focused = ctx.input(|i| i.focused);
        if self.was_focused && !focused {
            self.flush_saves();
        }
        if !self.was_focused && focused {
            self.reload_settings_if_changed(ctx);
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
        self.ui_rects_last = std::mem::take(&mut self.ui_rects);
        self.serve_plugin(&ctx);
        ui::panes::update_drag(&ctx, &mut self.layout);
        match self.picker.poll() {
            Some(Picked::Folder(root)) => self.set_folder(root, None, &ctx),
            Some(Picked::File(file)) => self.open_picked_file(file, &ctx),
            Some(Picked::NewFile(file)) => self.create_picked_file(&file, &ctx),
            Some(Picked::ExportTo(out)) => self.finish_export(out, &ctx),
            Some(Picked::Plugin(file)) => {
                if let Some(window) = self.plugins.as_mut() {
                    window.picked(file);
                }
            }
            None => {}
        }
        self.handle_disk_changes();
        self.clear_passing_notice(&ctx, Instant::now());
        self.update_speller(&ctx);
        self.handle_input(&ctx);
        // The name box goes away with the file list.
        if self.sidebar_tab != SidebarTab::Files || !self.layout.saved.sidebar_shown {
            self.new_file = None;
        }

        ui::top_bar::show(ui, self);
        ui::status_bar::show(ui, self);
        ui::sidebar::show(ui, self);
        ui::workspace::show(ui, self);
        ui::spell_menu::show(&ctx, self);
        ui::settings_window::show(&ctx, self);
        ui::about_window::show(&ctx, self);
        ui::plugins_window::show(&ctx, self);
        let screen = ctx.content_rect();
        self.mark("window", screen);
        if let Some(automation) = self.automation.as_mut() {
            automation.after_frame(&ctx);
        }

        self.autosave(&ctx);
        self.track_session(&ctx);
    }

    /// Simulated input from a plugin (FR-43), one batch a frame.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        let now = ctx.input(|i| i.time);
        if let Some(batch) = self.automation.as_mut().and_then(|a| a.next_input(now)) {
            raw_input.events.extend(batch);
            ctx.request_repaint_after(automation::FRAME);
        }
    }

    fn on_exit(&mut self) {
        if let Some(automation) = self.automation.as_mut() {
            automation.leave();
        }
        self.flush_saves();
        self.set_selection = None;
        self.write_session(self.snapshot());
    }
}

/// Byte offset of char index `chars` in `text` (the end when it is past it).
fn byte_index(text: &str, chars: usize) -> usize {
    text.char_indices().nth(chars).map_or(text.len(), |(b, _)| b)
}

/// True when `key` is pressed this frame with exactly `modifiers` (by logical
/// or physical key, so Ctrl+Shift+8 works whatever Shift+8 types).
fn key_down(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> bool {
    ctx.input(|i| i.events.iter().any(|e| key_matches(e, modifiers, key)))
}

/// Like `key_down`, and removes the key press so the text box doesn't see it.
fn take_key(ctx: &egui::Context, modifiers: Modifiers, key: Key) -> bool {
    ctx.input_mut(|i| {
        let before = i.events.len();
        i.events.retain(|e| !key_matches(e, modifiers, key));
        i.events.len() != before
    })
}

fn key_matches(event: &egui::Event, modifiers: Modifiers, key: Key) -> bool {
    matches!(
        event,
        egui::Event::Key { key: k, physical_key, pressed: true, modifiers: m, .. }
            if (*k == key || *physical_key == Some(key)) && m.matches_exact(modifiers)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_match_physical_keys_and_exact_modifiers() {
        let ctrl_shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
        // Shift+8 types "*", but the key is still the 8 key.
        let star = egui::Event::Key {
            key: Key::Plus,
            physical_key: Some(Key::Num8),
            pressed: true,
            repeat: false,
            modifiers: ctrl_shift,
        };
        assert!(key_matches(&star, ctrl_shift, Key::Num8));
        assert!(!key_matches(&star, Modifiers::COMMAND, Key::Num8));
        let enter = egui::Event::Key {
            key: Key::Enter,
            physical_key: Some(Key::Enter),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::SHIFT,
        };
        assert!(!key_matches(&enter, Modifiers::NONE, Key::Enter));
        assert_eq!(byte_index("café", 4), 5);
    }
}
