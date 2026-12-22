//! System fonts through fontconfig (`fc-list`, `fc-match`), which every Linux
//! desktop has: the editor font setting (FR-24) and a CJK fallback (D-025).
//!
//! Font files are memory-mapped, so a large CJK font costs page cache that the
//! system can share and drop, not private memory. Each file is mapped once.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{FontData, FontTweak};
use eframe::epaint::text::{Blob, VariationCoords};

/// A font face: the mapped file and fontconfig's index for it. For variable
/// fonts the index also names an instance in its high 16 bits.
#[derive(Clone)]
pub struct Face {
    pub blob: Blob,
    pub index: u32,
}

impl Face {
    /// egui font data for this face at a regular or bold weight (variable
    /// fonts are pinned to that weight; others ignore it).
    pub fn data(&self, bold: bool) -> FontData {
        let tweak = FontTweak {
            coords: VariationCoords::new([(b"wght", if bold { 700.0 } else { 400.0 })]),
            ..Default::default()
        };
        FontData::from_blob(self.blob.clone(), self.index & 0xFFFF).tweak(tweak)
    }
}

fn fc(args: &[&str]) -> Option<String> {
    let out = Command::new(args[0]).args(&args[1..]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Monospace font families installed on the system, sorted, without duplicates.
pub fn monospace_families() -> Vec<String> {
    let Some(out) = fc(&["fc-list", ":spacing=mono", "family"]) else {
        return Vec::new();
    };
    let mut families: Vec<String> = out
        .lines()
        // "Family,Localized name" lists several names; the first is the main one.
        .filter_map(|l| l.split(',').next())
        .map(|f| f.trim().to_owned())
        .filter(|f| !f.is_empty())
        .collect();
    families.sort_by_key(|f| f.to_lowercase());
    families.dedup();
    families
}

/// The file of `family` (bold or regular), only if fontconfig really has
/// that family rather than a substitute.
pub fn find(family: &str, bold: bool) -> Option<(PathBuf, u32)> {
    let pattern = format!("{}:weight={}", escape(family), if bold { "bold" } else { "regular" });
    let out = fc(&["fc-match", "-f", "%{family}\n%{file}\n%{index}", &pattern])?;
    let mut lines = out.lines();
    let names = lines.next()?;
    let wanted = family.to_lowercase();
    if !names.split(',').any(|n| n.trim().to_lowercase() == wanted) {
        return None;
    }
    let file = PathBuf::from(lines.next()?);
    let index = lines.next().and_then(|i| i.parse().ok()).unwrap_or(0);
    Some((file, index))
}

/// A font with Chinese, Japanese and Korean characters, preferring a sans
/// regular face (Noto Sans CJK and the like). Looked up once.
pub fn cjk() -> Option<Face> {
    static CJK: OnceLock<Option<(PathBuf, u32)>> = OnceLock::new();
    let found = CJK.get_or_init(|| {
        let out = fc(&["fc-list", ":lang=ja", "-f", "%{family[0]}|%{style[0]}|%{file}|%{index}\n"])?;
        let mut faces: Vec<(i32, PathBuf, u32)> = out
            .lines()
            .filter_map(|l| {
                let mut p = l.split('|');
                let (family, style, file, index) = (p.next()?, p.next()?, p.next()?, p.next()?);
                let mut score = 0;
                if family.contains("Sans") {
                    score += 4;
                }
                if family.contains("CJK") {
                    score += 2;
                }
                if style.eq_ignore_ascii_case("Regular") {
                    score += 3;
                }
                if family.contains("Mono") {
                    score -= 1;
                }
                Some((score, PathBuf::from(file), index.parse().ok()?))
            })
            .collect();
        faces.sort_by_key(|f| -f.0);
        faces.into_iter().next().map(|(_, file, index)| (file, index))
    });
    let (file, index) = found.as_ref()?;
    load(file, *index)
}

/// Maps a font file (once; later calls share the mapping) and returns the face.
pub fn load(path: &Path, index: u32) -> Option<Face> {
    static MAPPED: OnceLock<Mutex<HashMap<PathBuf, Blob>>> = OnceLock::new();
    let mut mapped = MAPPED.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(blob) = mapped.get(path) {
        return Some(Face { blob: blob.clone(), index });
    }
    let file = File::open(path).ok()?;
    // SAFETY: font files are not expected to change while the app runs; the
    // mapping is read-only.
    let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
    let blob: Blob = Arc::new(map);
    mapped.insert(path.to_owned(), blob.clone());
    Some(Face { blob, index })
}

/// Escapes fontconfig pattern characters in a family name.
fn escape(family: &str) -> String {
    family.chars().flat_map(|c| if "\\-:,".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_pattern_characters() {
        assert_eq!(escape("Fira Code"), "Fira Code");
        assert_eq!(escape("A-B:C,D"), "A\\-B\\:C\\,D");
    }

    /// Needs fontconfig; skipped quietly where it isn't installed.
    #[test]
    fn finds_installed_monospace_fonts() {
        let families = monospace_families();
        if let Some(first) = families.first() {
            let (file, _) = find(first, false).expect("a listed family is found");
            assert!(file.exists());
            assert!(load(&file, 0).is_some());
        }
        assert!(find("No Such Font Family 123", false).is_none());
    }
}
