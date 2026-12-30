//! Links to a note or folder that was renamed (RD v0.13 FR-56, design phase
//! 25): finding them in the other notes, and changing them to the new name.
//!
//! A rename changes one name in a path, so only that name is changed in a
//! link; "./", "../", the anchor and the title stay as they were written.

use std::fs;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};

use crate::folder::is_markdown;
use crate::markdown::{self, percent_decode};
use crate::new_file::renamed;

/// Bigger notes aren't searched (NFR-02).
const MAX_SIZE: u64 = 10 * 1024 * 1024;

/// A rename that happened: `from` is now `to`, in the same folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Rename {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// The notes in `root` with links to the old name, and how many each has.
/// Hidden files and linked files and folders are left out.
pub fn find(root: &Path, rename: &Rename) -> Vec<(PathBuf, usize)> {
    let Some(old) = rename.from.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if kind.is_dir() {
                dirs.push(path);
            } else if kind.is_file() && is_markdown(&path) && entry.metadata().is_ok_and(|m| m.len() <= MAX_SIZE) {
                let Ok(text) = fs::read_to_string(&path) else { continue };
                // Most notes don't have the name in them at all.
                if text.contains(&old) || text.contains('%') || text.contains('\\') || text.contains('&') {
                    let count = edits(&text, &path, rename).len();
                    if count > 0 {
                        found.push((path, count));
                    }
                }
            }
        }
    }
    found.sort();
    found
}

/// One link to change: where its target is in the text, and the new target.
pub type Edit = (Range<usize>, String);

/// The links in `text`, the note now at `path`, that lead to the old name.
pub fn edits(text: &str, path: &Path, rename: &Rename) -> Vec<Edit> {
    // Links were written for the place the note was at.
    let before = renamed(path, &rename.to, &rename.from).unwrap_or_else(|| path.to_owned());
    let Some(base) = before.parent() else {
        return Vec::new();
    };
    let mut out: Vec<Edit> = targets(text)
        .into_iter()
        .filter_map(|t| {
            let new = change(&text[t.range.clone()], t.image, t.angled, base, rename)?;
            Some((t.range, new))
        })
        .collect();
    out.sort_by_key(|(range, _)| range.start);
    out.dedup_by(|a, b| a.0.start < b.0.end);
    out
}

/// `text` with the edits made, and where a cursor at char `cursor` goes.
pub fn apply(text: &str, edits: &[Edit], cursor: usize) -> (String, usize) {
    let mut out = String::with_capacity(text.len() + 16 * edits.len());
    let mut at = 0;
    let mut chars = 0; // before `at`
    let mut moved = cursor as isize;
    for (range, new) in edits {
        chars += text[at..range.start].chars().count();
        let old_len = text[range.clone()].chars().count();
        let new_len = new.chars().count();
        if chars + old_len <= cursor {
            moved += new_len as isize - old_len as isize;
        } else if chars < cursor {
            // In the link itself: not past its end.
            moved = moved.min(moved - (cursor - chars) as isize + new_len as isize);
        }
        out.push_str(&text[at..range.start]);
        out.push_str(new);
        chars += old_len;
        at = range.end;
    }
    out.push_str(&text[at..]);
    (out, moved.max(0) as usize)
}

/// Where a link or picture leads, as written in the text.
struct Target {
    range: Range<usize>,
    image: bool,
    /// Written as `<target>`, where spaces are allowed.
    angled: bool,
}

fn targets(text: &str) -> Vec<Target> {
    let parser = Parser::new_ext(text, markdown::options());
    let mut out: Vec<Target> = parser
        .reference_definitions()
        .iter()
        .filter_map(|(_, def)| {
            // [label]: target "title"
            let start = def.span.start + text[def.span.clone()].find("]:")? + 2;
            target(text, start..def.span.end, &def.dest, false)
        })
        .collect();
    // The links being read, with where their text ends so far.
    let mut open: Vec<(usize, Option<String>, bool)> = Vec::new();
    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Link { link_type, dest_url, .. }) => {
                open.push((range.start + 1, (link_type == LinkType::Inline).then(|| dest_url.to_string()), false));
            }
            Event::Start(Tag::Image { link_type, dest_url, .. }) => {
                open.push((range.start + 2, (link_type == LinkType::Inline).then(|| dest_url.to_string()), true));
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                if let Some((text_end, Some(dest), image)) = open.pop() {
                    // [text](target "title")
                    let after = text.get(text_end..range.end).and_then(|s| s.find("](")).map(|i| text_end + i + 2);
                    out.extend(after.and_then(|start| target(text, start..range.end, &dest, image)));
                }
                if let Some(outer) = open.last_mut() {
                    outer.0 = outer.0.max(range.end);
                }
            }
            _ => {
                if let Some(inner) = open.last_mut() {
                    inner.0 = inner.0.max(range.end);
                }
            }
        }
    }
    out
}

/// The target at the start of `text[range]`, when it really is `dest`.
fn target(text: &str, range: Range<usize>, dest: &str, image: bool) -> Option<Target> {
    let rest = &text[range.clone()];
    let start = range.start + (rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r', '>']).len());
    let rest = &text[start..range.end];
    let angled = rest.starts_with('<');
    let start = start + usize::from(angled);
    let rest = &text[start..range.end];
    let (mut depth, mut escaped, mut end) = (0, false, rest.len());
    for (i, c) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        let ends = match c {
            '\\' => {
                escaped = true;
                false
            }
            '>' if angled => true,
            _ if angled => false,
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth -= 1;
                depth < 0
            }
            c => c.is_ascii_whitespace() || c.is_ascii_control(),
        };
        if ends {
            end = i;
            break;
        }
    }
    let raw = &rest[..end];
    (plain(raw) == dest).then_some(Target { range: start..start + end, image, angled })
}

/// Without Markdown's backslashes: `a\_b` is `a_b`.
fn plain(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek().is_some_and(char::is_ascii_punctuation) {
            out.extend(chars.next());
        } else {
            out.push(c);
        }
    }
    out
}

/// The target with the old name changed, if it leads to or through it.
fn change(raw: &str, image: bool, angled: bool, base: &Path, rename: &Rename) -> Option<String> {
    let whole = plain(raw);
    if whole.is_empty() || markdown::has_scheme(&whole) {
        return None;
    }
    // Like the preview: a link can end in an anchor, a picture can't.
    let path_len = if image { raw.len() } else { raw.find('#').unwrap_or(raw.len()) };
    let (path, anchor) = raw.split_at(path_len);
    let new_name = encode(&rename.to.file_name()?.to_string_lossy(), angled);
    let mut here = if path.starts_with('/') { PathBuf::from("/") } else { normal(base) };
    let mut changed = false;
    let names: Vec<String> = path
        .split('/')
        .map(|name| {
            match percent_decode(&plain(name)).as_str() {
                "" | "." => {}
                ".." => {
                    here.pop();
                }
                decoded => {
                    here.push(decoded);
                    if here == rename.from {
                        changed = true;
                        return new_name.clone();
                    }
                }
            }
            name.to_owned()
        })
        .collect();
    changed.then(|| names.join("/") + anchor)
}

/// Without "." and "..".
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// A name for use in a link: what would end the target or mean something else
/// there is written as %XX.
fn encode(name: &str, angled: bool) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        let special = c.is_ascii_control() || "%#?()<>\\\"&:|`*[]".contains(c) || (c == ' ' && !angled);
        if special {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rename(from: &str, to: &str) -> Rename {
        Rename { from: from.into(), to: to.into() }
    }

    /// `text`, the note at `path`, after the rename.
    fn after(text: &str, path: &str, r: &Rename) -> String {
        apply(text, &edits(text, Path::new(path), r), 0).0
    }

    #[test]
    fn every_kind_of_link_to_a_note() {
        let r = rename("/n/docs/guide.md", "/n/docs/hand book.md");
        for (old, new) in [
            ("[a](docs/guide.md)", "[a](docs/hand%20book.md)"),
            ("[a](./docs/guide.md#top \"The guide\")", "[a](./docs/hand%20book.md#top \"The guide\")"),
            ("[a](docs/../docs//guide.md)", "[a](docs/../docs//hand%20book.md)"),
            ("[a](<docs/guide.md>)", "[a](<docs/hand book.md>)"),
            ("[a](/n/docs/guide.md)", "[a](/n/docs/hand%20book.md)"),
            ("[a](docs/gu%69de.md)", "[a](docs/hand%20book.md)"),
            ("[**b** (c) \\]](docs/guide.md)", "[**b** (c) \\]](docs/hand%20book.md)"),
            ("[![p](p.png)](docs/guide.md)", "[![p](p.png)](docs/hand%20book.md)"),
            ("[]( docs/guide.md )", "[]( docs/hand%20book.md )"),
            ("[a][g] é\n\n[g]: docs/guide.md 'x'\n", "[a][g] é\n\n[g]: docs/hand%20book.md 'x'\n"),
            ("| [a](docs/guide.md) |\n|---|\n", "| [a](docs/hand%20book.md) |\n|---|\n"),
        ] {
            assert_eq!(after(old, "/n/README.md", &r), new);
        }
    }

    #[test]
    fn what_is_not_a_link_to_it_stays() {
        let r = rename("/n/docs/guide.md", "/n/docs/new.md");
        for text in [
            "docs/guide.md, `[a](docs/guide.md)`",
            "```\n[a](docs/guide.md)\n```\n",
            "[docs/guide.md](https://x.org/docs/guide.md)",
            "[a](guide.md) [b](docs/guide.markdown) [c](docs/guide.md.bak) [d](#docs/guide.md) [e]()",
            "[a](docs/%aé) [a](docs/%) <docs/guide.md>",
        ] {
            assert_eq!(after(text, "/n/README.md", &r), text);
        }
    }

    #[test]
    fn a_folder_changes_links_from_outside_and_inside() {
        let r = rename("/n/docs", "/n/texts");
        assert_eq!(after("[a](docs/a.md) ![p](docs/img/p.png) [d](docs/)", "/n/README.md", &r), "[a](texts/a.md) ![p](texts/img/p.png) [d](texts/)");
        assert_eq!(after("[a](../docs/a.md)", "/n/other/b.md", &r), "[a](../texts/a.md)");
        // A note in it has moved along with it.
        assert_eq!(after("[a](b.md) [r](../README.md) [s](../docs/b.md)", "/n/texts/a.md", &r), "[a](b.md) [r](../README.md) [s](../texts/b.md)");
        assert_eq!(after("[a](docs-old/a.md)", "/n/README.md", &r), "[a](docs-old/a.md)");
    }

    #[test]
    fn the_new_link_leads_to_the_new_note() {
        for name in ["a b.md", "50% (new) #1.md", "c:d.md", "é&amp;.md", "x|y`z*_[1].md", "q?\"<>\\.md"] {
            let r = rename("/n/old.md", &format!("/n/{name}"));
            for text in ["[a](old.md)", "[a](<old.md>)", "[a]\n\n[a]: old.md\n"] {
                let new = after(text, "/n/README.md", &r);
                let doc = markdown::parse(&new);
                let markdown::Block::Paragraph(p) = &doc.blocks[0] else { panic!("{new}") };
                let markdown::Inline::Text { style, .. } = &p[0] else { panic!("{new}") };
                let link = style.link.as_deref().unwrap_or_else(|| panic!("no link in {new}"));
                let Some(markdown::LinkTarget::File { path, .. }) = markdown::resolve_link(link, Path::new("/n/README.md"))
                else {
                    panic!("{new}")
                };
                assert_eq!(path, r.to, "{new}");
            }
        }
    }

    #[test]
    fn the_cursor_stays_at_its_text() {
        let r = rename("/n/old.md", "/n/longer.md");
        let text = "é [a](old.md) here [b](old.md)";
        let found = edits(text, Path::new("/n/README.md"), &r);
        assert_eq!(found.len(), 2);
        let at = |cursor: usize| apply(text, &found, cursor).1;
        assert_eq!((at(0), at(2)), (0, 2));
        assert_eq!(at(14), 17); // "here"
        assert_eq!(at(text.chars().count()), text.chars().count() + 6);
        assert!(at(12) <= 15);
    }

    #[test]
    fn searches_the_folder_but_not_hidden_or_linked_files() {
        let dir = std::env::temp_dir().join(format!("md-editor-links-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub/.hidden")).unwrap();
        let link = "[a](new.md) [b](old.md) [b](old.md)";
        fs::write(dir.join("a.md"), link).unwrap();
        fs::write(dir.join("a.txt"), link).unwrap();
        fs::write(dir.join("sub/b.md"), "[a](../old.md)").unwrap();
        fs::write(dir.join("sub/.hidden/c.md"), "[a](../../old.md)").unwrap();
        fs::write(dir.join("new.md"), "nothing").unwrap();
        std::os::unix::fs::symlink(dir.join("a.md"), dir.join("z.md")).unwrap();
        std::os::unix::fs::symlink(&dir, dir.join("sub/loop")).unwrap();
        let r = Rename { from: dir.join("old.md"), to: dir.join("new.md") };
        assert_eq!(find(&dir, &r), [(dir.join("a.md"), 2), (dir.join("sub/b.md"), 1)]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
