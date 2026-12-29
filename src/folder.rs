//! The opened folder: a lazily loaded tree of sub-folders and Markdown files.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::new_file::renamed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

/// One visible line of the sidebar tree.
pub struct Row {
    pub entry: Entry,
    pub depth: usize,
    pub expanded: bool,
}

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

/// Folders and Markdown files in `dir`, hidden entries skipped,
/// folders first, then by name ignoring case.
pub fn list_dir(dir: &Path) -> Vec<Entry> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<Entry> = read
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let path = e.path();
            // Follows symlinks, so a linked folder shows as a folder.
            let is_dir = path.is_dir();
            (is_dir || is_markdown(&path)).then_some(Entry { name, path, is_dir })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

pub struct FolderTree {
    pub root: PathBuf,
    expanded: HashSet<PathBuf>,
    /// Listed folders; cleared by `refresh` and filled again on demand.
    cache: HashMap<PathBuf, Vec<Entry>>,
}

impl FolderTree {
    pub fn new(root: PathBuf) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(root.clone());
        Self {
            root,
            expanded,
            cache: HashMap::new(),
        }
    }

    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.root.to_string_lossy().into_owned())
    }

    pub fn toggle(&mut self, dir: &Path) {
        if !self.expanded.remove(dir) {
            self.expanded.insert(dir.to_owned());
        }
    }

    /// Expanded folders below the root, sorted (for the session file).
    pub fn expanded(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self.expanded.iter().filter(|d| **d != self.root).cloned().collect();
        dirs.sort();
        dirs
    }

    /// Expands these folders, skipping any outside the root or no longer there.
    pub fn expand(&mut self, dirs: &[PathBuf]) {
        for dir in dirs {
            if dir.starts_with(&self.root) && dir.is_dir() {
                self.expanded.insert(dir.clone());
            }
        }
    }

    /// Keeps the folders in `from` expanded after it was renamed to `to`.
    pub fn renamed(&mut self, from: &Path, to: &Path) {
        self.expanded = self.expanded.drain().map(|d| renamed(&d, from, to).unwrap_or(d)).collect();
        self.refresh();
    }

    /// Forget listed folders so they are read again (after changes on disk).
    pub fn refresh(&mut self) {
        self.cache.clear();
    }

    fn children(&mut self, dir: &Path) -> &[Entry] {
        self.cache
            .entry(dir.to_owned())
            .or_insert_with(|| list_dir(dir))
    }

    /// The rows to draw: the root, then every entry under an expanded folder.
    pub fn rows(&mut self) -> Vec<Row> {
        let root = Entry {
            name: self.name(),
            path: self.root.clone(),
            is_dir: true,
        };
        let mut rows = Vec::new();
        self.push_rows(root, 0, &mut rows);
        rows
    }

    fn push_rows(&mut self, entry: Entry, depth: usize, rows: &mut Vec<Row>) {
        let expanded = entry.is_dir && self.expanded.contains(&entry.path);
        let path = entry.path.clone();
        rows.push(Row { entry, depth, expanded });
        if expanded {
            for child in self.children(&path).to_vec() {
                self.push_rows(child, depth + 1, rows);
            }
        }
    }

    /// Path parts from the root down to `path`, each with its full path,
    /// for the path bar: `[("my-notes", root), ("docs", root/docs), ("guide.md", …)]`.
    pub fn breadcrumb(&self, path: &Path) -> Vec<(String, PathBuf)> {
        let mut parts = vec![(self.name(), self.root.clone())];
        if let Ok(rel) = path.strip_prefix(&self.root) {
            let mut full = self.root.clone();
            for part in rel {
                full.push(part);
                parts.push((part.to_string_lossy().into_owned(), full.clone()));
            }
        }
        parts
    }

    /// Expands `dir` and every folder above it up to the root.
    pub fn reveal(&mut self, dir: &Path) {
        let dirs: Vec<PathBuf> = dir.ancestors().map(Path::to_owned).collect();
        self.expand(&dirs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::tests::temp_dir;

    fn setup() -> PathBuf {
        let root = temp_dir();
        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        fs::create_dir_all(root.join("Assets")).unwrap();
        fs::write(root.join("README.md"), "").unwrap();
        fs::write(root.join("notes.markdown"), "").unwrap();
        fs::write(root.join("image.png"), "").unwrap();
        fs::write(root.join(".hidden.md"), "").unwrap();
        fs::write(root.join("docs/guide.MD"), "").unwrap();
        root
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn lists_folders_first_and_only_markdown() {
        let root = setup();
        assert_eq!(
            names(&list_dir(&root)),
            ["Assets", "docs", "notes.markdown", "README.md"]
        );
    }

    #[test]
    fn rows_follow_expanded_folders() {
        let root = setup();
        let mut tree = FolderTree::new(root.clone());
        let row_names = |tree: &mut FolderTree| -> Vec<(String, usize)> {
            tree.rows().into_iter().map(|r| (r.entry.name, r.depth)).collect()
        };
        let collapsed = row_names(&mut tree);
        assert_eq!(collapsed.len(), 5);
        assert_eq!(collapsed[0].1, 0);

        tree.toggle(&root.join("docs"));
        let open = row_names(&mut tree);
        assert_eq!(open[3], ("guide.MD".to_owned(), 2));

        tree.toggle(&root);
        assert_eq!(row_names(&mut tree).len(), 1);
    }

    #[test]
    fn refresh_picks_up_new_files() {
        let root = setup();
        let mut tree = FolderTree::new(root.clone());
        let before = tree.rows().len();
        fs::write(root.join("new.md"), "").unwrap();
        assert_eq!(tree.rows().len(), before);
        tree.refresh();
        assert_eq!(tree.rows().len(), before + 1);
    }

    #[test]
    fn a_renamed_folder_stays_expanded() {
        let root = setup();
        fs::create_dir_all(root.join("docs/deep")).unwrap();
        let mut tree = FolderTree::new(root.clone());
        tree.reveal(&root.join("docs/deep"));
        fs::rename(root.join("docs"), root.join("texts")).unwrap();
        tree.renamed(&root.join("docs"), &root.join("texts"));
        assert_eq!(tree.expanded(), [root.join("texts"), root.join("texts/deep")]);
    }

    #[test]
    fn breadcrumb_from_root() {
        let tree = FolderTree::new(PathBuf::from("/home/u/my-notes"));
        let parts = tree.breadcrumb(Path::new("/home/u/my-notes/docs/guide.md"));
        let names: Vec<&str> = parts.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["my-notes", "docs", "guide.md"]);
        assert_eq!(parts[1].1, PathBuf::from("/home/u/my-notes/docs"));
    }

    #[test]
    fn reveal_expands_the_way_down() {
        let root = setup();
        fs::create_dir_all(root.join("docs/deep")).unwrap();
        let mut tree = FolderTree::new(root.clone());
        tree.toggle(&root); // collapse the root
        tree.reveal(&root.join("docs/deep"));
        assert_eq!(tree.expanded(), [root.join("docs"), root.join("docs/deep")]);
        assert!(tree.rows().iter().any(|r| r.entry.name == "deep"));
    }
}
