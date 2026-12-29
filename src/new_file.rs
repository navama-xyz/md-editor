//! Naming a note or a folder in the file list: a new one (Ctrl+N, the
//! right-click menu), or one that is there (Rename).

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::folder::{Row, is_markdown};

/// Longest file name, in bytes. Linux allows 255; saving adds a little to it
/// for its temporary file.
const MAX_NAME: usize = 235;

/// What the name is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    /// A new name for the note at this path.
    RenameFile(PathBuf),
    /// A new name for the folder at this path.
    RenameFolder(PathBuf),
}

/// The name box in the file list, while it is open.
pub struct NewFile {
    pub kind: Kind,
    /// The folder the note or folder goes in, or is in.
    pub dir: PathBuf,
    /// The name as typed, usually without ".md".
    pub name: String,
    /// Why creating it failed, until the name changes.
    pub failed: Option<String>,
    /// Take the keyboard focus and scroll into view on the next frame.
    pub focus: bool,
}

impl NewFile {
    pub fn new(kind: Kind, dir: PathBuf) -> Self {
        Self { kind, dir, name: String::new(), failed: None, focus: true }
    }

    /// The box for renaming the note or folder at `path`, with its name in it.
    pub fn rename(path: &Path, is_dir: bool) -> Option<Self> {
        let name = path.file_name()?.to_string_lossy().into_owned();
        let kind = if is_dir { Kind::RenameFolder(path.to_owned()) } else { Kind::RenameFile(path.to_owned()) };
        Some(Self { name, ..Self::new(kind, path.parent()?.to_owned()) })
    }

    /// What is being renamed.
    pub fn renames(&self) -> Option<&Path> {
        match &self.kind {
            Kind::RenameFile(path) | Kind::RenameFolder(path) => Some(path),
            Kind::File | Kind::Folder => None,
        }
    }

    fn is_note(&self) -> bool {
        matches!(self.kind, Kind::File | Kind::RenameFile(_))
    }

    /// How many characters are selected when the box opens: a note's name
    /// without its extension.
    pub fn selected(&self) -> usize {
        let name = Path::new(&self.name);
        let stem = if self.is_note() { name.file_stem() } else { name.file_name() };
        stem.map_or(0, |s| s.to_string_lossy().chars().count())
    }

    /// The path with this name, or what to say about the name. `Ok(None)`
    /// while nothing is typed.
    pub fn path(&self) -> Result<Option<PathBuf>, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Ok(None);
        }
        if name.contains('/') {
            return Err("A name can't have a / in it".into());
        }
        // The file list leaves hidden files out.
        if name.starts_with('.') {
            return Err("A name can't start with a dot".into());
        }
        let file = if self.is_note() { with_extension(name) } else { name.to_owned() };
        if file.len() > MAX_NAME {
            return Err("This name is too long".into());
        }
        let path = self.dir.join(&file);
        // Also true for a link that leads nowhere. Its own name is fine.
        if self.renames() != Some(&path) && path.symlink_metadata().is_ok() {
            return Err(format!("{file} already exists here"));
        }
        Ok(Some(path))
    }

    /// True when ".md" will be added to what is typed.
    pub fn adds_extension(&self) -> bool {
        self.is_note() && !is_markdown(Path::new(self.name.trim()))
    }
}

fn with_extension(name: &str) -> String {
    if is_markdown(Path::new(name)) { name.to_owned() } else { format!("{name}.md") }
}

/// `path` with ".md" added when it isn't a Markdown file's name.
pub fn markdown_path(path: &Path) -> PathBuf {
    match path.file_name() {
        Some(name) => path.with_file_name(with_extension(&name.to_string_lossy())),
        None => path.to_owned(),
    }
}

/// Creates an empty file. Never touches one that is already there.
pub fn create(path: &Path) -> io::Result<()> {
    OpenOptions::new().write(true).create_new(true).open(path).map(|_| ())
}

/// Renames a note or folder. Never replaces one that is already there.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use rustix::io::Errno;
    match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
        Ok(()) => Ok(()),
        // Some file systems can't check and rename in one step.
        Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP) => {
            if to.symlink_metadata().is_ok() {
                return Err(ErrorKind::AlreadyExists.into());
            }
            fs::rename(from, to)
        }
        Err(e) => Err(e.into()),
    }
}

/// `path` after `from` was renamed to `to`: changed when it is `from` or
/// something in it.
pub fn renamed(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;
    // Joining an empty rest would leave a "/" at the end.
    Some(if rest.as_os_str().is_empty() { to.to_owned() } else { to.join(rest) })
}

/// Deletes a note, or a folder with everything in it, for good. A link is
/// deleted itself, not what it leads to.
pub fn delete(path: &Path) -> io::Result<()> {
    if path.symlink_metadata()?.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }
}

/// Counting stops here, so a huge folder doesn't hold up the window.
const COUNT_MAX: usize = 10_000;

/// What the window says is lost when `path` is deleted for good.
pub fn loss(path: &Path) -> Vec<String> {
    let trash = |it: &str| format!("{it} go to the trash.");
    let Ok(meta) = path.symlink_metadata() else {
        return vec!["It no longer exists.".into()];
    };
    if meta.is_symlink() {
        return vec!["It is a link: only the link is deleted, not what it leads to.".into()];
    }
    if !meta.is_dir() {
        return vec![format!("It is deleted for good. {}", trash("It doesn't"))];
    }
    let (mut notes, mut others) = (0, 0);
    let mut dirs = vec![path.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                dirs.push(entry.path());
            } else if is_markdown(&entry.path()) {
                notes += 1;
            } else {
                others += 1;
            }
        }
        if notes + others > COUNT_MAX {
            return vec![format!("More than {COUNT_MAX} files in it are deleted for good."), trash("They don't")];
        }
    }
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let what = match (notes, others) {
        (0, 0) => return vec!["It has no files in it.".into()],
        (n, 0) => count(n, "note"),
        (0, o) => count(o, "file"),
        (n, o) => format!("{} and {}", count(n, "note"), count(o, "other file")),
    };
    let one = notes + others == 1;
    vec![
        format!("{what} in it {} deleted for good.", if one { "is" } else { "are" }),
        trash(if one { "It doesn't" } else { "They don't" }),
    ]
}

/// What to say when `create` or `rename` failed.
pub fn explain(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::AlreadyExists => "It already exists here".into(),
        ErrorKind::PermissionDenied => "You can't write in this folder".into(),
        ErrorKind::NotFound => "It no longer exists".into(),
        _ => format!("That didn't work: {error}"),
    }
}

/// Where the name box goes: after how many rows, and how deep it is. It comes
/// after everything in `dir`. `None` when `dir` isn't shown.
pub fn place(rows: &[Row], dir: &Path) -> Option<(usize, usize)> {
    let at = rows.iter().position(|r| r.entry.is_dir && r.expanded && r.entry.path == dir)?;
    let depth = rows[at].depth;
    let inside = rows[at + 1..].iter().take_while(|r| r.depth > depth).count();
    Some((at + 1 + inside, depth + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::tests::temp_dir;
    use crate::folder::FolderTree;

    fn named(dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
        NewFile { name: name.into(), ..NewFile::new(Kind::File, dir.to_owned()) }.path()
    }

    #[test]
    fn adds_md_unless_it_is_there() {
        let dir = temp_dir();
        for (typed, file) in [
            ("shopping", "shopping.md"),
            ("  my list ", "my list.md"),
            ("plan.md", "plan.md"),
            ("plan.MARKDOWN", "plan.MARKDOWN"),
            ("v1.2 notes", "v1.2 notes.md"),
            ("日記", "日記.md"),
        ] {
            assert_eq!(named(&dir, typed), Ok(Some(dir.join(file))), "{typed}");
        }
        assert_eq!(markdown_path(Path::new("/a/b.txt")), Path::new("/a/b.txt.md"));
        assert_eq!(markdown_path(Path::new("/a/b.md")), Path::new("/a/b.md"));
    }

    #[test]
    fn refuses_names_that_do_not_work() {
        let dir = temp_dir();
        fs::write(dir.join("README.md"), "text").unwrap();
        std::os::unix::fs::symlink("/nowhere", dir.join("link.md")).unwrap();
        assert_eq!(named(&dir, "   "), Ok(None));
        for name in ["README", "README.md", "link", "a/b", "../up", ".hidden", ".md", &"x".repeat(240)] {
            assert!(named(&dir, name).is_err(), "{name}");
        }
        assert!(named(&dir, "readme").is_ok());
    }

    #[test]
    fn creating_never_overwrites() {
        let dir = temp_dir();
        let path = dir.join("a.md");
        create(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        fs::write(&path, "mine").unwrap();
        assert_eq!(create(&path).unwrap_err().kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(create(&dir.join("gone/a.md")).unwrap_err().kind(), ErrorKind::NotFound);
    }

    #[test]
    fn a_folder_keeps_its_name_as_typed() {
        let dir = temp_dir();
        let folder = NewFile { name: " recipes ".into(), ..NewFile::new(Kind::Folder, dir.clone()) };
        assert_eq!(folder.path(), Ok(Some(dir.join("recipes"))));
        assert!(!folder.adds_extension());
        fs::create_dir(dir.join("recipes")).unwrap();
        assert!(folder.path().is_err());
    }

    #[test]
    fn rename_starts_from_the_name() {
        let dir = temp_dir();
        for file in ["a.b.md", "other.md"] {
            fs::write(dir.join(file), file).unwrap();
        }
        let mut new = NewFile::rename(&dir.join("a.b.md"), false).unwrap();
        assert_eq!((new.name.as_str(), new.selected()), ("a.b.md", 3));
        // Its own name isn't "taken".
        assert_eq!(new.path(), Ok(Some(dir.join("a.b.md"))));
        new.name = "other".into();
        assert!(new.path().is_err());
        new.name = "c".into();
        assert_eq!(new.path(), Ok(Some(dir.join("c.md"))));
        let folder = NewFile::rename(&dir.join("v1.2"), true).unwrap();
        assert_eq!(folder.selected(), 4);
    }

    #[test]
    fn renaming_never_replaces() {
        let dir = temp_dir();
        fs::write(dir.join("a.md"), "a").unwrap();
        fs::write(dir.join("b.md"), "b").unwrap();
        fs::create_dir(dir.join("one")).unwrap();
        fs::create_dir(dir.join("two")).unwrap();
        for (from, to) in [("a.md", "b.md"), ("one", "two")] {
            assert_eq!(rename(&dir.join(from), &dir.join(to)).unwrap_err().kind(), ErrorKind::AlreadyExists);
        }
        assert_eq!(fs::read_to_string(dir.join("b.md")).unwrap(), "b");
        rename(&dir.join("a.md"), &dir.join("c.md")).unwrap();
        assert_eq!(fs::read_to_string(dir.join("c.md")).unwrap(), "a");
    }

    #[test]
    fn paths_follow_a_rename() {
        let (from, to) = (Path::new("/n/docs"), Path::new("/n/texts"));
        assert_eq!(renamed(Path::new("/n/docs/a/b.md"), from, to), Some("/n/texts/a/b.md".into()));
        assert_eq!(renamed(from, from, to).unwrap().as_os_str(), "/n/texts");
        assert_eq!(renamed(Path::new("/n/docs-old/a.md"), from, to), None);
    }

    #[test]
    fn deleting_says_what_is_lost_and_spares_what_a_link_leads_to() {
        let dir = temp_dir();
        fs::create_dir_all(dir.join("docs/.deep")).unwrap();
        fs::create_dir_all(dir.join("empty/inner")).unwrap();
        for file in ["docs/a.md", "docs/.hidden", "docs/.deep/x.png", "keep.md"] {
            fs::write(dir.join(file), "").unwrap();
        }
        std::os::unix::fs::symlink(dir.join("docs"), dir.join("link")).unwrap();
        assert_eq!(loss(&dir.join("docs"))[0], "1 note and 2 other files in it are deleted for good.");
        assert_eq!(loss(&dir.join("empty")), ["It has no files in it."]);
        assert!(loss(&dir.join("keep.md"))[0].starts_with("It is deleted for good."));
        assert!(loss(&dir.join("link"))[0].starts_with("It is a link"));

        delete(&dir.join("link")).unwrap();
        assert!(dir.join("docs/a.md").exists());
        delete(&dir.join("docs")).unwrap();
        delete(&dir.join("keep.md")).unwrap();
        assert!(!dir.join("docs").exists() && !dir.join("keep.md").exists());
        assert!(delete(&dir.join("keep.md")).is_err());
    }

    #[test]
    fn the_box_comes_after_the_folders_contents() {
        let root = temp_dir();
        fs::create_dir_all(root.join("docs/deep")).unwrap();
        fs::create_dir_all(root.join("empty")).unwrap();
        for file in ["docs/guide.md", "docs/deep/a.md", "z.md"] {
            fs::write(root.join(file), "").unwrap();
        }
        let mut tree = FolderTree::new(root.clone());
        tree.reveal(&root.join("docs/deep"));
        // root, docs, deep, a.md, guide.md, empty, z.md
        let rows = tree.rows();
        assert_eq!(rows.len(), 7);
        assert_eq!(place(&rows, &root), Some((7, 1)));
        assert_eq!(place(&rows, &root.join("docs")), Some((5, 2)));
        assert_eq!(place(&rows, &root.join("docs/deep")), Some((4, 3)));
        assert_eq!(place(&rows, &root.join("empty")), None); // not expanded
        tree.reveal(&root.join("empty"));
        assert_eq!(place(&tree.rows(), &root.join("empty")), Some((6, 2)));
    }
}
