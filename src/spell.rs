//! Spell checking (D-020) with `spellbook` and Hunspell dictionaries: the
//! system's (`/usr/share/hunspell` and friends) plus a bundled en_US.
//!
//! The dictionary loads on a background thread. Words are checked as they are
//! drawn, with results cached; the personal word list is
//! `~/.config/md-editor/dictionary.txt`.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use spellbook::Dictionary;

const BUNDLED_AFF: &str = include_str!("../assets/dictionaries/en_US.aff");
const BUNDLED_DIC: &str = include_str!("../assets/dictionaries/en_US.dic");
pub const DEFAULT_LANGUAGE: &str = "en_US";
const MAX_SUGGESTIONS: usize = 5;
/// The word cache is dropped when it grows past this.
const CACHE_LIMIT: usize = 50_000;

/// Folders searched for `<language>.aff` / `<language>.dic`.
fn dictionary_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/hunspell"),
        PathBuf::from("/usr/share/myspell"),
        PathBuf::from("/usr/share/myspell/dicts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.insert(0, PathBuf::from(home).join(".local/share/hunspell"));
    }
    dirs
}

/// Dictionaries that can be chosen: (code, label), sorted by label. The
/// bundled en_US is always there.
pub fn available_languages() -> Vec<(String, String)> {
    let mut codes: HashSet<String> = HashSet::from([DEFAULT_LANGUAGE.to_owned()]);
    for dir in dictionary_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "dic")
                && path.with_extension("aff").is_file()
                && let Some(code) = path.file_stem().and_then(|s| s.to_str())
                // Skip hyphenation and thesaurus files that share the folder.
                && !code.starts_with("hyph_")
                && !code.starts_with("th_")
            {
                codes.insert(code.to_owned());
            }
        }
    }
    let mut list: Vec<(String, String)> = codes.into_iter().map(|c| { let l = label(&c); (c, l) }).collect();
    list.sort_by_key(|(_, label)| label.to_lowercase());
    list
}

/// A readable name for a dictionary code, e.g. `en_GB` → "English (UK)".
pub fn label(code: &str) -> String {
    let (lang, region) = code.split_once(['_', '-']).unwrap_or((code, ""));
    let language = match lang {
        "en" => "English",
        "de" => "German",
        "fr" => "French",
        "es" => "Spanish",
        "it" => "Italian",
        "pt" => "Portuguese",
        "nl" => "Dutch",
        "sv" => "Swedish",
        "da" => "Danish",
        "nb" | "no" => "Norwegian",
        "fi" => "Finnish",
        "pl" => "Polish",
        "cs" => "Czech",
        "ru" => "Russian",
        "uk" => "Ukrainian",
        "tr" => "Turkish",
        "el" => "Greek",
        "hu" => "Hungarian",
        "ro" => "Romanian",
        _ => return code.to_owned(),
    };
    let region = match region {
        "" => return language.to_owned(),
        "US" => "US",
        "GB" => "UK",
        "AU" => "Australia",
        "CA" => "Canada",
        "NZ" => "New Zealand",
        "IE" => "Ireland",
        "IN" => "India",
        "ZA" => "South Africa",
        "DE" => "Germany",
        "AT" => "Austria",
        "CH" => "Switzerland",
        "FR" => "France",
        "BE" => "Belgium",
        "ES" => "Spain",
        "MX" => "Mexico",
        "BR" => "Brazil",
        "PT" => "Portugal",
        other => other,
    };
    format!("{language} ({region})")
}

/// The .aff and .dic text for a language: the system's, or the bundled en_US.
fn dictionary_files(code: &str) -> Option<(String, String)> {
    for dir in dictionary_dirs() {
        let aff = dir.join(format!("{code}.aff"));
        let dic = dir.join(format!("{code}.dic"));
        if let (Ok(a), Ok(d)) = (fs::read_to_string(&aff), fs::read_to_string(&dic)) {
            return Some((a, d));
        }
    }
    (code == DEFAULT_LANGUAGE).then(|| (BUNDLED_AFF.to_owned(), BUNDLED_DIC.to_owned()))
}

pub struct Speller {
    language: String,
    dictionary: Option<Dictionary>,
    loading: Option<Receiver<Result<Dictionary, String>>>,
    /// Words added by the user (saved) and ignored for this session.
    personal: HashSet<String>,
    ignored: HashSet<String>,
    personal_path: Option<PathBuf>,
    cache: HashMap<String, bool>,
    /// Why the dictionary couldn't be loaded, once, for the status bar.
    pub error: Option<String>,
}

impl Speller {
    pub fn new(personal_path: Option<PathBuf>) -> Self {
        let personal = personal_path
            .as_deref()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|text| text.lines().map(str::trim).filter(|w| !w.is_empty()).map(str::to_owned).collect())
            .unwrap_or_default();
        Self {
            language: String::new(),
            dictionary: None,
            loading: None,
            personal,
            ignored: HashSet::new(),
            personal_path,
            cache: HashMap::new(),
            error: None,
        }
    }

    /// Starts loading `language` in the background unless it is already the one.
    pub fn set_language(&mut self, language: &str, ctx: &eframe::egui::Context) {
        if self.language == language {
            return;
        }
        self.language = language.to_owned();
        self.dictionary = None;
        self.cache.clear();
        let (tx, rx) = channel();
        let code = language.to_owned();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = match dictionary_files(&code) {
                Some((aff, dic)) => Dictionary::new(&aff, &dic).map_err(|e| format!("Can't read the {code} dictionary: {e}")),
                None => Err(format!("No {} dictionary on this system", label(&code))),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.loading = Some(rx);
    }

    /// Takes a finished background load.
    pub fn poll(&mut self) {
        let Some(rx) = &self.loading else { return };
        match rx.try_recv() {
            Ok(Ok(mut dictionary)) => {
                for word in &self.personal {
                    let _ = dictionary.add(word);
                }
                self.dictionary = Some(dictionary);
                self.loading = None;
            }
            Ok(Err(e)) => {
                self.error = Some(e);
                self.loading = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.loading = None,
        }
    }

    pub fn ready(&self) -> bool {
        self.dictionary.is_some()
    }

    pub fn is_correct(&mut self, word: &str) -> bool {
        let Some(dictionary) = &self.dictionary else {
            return true;
        };
        if self.ignored.contains(word) || self.personal.contains(word) {
            return true;
        }
        if let Some(&ok) = self.cache.get(word) {
            return ok;
        }
        if self.cache.len() > CACHE_LIMIT {
            self.cache.clear();
        }
        let ok = dictionary.check(word);
        self.cache.insert(word.to_owned(), ok);
        ok
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(dictionary) = &self.dictionary {
            dictionary.suggest(word, &mut out);
        }
        out.truncate(MAX_SUGGESTIONS);
        out
    }

    /// Adds a word to the personal word list (saved) and the dictionary.
    pub fn add_to_dictionary(&mut self, word: &str) -> Result<(), String> {
        if self.personal.insert(word.to_owned()) {
            if let Some(dictionary) = &mut self.dictionary {
                let _ = dictionary.add(word);
            }
            if let Some(path) = &self.personal_path {
                save_word_list(path, &self.personal).map_err(|e| format!("Can't save the word list: {e}"))?;
            }
        }
        self.cache.remove(word);
        Ok(())
    }

    /// Accepts a word for the rest of the session.
    pub fn ignore(&mut self, word: &str) {
        self.ignored.insert(word.to_owned());
    }

    /// Misspelled words in `text[range]` (byte ranges in `text`), skipping
    /// what isn't prose. `in_code` tells which lines are inside fenced code.
    pub fn misspelled(&mut self, text: &str, lines: Range<usize>, code_lines: &[bool]) -> Vec<Range<usize>> {
        if !self.ready() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut offset = 0;
        for (n, line) in text.split_inclusive('\n').enumerate() {
            if n >= lines.end {
                break;
            }
            if n >= lines.start && !code_lines.get(n).copied().unwrap_or(false) {
                for word in words(line) {
                    if !self.is_correct(&line[word.clone()]) {
                        out.push(offset + word.start..offset + word.end);
                    }
                }
            }
            offset += line.len();
        }
        out
    }
}

fn save_word_list(path: &Path, words: &HashSet<String>) -> std::io::Result<()> {
    let mut list: Vec<&String> = words.iter().collect();
    list.sort();
    let mut text = String::new();
    for word in list {
        text.push_str(word);
        text.push('\n');
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, text)
}

/// For each line, whether it is inside (or fences) a code block.
pub fn code_lines(text: &str) -> Vec<bool> {
    let mut inside = false;
    text.split_inclusive('\n')
        .map(|line| {
            let fence = line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
            if fence {
                inside = !inside;
                return true;
            }
            inside || line.starts_with("    ") || line.starts_with('\t')
        })
        .collect()
}

/// Word ranges in one line worth checking: letters with inner apostrophes,
/// skipping inline code, URLs, link targets, HTML tags, and words with
/// digits, underscores or all capitals.
pub fn words(line: &str) -> Vec<Range<usize>> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        // Skip whole spans that aren't prose.
        let skip = if rest.starts_with('`') {
            let ticks = rest.len() - rest.trim_start_matches('`').len();
            let fence = &rest[..ticks];
            rest[ticks..].find(fence).map(|e| ticks + e + ticks).or(Some(rest.len()))
        } else if rest.starts_with("](") {
            rest.find(')').map(|e| e + 1)
        } else if rest.starts_with('<') {
            rest.find('>').map(|e| e + 1)
        } else if rest.starts_with("http://") || rest.starts_with("https://") || rest.starts_with("www.") {
            Some(rest.find(char::is_whitespace).unwrap_or(rest.len()))
        } else {
            None
        };
        if let Some(n) = skip {
            i += n.max(1);
            continue;
        }
        let c = rest.chars().next().expect("not at the end");
        if !(c.is_alphanumeric() || c == '_') {
            i += c.len_utf8();
            continue;
        }
        // A token: letters, digits, underscores and inner apostrophes.
        let start = i;
        let mut end = i;
        for (k, ch) in rest.char_indices() {
            let inner_quote = (ch == '\'' || ch == '’')
                && rest[k + ch.len_utf8()..].chars().next().is_some_and(char::is_alphabetic);
            if ch.is_alphanumeric() || ch == '_' || inner_quote {
                end = i + k + ch.len_utf8();
            } else {
                break;
            }
        }
        i = end;
        let token = &line[start..end];
        // Part of an email address or a path: skip.
        if bytes.get(end).is_some_and(|b| *b == b'@' || *b == b'/') || (start > 0 && matches!(bytes[start - 1], b'@' | b'/' | b'.')) {
            continue;
        }
        let letters = token.chars().filter(|c| c.is_alphabetic()).count();
        let all_caps = letters > 1 && !token.chars().any(char::is_lowercase);
        if letters < 2 || all_caps || token.contains(|c: char| c.is_ascii_digit() || c == '_') {
            continue;
        }
        out.push(start..end);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_list(line: &str) -> Vec<&str> {
        words(line).into_iter().map(|r| &line[r]).collect()
    }

    #[test]
    fn words_skip_code_urls_and_markup() {
        assert_eq!(word_list("Hello, wörld! It's fine."), ["Hello", "wörld", "It's", "fine"]);
        assert_eq!(word_list("run `cargo buld` now"), ["run", "now"]);
        assert_eq!(word_list("see [the guide](docs/guid.md) and https://exmple.com"), ["see", "the", "guide", "and"]);
        assert_eq!(word_list("<span class=\"x\">texxt</span>"), ["texxt"]);
        assert_eq!(word_list("NASA v2 snake_case a I x86"), Vec::<&str>::new());
        assert_eq!(word_list("mail me@exmple.org"), ["mail"]);
    }

    #[test]
    fn code_blocks_are_marked() {
        let text = "a\n```\ncode\n```\nb\n    indented\n";
        assert_eq!(code_lines(text), [false, true, true, true, false, true]);
    }

    #[test]
    fn labels() {
        assert_eq!(label("en_US"), "English (US)");
        assert_eq!(label("en_GB"), "English (UK)");
        assert_eq!(label("de_DE"), "German (Germany)");
        assert_eq!(label("xx_YY"), "xx_YY");
        assert!(available_languages().iter().any(|(c, _)| c == "en_US"));
    }

    fn loaded() -> Speller {
        let ctx = eframe::egui::Context::default();
        let mut speller = Speller::new(None);
        speller.set_language(DEFAULT_LANGUAGE, &ctx);
        for _ in 0..500 {
            speller.poll();
            if speller.ready() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(speller.ready(), "dictionary loaded");
        speller
    }

    #[test]
    fn checks_suggests_and_learns() {
        let mut s = loaded();
        let text = "A Markdwon editor.\n```\nfn mian()\n```\nThe recieve function.\n";
        let codes = code_lines(text);
        let wrong: Vec<&str> = s.misspelled(text, 0..10, &codes).into_iter().map(|r| &text[r]).collect();
        assert_eq!(wrong, ["Markdwon", "recieve"]);
        assert!(s.suggest("recieve").contains(&"receive".to_owned()));

        let dir = crate::document::tests::temp_dir();
        s.personal_path = Some(dir.join("dictionary.txt"));
        s.add_to_dictionary("Markdwon").unwrap();
        assert!(s.is_correct("Markdwon"));
        assert_eq!(fs::read_to_string(dir.join("dictionary.txt")).unwrap(), "Markdwon\n");
        s.ignore("recieve");
        assert!(s.misspelled(text, 0..10, &codes).is_empty());
    }
}
