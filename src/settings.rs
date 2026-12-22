//! User settings (FR-23, FR-24) in `$XDG_CONFIG_HOME/md-editor/settings.toml`
//! (default `~/.config/md-editor/settings.toml`).
//!
//! The file is written with comments so it is easy to edit by hand. Reading is
//! forgiving: a missing file gives the defaults, and a bad value is skipped
//! (keeping its default) with a warning, so the app always starts.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const EDITOR_SIZES: (f32, f32) = (10.0, 24.0);
pub const PREVIEW_SIZES: (f32, f32) = (11.0, 24.0);

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Editor font family; empty for the built-in Hack.
    pub editor_font: String,
    pub editor_font_size: f32,
    pub word_wrap: bool,
    /// Body text size in the preview; everything else scales with it.
    pub preview_text_size: f32,
    /// Page size of the last DOCX export (FR-22).
    pub export_page: md2docx::PageSize,
    /// Underline misspelled words, and the dictionary to use (e.g. "en_US").
    pub spell_check: bool,
    pub spell_language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            editor_font: String::new(),
            editor_font_size: 13.0,
            word_wrap: true,
            preview_text_size: 14.0,
            export_page: md2docx::PageSize::A4,
            spell_check: true,
            spell_language: crate::spell::DEFAULT_LANGUAGE.to_owned(),
        }
    }
}

/// The settings file's path; `None` without `$HOME`.
pub fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("md-editor").join("settings.toml"))
}

/// When the file was last changed, to notice edits made outside the app.
pub fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Settings {
    /// Reads the file. Returns the settings and, if something was wrong with
    /// it, a short message for the status bar.
    pub fn load(path: &Path) -> (Settings, Option<String>) {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return (Settings::default(), None),
            Err(e) => return (Settings::default(), Some(format!("Can't read settings: {e}"))),
        };
        Self::parse(&text)
    }

    fn parse(text: &str) -> (Settings, Option<String>) {
        let mut settings = Settings::default();
        let table: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => {
                let first = e.to_string().lines().next().unwrap_or_default().to_owned();
                return (settings, Some(format!("Settings file has an error, using defaults: {first}")));
            }
        };
        let mut bad: Vec<String> = Vec::new();
        let section = |name: &str| table.get(name).and_then(|v| v.as_table());
        let editor = section("editor");
        let preview = section("preview");
        let export = section("export");
        let get = |table: Option<&toml::Table>, key: &str| table?.get(key).cloned();

        if let Some(v) = get(editor, "font") {
            match v.as_str() {
                Some(font) => settings.editor_font = font.trim().to_owned(),
                None => bad.push("editor.font".into()),
            }
        }
        let mut size = |v: Option<toml::Value>, name: &str, range: (f32, f32), out: &mut f32| {
            if let Some(v) = v {
                match v.as_float().or_else(|| v.as_integer().map(|i| i as f64)) {
                    Some(n) => *out = (n as f32).clamp(range.0, range.1).round(),
                    None => bad.push(name.into()),
                }
            }
        };
        size(get(editor, "font_size"), "editor.font_size", EDITOR_SIZES, &mut settings.editor_font_size);
        size(get(preview, "text_size"), "preview.text_size", PREVIEW_SIZES, &mut settings.preview_text_size);
        if let Some(v) = get(editor, "word_wrap") {
            match v.as_bool() {
                Some(b) => settings.word_wrap = b,
                None => bad.push("editor.word_wrap".into()),
            }
        }
        let spell = section("spell");
        if let Some(v) = get(spell, "check") {
            match v.as_bool() {
                Some(b) => settings.spell_check = b,
                None => bad.push("spell.check".into()),
            }
        }
        if let Some(v) = get(spell, "language") {
            match v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                Some(lang) => settings.spell_language = lang.to_owned(),
                None => bad.push("spell.language".into()),
            }
        }
        if let Some(v) = get(export, "page_size") {
            match v.as_str().map(str::to_ascii_lowercase).as_deref() {
                Some("a4") => settings.export_page = md2docx::PageSize::A4,
                Some("letter") => settings.export_page = md2docx::PageSize::Letter,
                _ => bad.push("export.page_size".into()),
            }
        }
        let warning = (!bad.is_empty()).then(|| format!("Ignored invalid settings: {}", bad.join(", ")));
        (settings, warning)
    }

    /// Writes the file (atomically), with comments.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let text = format!(
            "# md-editor settings. Changes made in the app are saved here;\n\
             # edits to this file are picked up when the window is focused again.\n\
             \n\
             [editor]\n\
             # Font family for the editor, e.g. \"JetBrains Mono\". Empty for the built-in Hack.\n\
             font = {font}\n\
             # Font size in points ({emin}–{emax}).\n\
             font_size = {size}\n\
             # Wrap long lines (also toggled with Alt+Z).\n\
             word_wrap = {wrap}\n\
             \n\
             [preview]\n\
             # Size of body text in points ({pmin}–{pmax}); headings and code scale with it.\n\
             text_size = {text_size}\n\
             \n\
             [spell]\n\
             # Underline misspelled words.\n\
             check = {spell}\n\
             # Dictionary, e.g. \"en_US\" or \"en_GB\" (Hunspell .dic/.aff in /usr/share/hunspell).\n\
             language = {language}\n\
             \n\
             [export]\n\
             # Page size for DOCX export: \"a4\" or \"letter\" (the last one used).\n\
             page_size = \"{page}\"\n",
            font = quote(&self.editor_font),
            size = self.editor_font_size,
            wrap = self.word_wrap,
            text_size = self.preview_text_size,
            spell = self.spell_check,
            language = quote(&self.spell_language),
            page = match self.export_page {
                md2docx::PageSize::A4 => "a4",
                md2docx::PageSize::Letter => "letter",
            },
            emin = EDITOR_SIZES.0,
            emax = EDITOR_SIZES.1,
            pmin = PREVIEW_SIZES.0,
            pmax = PREVIEW_SIZES.1,
        );
        let dir = path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }

    /// Editor line height for the font size.
    pub fn editor_line_height(&self) -> f32 {
        (self.editor_font_size * 1.7).round()
    }
}

/// A TOML basic string.
fn quote(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_comments() {
        let path = crate::document::tests::temp_dir().join("settings.toml");
        let settings = Settings {
            editor_font: "Odd \"Mono\" \\ Font".into(),
            editor_font_size: 16.0,
            word_wrap: false,
            preview_text_size: 18.0,
            export_page: md2docx::PageSize::Letter,
            spell_check: false,
            spell_language: "en_GB".into(),
        };
        settings.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Font family for the editor"));
        assert_eq!(Settings::load(&path), (settings, None));
    }

    #[test]
    fn missing_file_gives_defaults() {
        let path = crate::document::tests::temp_dir().join("none.toml");
        assert_eq!(Settings::load(&path), (Settings::default(), None));
    }

    #[test]
    fn bad_values_are_skipped_and_reported() {
        let (s, warning) = Settings::parse(
            "[editor]\nfont = 5\nfont_size = 99\nword_wrap = \"yes\"\nunknown = 1\n[preview]\ntext_size = 12\n",
        );
        assert_eq!(s.editor_font, "");
        assert_eq!(s.editor_font_size, EDITOR_SIZES.1); // clamped
        assert!(s.word_wrap);
        assert_eq!(s.preview_text_size, 12.0);
        assert_eq!(warning.as_deref(), Some("Ignored invalid settings: editor.font, editor.word_wrap"));

        let (s, warning) = Settings::parse("[editor\nfont = ");
        assert_eq!(s, Settings::default());
        assert!(warning.unwrap().starts_with("Settings file has an error"));
    }
}
