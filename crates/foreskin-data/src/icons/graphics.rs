//! Decoding cached PNGs and loading the app's own graphics (`IconCache.GetIcon`).

use std::path::Path;

use image::imageops::{self, FilterType};
use image::{ImageFormat, RgbaImage};

use super::Result;

/// Decodes one cached PNG to RGBA.
pub fn decode_png(png: &[u8]) -> Result<RgbaImage> {
    Ok(image::load_from_memory_with_format(png, ImageFormat::Png)?.into_rgba8())
}

/// Loads an app graphic into a `size` x `size` image: scaled to height `size` keeping the
/// aspect ratio, anchored top left. A file that cannot be read gives a blank image.
pub fn get_icon(path: impl AsRef<Path>, size: u32) -> RgbaImage {
    let path = path.as_ref();
    let mut canvas = RgbaImage::new(size, size);
    match image::open(path) {
        Ok(source) if source.height() > 0 => {
            let width = u64::from(size) * u64::from(source.width()) / u64::from(source.height());
            let width = u32::try_from(width).unwrap_or(u32::MAX);
            // GDI+ draws bilinear by default.
            let scaled = imageops::resize(&source.into_rgba8(), width, size, FilterType::Triangle);
            imageops::replace(&mut canvas, &scaled, 0, 0);
        }
        Ok(_) => log::error!("IconCache.GetIcon failed for '{}' (size {size})", path.display()),
        Err(error) => log::error!(
            "IconCache.GetIcon failed for '{}' (size {size}): {error}",
            path.display()
        ),
    }
    canvas
}

/// `IconCache.UnknownIcon`, from the bundled `graphics` directory.
pub fn unknown_icon(graphics_dir: impl AsRef<Path>) -> RgbaImage {
    get_icon(graphics_dir.as_ref().join("UnknownIcon.png"), 32)
}
