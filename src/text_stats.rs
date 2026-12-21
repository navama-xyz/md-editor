//! Small text helpers used by the status bar.

/// 1-based (line, column) of a cursor given as a char index into `text`.
pub fn line_col(text: &str, char_index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for c in text.chars().take(char_index) {
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Number of whitespace-separated words.
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_at_start() {
        assert_eq!(line_col("abc", 0), (1, 1));
    }

    #[test]
    fn line_col_counts_lines_and_columns() {
        let text = "# Title\n\nHello";
        assert_eq!(line_col(text, 7), (1, 8));
        assert_eq!(line_col(text, 8), (2, 1));
        assert_eq!(line_col(text, 14), (3, 6));
    }

    #[test]
    fn line_col_counts_chars_not_bytes() {
        assert_eq!(line_col("日本語\nx", 3), (1, 4));
        assert_eq!(line_col("日本語\nx", 5), (2, 2));
    }

    #[test]
    fn line_col_clamps_past_end() {
        assert_eq!(line_col("ab", 99), (1, 3));
    }

    #[test]
    fn word_count_basic() {
        assert_eq!(word_count(""), 0);
        assert_eq!(word_count("  one two\nthree\t four  "), 4);
    }
}
