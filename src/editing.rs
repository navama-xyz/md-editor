//! Markdown editing commands (FR-17, FR-20): formatting from the toolbar and
//! shortcuts, list continuation on Enter, indenting with Tab.
//!
//! Each command takes the text and the selection (byte offsets, start ≤ end)
//! and returns the new text with the new selection, or `None` to do nothing.

/// A text change and where the selection ends up (byte offsets).
#[derive(Debug, PartialEq)]
pub struct Edit {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Bullet,
    Numbered,
    /// Task list items, checked (`- [x]`) or not (`- [ ]`).
    Task { checked: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Cycle the heading level: none → # → ## → ### → none.
    CycleHeading,
    Heading(u8),
    Bold,
    Italic,
    Strike,
    List(ListKind),
    Code,
    Link,
    Image,
}

pub fn apply(format: Format, text: &str, start: usize, end: usize) -> Edit {
    match format {
        Format::CycleHeading => {
            let level = heading_level(line_of(text, start));
            heading(text, start, end, if level >= 3 { 0 } else { level + 1 })
        }
        Format::Heading(level) => heading(text, start, end, level),
        Format::Bold => wrap(text, start, end, "**"),
        Format::Italic => wrap(text, start, end, "*"),
        Format::Strike => wrap(text, start, end, "~~"),
        Format::List(kind) => list(text, start, end, kind),
        Format::Code => code(text, start, end),
        Format::Link => link(text, start, end),
        Format::Image => image(text, start, end),
    }
}

/// Replaces `start..end` with `with`, selecting `sel` (offsets within `with`).
fn splice(text: &str, start: usize, end: usize, with: &str, sel: (usize, usize)) -> Edit {
    let mut out = String::with_capacity(text.len() + with.len());
    out.push_str(&text[..start]);
    out.push_str(with);
    out.push_str(&text[end..]);
    Edit { text: out, start: start + sel.0, end: start + sel.1 }
}

/// Inserts `with` in place of the selection, with the cursor after it.
pub fn insert(text: &str, start: usize, end: usize, with: &str) -> Edit {
    splice(text, start, end, with, (with.len(), with.len()))
}

/// Wraps the selection in `marker`, or unwraps it when it already is.
fn wrap(text: &str, start: usize, end: usize, marker: &str) -> Edit {
    let m = marker.len();
    let selected = &text[start..end];
    // Markers just outside the selection: remove them.
    if start >= m && text[..start].ends_with(marker) && text[end..].starts_with(marker) {
        let mut out = String::with_capacity(text.len());
        out.push_str(&text[..start - m]);
        out.push_str(selected);
        out.push_str(&text[end + m..]);
        return Edit { text: out, start: start - m, end: end - m };
    }
    // Markers inside the selection: remove them.
    if selected.len() >= 2 * m && selected.starts_with(marker) && selected.ends_with(marker) {
        let inner = &selected[m..selected.len() - m];
        return splice(text, start, end, inner, (0, inner.len()));
    }
    let with = format!("{marker}{selected}{marker}");
    splice(text, start, end, &with, (m, m + selected.len()))
}

/// The lines the selection touches: (start of the first, end of the last).
fn line_span(text: &str, start: usize, end: usize) -> (usize, usize) {
    let first = text[..start].rfind('\n').map_or(0, |i| i + 1);
    // A selection ending right after a newline doesn't include the next line.
    let last_end = if end > start && text[..end].ends_with('\n') { end - 1 } else { end };
    let last = text[last_end..].find('\n').map_or(text.len(), |i| last_end + i);
    (first, last.max(first))
}

fn line_of(text: &str, at: usize) -> &str {
    let (a, b) = line_span(text, at, at);
    &text[a..b]
}

/// Rewrites every line the selection touches with `f`. A caret stays at the
/// same place in its line; a selection covers the rewritten lines.
fn map_lines(text: &str, start: usize, end: usize, mut f: impl FnMut(usize, &str) -> String) -> Edit {
    let (a, b) = line_span(text, start, end);
    let old: Vec<&str> = text[a..b].split('\n').collect();
    let new: Vec<String> = old.iter().enumerate().map(|(i, l)| f(i, l)).collect();
    let with = new.join("\n");
    if start == end && old.len() == 1 {
        // Only the start of the line changes, so keep the caret's distance
        // from the line end: it stays on the same character.
        let caret = with.len().saturating_sub(b - start);
        return splice(text, a, b, &with, (caret, caret));
    }
    splice(text, a, b, &with, (0, with.len()))
}

fn heading_level(line: &str) -> u8 {
    let hashes = line.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].chars().next().is_none_or(|c| c == ' ') {
        hashes as u8
    } else {
        0
    }
}

fn heading(text: &str, start: usize, end: usize, level: u8) -> Edit {
    map_lines(text, start, end, |_, line| {
        let current = heading_level(line) as usize;
        let content = if current > 0 { line[current..].trim_start_matches(' ') } else { line };
        if level == 0 { content.to_owned() } else { format!("{} {content}", "#".repeat(level as usize)) }
    })
}

/// A list line split into indent, marker and content.
#[derive(Debug, PartialEq)]
struct ListLine<'a> {
    indent: &'a str,
    marker: Marker,
    content: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Marker {
    /// `-`, `*` or `+`.
    Bullet(char),
    /// Number and delimiter (`.` or `)`).
    Number(u64, char),
    /// Bullet char and checked.
    Task(char, bool),
    Quote,
}

impl Marker {
    fn kind(self) -> Option<ListKind> {
        match self {
            Marker::Bullet(_) => Some(ListKind::Bullet),
            Marker::Number(..) => Some(ListKind::Numbered),
            Marker::Task(_, checked) => Some(ListKind::Task { checked }),
            Marker::Quote => None,
        }
    }

    /// The marker for the next line: same bullet, next number, unchecked task.
    fn next(self) -> String {
        match self {
            Marker::Bullet(c) => format!("{c} "),
            Marker::Number(n, d) => format!("{}{d} ", n + 1),
            Marker::Task(c, _) => format!("{c} [ ] "),
            Marker::Quote => "> ".into(),
        }
    }

    /// How far a nested item is indented under this one.
    fn indent_width(self) -> usize {
        match self {
            Marker::Number(n, _) => n.to_string().len() + 2,
            _ => 2,
        }
    }
}

fn parse_list(line: &str) -> Option<ListLine<'_>> {
    let rest = line.trim_start_matches([' ', '\t']);
    let indent = &line[..line.len() - rest.len()];
    let (marker, content) = if let Some(after) = rest.strip_prefix("> ").or_else(|| (rest == ">").then_some("")) {
        (Marker::Quote, after)
    } else if let Some(c) = rest.chars().next().filter(|c| "-*+".contains(*c)) {
        let after = rest[1..].strip_prefix(' ').or_else(|| (rest.len() == 1).then_some(""))?;
        let task = after.strip_prefix("[ ] ").map(|t| (false, t)).or_else(|| {
            after.strip_prefix("[x] ").or_else(|| after.strip_prefix("[X] ")).map(|t| (true, t))
        });
        match task {
            Some((checked, t)) => (Marker::Task(c, checked), t),
            None => (Marker::Bullet(c), after),
        }
    } else {
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || digits > 9 {
            return None;
        }
        let delim = rest[digits..].chars().next().filter(|c| *c == '.' || *c == ')')?;
        let after = &rest[digits + 1..];
        let content = after.strip_prefix(' ').or_else(|| after.is_empty().then_some(""))?;
        (Marker::Number(rest[..digits].parse().ok()?, delim), content)
    };
    Some(ListLine { indent, marker, content })
}

fn list(text: &str, start: usize, end: usize, kind: ListKind) -> Edit {
    let (a, b) = line_span(text, start, end);
    let all_already = text[a..b]
        .split('\n')
        .filter(|l| !l.trim().is_empty())
        .all(|l| parse_list(l).and_then(|p| p.marker.kind()) == Some(kind));
    let mut number = 0;
    map_lines(text, start, end, |_, line| {
        let (indent, content) = match parse_list(line) {
            Some(p) if p.marker != Marker::Quote => (p.indent, p.content),
            _ => {
                let rest = line.trim_start_matches([' ', '\t']);
                (&line[..line.len() - rest.len()], rest)
            }
        };
        if all_already {
            return format!("{indent}{content}");
        }
        if line.trim().is_empty() && start != end {
            return line.to_owned();
        }
        number += 1;
        match kind {
            ListKind::Bullet => format!("{indent}- {content}"),
            ListKind::Numbered => format!("{indent}{number}. {content}"),
            ListKind::Task { checked: false } => format!("{indent}- [ ] {content}"),
            ListKind::Task { checked: true } => format!("{indent}- [x] {content}"),
        }
    })
}

fn code(text: &str, start: usize, end: usize) -> Edit {
    let selected = &text[start..end];
    if !selected.contains('\n') {
        return wrap(text, start, end, "`");
    }
    let (a, b) = line_span(text, start, end);
    let body = &text[a..b];
    let with = format!("```\n{body}\n```");
    splice(text, a, b, &with, (4, 4 + body.len()))
}

fn link(text: &str, start: usize, end: usize) -> Edit {
    let selected = &text[start..end];
    if selected.starts_with("http://") || selected.starts_with("https://") {
        let with = format!("[]({selected})");
        return splice(text, start, end, &with, (1, 1));
    }
    let with = format!("[{selected}]()");
    if selected.is_empty() {
        return splice(text, start, end, &with, (1, 1));
    }
    let url = selected.len() + 3;
    splice(text, start, end, &with, (url, url))
}

fn image(text: &str, start: usize, end: usize) -> Edit {
    let selected = &text[start..end];
    let with = format!("![{selected}]()");
    let url = selected.len() + 4;
    splice(text, start, end, &with, (url, url))
}

/// Enter on a list or quote line (FR-20): continue it, or end it when the
/// item is empty. `None` for an ordinary newline.
pub fn enter(text: &str, at: usize) -> Option<Edit> {
    let (a, b) = line_span(text, at, at);
    let line = &text[a..b];
    let item = parse_list(line)?;
    if item.content.trim().is_empty() && at == b {
        // Empty item: drop the marker, which ends the list.
        return Some(splice(text, a, b, "", (0, 0)));
    }
    if at < a + item.indent.len() + (line.len() - item.indent.len() - item.content.len()) {
        return None; // The cursor is inside the marker.
    }
    let with = format!("\n{}{}", item.indent, item.marker.next());
    Some(insert(text, at, at, &with))
}

/// Tab / Shift+Tab on list lines (FR-20): indent or outdent the items.
/// `None` when a touched line isn't a list item.
pub fn indent(text: &str, start: usize, end: usize, outdent: bool) -> Option<Edit> {
    let (a, b) = line_span(text, start, end);
    let lines: Vec<&str> = text[a..b].split('\n').collect();
    let items: Vec<Option<ListLine>> = lines.iter().map(|l| parse_list(l)).collect();
    if items.iter().any(|i| i.as_ref().is_none_or(|i| i.marker == Marker::Quote)) {
        return None;
    }
    let edit = map_lines(text, start, end, |i, line| {
        let width = items[i].as_ref().map_or(2, |p| p.marker.indent_width());
        if outdent {
            let spaces = line.len() - line.trim_start_matches(' ').len();
            line[spaces.min(width)..].to_owned()
        } else {
            format!("{}{line}", " ".repeat(width))
        }
    });
    // A caret moves with its line's content.
    if start == end {
        let delta = edit.text.len() as isize - text.len() as isize;
        let caret = (start as isize + delta).max(a as isize) as usize;
        return Some(Edit { start: caret, end: caret, ..edit });
    }
    Some(edit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs an edit on text with `|` marking the selection (`|a|` or a caret `|`).
    fn run(f: impl Fn(&str, usize, usize) -> Option<Edit>, marked: &str) -> String {
        let start = marked.find('|').unwrap();
        let rest = &marked[start + 1..];
        let (text, end) = match rest.find('|') {
            Some(i) => (format!("{}{}{}", &marked[..start], &rest[..i], &rest[i + 1..]), start + i),
            None => (format!("{}{rest}", &marked[..start]), start),
        };
        match f(&text, start, end) {
            None => "None".into(),
            Some(e) if e.start == e.end => format!("{}|{}", &e.text[..e.start], &e.text[e.start..]),
            Some(e) => format!("{}|{}|{}", &e.text[..e.start], &e.text[e.start..e.end], &e.text[e.end..]),
        }
    }

    fn fmt(format: Format, marked: &str) -> String {
        run(|t, s, e| Some(apply(format, t, s, e)), marked)
    }

    #[test]
    fn bold_wraps_unwraps_and_inserts() {
        assert_eq!(fmt(Format::Bold, "a |word| b"), "a **|word|** b");
        assert_eq!(fmt(Format::Bold, "a **|word|** b"), "a |word| b");
        assert_eq!(fmt(Format::Bold, "a |**word**| b"), "a |word| b");
        assert_eq!(fmt(Format::Bold, "a | b"), "a **|** b");
        assert_eq!(fmt(Format::Strike, "|x|"), "~~|x|~~");
    }

    #[test]
    fn headings_cycle_and_set() {
        assert_eq!(fmt(Format::CycleHeading, "Ti|tle"), "# Ti|tle");
        assert_eq!(fmt(Format::CycleHeading, "# Ti|tle"), "## Ti|tle");
        assert_eq!(fmt(Format::CycleHeading, "### Ti|tle"), "Ti|tle");
        assert_eq!(fmt(Format::Heading(2), "### Ti|tle"), "## Ti|tle");
        assert_eq!(fmt(Format::Heading(0), "## Ti|tle"), "Ti|tle");
    }

    #[test]
    fn lists_toggle_and_number() {
        assert_eq!(fmt(Format::List(ListKind::Bullet), "|a\nb|"), "|- a\n- b|");
        assert_eq!(fmt(Format::List(ListKind::Bullet), "|- a\n- b|"), "|a\nb|");
        assert_eq!(fmt(Format::List(ListKind::Numbered), "|- a\n\n- b|"), "|1. a\n\n2. b|");
        let open = Format::List(ListKind::Task { checked: false });
        let done = Format::List(ListKind::Task { checked: true });
        assert_eq!(fmt(open, "it|em"), "- [ ] it|em");
        assert_eq!(fmt(done, "it|em"), "- [x] it|em");
        // The other kind of task flips; the same kind is removed.
        assert_eq!(fmt(done, "|- [ ] a\n- [ ] b|"), "|- [x] a\n- [x] b|");
        assert_eq!(fmt(done, "- [x] it|em"), "it|em");
        assert_eq!(fmt(Format::List(ListKind::Bullet), "  1. it|em"), "  - it|em");
    }

    #[test]
    fn code_link_and_image() {
        assert_eq!(fmt(Format::Code, "run |ls| now"), "run `|ls|` now");
        assert_eq!(fmt(Format::Code, "|a\nb|"), "```\n|a\nb|\n```");
        assert_eq!(fmt(Format::Link, "see |docs|"), "see [docs](|)");
        assert_eq!(fmt(Format::Link, "|https://e.com|"), "[|](https://e.com)");
        assert_eq!(fmt(Format::Link, "x |"), "x [|]()");
        assert_eq!(fmt(Format::Image, "|"), "![](|)");
    }

    #[test]
    fn enter_continues_and_ends_lists() {
        let enter = |t: &str, s: usize, _e: usize| super::enter(t, s);
        assert_eq!(run(enter, "- item|"), "- item\n- |");
        assert_eq!(run(enter, "  * item|"), "  * item\n  * |");
        assert_eq!(run(enter, "9. item|"), "9. item\n10. |");
        assert_eq!(run(enter, "- [x] done|"), "- [x] done\n- [ ] |");
        assert_eq!(run(enter, "> quote|"), "> quote\n> |");
        assert_eq!(run(enter, "a\n- |"), "a\n|");
        assert_eq!(run(enter, "plain|"), "None");
        assert_eq!(run(enter, "-|- not a list"), "None");
    }

    #[test]
    fn tab_indents_list_items_only() {
        let tab = |t: &str, s: usize, e: usize| indent(t, s, e, false);
        let untab = |t: &str, s: usize, e: usize| indent(t, s, e, true);
        assert_eq!(run(tab, "- a\n- b|"), "- a\n  - b|");
        assert_eq!(run(tab, "1. b|"), "   1. b|");
        assert_eq!(run(untab, "- a\n  - b|"), "- a\n- b|");
        assert_eq!(run(tab, "|- a\n- b|"), "|  - a\n  - b|");
        assert_eq!(run(tab, "plain|"), "None");
    }
}
