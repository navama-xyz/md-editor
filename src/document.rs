//! An open Markdown file: its text, what is on disk, and changes made outside the app.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long after the last edit a file is saved on its own.
pub const AUTOSAVE_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    pub fn label(self) -> &'static str {
        match self {
            LineEnding::Lf => "LF",
            LineEnding::CrLf => "CRLF",
        }
    }
}

#[derive(Debug)]
pub enum OpenError {
    Io(io::Error),
    NotUtf8,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Io(e) => write!(f, "{e}"),
            OpenError::NotUtf8 => write!(f, "not valid UTF-8"),
        }
    }
}

/// What `check_disk` found.
#[derive(Debug, PartialEq, Eq)]
pub enum DiskChange {
    /// Disk matches what we last loaded or saved.
    Unchanged,
    /// Changed on disk with no unsaved edits here: reloaded silently.
    Reloaded,
    /// Changed on disk while there are unsaved edits: the user must choose.
    Conflict,
    /// The file is gone (or unreadable); the buffer is kept as unsaved.
    Missing,
}

/// File contents as the app holds them: `\n` line endings, no BOM.
struct DiskText {
    text: String,
    line_ending: LineEnding,
    bom: bool,
}

fn decode(bytes: Vec<u8>) -> Result<DiskText, OpenError> {
    let raw = String::from_utf8(bytes).map_err(|_| OpenError::NotUtf8)?;
    let (bom, body) = match raw.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, raw.as_str()),
    };
    let line_ending = if body.contains("\r\n") {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    };
    let text = if line_ending == LineEnding::CrLf {
        body.replace("\r\n", "\n")
    } else {
        body.to_owned()
    };
    Ok(DiskText { text, line_ending, bom })
}

fn read(path: &Path) -> Result<DiskText, OpenError> {
    decode(fs::read(path).map_err(OpenError::Io)?)
}

pub struct Document {
    pub path: PathBuf,
    /// The text being edited, always with `\n` line endings.
    pub text: String,
    /// What we believe is on disk, normalised like `text`.
    saved_text: String,
    pub line_ending: LineEnding,
    bom: bool,
    dirty: bool,
    /// Newer disk contents waiting for the user's choice (see `DiskChange::Conflict`).
    pending_disk: Option<String>,
    /// Goes up whenever `text` changes, so views can cache work per revision.
    revision: u64,
    /// When the edits should be autosaved (FR-06); `None` when nothing is due.
    autosave_at: Option<Instant>,
}

impl Document {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let disk = read(path)?;
        Ok(Self {
            path: path.to_owned(),
            saved_text: disk.text.clone(),
            text: disk.text,
            line_ending: disk.line_ending,
            bom: disk.bom,
            dirty: false,
            pending_disk: None,
            revision: 0,
            autosave_at: None,
        })
    }

    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn has_conflict(&self) -> bool {
        self.pending_disk.is_some()
    }

    /// Call after `text` was edited.
    pub fn edited(&mut self) {
        self.revision += 1;
        self.dirty = self.text != self.saved_text;
        self.autosave_at = self.dirty.then(|| Instant::now() + AUTOSAVE_DELAY);
    }

    /// When an autosave is waiting: the edits are unsaved, typing has started
    /// the timer, and there is no conflict with the file on disk to settle first.
    pub fn autosave_at(&self) -> Option<Instant> {
        self.autosave_at.filter(|_| self.dirty && !self.has_conflict())
    }

    /// Stops the autosave timer (after a failed save, until the next edit).
    pub fn cancel_autosave(&mut self) {
        self.autosave_at = None;
    }

    /// Writes the text with the file's own line endings, via a temporary file
    /// in the same folder so a crash never leaves a half-written file.
    pub fn save(&mut self) -> io::Result<()> {
        let mut out = String::with_capacity(self.text.len() + 4);
        if self.bom {
            out.push('\u{feff}');
        }
        match self.line_ending {
            LineEnding::Lf => out.push_str(&self.text),
            LineEnding::CrLf => out.push_str(&self.text.replace('\n', "\r\n")),
        }

        let dir = self.path.parent().unwrap_or(Path::new("."));
        let tmp = dir.join(format!(".{}.md-editor-tmp", self.file_name()));
        fs::write(&tmp, out)?;
        if let Ok(meta) = fs::metadata(&self.path) {
            let _ = fs::set_permissions(&tmp, meta.permissions());
        }
        if let Err(e) = fs::rename(&tmp, &self.path) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }

        self.saved_text = self.text.clone();
        self.pending_disk = None;
        self.dirty = false;
        self.autosave_at = None;
        Ok(())
    }

    /// Compares the file on disk with what we last loaded or saved.
    pub fn check_disk(&mut self) -> DiskChange {
        let disk = match read(&self.path) {
            Ok(d) => d,
            Err(_) => {
                // Keep the user's text; saving will write it back.
                self.dirty = true;
                return DiskChange::Missing;
            }
        };
        if disk.text == self.saved_text {
            return DiskChange::Unchanged;
        }
        if self.pending_disk.as_deref() == Some(disk.text.as_str()) {
            return DiskChange::Conflict;
        }
        self.line_ending = disk.line_ending;
        self.bom = disk.bom;
        if self.dirty {
            self.pending_disk = Some(disk.text);
            DiskChange::Conflict
        } else {
            self.saved_text = disk.text.clone();
            self.text = disk.text;
            self.revision += 1;
            DiskChange::Reloaded
        }
    }

    /// Conflict choice: replace the edits with the disk version.
    pub fn reload_from_disk(&mut self) {
        if let Some(disk) = self.pending_disk.take() {
            self.saved_text = disk.clone();
            self.text = disk;
            self.dirty = false;
            self.revision += 1;
        }
    }

    /// Conflict choice: keep the edits; they stay unsaved until the next save.
    pub fn keep_mine(&mut self) {
        if let Some(disk) = self.pending_disk.take() {
            self.saved_text = disk;
            self.edited();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh empty folder under the system temp dir.
    pub(crate) fn temp_dir() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "md-editor-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn open_and_save_round_trip() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "# hi\n").unwrap();
        let mut doc = Document::open(&path).unwrap();
        assert_eq!(doc.text, "# hi\n");
        assert!(!doc.is_dirty());

        doc.text.push_str("more\n");
        doc.edited();
        assert!(doc.is_dirty());
        doc.save().unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# hi\nmore\n");
    }

    #[test]
    fn editing_back_to_saved_text_is_clean() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "abc").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.text = "abcd".into();
        doc.edited();
        doc.text = "abc".into();
        doc.edited();
        assert!(!doc.is_dirty());
    }

    #[test]
    fn keeps_crlf_and_bom() {
        let path = temp_dir().join("w.md");
        fs::write(&path, "\u{feff}a\r\nb\r\n").unwrap();
        let mut doc = Document::open(&path).unwrap();
        assert_eq!(doc.text, "a\nb\n");
        assert_eq!(doc.line_ending, LineEnding::CrLf);
        doc.text.push_str("c\n");
        doc.edited();
        doc.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "\u{feff}a\r\nb\r\nc\r\n");
    }

    #[test]
    fn rejects_non_utf8() {
        let path = temp_dir().join("bad.md");
        fs::write(&path, [0xff, 0xfe, 0x00, 0x41]).unwrap();
        assert!(matches!(Document::open(&path), Err(OpenError::NotUtf8)));
    }

    #[test]
    fn own_save_is_not_an_external_change() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "x").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.text = "y".into();
        doc.edited();
        doc.save().unwrap();
        assert_eq!(doc.check_disk(), DiskChange::Unchanged);
    }

    #[test]
    fn external_change_reloads_when_clean() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "old").unwrap();
        let mut doc = Document::open(&path).unwrap();
        fs::write(&path, "new").unwrap();
        assert_eq!(doc.check_disk(), DiskChange::Reloaded);
        assert_eq!(doc.text, "new");
        assert!(!doc.is_dirty());
    }

    #[test]
    fn external_change_conflicts_when_dirty() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "old").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.text = "mine".into();
        doc.edited();
        fs::write(&path, "theirs").unwrap();
        assert_eq!(doc.check_disk(), DiskChange::Conflict);
        assert!(doc.has_conflict());
        assert_eq!(doc.text, "mine");

        let mut reload = Document::open(&path).unwrap();
        reload.text = "mine".into();
        reload.edited();
        fs::write(&path, "theirs 2").unwrap();
        reload.check_disk();
        reload.reload_from_disk();
        assert_eq!(reload.text, "theirs 2");
        assert!(!reload.is_dirty() && !reload.has_conflict());
    }

    #[test]
    fn autosave_timer_follows_edits_saves_and_conflicts() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "old").unwrap();
        let mut doc = Document::open(&path).unwrap();
        assert_eq!(doc.autosave_at(), None);

        let before = Instant::now();
        doc.text = "new".into();
        doc.edited();
        let at = doc.autosave_at().unwrap();
        assert!(at >= before + AUTOSAVE_DELAY);

        // Typing back to the saved text leaves nothing to save.
        doc.text = "old".into();
        doc.edited();
        assert_eq!(doc.autosave_at(), None);

        doc.text = "new".into();
        doc.edited();
        doc.save().unwrap();
        assert_eq!(doc.autosave_at(), None);

        // While the disk version conflicts, autosave waits for the user's choice.
        doc.text = "mine".into();
        doc.edited();
        fs::write(&path, "theirs").unwrap();
        doc.check_disk();
        assert_eq!(doc.autosave_at(), None);
        doc.keep_mine();
        assert!(doc.autosave_at().is_some());

        doc.cancel_autosave();
        assert_eq!(doc.autosave_at(), None);
        assert!(doc.is_dirty());
    }

    #[test]
    fn keep_mine_stays_dirty_and_save_overwrites() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "old").unwrap();
        let mut doc = Document::open(&path).unwrap();
        doc.text = "mine".into();
        doc.edited();
        fs::write(&path, "theirs").unwrap();
        doc.check_disk();
        doc.keep_mine();
        assert!(doc.is_dirty() && !doc.has_conflict());
        assert_eq!(doc.check_disk(), DiskChange::Unchanged);
        doc.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    }

    #[test]
    fn deleted_file_keeps_text_as_unsaved() {
        let path = temp_dir().join("a.md");
        fs::write(&path, "keep me").unwrap();
        let mut doc = Document::open(&path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(doc.check_disk(), DiskChange::Missing);
        assert_eq!(doc.text, "keep me");
        assert!(doc.is_dirty());
        doc.save().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "keep me");
    }
}
