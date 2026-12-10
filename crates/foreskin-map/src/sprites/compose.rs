//! Cuts the layers out of their images and puts them on top of each other.

use std::collections::HashMap;
use std::io::Cursor;

use foreskin_data::import::icons::ModSources;
use image::imageops::{self, FilterType};
use image::{ImageFormat, RgbaImage};

use super::params::PIXELS_PER_TILE;
use super::{Layer, SpriteImage};

/// No entity is drawn larger than this many pixels a side.
const MAX_SIDE: f64 = 4096.0;
/// Decoded source images kept, in bytes.
const KEEP_BYTES: usize = 256 * 1024 * 1024;

/// Source images, each decoded once while they fit.
pub(super) struct Images {
    sources: ModSources,
    decoded: HashMap<String, Result<RgbaImage, String>>,
    bytes: usize,
}

impl Images {
    pub fn new(sources: ModSources) -> Self {
        Self {
            sources,
            decoded: HashMap::new(),
            bytes: 0,
        }
    }

    fn get(&mut self, path: &str) -> Result<&RgbaImage, String> {
        if !self.decoded.contains_key(path) {
            if self.bytes > KEEP_BYTES {
                self.decoded.clear();
                self.bytes = 0;
            }
            let image = self.sources.read(path);
            self.bytes += image.as_ref().map_or(0, |i| i.as_raw().len());
            self.decoded.insert(path.to_string(), image);
        }
        match &self.decoded[path] {
            Ok(image) => Ok(image),
            Err(error) => Err(format!("{path}: {error}")),
        }
    }

    fn cut(&mut self, layer: &Layer) -> Result<RgbaImage, String> {
        let image = self.get(&layer.filename)?;
        let fits = |at: u32, size: u32, all: u32| at.checked_add(size).is_some_and(|end| end <= all);
        if !fits(layer.x, layer.width, image.width()) || !fits(layer.y, layer.height, image.height()) {
            return Err(format!("{}: the frame is outside the image", layer.filename));
        }
        let frame = imageops::crop_imm(image, layer.x, layer.y, layer.width, layer.height);
        let mut cut = frame.to_image();
        if let Some(tint) = layer.tint {
            for pixel in cut.pixels_mut() {
                for (channel, factor) in pixel.0.iter_mut().zip(tint) {
                    *channel = (f32::from(*channel) * factor).round() as u8;
                }
            }
        }
        Ok(cut)
    }

    /// One image of all layers, at the resolution of the finest one.
    pub fn compose(&mut self, layers: &[Layer]) -> Result<SpriteImage, String> {
        // `util.empty_sprite` and the like would only widen the picture.
        let layers: Vec<&Layer> = layers.iter().filter(|l| l.width > 1 || l.height > 1).collect();
        let density = layers
            .iter()
            .map(|layer| PIXELS_PER_TILE / layer.scale)
            .fold(0.0, f64::max);
        let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
        for layer in &layers {
            for (axis, (size, shift)) in layer.tile_size().into_iter().zip(layer.shift).enumerate() {
                min[axis] = min[axis].min(shift - size / 2.0);
                max[axis] = max[axis].max(shift + size / 2.0);
            }
        }
        let side = |axis: usize| ((max[axis] - min[axis]) * density).round();
        let (width, height) = (side(0), side(1));
        if !(1.0..=MAX_SIDE).contains(&width) || !(1.0..=MAX_SIDE).contains(&height) {
            return Err("the picture is empty or too large".into());
        }

        let mut canvas = RgbaImage::new(width as u32, height as u32);
        for layer in layers {
            let mut cut = self.cut(layer)?;
            let size = layer.tile_size();
            let scaled = size.map(|tiles| (tiles * density).round().clamp(1.0, MAX_SIDE) as u32);
            if scaled != [cut.width(), cut.height()] {
                cut = imageops::resize(&cut, scaled[0], scaled[1], FilterType::Triangle);
            }
            let at = |axis: usize| ((layer.shift[axis] - size[axis] / 2.0 - min[axis]) * density).round() as i64;
            imageops::overlay(&mut canvas, &cut, at(0), at(1));
        }

        let mut png = Cursor::new(Vec::new());
        let written = canvas.write_to(&mut png, ImageFormat::Png);
        written.map_err(|e| e.to_string())?;
        let size = [width / density, height / density];
        Ok(SpriteImage {
            png: png.into_inner(),
            width: canvas.width(),
            height: canvas.height(),
            size: size.map(|tiles| tiles as f32),
            shift: [0, 1].map(|axis| (min[axis] + size[axis] / 2.0) as f32),
        })
    }
}
