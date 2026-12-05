//! Layer blending, average color and border of one icon. The arithmetic is Foreman's; scaling
//! and the conversions from and to premultiplied alpha stand in for GDI+.

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

/// RGBA.
pub const NO_TINT: [u8; 4] = [255; 4];

/// Larger draw sizes come from broken data.
const MAX_DRAW_SIZE: i32 = 4096;

/// One layer of an icon (C# `IconInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct IconLayer {
    /// `__mod__/path/to/file.png`
    pub path: String,
    /// Source pixels of the icon; 0 or less takes the base icon's.
    pub size: i32,
    /// 0 or less scales to the default icon size.
    pub scale: f64,
    /// Shift of the layer on the canvas, in canvas pixels.
    pub offset: (i32, i32),
    /// RGBA.
    pub tint: [u8; 4],
}

impl IconLayer {
    pub fn new(path: impl Into<String>, size: i32) -> Self {
        Self {
            path: path.into(),
            size,
            scale: 1.0,
            offset: (0, 0),
            tint: NO_TINT,
        }
    }

    /// Components up to 1 are fractions, larger ones are bytes (out of range values are
    /// clamped; C# throws).
    pub fn set_tint(&mut self, r: f64, g: f64, b: f64, a: f64) {
        let byte = |v: f64| (if v <= 1.0 { v * 255.0 } else { v }) as u8;
        self.tint = [byte(r), byte(g), byte(b), byte(a)];
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedIcon {
    /// Straight alpha; `None` when no layer names a file.
    pub image: Option<RgbaImage>,
    /// Average color as `[a, r, g, b]`.
    pub color: [u8; 4],
}

fn premultiply(image: &RgbaImage) -> RgbaImage {
    let mut result = image.clone();
    for Rgba(p) in result.pixels_mut() {
        let alpha = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = ((u32::from(*c) * alpha + 127) / 255) as u8;
        }
    }
    result
}

fn unpremultiply(image: &RgbaImage) -> RgbaImage {
    let mut result = image.clone();
    for Rgba(p) in result.pixels_mut() {
        let alpha = u32::from(p[3]);
        for c in &mut p[..3] {
            *c = (u32::from(*c) * 255 + alpha / 2)
                .checked_div(alpha)
                .map_or(0, |v| v.min(255) as u8);
        }
    }
    result
}

/// A `size` x `size` premultiplied image of `source` (straight alpha) scaled to height `size`
/// keeping its aspect ratio, anchored top left. Icon files carry their smaller mipmaps to the
/// right, which this cuts off.
pub fn scale_to_height(source: &RgbaImage, size: u32) -> RgbaImage {
    let mut canvas = RgbaImage::new(size, size);
    if source.height() == 0 {
        return canvas;
    }
    let width = u64::from(size) * u64::from(source.width()) / u64::from(source.height());
    let width = u32::try_from(width.min(u64::from(size) * 64)).unwrap_or(size);
    if width == 0 {
        return canvas;
    }
    let mut scaled = premultiply(source);
    if scaled.dimensions() != (width, size) {
        scaled = imageops::resize(&scaled, width, size, FilterType::CatmullRom);
        // Bicubic overshoot must not break the premultiplied invariant.
        for Rgba(p) in scaled.pixels_mut() {
            let alpha = p[3];
            p[..3].iter_mut().for_each(|c| *c = (*c).min(alpha));
        }
    }
    imageops::replace(&mut canvas, &scaled, 0, 0);
    canvas
}

/// Tints a layer and puts it over the canvas, both premultiplied:
/// `canvas = layer * tint + canvas * (1 - tint.a * layer.a)` (Factorio FFF-172).
fn blend(canvas: &mut RgbaImage, layer: &RgbaImage, left: i64, top: i64, tint: [u8; 4]) {
    for (x, y, Rgba(target)) in canvas.enumerate_pixels_mut() {
        let (lx, ly) = (i64::from(x) - left, i64::from(y) - top);
        let inside = lx >= 0 && ly >= 0 && lx < i64::from(layer.width()) && ly < i64::from(layer.height());
        if !inside {
            continue;
        }
        let source = layer.get_pixel(lx as u32, ly as u32).0;
        let keep = 255 - u32::from(tint[3]) * u32::from(source[3]) / 255;
        for ((target, source), tint) in target.iter_mut().zip(source).zip(tint) {
            let value = u32::from(source) * u32::from(tint) / 255 + u32::from(*target) * keep / 255;
            *target = value.min(255) as u8;
        }
    }
}

/// Composes an icon. `layers` empty means `base` alone. `load` returns a layer's file as a
/// premultiplied square of the asked size (see [`scale_to_height`]).
pub fn compose_icon(
    base: &IconLayer,
    layers: &[IconLayer],
    default_size: i32,
    mut load: impl FnMut(&str, u32) -> Option<RgbaImage>,
) -> ComposedIcon {
    // Item icons are designed at 32 but look better at 64.
    let canvas_scale = if default_size == 32 { 2 } else { 1 };
    let canvas_size = default_size * canvas_scale;
    let layers = if layers.is_empty() {
        std::slice::from_ref(base)
    } else {
        layers
    };
    if layers.iter().all(|l| l.path.is_empty()) {
        return ComposedIcon {
            image: None,
            color: [255, 0, 0, 0],
        };
    }

    let side = canvas_size.max(0) as u32;
    let mut canvas = RgbaImage::new(side, side);
    for layer in layers {
        let size = if layer.size > 0 { layer.size } else { base.size };
        let scale = if layer.scale > 0.0 {
            layer.scale
        } else {
            f64::from(default_size) / f64::from(size)
        };
        let draw = (f64::from(size) * scale) as i32;
        let draw = draw.saturating_mul(canvas_scale);
        if draw <= 0 || draw > MAX_DRAW_SIZE {
            log::error!("IconCacheProcessor: cannot draw {} at size {draw}", layer.path);
            continue;
        }
        let Some(image) = load(&layer.path, draw as u32) else {
            continue;
        };
        let corner = |offset: i32| i64::from(canvas_size / 2 - draw / 2) + i64::from(offset);
        blend(
            &mut canvas,
            &image,
            corner(layer.offset.0),
            corner(layer.offset.1),
            layer.tint,
        );
    }

    let mut result = unpremultiply(&canvas);
    let [r, g, b] = average_color(&result);
    let brightness = brightness(r, g, b);
    // Too bright to see on a light background.
    if brightness > 0.9 {
        result = add_border(&result);
    }
    let color = if brightness > 0.7 {
        let darker = |c: u8| (f64::from(c) * 0.7) as u8;
        [255, darker(r), darker(g), darker(b)]
    } else {
        [255, r, g, b]
    };
    ComposedIcon {
        image: Some(result),
        color,
    }
}

/// RGB average of the pixels with alpha above 10. The divisor starts at 1.
fn average_color(image: &RgbaImage) -> [u8; 3] {
    let mut total = [0u64; 3];
    let mut count = 1;
    for Rgba(p) in image.pixels().filter(|p| p.0[3] > 10) {
        for (total, &channel) in total.iter_mut().zip(p) {
            *total += u64::from(channel);
        }
        count += 1;
    }
    total.map(|t| (t / count).min(255) as u8)
}

/// `Color.GetBrightness`: HSL lightness, computed in single precision.
fn brightness(r: u8, g: u8, b: u8) -> f64 {
    let sum = u16::from(r.max(g).max(b)) + u16::from(r.min(g).min(b));
    f64::from(f32::from(sum) / 510.0)
}

/// A faint grey outline: 3x3 blocks around every inner pixel with alpha above 11, with the
/// icon drawn over them.
fn add_border(icon: &RgbaImage) -> RgbaImage {
    let (width, height) = icon.dimensions();
    let mut canvas = RgbaImage::new(width, height);
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            if icon.get_pixel(x, y).0[3] <= 11 {
                continue;
            }
            for ny in y - 1..=y + 1 {
                for nx in x - 1..=x + 1 {
                    canvas.put_pixel(nx, ny, Rgba([64; 4]));
                }
            }
        }
    }
    imageops::overlay(&mut canvas, icon, 0, 0);
    canvas
}
