//! What the file list's name box and right-click menu do: New File, New
//! Folder, Rename, Trash and Delete (design phase 22).

use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;

use eframe::egui::{self, text_edit::TextEditState};

use super::{MdEditorApp, SidebarTab};
use crate::document::Document;
use crate::links::{self, Rename};
use crate::new_file::{self, Kind, NewFile, renamed};
use crate::session;
use crate::ui::editor::{self, Selection};

/// The right-click menu.
pub struct FileMenu {
    /// What was right-clicked; the open folder for the empty space.
    pub path: PathBuf,
    pub is_dir: bool,
    /// The open folder itself: it only takes new files and folders.
    pub is_root: bool,
    pub pos: egui::Pos2,
}

/// The question before something is deleted for good.
pub struct ConfirmDelete {
    pub path: PathBuf,
    pub title: String,
    /// What is lost, line by line.
    pub loss: Vec<String>,
}

/// The question whether links to a renamed note or folder are updated.
pub struct UpdateLinks {
    pub rename: Rename,
    /// The notes with links to the old name, and how many each has.
    pub notes: Vec<(PathBuf, usize)>,
}

impl UpdateLinks {
    pub fn title(&self) -> String {
        let count = self.notes.iter().map(|(_, n)| n).sum();
        format!("Update {} to {}?", counted(count, "link"), name_of(&self.rename.to))
    }
}

/// "1 link", "2 links".
pub fn counted(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn name_of(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

impl MdEditorApp {
    /// New file (Ctrl+N, the ☰ menu): opens the name box in the folder of the open
    /// note. With no folder open, the system's save dialog asks where it goes.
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
        self.new_in(Kind::File, dir);
    }

    /// Opens the name box for a new note or folder in `dir`.
    pub fn new_in(&mut self, kind: Kind, dir: PathBuf) {
        let Some(tree) = &mut self.folder else {
            return;
        };
        tree.reveal(&dir);
        self.sidebar_tab = SidebarTab::Files;
        self.layout.show_sidebar();
        match &mut self.new_file {
            // Ctrl+N again: back to the box, with the name kept.
            Some(open) if open.dir == dir && open.kind == kind => open.focus = true,
            _ => self.new_file = Some(NewFile::new(kind, dir)),
        }
    }

    /// Opens the name box over the row of the note or folder at `path`.
    pub fn rename_in_list(&mut self, path: &Path, is_dir: bool) {
        if self.is_inside(path) {
            self.new_file = NewFile::rename(path, is_dir);
        }
    }

    /// Enter in the name box: creates or renames. The box stays open when the
    /// name can't be used.
    pub fn use_name(&mut self, ctx: &egui::Context) {
        let Some(new) = &mut self.new_file else {
            return;
        };
        new.focus = true;
        let Ok(Some(path)) = new.path() else {
            return;
        };
        let kind = new.kind.clone();
        let done = match &kind {
            Kind::File => new_file::create(&path),
            Kind::Folder => std::fs::create_dir(&path),
            Kind::RenameFile(from) | Kind::RenameFolder(from) if *from == path => Ok(()),
            Kind::RenameFile(from) | Kind::RenameFolder(from) => new_file::rename(from, &path),
        };
        if let Err(e) = done {
            new.failed = Some(new_file::explain(&e));
            return;
        }
        if let Some(tree) = &mut self.folder {
            tree.refresh();
        }
        match kind {
            Kind::File => {
                self.new_file = None;
                self.open_file(&path);
                self.start_writing(path);
            }
            Kind::Folder => {
                self.leave_name_box();
                self.reveal_in_files(path);
            }
            Kind::RenameFile(from) | Kind::RenameFolder(from) => {
                self.leave_name_box();
                self.follow_rename(&from, &path, ctx);
                self.reveal_row = Some(path.clone());
                if from != path {
                    self.search_links(Rename { from, to: path }, ctx);
                }
            }
        }
    }

    /// Open notes, the recent list and expanded folders follow a rename.
    fn follow_rename(&mut self, from: &Path, to: &Path, ctx: &egui::Context) {
        if let Some(tree) = &mut self.folder {
            tree.renamed(from, to);
        }
        if let Some(new) = self.marked_folder.as_ref().and_then(|dir| renamed(dir, from, to)) {
            self.marked_folder = Some(new);
        }
        for (i, doc) in self.docs.iter_mut().enumerate() {
            let Some(path) = renamed(&doc.path, from, to) else { continue };
            // The text box, with its undo steps, goes by the path.
            let state = TextEditState::load(ctx, editor::text_id(doc));
            doc.path = path;
            if let Some(state) = state {
                state.store(ctx, editor::text_id(doc));
            }
            if self.active == Some(i) {
                self.scroll_sync.set_editor = Some(self.editor_scroll);
            }
        }
        let mut changed = false;
        for recent in &mut self.recent {
            for path in [&mut recent.folder, &mut recent.file] {
                if let Some(new) = renamed(path, from, to) {
                    *path = new;
                    changed = true;
                }
            }
        }
        if changed {
            self.save_recent();
        }
    }

    /// Looks for links to the old name, in the background: a folder can hold
    /// thousands of notes.
    fn search_links(&mut self, rename: Rename, ctx: &egui::Context) {
        let Some(root) = self.folder.as_ref().map(|f| f.root.clone()) else {
            return;
        };
        // The search reads the files.
        self.flush_saves();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let notes = links::find(&root, &rename);
            let _ = tx.send(UpdateLinks { rename, notes });
            ctx.request_repaint();
        });
        self.link_search = Some(rx);
    }

    /// Asks about the links once they are found. Without any, nothing is said.
    pub(super) fn poll_link_search(&mut self) {
        let Some(found) = self.link_search.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        self.link_search = None;
        // It may be gone again by now.
        if !found.notes.is_empty() && found.rename.to.exists() {
            self.update_links = Some(found);
        }
    }

    /// Leave them: the links keep the old name.
    pub fn leave_links(&mut self) {
        if let Some(asked) = self.update_links.take() {
            self.tell(format!("Renamed to {}", name_of(&asked.rename.to)));
        }
    }

    /// Update: changes the links in every note that was found. A note that
    /// can't be changed safely is left alone and named.
    pub fn change_links(&mut self, ctx: &egui::Context) {
        let Some(UpdateLinks { rename, notes }) = self.update_links.take() else {
            return;
        };
        let (mut links, mut changed, mut left) = (0, 0, Vec::new());
        for (path, _) in &notes {
            match self.change_links_in(path, &rename, ctx) {
                Some(0) => {}
                Some(n) => {
                    links += n;
                    changed += 1;
                }
                None => left.push(path),
            }
        }
        let done = format!("Updated {} in {}", counted(links, "link"), counted(changed, "note"));
        let root = self.folder.as_ref().map(|f| f.root.clone()).unwrap_or_default();
        match left.as_slice() {
            [] => self.tell(done),
            [one] => {
                let name = one.strip_prefix(&root).unwrap_or(one).display();
                self.notice = Some(format!("{done}. {name} was left alone."));
            }
            more => self.notice = Some(format!("{done}. {} notes were left alone.", more.len())),
        }
    }

    /// How many links were changed in the note at `path`; `None` when it can't
    /// be changed: it is read-only, or it has changes that aren't settled.
    fn change_links_in(&mut self, path: &Path, rename: &Rename, ctx: &egui::Context) -> Option<usize> {
        // Saving replaces the file, which would work for a read-only one too.
        if std::fs::metadata(path).ok()?.permissions().readonly() {
            return None;
        }
        if let Some(i) = self.docs.iter().position(|d| d.path == path) {
            self.autosave_doc(i);
            let doc = &mut self.docs[i];
            doc.check_disk();
            if doc.is_dirty() || doc.has_conflict() {
                return None;
            }
            let edits = links::edits(&doc.text, path, rename);
            if edits.is_empty() {
                return Some(0);
            }
            let active = self.active == Some(i);
            let (start, end) = if active { self.selection } else { (0, 0) };
            let (text, new_start) = links::apply(&doc.text, &edits, start);
            let (_, new_end) = links::apply(&doc.text, &edits, end);
            // One undo step.
            editor::replace_text(ctx, doc, text, (new_start, new_end));
            if active {
                self.set_selection = Some(Selection { start: new_start, end: new_end, focus: false });
            }
            return doc.save().ok().map(|()| edits.len());
        }
        let mut doc = Document::open(path).ok()?;
        let edits = links::edits(&doc.text, path, rename);
        if edits.is_empty() {
            return Some(0);
        }
        doc.text = links::apply(&doc.text, &edits, 0).0;
        doc.edited();
        doc.save().ok().map(|()| edits.len())
    }

    /// True for a note or folder in the open folder, not that folder itself.
    fn is_inside(&self, path: &Path) -> bool {
        self.folder.as_ref().is_some_and(|f| path != f.root && path.starts_with(&f.root))
    }

    /// Moves a note or folder to the system's trash. Edits are saved first, so
    /// they are in the trash too.
    pub fn trash(&mut self, path: &Path) {
        if !self.is_inside(path) {
            return;
        }
        for i in 0..self.docs.len() {
            if self.docs[i].path.starts_with(path) {
                self.autosave_doc(i);
            }
        }
        if let Some(doc) = self.docs.iter().find(|d| d.path.starts_with(path) && d.is_dirty()) {
            self.notice = Some(format!("{} has unsaved changes. Save it before moving it to the trash.", doc.file_name()));
            return;
        }
        match trash::delete(path) {
            Ok(()) => {
                self.forget(path);
                self.tell(format!("Moved {} to the trash", name_of(path)));
            }
            Err(e) => self.notice = Some(format!("Can't move {} to the trash: {e}", name_of(path))),
        }
    }

    /// Delete in the menu: asks first.
    pub fn ask_delete(&mut self, path: &Path, is_dir: bool) {
        if self.is_inside(path) {
            let title = if is_dir { format!("Delete the folder {}?", name_of(path)) } else { format!("Delete {}?", name_of(path)) };
            self.confirm_delete = Some(ConfirmDelete { path: path.to_owned(), title, loss: new_file::loss(path) });
        }
    }

    /// Deletes the note or folder that was asked about, for good.
    pub fn delete_confirmed(&mut self) {
        let Some(ConfirmDelete { path, .. }) = self.confirm_delete.take().filter(|c| self.is_inside(&c.path)) else {
            return;
        };
        let result = new_file::delete(&path);
        // A folder can be gone in part, so go by what is left.
        if path.symlink_metadata().is_err() {
            self.forget(&path);
        } else if let Some(tree) = &mut self.folder {
            tree.refresh();
        }
        match result {
            Ok(()) => self.tell(format!("Deleted {}", name_of(&path))),
            Err(e) => self.notice = Some(format!("Can't delete {}: {e}", name_of(&path))),
        }
    }

    /// Closes the notes at or in `path`, which is gone, and drops them from
    /// the recent list.
    fn forget(&mut self, path: &Path) {
        let active = self.active_doc().map(|d| d.path.clone());
        self.close_docs(|d| d.path.starts_with(path));
        self.active = active.as_ref().and_then(|a| self.docs.iter().position(|d| d.path == *a));
        if active.is_some() && self.active.is_none() {
            self.cursor = 0;
            self.selection = (0, 0);
            self.set_selection = None;
            self.find.open = false;
        }
        if let Some(tree) = &mut self.folder {
            tree.refresh();
        }
        let before = self.recent.len();
        self.recent.retain(|r| !r.file.starts_with(path));
        if self.recent.len() != before {
            self.save_recent();
        }
    }

    /// Closes the name box (Escape, or when it is done), back to the editor.
    pub(super) fn leave_name_box(&mut self) {
        self.new_file = None;
        if self.active_doc().is_some() {
            let (start, end) = self.selection;
            self.set_selection = Some(Selection { start, end, focus: true });
        }
    }

    /// The save dialog's answer for a new note, when no folder was open.
    pub(super) fn create_picked_file(&mut self, picked: &Path, ctx: &egui::Context) {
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
}
