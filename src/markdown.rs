//! Markdown → a small document model the preview can draw.
//!
//! Parsing uses pulldown-cmark (GFM tables, task lists, strikethrough, footnotes).
//! Bare URLs such as `https://example.com` are turned into links here, since
//! pulldown-cmark only links `<https://…>` (D-038).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, Default, PartialEq, Hash)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Inline {
    Text { text: String, style: Style },
    FootnoteRef { number: usize },
    Image { url: String, alt: String },
    LineBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct ListItem {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub enum Block {
    Heading { level: u8, content: Vec<Inline> },
    Paragraph(Vec<Inline>),
    List { start: Option<u64>, items: Vec<ListItem> },
    Quote(Vec<Block>),
    Code { lang: String, text: String },
    Table { aligns: Vec<Align>, head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>> },
    Rule,
    Html(String),
}

#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Footnote {
    pub number: usize,
    pub blocks: Vec<Block>,
}

/// A parsed document. Anchors point at top-level block indices; footnote `k`
/// (0-based in `footnotes`) sits at index `blocks.len() + 1 + k`, after the
/// rule that starts the footnote section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub blocks: Vec<Block>,
    pub footnotes: Vec<Footnote>,
    pub anchors: HashMap<String, usize>,
    /// 0-based source line where each top-level block starts (same length as `blocks`).
    pub block_lines: Vec<usize>,
}

impl Doc {
    /// Number of drawable items: blocks, then (if any footnotes) a rule and each footnote.
    pub fn item_count(&self) -> usize {
        if self.footnotes.is_empty() {
            self.blocks.len()
        } else {
            self.blocks.len() + 1 + self.footnotes.len()
        }
    }
}

pub fn footnote_anchor(number: usize) -> String {
    format!("fn-{number}")
}

pub fn footnote_ref_anchor(number: usize) -> String {
    format!("fnref-{number}")
}

enum Container {
    Quote(Vec<Block>),
    List { start: Option<u64>, items: Vec<ListItem> },
    Item { task: Option<bool>, blocks: Vec<Block> },
    Footnote { label: String, blocks: Vec<Block> },
    Table { aligns: Vec<Align>, head: Vec<Vec<Inline>>, rows: Vec<Vec<Vec<Inline>>>, row: Vec<Vec<Inline>> },
}

#[derive(PartialEq)]
enum InlineKind {
    Paragraph,
    /// A tight list item's text, which has no paragraph tags.
    Implicit,
    Heading(u8),
    Cell,
}

struct Builder {
    root: Vec<Block>,
    stack: Vec<Container>,
    inline: Option<(InlineKind, Vec<Inline>)>,
    bold: u32,
    italic: u32,
    strike: u32,
    links: Vec<String>,
    image: Option<(String, String)>,
    code: Option<(String, String)>,
    html: Option<String>,
    footnote_defs: Vec<(String, Vec<Block>)>,
    footnote_numbers: HashMap<String, usize>,
    /// First top-level block that references each footnote number.
    footnote_refs: HashMap<usize, usize>,
    headings: Vec<(String, usize)>,
    /// Source line of the top-level block being read, and of each finished one.
    start_line: usize,
    block_lines: Vec<usize>,
}

impl Builder {
    fn new() -> Self {
        Self {
            root: Vec::new(),
            stack: Vec::new(),
            inline: None,
            bold: 0,
            italic: 0,
            strike: 0,
            links: Vec::new(),
            image: None,
            code: None,
            html: None,
            footnote_defs: Vec::new(),
            footnote_numbers: HashMap::new(),
            footnote_refs: HashMap::new(),
            headings: Vec::new(),
            start_line: 0,
            block_lines: Vec::new(),
        }
    }

    fn style(&self) -> Style {
        Style {
            bold: self.bold > 0,
            italic: self.italic > 0,
            strike: self.strike > 0,
            code: false,
            link: self.links.last().cloned(),
        }
    }

    fn push_block(&mut self, block: Block) {
        let target = self.stack.iter_mut().rev().find_map(|c| match c {
            Container::Quote(blocks) | Container::Item { blocks, .. } | Container::Footnote { blocks, .. } => {
                Some(blocks)
            }
            _ => None,
        });
        match target {
            Some(blocks) => blocks.push(block),
            None => {
                self.root.push(block);
                self.block_lines.push(self.start_line);
            }
        }
    }

    fn inlines(&mut self) -> &mut Vec<Inline> {
        if self.inline.is_none() {
            self.inline = Some((InlineKind::Implicit, Vec::new()));
        }
        &mut self.inline.as_mut().unwrap().1
    }

    fn push_text(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        let inlines = self.inlines();
        if let Some(Inline::Text { text: last, style: last_style }) = inlines.last_mut()
            && *last_style == style
        {
            last.push_str(text);
            return;
        }
        inlines.push(Inline::Text { text: text.to_owned(), style });
    }

    /// Closes a tight list item's implicit paragraph before a nested block starts.
    fn flush_implicit(&mut self) {
        if matches!(self.inline, Some((InlineKind::Implicit, _))) {
            let (_, inlines) = self.inline.take().unwrap();
            if !inlines.is_empty() {
                self.push_block(Block::Paragraph(inlines));
            }
        }
    }

    fn take_inlines(&mut self) -> Vec<Inline> {
        self.inline.take().map(|(_, i)| i).unwrap_or_default()
    }

    fn event(&mut self, event: Event) {
        if let Some((_, code)) = &mut self.code {
            match event {
                Event::Text(t) => code.push_str(&t),
                Event::End(TagEnd::CodeBlock) => {
                    let (lang, mut text) = self.code.take().unwrap();
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    self.push_block(Block::Code { lang, text });
                }
                _ => {}
            }
            return;
        }
        if let Some(html) = &mut self.html {
            match event {
                Event::Html(t) | Event::Text(t) => html.push_str(&t),
                Event::End(TagEnd::HtmlBlock) => {
                    let html = self.html.take().unwrap();
                    self.push_block(Block::Html(html.trim_end().to_owned()));
                }
                _ => {}
            }
            return;
        }
        if let Some((_, alt)) = &mut self.image {
            match event {
                Event::Text(t) | Event::Code(t) => alt.push_str(&t),
                Event::End(TagEnd::Image) => {
                    let (url, alt) = self.image.take().unwrap();
                    self.inlines().push(Inline::Image { url, alt });
                }
                _ => {}
            }
            return;
        }

        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(t) => {
                let style = self.style();
                if style.link.is_some() {
                    self.push_text(&t, style);
                } else {
                    for (part, url) in split_bare_urls(&t) {
                        let mut s = style.clone();
                        s.link = url;
                        self.push_text(&part, s);
                    }
                }
            }
            Event::Code(t) => {
                let mut style = self.style();
                style.code = true;
                self.push_text(&t, style);
            }
            Event::InlineHtml(t) | Event::Html(t) | Event::InlineMath(t) | Event::DisplayMath(t) => {
                let style = self.style();
                self.push_text(&t, style);
            }
            Event::FootnoteReference(label) => {
                let next = self.footnote_numbers.len() + 1;
                let number = *self.footnote_numbers.entry(label.to_string()).or_insert(next);
                let block = self.root.len();
                self.footnote_refs.entry(number).or_insert(block);
                self.inlines().push(Inline::FootnoteRef { number });
            }
            Event::SoftBreak => {
                let style = self.style();
                self.push_text(" ", style);
            }
            Event::HardBreak => self.inlines().push(Inline::LineBreak),
            Event::Rule => {
                self.flush_implicit();
                self.push_block(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some(Container::Item { task, .. }) = self.stack.last_mut() {
                    *task = Some(done);
                }
            }
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => {
                self.flush_implicit();
                self.inline = Some((InlineKind::Paragraph, Vec::new()));
            }
            Tag::Heading { level, .. } => {
                self.flush_implicit();
                self.inline = Some((InlineKind::Heading(level as u8), Vec::new()));
            }
            Tag::BlockQuote(_) => {
                self.flush_implicit();
                self.stack.push(Container::Quote(Vec::new()));
            }
            Tag::CodeBlock(kind) => {
                self.flush_implicit();
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or("").to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((lang, String::new()));
            }
            Tag::HtmlBlock => {
                self.flush_implicit();
                self.html = Some(String::new());
            }
            Tag::List(start) => {
                self.flush_implicit();
                self.stack.push(Container::List { start, items: Vec::new() });
            }
            Tag::Item => self.stack.push(Container::Item { task: None, blocks: Vec::new() }),
            Tag::FootnoteDefinition(label) => {
                self.flush_implicit();
                self.stack.push(Container::Footnote { label: label.to_string(), blocks: Vec::new() });
            }
            Tag::Table(aligns) => {
                let aligns = aligns
                    .into_iter()
                    .map(|a| match a {
                        pulldown_cmark::Alignment::Center => Align::Center,
                        pulldown_cmark::Alignment::Right => Align::Right,
                        _ => Align::Left,
                    })
                    .collect();
                self.stack.push(Container::Table { aligns, head: Vec::new(), rows: Vec::new(), row: Vec::new() });
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(Container::Table { row, .. }) = self.stack.last_mut() {
                    row.clear();
                }
            }
            Tag::TableCell => self.inline = Some((InlineKind::Cell, Vec::new())),
            Tag::Emphasis => self.italic += 1,
            Tag::Strong => self.bold += 1,
            Tag::Strikethrough => self.strike += 1,
            Tag::Link { dest_url, .. } => self.links.push(dest_url.to_string()),
            Tag::Image { dest_url, .. } => self.image = Some((dest_url.to_string(), String::new())),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                let inlines = self.take_inlines();
                if !inlines.is_empty() {
                    self.push_block(Block::Paragraph(inlines));
                }
            }
            TagEnd::Heading(level) => {
                let content = self.take_inlines();
                if self.stack.is_empty() {
                    self.headings.push((plain_text(&content), self.root.len()));
                }
                self.push_block(Block::Heading { level: level as u8, content });
            }
            TagEnd::BlockQuote(_) => {
                self.flush_implicit();
                if let Some(Container::Quote(blocks)) = self.stack.pop() {
                    self.push_block(Block::Quote(blocks));
                }
            }
            TagEnd::List(_) => {
                if let Some(Container::List { start, items }) = self.stack.pop() {
                    self.push_block(Block::List { start, items });
                }
            }
            TagEnd::Item => {
                self.flush_implicit();
                if let Some(Container::Item { task, blocks }) = self.stack.pop()
                    && let Some(Container::List { items, .. }) = self.stack.last_mut()
                {
                    items.push(ListItem { task, blocks });
                }
            }
            TagEnd::FootnoteDefinition => {
                self.flush_implicit();
                if let Some(Container::Footnote { label, blocks }) = self.stack.pop() {
                    self.footnote_defs.push((label, blocks));
                }
            }
            TagEnd::TableCell => {
                let cell = self.take_inlines();
                if let Some(Container::Table { row, .. }) = self.stack.last_mut() {
                    row.push(cell);
                }
            }
            TagEnd::TableHead => {
                if let Some(Container::Table { head, row, .. }) = self.stack.last_mut() {
                    *head = std::mem::take(row);
                }
            }
            TagEnd::TableRow => {
                if let Some(Container::Table { rows, row, .. }) = self.stack.last_mut() {
                    rows.push(std::mem::take(row));
                }
            }
            TagEnd::Table => {
                if let Some(Container::Table { aligns, head, rows, .. }) = self.stack.pop() {
                    self.push_block(Block::Table { aligns, head, rows });
                }
            }
            TagEnd::Emphasis => self.italic = self.italic.saturating_sub(1),
            TagEnd::Strong => self.bold = self.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.strike = self.strike.saturating_sub(1),
            TagEnd::Link => {
                self.links.pop();
            }
            _ => {}
        }
    }

    fn finish(mut self) -> Doc {
        self.flush_implicit();
        let mut anchors = HashMap::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        for (text, index) in &self.headings {
            let base = slug(text);
            let count = seen.entry(base.clone()).or_insert(0);
            let anchor = if *count == 0 { base.clone() } else { format!("{base}-{count}") };
            *count += 1;
            anchors.entry(anchor).or_insert(*index);
        }

        // Footnotes in order of first reference; unreferenced ones go last.
        let mut footnotes: Vec<Footnote> = Vec::new();
        let mut next = self.footnote_numbers.len() + 1;
        for (label, blocks) in self.footnote_defs {
            let number = match self.footnote_numbers.get(&label) {
                Some(n) => *n,
                None => {
                    next += 1;
                    next - 1
                }
            };
            footnotes.push(Footnote { number, blocks });
        }
        footnotes.sort_by_key(|f| f.number);
        let first_footnote = self.root.len() + 1;
        for (k, f) in footnotes.iter().enumerate() {
            anchors.insert(footnote_anchor(f.number), first_footnote + k);
        }
        for (number, block) in &self.footnote_refs {
            anchors.insert(footnote_ref_anchor(*number), *block);
        }

        Doc { blocks: self.root, footnotes, anchors, block_lines: self.block_lines }
    }
}

pub fn parse(text: &str) -> Doc {
    let options = options();
    let mut builder = Builder::new();
    // Line numbers are counted forward as the parser's offsets move on.
    let mut line = 0;
    let mut counted = 0;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        let at_top = builder.stack.is_empty()
            && builder.inline.is_none()
            && builder.code.is_none()
            && builder.html.is_none();
        let starts_block = matches!(event, Event::Start(_) | Event::Rule)
            && !matches!(event, Event::Start(Tag::FootnoteDefinition(_)));
        if at_top && starts_block && range.start >= counted {
            line += text.as_bytes()[counted..range.start].iter().filter(|&&b| b == b'\n').count();
            counted = range.start;
            builder.start_line = line;
        }
        builder.event(event);
    }
    builder.finish()
}

pub fn plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text, .. } => out.push_str(text),
            Inline::Image { alt, .. } => out.push_str(alt),
            Inline::LineBreak => out.push(' '),
            Inline::FootnoteRef { .. } => {}
        }
    }
    out
}

/// GitHub-style heading anchor: lowercase, spaces to `-`, punctuation dropped.
pub fn slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// Splits text into pieces, marking bare `http(s)://` and `www.` URLs as links.
pub fn split_bare_urls(text: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((start, scheme_len)) = find_url_start(rest) {
        let candidate = &rest[start..];
        let mut end = candidate
            .find(|c: char| c.is_whitespace() || c == '<')
            .unwrap_or(candidate.len());
        // Trailing punctuation belongs to the sentence, not the URL.
        loop {
            let url = &candidate[..end];
            let Some(last) = url.chars().last() else { break };
            let unbalanced_paren = last == ')' && url.matches(')').count() > url.matches('(').count();
            if ".,:;!?'\"*_~".contains(last) || unbalanced_paren {
                end -= last.len_utf8();
            } else {
                break;
            }
        }
        if end <= scheme_len {
            // Just "https://" or "www." with nothing after it.
            out.push((rest[..start + end.max(1)].to_owned(), None));
            rest = &rest[start + end.max(1)..];
            continue;
        }
        if start > 0 {
            out.push((rest[..start].to_owned(), None));
        }
        let url = &candidate[..end];
        let href = if url.starts_with("www.") { format!("http://{url}") } else { url.to_owned() };
        out.push((url.to_owned(), Some(href)));
        rest = &candidate[end..];
    }
    if !rest.is_empty() {
        out.push((rest.to_owned(), None));
    }
    out
}

/// Byte offset of the next URL start at a word boundary, and the prefix length.
fn find_url_start(text: &str) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    for prefix in ["https://", "http://", "www."] {
        let mut from = 0;
        while let Some(pos) = text[from..].find(prefix) {
            let at = from + pos;
            let boundary = text[..at].chars().last().is_none_or(|c| !c.is_alphanumeric() && c != '/');
            if boundary {
                if best.is_none_or(|(b, _)| at < b) {
                    best = Some((at, prefix.len()));
                }
                break;
            }
            from = at + prefix.len();
        }
    }
    best
}

/// The Markdown md-editor reads (FR-03).
pub fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

/// Where a clicked link should go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    /// Opened in the system browser (http, https, mailto, …).
    Web(String),
    /// A heading or footnote in the current preview.
    Anchor(String),
    /// Another file, relative to the current one, with an optional anchor.
    File { path: PathBuf, anchor: Option<String> },
}

pub fn resolve_link(href: &str, doc_path: &Path) -> Option<LinkTarget> {
    let href = href.trim();
    if href.is_empty() {
        return None;
    }
    if let Some(anchor) = href.strip_prefix('#') {
        return Some(LinkTarget::Anchor(percent_decode(anchor)));
    }
    if has_scheme(href) {
        return Some(LinkTarget::Web(href.to_owned()));
    }
    let (path, anchor) = match href.split_once('#') {
        Some((p, a)) => (p, Some(percent_decode(a))),
        None => (href, None),
    };
    let base = doc_path.parent().unwrap_or(Path::new("."));
    Some(LinkTarget::File { path: base.join(percent_decode(path)), anchor })
}

/// Local file for an image URL, or `None` for remote (http/https) images.
pub fn local_image_path(url: &str, doc_path: &Path) -> Option<PathBuf> {
    if has_scheme(url) {
        return url.strip_prefix("file://").map(|p| PathBuf::from(percent_decode(p)));
    }
    let base = doc_path.parent().unwrap_or(Path::new("."));
    Some(base.join(percent_decode(url)))
}

pub fn has_scheme(href: &str) -> bool {
    match href.split_once(':') {
        Some((scheme, _)) => {
            scheme.len() > 1
                && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        }
        None => false,
    }
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            // `None` when it would cut a letter in half.
            && let Some(Ok(b)) = s.get(i + 1..i + 3).map(|hex| u8::from_str_radix(hex, 16))
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Inline {
        Inline::Text { text: t.into(), style: Style::default() }
    }

    #[test]
    fn percent_signs_before_other_letters_are_kept() {
        for text in ["%aé", "%é", "50%", "%", "%zz"] {
            assert_eq!(percent_decode(text), text);
        }
        assert_eq!(percent_decode("a%20b%C3%A9"), "a bé");
    }

    #[test]
    fn headings_paragraphs_and_anchors() {
        let doc = parse("# Hello World\n\nSome *text*.\n\n## Hello World\n");
        assert_eq!(doc.blocks.len(), 3);
        assert!(matches!(&doc.blocks[0], Block::Heading { level: 1, .. }));
        assert_eq!(doc.anchors.get("hello-world"), Some(&0));
        assert_eq!(doc.anchors.get("hello-world-1"), Some(&2));
        let Block::Paragraph(p) = &doc.blocks[1] else { panic!() };
        assert_eq!(p[0], text("Some "));
        assert!(matches!(&p[1], Inline::Text { style, .. } if style.italic));
    }

    #[test]
    fn tight_and_task_lists() {
        let doc = parse("- one\n- [x] done\n- [ ] open\n  - nested\n");
        let Block::List { start: None, items } = &doc.blocks[0] else { panic!() };
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].task, None);
        assert_eq!(items[1].task, Some(true));
        assert_eq!(items[2].task, Some(false));
        assert!(matches!(items[0].blocks[0], Block::Paragraph(_)));
        assert!(matches!(items[2].blocks[1], Block::List { .. }));
    }

    #[test]
    fn ordered_list_start() {
        let doc = parse("3. c\n4. d\n");
        assert!(matches!(&doc.blocks[0], Block::List { start: Some(3), items } if items.len() == 2));
    }

    #[test]
    fn code_block_and_quote() {
        let doc = parse("> quoted\n\n```rust\nfn main() {}\n```\n");
        assert!(matches!(&doc.blocks[0], Block::Quote(b) if b.len() == 1));
        assert_eq!(doc.blocks[1], Block::Code { lang: "rust".into(), text: "fn main() {}".into() });
    }

    #[test]
    fn table_with_alignment() {
        let doc = parse("| a | b |\n|:--|--:|\n| 1 | 2 |\n| 3 | 4 |\n");
        let Block::Table { aligns, head, rows } = &doc.blocks[0] else { panic!() };
        assert_eq!(aligns, &[Align::Left, Align::Right]);
        assert_eq!(head.len(), 2);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][1], vec![text("4")]);
    }

    #[test]
    fn footnotes_numbered_by_reference_order() {
        let doc = parse("Second[^b] first[^a].\n\n[^a]: A note.\n[^b]: B note.\n");
        let Block::Paragraph(p) = &doc.blocks[0] else { panic!() };
        assert!(p.contains(&Inline::FootnoteRef { number: 1 }));
        assert_eq!(doc.footnotes.len(), 2);
        assert_eq!(doc.footnotes[0].number, 1);
        assert_eq!(doc.footnotes[0].blocks, vec![Block::Paragraph(vec![text("B note.")])]);
        assert_eq!(doc.anchors.get("fn-1"), Some(&2));
        assert_eq!(doc.anchors.get("fnref-1"), Some(&0));
        assert_eq!(doc.item_count(), 4);
    }

    #[test]
    fn images_and_links() {
        let doc = parse("![Alt text](img/a.png) and [site](https://example.com)\n");
        let Block::Paragraph(p) = &doc.blocks[0] else { panic!() };
        assert_eq!(p[0], Inline::Image { url: "img/a.png".into(), alt: "Alt text".into() });
        assert!(matches!(&p[2], Inline::Text { style, .. } if style.link.as_deref() == Some("https://example.com")));
    }

    #[test]
    fn bare_urls_become_links() {
        let parts = split_bare_urls("See https://example.com/a_(b). Or www.rust-lang.org, ok");
        assert_eq!(parts[0], ("See ".into(), None));
        assert_eq!(parts[1].1.as_deref(), Some("https://example.com/a_(b)"));
        assert_eq!(parts[2].0, ". Or ");
        assert_eq!(parts[3], ("www.rust-lang.org".into(), Some("http://www.rust-lang.org".into())));
        assert_eq!(parts[4].0, ", ok");
    }

    #[test]
    fn bare_url_edge_cases() {
        assert_eq!(split_bare_urls("no links here"), vec![("no links here".into(), None)]);
        assert_eq!(split_bare_urls("xhttps://a.b").len(), 1);
        let only_scheme = split_bare_urls("https:// alone");
        assert!(only_scheme.iter().all(|(_, l)| l.is_none()));
        assert_eq!(only_scheme.iter().map(|p| p.0.as_str()).collect::<String>(), "https:// alone");
    }

    #[test]
    fn bare_urls_not_inside_code_or_links() {
        let doc = parse("`https://a.com` [https://b.com](https://c.com)\n");
        let Block::Paragraph(p) = &doc.blocks[0] else { panic!() };
        assert!(matches!(&p[0], Inline::Text { style, .. } if style.code && style.link.is_none()));
        assert!(matches!(&p[2], Inline::Text { style, .. } if style.link.as_deref() == Some("https://c.com")));
    }

    #[test]
    fn block_source_lines() {
        let doc = parse("# Title\n\nPara one\nstill one\n\n- a\n- b\n\n```\ncode\n```\n\n---\n\n[^1]: note\n\nLast\n");
        assert_eq!(doc.blocks.len(), 6);
        assert_eq!(doc.block_lines, vec![0, 2, 5, 8, 12, 16]);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Hello, World!"), "hello-world");
        assert_eq!(slug("  Quotes and code "), "quotes-and-code");
        assert_eq!(slug("日本語 見出し"), "日本語-見出し");
    }

    #[test]
    fn resolving_links() {
        let doc = Path::new("/notes/docs/a.md");
        assert_eq!(resolve_link("https://x.org", doc), Some(LinkTarget::Web("https://x.org".into())));
        assert_eq!(resolve_link("mailto:a@b.c", doc), Some(LinkTarget::Web("mailto:a@b.c".into())));
        assert_eq!(resolve_link("#my-heading", doc), Some(LinkTarget::Anchor("my-heading".into())));
        assert_eq!(
            resolve_link("../README.md#intro", doc),
            Some(LinkTarget::File { path: "/notes/docs/../README.md".into(), anchor: Some("intro".into()) })
        );
        assert_eq!(
            resolve_link("my%20notes.md", doc),
            Some(LinkTarget::File { path: "/notes/docs/my notes.md".into(), anchor: None })
        );
        assert_eq!(resolve_link("  ", doc), None);
    }

    #[test]
    fn image_paths() {
        let doc = Path::new("/notes/a.md");
        assert_eq!(local_image_path("img/x.png", doc), Some("/notes/img/x.png".into()));
        assert_eq!(local_image_path("https://e.com/x.png", doc), None);
        assert_eq!(local_image_path("file:///tmp/x.png", doc), Some("/tmp/x.png".into()));
    }
}
