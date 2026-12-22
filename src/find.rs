//! Find and replace (FR-11): plain text or regular expressions (`regex-lite`),
//! with match case and whole word options. Matches are byte ranges in the text.

use std::ops::Range;

use regex_lite::{Regex, RegexBuilder};

/// Searching stops here, so a pattern like `.` on a huge file stays fast.
pub const MAX_MATCHES: usize = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Options {
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// A compiled search. `^` and `$` match at line starts and ends.
pub struct Search {
    regex: Regex,
    expand: bool,
}

impl Search {
    /// `None` for an empty query; `Err` for an invalid regular expression.
    pub fn new(query: &str, options: Options) -> Option<Result<Self, ()>> {
        if query.is_empty() {
            return None;
        }
        let mut pattern = if options.regex { query.to_owned() } else { regex_lite::escape(query) };
        if options.whole_word {
            pattern = format!(r"\b(?:{pattern})\b");
        }
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!options.match_case)
            .multi_line(true)
            .build()
            .map_err(|_| ());
        Some(regex.map(|regex| Search { regex, expand: options.regex }))
    }

    /// Every non-empty match, in order (at most `MAX_MATCHES`).
    pub fn find_all(&self, text: &str) -> Vec<Range<usize>> {
        self.regex
            .find_iter(text)
            .filter(|m| !m.is_empty())
            .take(MAX_MATCHES)
            .map(|m| m.range())
            .collect()
    }

    /// What `range` (a match) is replaced with: `$1`, `${name}` are expanded
    /// in regex mode; otherwise the replacement is used as typed.
    pub fn replacement_for(&self, text: &str, range: Range<usize>, replacement: &str) -> String {
        if !self.expand {
            return replacement.to_owned();
        }
        let mut out = String::new();
        if let Some(caps) = self.regex.captures_at(text, range.start).filter(|c| c.get(0).map(|m| m.range()) == Some(range.clone())) {
            caps.expand(replacement, &mut out);
        } else {
            out.push_str(replacement);
        }
        out
    }

    /// Replaces every match; returns the new text and how many were replaced.
    pub fn replace_all(&self, text: &str, replacement: &str) -> (String, usize) {
        let matches = self.find_all(text);
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for range in &matches {
            out.push_str(&text[last..range.start]);
            out.push_str(&self.replacement_for(text, range.clone(), replacement));
            last = range.end;
        }
        out.push_str(&text[last..]);
        (out, matches.len())
    }
}

/// Char index of a byte offset (the editor's cursor counts chars).
pub fn char_index(text: &str, byte: usize) -> usize {
    text[..byte].chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(query: &str, options: Options) -> Search {
        Search::new(query, options).unwrap().unwrap()
    }

    const TEXT: &str = "# md-editor\nA Markdown editor.\n    md_editor::run();\nEditors edit.";

    #[test]
    fn plain_search_ignores_case_and_regex_syntax() {
        let s = search("editor", Options::default());
        let found: Vec<&str> = s.find_all(TEXT).into_iter().map(|r| &TEXT[r]).collect();
        assert_eq!(found, ["editor", "editor", "editor", "Editor"]);
        // Regex characters are literal in plain mode.
        assert_eq!(search("md-editor", Options::default()).find_all(TEXT).len(), 1);
        assert_eq!(search(".", Options::default()).find_all(TEXT).len(), 2);
    }

    #[test]
    fn options_narrow_the_search() {
        let case = Options { match_case: true, ..Default::default() };
        assert_eq!(search("Editor", case).find_all(TEXT).len(), 1);
        let word = Options { whole_word: true, ..Default::default() };
        // "md-editor" and "Markdown editor." count; "md_editor" and "Editors" don't.
        assert_eq!(search("editor", word).find_all(TEXT).len(), 2);
    }

    #[test]
    fn regex_mode_lines_and_errors() {
        let re = Options { regex: true, ..Default::default() };
        let headings = search("^# .*$", re).find_all(TEXT);
        assert_eq!(headings, vec![0..11]);
        assert!(Search::new("[unclosed", re).unwrap().is_err());
        assert!(Search::new("", re).is_none());
        // Empty matches are skipped.
        assert!(search("x*", re).find_all("abc").is_empty());
    }

    #[test]
    fn replace_expands_groups_only_in_regex_mode() {
        let text = "see [the guide](docs/guide.md) and [home](/)";
        let re = Options { regex: true, ..Default::default() };
        let s = search(r"\[(.*?)\]\((.*?)\)", re);
        let (out, n) = s.replace_all(text, "$1 <$2>");
        assert_eq!((out.as_str(), n), ("see the guide <docs/guide.md> and home </>", 2));

        let plain = search("guide", Options::default());
        let (out, n) = plain.replace_all(text, "$1");
        assert_eq!((out.as_str(), n), ("see [the $1](docs/$1.md) and [home](/)", 2));

        let first = s.find_all(text)[0].clone();
        assert_eq!(s.replacement_for(text, first, "<$2>"), "<docs/guide.md>");
    }

    #[test]
    fn char_index_counts_multibyte_chars() {
        assert_eq!(char_index("café editor", 6), 5);
    }
}
