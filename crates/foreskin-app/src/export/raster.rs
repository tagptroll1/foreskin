//! Rasterizes egui's tessellated shapes on the CPU, as its GPU backends would: premultiplied
//! colors in gamma space, bilinear textures, anti-aliasing from the tessellator's feathering.

use std::collections::HashMap;

use eframe::egui::epaint::{ClippedPrimitive, ImageDelta, Primitive, Vertex};
use eframe::egui::{Color32, ColorImage, ImageData, Pos2, TextureId, TexturesDelta};

/// Larger images are refused rather than exhausting the memory.
const MAX_BYTES: usize = 1 << 31;

/// The textures an egui context has uploaded.
#[derive(Default)]
pub struct Textures(HashMap<TextureId, ColorImage>);

impl Textures {
    pub fn apply(&mut self, delta: &TexturesDelta) {
        for (&id, changes) in &delta.set {
            for change in changes {
                self.change(id, change);
            }
        }
    }

    /// Replaces a texture, or a patch of it.
    fn change(&mut self, id: TextureId, delta: &ImageDelta) {
        let ImageData::Color(image) = &delta.image;
        let Some([left, top]) = delta.pos else {
            self.0.insert(id, ColorImage::clone(image));
            return;
        };
        let Some(texture) = self.0.get_mut(&id) else {
            return;
        };
        let width = image.width();
        for (row, source) in image.pixels().chunks_exact(width.max(1)).enumerate() {
            let start = (top + row) * texture.width() + left;
            if let Some(target) = texture.pixels_mut().get_mut(start..start + width) {
                target.copy_from_slice(source);
            }
        }
    }
}

/// The color at `u`, `v` (0 to 1), blended from the four nearest texels.
fn sample(texture: &ColorImage, u: f64, v: f64) -> [f64; 4] {
    let (width, height) = (texture.width(), texture.height());
    if width == 0 || height == 0 {
        return [255.0; 4];
    }
    let x = (u * width as f64 - 0.5).clamp(0.0, (width - 1) as f64);
    let y = (v * height as f64 - 0.5).clamp(0.0, (height - 1) as f64);
    let (left, top) = (x as usize, y as usize);
    let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
    let (fx, fy) = (x - left as f64, y - top as f64);
    let texel = |x: usize, y: usize| texture.pixels()[y * width + x].to_array().map(f64::from);
    let (a, b, c, d) = (
        texel(left, top),
        texel(right, top),
        texel(left, bottom),
        texel(right, bottom),
    );
    std::array::from_fn(|i| {
        let upper = a[i] + (b[i] - a[i]) * fx;
        let lower = c[i] + (d[i] - c[i]) * fx;
        upper + (lower - upper) * fy
    })
}

/// An edge of a triangle with positive area: positive on its inner side.
#[derive(Clone, Copy)]
struct Edge {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    /// A pixel exactly on a top or left edge belongs to the triangle, so that shared edges are
    /// not blended twice.
    top_left: bool,
}

impl Edge {
    fn new(from: Pos2, to: Pos2) -> Self {
        let (x, y) = (f64::from(from.x), f64::from(from.y));
        let (dx, dy) = (f64::from(to.x) - x, f64::from(to.y) - y);
        let top_left = dy < 0.0 || (dy == 0.0 && dx > 0.0);
        Self { x, y, dx, dy, top_left }
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        self.dx * (y - self.y) - self.dy * (x - self.x)
    }

    fn covers(&self, value: f64) -> bool {
        value > 0.0 || (value == 0.0 && self.top_left)
    }

    /// Narrows the span of a row to where the edge can cover it, with a pixel to spare.
    fn narrow(&self, y: f64, span: &mut (f64, f64)) {
        if self.dy == 0.0 {
            return;
        }
        let crossing = self.x + self.dx * (y - self.y) / self.dy;
        if self.dy < 0.0 {
            span.0 = span.0.max(crossing - 1.0);
        } else {
            span.1 = span.1.min(crossing + 1.0);
        }
    }
}

/// An image being drawn, in premultiplied RGBA.
pub struct Target {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Target {
    /// `None` if an image of that size does not fit in memory.
    pub fn new(width: u32, height: u32, background: Color32) -> Option<Self> {
        let (width, height) = (width as usize, height as usize);
        let bytes = width.checked_mul(height)?.checked_mul(4)?;
        if bytes > MAX_BYTES {
            return None;
        }
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(bytes).ok()?;
        pixels.resize(bytes, 0);
        if background != Color32::TRANSPARENT {
            pixels.as_chunks_mut::<4>().0.fill(background.to_array());
        }
        Some(Self { width, height, pixels })
    }

    pub fn draw(&mut self, primitives: &[ClippedPrimitive], textures: &Textures) {
        for primitive in primitives {
            // Paint callbacks need a GPU; the graph has none.
            let Primitive::Mesh(mesh) = &primitive.primitive else {
                continue;
            };
            let texture = textures.0.get(&mesh.texture_id);
            let clip = primitive.clip_rect;
            // Clip rectangles are rounded to whole pixels, as the GPU backends do.
            let side = |value: f32, size: usize| (value.round().max(0.0) as usize).min(size);
            let columns = (side(clip.min.x, self.width), side(clip.max.x, self.width));
            let rows = (side(clip.min.y, self.height), side(clip.max.y, self.height));
            for corners in mesh.indices.as_chunks::<3>().0 {
                let vertex = |i: usize| mesh.vertices.get(corners[i] as usize);
                if let (Some(a), Some(b), Some(c)) = (vertex(0), vertex(1), vertex(2)) {
                    self.triangle([a, b, c], texture, columns, rows);
                }
            }
        }
    }

    fn triangle(
        &mut self,
        [a, mut b, mut c]: [&Vertex; 3],
        texture: Option<&ColorImage>,
        columns: (usize, usize),
        rows: (usize, usize),
    ) {
        let mut area = Edge::new(a.pos, b.pos).at(f64::from(c.pos.x), f64::from(c.pos.y));
        if area < 0.0 {
            std::mem::swap(&mut b, &mut c);
            area = -area;
        }
        if area == 0.0 || !area.is_finite() {
            return;
        }
        // Each edge is opposite the corner whose weight it gives.
        let edges = [
            Edge::new(b.pos, c.pos),
            Edge::new(c.pos, a.pos),
            Edge::new(a.pos, b.pos),
        ];
        let corners = [a, b, c];
        let top = f64::from(a.pos.y.min(b.pos.y).min(c.pos.y));
        let bottom = f64::from(a.pos.y.max(b.pos.y).max(c.pos.y));
        let left = f64::from(a.pos.x.min(b.pos.x).min(c.pos.x));
        let right = f64::from(a.pos.x.max(b.pos.x).max(c.pos.x));
        let first_row = rows.0.max(top.floor().max(0.0) as usize);
        let last_row = rows.1.min(bottom.ceil().max(0.0) as usize);
        let colors = corners.map(|v| v.color.to_array().map(f64::from));
        // Plain shapes use one white texel everywhere.
        let flat =
            (a.uv == b.uv && b.uv == c.uv).then(|| texture.map(|t| sample(t, f64::from(a.uv.x), f64::from(a.uv.y))));

        for row in first_row..last_row {
            let y = row as f64 + 0.5;
            let mut span = (left, right);
            for edge in &edges {
                edge.narrow(y, &mut span);
            }
            let start = columns.0.max(span.0.floor().max(0.0) as usize);
            let end = columns.1.min(span.1.ceil().max(0.0) as usize);
            for column in start..end {
                let x = column as f64 + 0.5;
                let values = edges.map(|edge| edge.at(x, y));
                if !(0..3).all(|i| edges[i].covers(values[i])) {
                    continue;
                }
                let weights = values.map(|value| value / area);
                let mix = |of: [f64; 3]| (0..3).map(|i| of[i] * weights[i]).sum::<f64>();
                let texel = match flat {
                    Some(texel) => texel,
                    None => texture.map(|t| {
                        let u = mix(corners.map(|v| f64::from(v.uv.x)));
                        let v = mix(corners.map(|v| f64::from(v.uv.y)));
                        sample(t, u, v)
                    }),
                };
                let texel = texel.unwrap_or([255.0; 4]);
                let source: [u32; 4] = std::array::from_fn(|channel| {
                    let color = mix(colors.map(|c| c[channel]));
                    (color * texel[channel] / 255.0).round().clamp(0.0, 255.0) as u32
                });
                self.blend((row * self.width + column) * 4, source);
            }
        }
    }

    /// Premultiplied "source over".
    fn blend(&mut self, index: usize, source: [u32; 4]) {
        let rest = 255 - source[3];
        for (target, source) in self.pixels[index..index + 4].iter_mut().zip(source) {
            *target = (source + (u32::from(*target) * rest + 127) / 255).min(255) as u8;
        }
    }

    /// The pixels with straight alpha, as PNG stores them.
    pub fn into_straight_rgba(mut self) -> Vec<u8> {
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            let alpha = u32::from(pixel[3]);
            if alpha == 0 {
                pixel.fill(0);
            } else if alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        self.pixels
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::epaint::Mesh;
    use eframe::egui::{Rect, pos2};

    use super::*;

    #[test]
    fn shared_edges_are_blended_once() {
        let half = Color32::from_rgba_unmultiplied(255, 0, 0, 128);
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(Rect::from_min_max(pos2(1.0, 1.0), pos2(7.0, 7.0)), half);
        let clipped = ClippedPrimitive {
            clip_rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(8.0, 6.0)),
            primitive: Primitive::Mesh(mesh),
        };
        let mut target = Target::new(8, 8, Color32::TRANSPARENT).unwrap();
        target.draw(&[clipped], &Textures::default());
        let pixels = target.into_straight_rgba();
        for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (index % 8, index / 8);
            // The clip rectangle cuts the last rows.
            let inside = (1..7).contains(&x) && (1..6).contains(&y);
            let expected = if inside { [255, 0, 0, 128] } else { [0; 4] };
            assert_eq!(*pixel, expected, "at {x}, {y}");
        }
    }

    #[test]
    fn huge_images_are_refused() {
        assert!(Target::new(100_000, 100_000, Color32::TRANSPARENT).is_none());
    }
}
