//! Session restore (FR-07) and recent files (FR-08).
//!
//! Both live in `$XDG_STATE_HOME/md-editor/` (default `~/.local/state/md-editor/`)
//! as small `key = value` text files: `session` and `recent`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::layout::{self, View};

/// How many recent files are kept.
pub const MAX_RECENT: usize = 10;

/// What is reopened on the next start.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub folder: Option<PathBuf>,
    /// Expanded folders in the sidebar (the root is always expanded).
    pub expanded: Vec<PathBuf>,
    pub file: Option<PathBuf>,
    /// Cursor in the open file, as a char index.
    pub cursor: usize,
    /// Editor scroll offset in points.
    pub scroll: f32,
    /// Inner window size in points.
    pub window: Option<[f32; 2]>,
    pub maximized: bool,
    /// The sidebar shows the Outline tab instead of Files.
    pub outline: bool,
    /// Sidebar width and visibility, and the view (FR-33).
    pub layout: layout::Saved,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            folder: None,
            expanded: Vec::new(),
            file: None,
            cursor: 0,
            scroll: 0.0,
            window: None,
            maximized: false,
            outline: false,
            layout: layout::Saved::default(),
        }
    }
}

/// A recently opened file and the folder it was opened from.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub folder: PathBuf,
    pub file: PathBuf,
}

/// Where the state files live; `None` without `$HOME`.
pub fn state_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(base.join("md-editor"))
}

impl Session {
    pub fn load(dir: &Path) -> Self {
        let mut session = Session::default();
        for (key, value) in read_pairs(&dir.join("session")) {
            match key.as_str() {
                "folder" => session.folder = Some(value.into()),
                "expanded" => session.expanded.push(value.into()),
                "file" => session.file = Some(value.into()),
                "cursor" => session.cursor = value.parse().unwrap_or(0),
                "scroll" => session.scroll = value.parse().unwrap_or(0.0),
                "window" => {
                    let mut parts = value.split_whitespace().map(str::parse::<f32>);
                    if let (Some(Ok(w)), Some(Ok(h))) = (parts.next(), parts.next())
                        && w >= 100.0
                        && h >= 100.0
                    {
                        session.window = Some([w, h]);
                    }
                }
                "maximized" => session.maximized = value == "true",
                "sidebar" => session.outline = value == "outline",
                "sidebar_width" => {
                    if let Ok(w) = value.parse() {
                        session.layout.sidebar_width = w;
                    }
                }
                "sidebar_shown" => session.layout.sidebar_shown = value != "false",
                "view" => session.layout.view = View::from_key(&value).unwrap_or_default(),
                _ => {}
            }
        }
        session.layout = session.layout.sanitized();
        session
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let mut out = String::from("# md-editor session (written by the app)\n");
        let mut path = |key: &str, p: &Path| push_path(&mut out, key, p);
        if let Some(folder) = &self.folder {
            path("folder", folder);
        }
        for dir in &self.expanded {
            path("expanded", dir);
        }
        if let Some(file) = &self.file {
            path("file", file);
        }
        out.push_str(&format!("cursor = {}\n", self.cursor));
        out.push_str(&format!("scroll = {}\n", self.scroll.round()));
        if let Some([w, h]) = self.window {
            out.push_str(&format!("window = {} {}\n", w.round(), h.round()));
        }
        out.push_str(&format!("maximized = {}\n", self.maximized));
        out.push_str(if self.outline { "sidebar = outline\n" } else { "sidebar = files\n" });
        let l = &self.layout;
        out.push_str(&format!("sidebar_width = {}\n", l.sidebar_width.round()));
        out.push_str(&format!("sidebar_shown = {}\n", l.sidebar_shown));
        out.push_str(&format!("view = {}\n", l.view.key()));
        write_atomic(&dir.join("session"), &out)
    }
}

/// Loads the recent list, dropping files that no longer exist.
pub fn load_recent(dir: &Path) -> Vec<Recent> {
    let mut list = Vec::new();
    let mut folder = None;
    for (key, value) in read_pairs(&dir.join("recent")) {
        match key.as_str() {
            "folder" => folder = Some(PathBuf::from(value)),
            "file" => {
                if let Some(folder) = folder.take() {
                    list.push(Recent { folder, file: value.into() });
                }
            }
            _ => {}
        }
    }
    list.retain(|r| r.file.is_file());
    list.truncate(MAX_RECENT);
    list
}

pub fn save_recent(dir: &Path, list: &[Recent]) -> io::Result<()> {
    let mut out = String::from("# md-editor recent files, newest first (written by the app)\n");
    for r in list {
        push_path(&mut out, "folder", &r.folder);
        push_path(&mut out, "file", &r.file);
    }
    write_atomic(&dir.join("recent"), &out)
}

/// Moves `entry` to the front of the list, without duplicates.
pub fn add_recent(list: &mut Vec<Recent>, entry: Recent) {
    list.retain(|r| r.file != entry.file);
    list.insert(0, entry);
    list.truncate(MAX_RECENT);
}

/// `/home/me/notes` → `~/notes`, for display.
pub fn tilde(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && let Ok(rest) = path.strip_prefix(&home)
    {
        return if rest.as_os_str().is_empty() {
            "~".into()
        } else {
            format!("~/{}", rest.display())
        };
    }
    path.display().to_string()
}

/// Paths that aren't UTF-8 or contain a newline can't be stored and are skipped.
fn push_path(out: &mut String, key: &str, path: &Path) {
    if let Some(s) = path.to_str().filter(|s| !s.contains('\n')) {
        out.push_str(&format!("{key} = {s}\n"));
    }
}

fn read_pairs(path: &Path) -> Vec<(String, String)> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once(" = "))
        .map(|(k, v)| (k.trim().to_owned(), v.to_owned()))
        .collect()
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::tests::temp_dir;

    #[test]
    fn session_round_trip() {
        let dir = temp_dir();
        let session = Session {
            folder: Some("/home/u/my notes".into()),
            expanded: vec!["/home/u/my notes/docs".into(), "/home/u/my notes/a = b".into()],
            file: Some("/home/u/my notes/README.md".into()),
            cursor: 42,
            scroll: 310.0,
            window: Some([1280.0, 800.0]),
            maximized: true,
            outline: true,
            layout: layout::Saved { sidebar_width: 320.0, sidebar_shown: false, view: View::Preview },
        };
        session.save(&dir).unwrap();
        assert_eq!(Session::load(&dir), session);
    }

    #[test]
    fn missing_or_broken_files_give_defaults() {
        let dir = temp_dir();
        assert_eq!(Session::load(&dir), Session::default());
        fs::write(dir.join("session"), "cursor = x\nwindow = 5 5\nsplit = x\nview = both\nnonsense\n").unwrap();
        assert_eq!(Session::load(&dir), Session::default());
    }

    #[test]
    fn a_0_1_1_session_loads_without_its_split_and_narrow_width() {
        let dir = temp_dir();
        fs::write(dir.join("session"), "sidebar_width = 200\nsidebar_shown = true\nsplit = 0.6250\nview = editor\n").unwrap();
        let layout = Session::load(&dir).layout;
        assert_eq!(layout, layout::Saved { sidebar_width: 240.0, sidebar_shown: true, view: View::Editor });
        Session { layout, ..Session::default() }.save(&dir).unwrap();
        assert!(!fs::read_to_string(dir.join("session")).unwrap().contains("split"));
    }

    #[test]
    fn recent_list_order_limit_and_missing_files() {
        let dir = temp_dir();
        let mut list = Vec::new();
        for i in 0..12 {
            let file = dir.join(format!("{i}.md"));
            fs::write(&file, "").unwrap();
            add_recent(&mut list, Recent { folder: dir.clone(), file });
        }
        // Reopening a file moves it to the front instead of adding it twice.
        add_recent(&mut list, Recent { folder: dir.clone(), file: dir.join("5.md") });
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!(list[0].file, dir.join("5.md"));
        assert_eq!(list[1].file, dir.join("11.md"));

        fs::remove_file(dir.join("11.md")).unwrap();
        save_recent(&dir, &list).unwrap();
        let loaded = load_recent(&dir);
        assert_eq!(loaded.len(), MAX_RECENT - 1);
        assert_eq!(loaded[0].file, dir.join("5.md"));
        assert_eq!(loaded[1].file, dir.join("10.md"));
    }
}
