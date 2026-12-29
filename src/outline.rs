//! Outline / table of contents (FR-16): the document's top-level headings,
//! with collapsible sections and the section currently in view.

use std::collections::{HashMap, HashSet};

use crate::markdown::{self, Block, Doc};

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: u8,
    /// Heading text without Markdown formatting.
    pub text: String,
    /// 0-based source line.
    pub line: usize,
    /// Identifies the heading for collapsing; stays the same while other
    /// parts of the file are edited.
    pub key: String,
}

/// A heading to draw.
#[derive(Debug, PartialEq)]
pub struct Row {
    /// Index into the heading list.
    pub index: usize,
    /// Indent steps, from the file's top heading level.
    pub depth: usize,
    pub has_children: bool,
    pub collapsed: bool,
}

/// Top-level headings in document order. Headings inside quotes or lists
/// are left out, as in GitHub's table of contents.
pub fn headings(doc: &Doc) -> Vec<Heading> {
    let mut seen: HashMap<(u8, String), usize> = HashMap::new();
    doc.blocks
        .iter()
        .zip(&doc.block_lines)
        .filter_map(|(block, &line)| match block {
            Block::Heading { level, content } => {
                let text = markdown::plain_text(content).trim().to_owned();
                let count = seen.entry((*level, text.clone())).or_default();
                let nth = *count;
                *count += 1;
                Some(Heading { level: *level, key: format!("{level}:{nth}:{text}"), text, line })
            }
            _ => None,
        })
        .collect()
}

/// The rows to draw: headings inside a collapsed section are hidden.
pub fn rows(headings: &[Heading], collapsed: &HashSet<String>) -> Vec<Row> {
    let top = headings.iter().map(|h| h.level).min().unwrap_or(1);
    let mut hide_below: Option<u8> = None;
    let mut rows = Vec::new();
    for (index, h) in headings.iter().enumerate() {
        if hide_below.is_some_and(|level| h.level > level) {
            continue;
        }
        hide_below = None;
        let has_children = headings.get(index + 1).is_some_and(|next| next.level > h.level);
        let is_collapsed = has_children && collapsed.contains(&h.key);
        if is_collapsed {
            hide_below = Some(h.level);
        }
        rows.push(Row {
            index,
            depth: usize::from(h.level - top),
            has_children,
            collapsed: is_collapsed,
        });
    }
    rows
}

/// The section in view: the last heading at or above `top_line`. When it is
/// hidden in a collapsed section, the visible heading that contains it.
pub fn current(headings: &[Heading], rows: &[Row], top_line: usize) -> Option<usize> {
    let index = headings.iter().rposition(|h| h.line <= top_line)?;
    rows.iter().rev().map(|r| r.index).find(|&i| i <= index)
}

/// The line whose section counts as current: the top line in view, except when
/// the editor can't scroll further down (or the file fits on screen). Headings
/// near the end can never reach the top then, so the cursor's line is used
/// instead while the cursor is in view, which is where an outline jump puts it.
pub fn focus_line(top: usize, bottom: usize, cursor: usize, at_end: bool) -> usize {
    if at_end && (top..=bottom).contains(&cursor) { cursor } else { top }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\
# Title

## Features **bold**

### Preview

> # Not in the outline

### Sync

## Install

### Linux

## Features **bold**
";

    fn parsed() -> Vec<Heading> {
        headings(&markdown::parse(TEXT))
    }

    #[test]
    fn collects_top_level_headings_with_lines() {
        let h = parsed();
        let summary: Vec<(u8, &str, usize)> = h.iter().map(|h| (h.level, h.text.as_str(), h.line)).collect();
        assert_eq!(
            summary,
            [
                (1, "Title", 0),
                (2, "Features bold", 2),
                (3, "Preview", 4),
                (3, "Sync", 8),
                (2, "Install", 10),
                (3, "Linux", 12),
                (2, "Features bold", 14),
            ]
        );
        // Repeated headings get different keys.
        assert_ne!(h[1].key, h[6].key);
    }

    #[test]
    fn collapsing_hides_subsections() {
        let h = parsed();
        let all = rows(&h, &HashSet::new());
        assert_eq!(all.len(), 7);
        assert_eq!(all[2].depth, 2);
        assert!(all[1].has_children && !all[2].has_children && !all[6].has_children);

        let collapsed = HashSet::from([h[1].key.clone()]);
        let shown: Vec<usize> = rows(&h, &collapsed).iter().map(|r| r.index).collect();
        assert_eq!(shown, [0, 1, 4, 5, 6]);

        // Collapsing the top heading leaves only it.
        let collapsed = HashSet::from([h[0].key.clone()]);
        assert_eq!(rows(&h, &collapsed).len(), 1);
    }

    #[test]
    fn depth_starts_at_the_files_top_level() {
        let h = headings(&markdown::parse("## A\n\n### B\n"));
        let r = rows(&h, &HashSet::new());
        assert_eq!((r[0].depth, r[1].depth), (0, 1));
    }

    #[test]
    fn focus_follows_the_cursor_only_at_the_end() {
        assert_eq!(focus_line(10, 40, 35, false), 10);
        assert_eq!(focus_line(10, 40, 35, true), 35);
        // Cursor out of view: back to the top line.
        assert_eq!(focus_line(10, 40, 3, true), 10);
    }

    #[test]
    fn current_section_follows_the_top_line() {
        let h = parsed();
        let all = rows(&h, &HashSet::new());
        assert_eq!(current(&h, &all, 0), Some(0));
        assert_eq!(current(&h, &all, 9), Some(3));
        assert_eq!(current(&h, &all, 100), Some(6));
        assert_eq!(current(&headings(&markdown::parse("text\n\n# A\n")), &[], 0), None);

        // Inside a collapsed section, its visible heading is current.
        let collapsed = HashSet::from([h[1].key.clone()]);
        let some = rows(&h, &collapsed);
        assert_eq!(current(&h, &some, 9), Some(1));
    }
}
