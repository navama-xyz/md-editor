//! Pasting images (FR-21): the clipboard image is saved as PNG in an `assets/`
//! folder next to the Markdown file, and a link to it is inserted.

use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::ColorImage;

/// Saves `image` in `<doc_dir>/assets/` and returns its path relative to
/// `doc_dir`, e.g. `assets/image-20261222-143005.png`.
pub fn save_image(doc_dir: &Path, image: &ColorImage) -> io::Result<String> {
    let dir = doc_dir.join("assets");
    std::fs::create_dir_all(&dir)?;
    let stamp = timestamp(SystemTime::now());
    let name = (1..)
        .map(|n| if n == 1 { format!("image-{stamp}.png") } else { format!("image-{stamp}-{n}.png") })
        .find(|name| !dir.join(name).exists())
        .expect("some name is free");

    let [width, height] = image.resolution();
    let rgba: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    let buffer = image::RgbaImage::from_raw(width as u32, height as u32, rgba)
        .ok_or_else(|| io::Error::other("clipboard image has the wrong size"))?;
    buffer.save(dir.join(&name)).map_err(io::Error::other)?;
    Ok(format!("assets/{name}"))
}

/// `YYYYMMDD-HHMMSS` in UTC.
fn timestamp(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Days since 1970-01-01 to (year, month, day), from Howard Hinnant's algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;
    use std::time::Duration;

    #[test]
    fn timestamps_are_dates() {
        assert_eq!(timestamp(UNIX_EPOCH), "19700101-000000");
        // 2026-12-22 14:30:05 UTC
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(1_797_949_805)), "20261222-143005");
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn saves_png_with_unique_names() {
        let dir = crate::document::tests::temp_dir();
        let image = ColorImage::new([3, 2], vec![Color32::from_rgb(200, 10, 10); 6]);
        let first = save_image(&dir, &image).unwrap();
        let second = save_image(&dir, &image).unwrap();
        assert!(first.starts_with("assets/image-") && first.ends_with(".png"));
        assert_ne!(first, second);
        let saved = image::open(dir.join(&first)).unwrap().to_rgba8();
        assert_eq!(saved.dimensions(), (3, 2));
        assert_eq!(saved.get_pixel(0, 0).0, [200, 10, 10, 255]);
    }
}
