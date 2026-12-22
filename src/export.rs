//! DOCX export (FR-22) through the `md2docx` library: this side supplies the
//! images, from local files and the remote image cache.

use std::io::Cursor;
use std::path::Path;

use eframe::egui;

use crate::document::Document;
use crate::markdown;
use crate::remote::{self, RemoteImages, Status};

/// Writes `doc` as a .docx file at `out`.
pub fn export(
    doc: &Document,
    page: md2docx::PageSize,
    out: &Path,
    remote_images: &RemoteImages,
    ctx: &egui::Context,
) -> Result<(), String> {
    let mut images = |url: &str| {
        let path = if remote::is_remote(url) {
            // Only images already downloaded for the preview; export doesn't wait.
            match remote_images.get(url, ctx) {
                Status::Ready(path) => path,
                _ => return None,
            }
        } else {
            markdown::local_image_path(url, &doc.path)?
        };
        load_image(&path)
    };
    let options = md2docx::Options { page, title: None };
    let bytes = md2docx::convert(&doc.text, &options, &mut images).map_err(|e| e.to_string())?;
    let tmp = out.with_extension("docx.tmp");
    std::fs::write(&tmp, bytes)
        .and_then(|_| std::fs::rename(&tmp, out))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
}

/// An image file for Word: PNG, JPEG and GIF as they are, anything else the
/// `image` crate reads (WebP) converted to PNG.
fn load_image(path: &Path) -> Option<md2docx::Image> {
    let bytes = std::fs::read(path).ok()?;
    let format = image::guess_format(&bytes).ok()?;
    let reader = || image::ImageReader::with_format(Cursor::new(&bytes), format);
    let keep = match format {
        image::ImageFormat::Png => Some(md2docx::ImageFormat::Png),
        image::ImageFormat::Jpeg => Some(md2docx::ImageFormat::Jpeg),
        image::ImageFormat::Gif => Some(md2docx::ImageFormat::Gif),
        _ => None,
    };
    if let Some(kind) = keep {
        let (width, height) = reader().into_dimensions().ok()?;
        return Some(md2docx::Image { bytes, format: kind, width, height });
    }
    let decoded = reader().decode().ok()?;
    let mut png = Vec::new();
    decoded.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
    Some(md2docx::Image {
        bytes: png,
        format: md2docx::ImageFormat::Png,
        width: decoded.width(),
        height: decoded.height(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_is_kept_and_webp_becomes_png() {
        let dir = crate::document::tests::temp_dir();
        let img = image::RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]));
        img.save(dir.join("a.png")).unwrap();
        let png = load_image(&dir.join("a.png")).unwrap();
        assert_eq!((png.format, png.width, png.height), (md2docx::ImageFormat::Png, 4, 3));

        image::DynamicImage::ImageRgba8(img).save_with_format(dir.join("b.webp"), image::ImageFormat::WebP).ok();
        if let Some(webp) = dir.join("b.webp").exists().then(|| load_image(&dir.join("b.webp"))).flatten() {
            assert_eq!((webp.format, webp.width, webp.height), (md2docx::ImageFormat::Png, 4, 3));
            assert!(webp.bytes.starts_with(b"\x89PNG"));
        }
        assert!(load_image(&dir.join("missing.png")).is_none());
    }

    #[test]
    fn exports_a_document_with_its_local_image() {
        let dir = crate::document::tests::temp_dir();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255])).save(dir.join("pic.png")).unwrap();
        let md = dir.join("doc.md");
        std::fs::write(&md, "# Title\n\n![pic](pic.png)\n").unwrap();
        let doc = Document::open(&md).unwrap();
        let out = dir.join("doc.docx");
        export(&doc, md2docx::PageSize::Letter, &out, &RemoteImages::default(), &egui::Context::default()).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert!(bytes.starts_with(b"PK"));
        // The image is embedded under word/media/.
        assert!(bytes.windows(17).any(|w| w == b"word/media/image1"));
    }
}
