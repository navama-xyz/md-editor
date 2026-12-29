//! New file: a note named in the file list, then created empty and opened.

use std::fs::OpenOptions;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::folder::{Row, is_markdown};

/// Longest file name, in bytes. Linux allows 255; saving adds a little to it
/// for its temporary file.
const MAX_NAME: usize = 235;

/// The name box in the file list, while it is open.
pub struct NewFile {
    /// The folder the note goes in.
    pub dir: PathBuf,
    /// The name as typed, usually without ".md".
    pub name: String,
    /// Why creating it failed, until the name changes.
    pub failed: Option<String>,
    /// Take the keyboard focus and scroll into view on the next frame.
    pub focus: bool,
}

impl NewFile {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, name: String::new(), failed: None, focus: true }
    }

    /// The note's path, or what to say about the name. `Ok(None)` while
    /// nothing is typed.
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
        let file = with_extension(name);
        if file.len() > MAX_NAME {
            return Err("This name is too long".into());
        }
        let path = self.dir.join(&file);
        // Also true for a link that leads nowhere.
        if path.symlink_metadata().is_ok() {
            return Err(format!("{file} already exists here"));
        }
        Ok(Some(path))
    }

    /// True when ".md" will be added to what is typed.
    pub fn adds_extension(&self) -> bool {
        !is_markdown(Path::new(self.name.trim()))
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

/// What to say when `create` failed.
pub fn explain(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::AlreadyExists => "It already exists here".into(),
        ErrorKind::PermissionDenied => "You can't write in this folder".into(),
        ErrorKind::NotFound => "The folder no longer exists".into(),
        _ => format!("Can't create it: {error}"),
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
    use std::fs;

    fn named(dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
        NewFile { name: name.into(), ..NewFile::new(dir.to_owned()) }.path()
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
