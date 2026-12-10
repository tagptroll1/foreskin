//! "Export Image" (`ImageExportForm`): the graph drawn offscreen into a PNG. `window` is the
//! form, `raster` turns egui's triangles into pixels.

mod raster;
#[cfg(test)]
mod tests;
mod window;

use std::path::{Path, PathBuf};

use eframe::egui::{self, Rect, pos2, vec2};
use foreskin_graph::annotations::{is_exportable, scaled_height, scaled_width};
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::Point;
use image::{ImageFormat, RgbaImage};

pub use self::window::{ExportWindow, Shown};
use crate::canvas::graph::paint_full;
use crate::canvas::grid::GridColors;
use crate::canvas::transform::Viewport;
use crate::document::Document;
use crate::icons::IconTextures;
use crate::settings::store::Settings;

/// The scales offered, with their names.
pub const SCALES: [(f32, &str); 7] = [
    (0.05, "1/20"),
    (0.1, "1/10"),
    (0.2, "1/5"),
    (0.5, "1/2"),
    (1.0, "1"),
    (2.0, "2"),
    (3.0, "3"),
];
pub const DEFAULT_SCALE: usize = 4;

pub const MISSING_DIRECTORY: &str = "Directory doesn't exist!";
pub const NOTHING_TO_EXPORT: &str = "There is nothing to export. Add nodes or annotations to the graph first.";
pub const SAVE_FAILED: &str = "Error saving image. See log for more details.";

/// The largest side of egui's font atlas while exporting.
const MAX_TEXTURE_SIDE: usize = 8192;

/// The canvas as it is on screen, for "Limit to View".
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub size: egui::Vec2,
    pub scale: f32,
    pub offset: Point,
}

/// What part of the graph the image shows, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    /// The pixel graph (0, 0) lands on.
    pub origin: egui::Pos2,
}

fn sized(bounds: Bounds, scale: f32, origin: egui::Pos2) -> Framing {
    Framing {
        width: scaled_width(bounds, scale).unsigned_abs(),
        height: scaled_height(bounds, scale).unsigned_abs(),
        scale,
        origin,
    }
}

/// The whole graph with its annotations; `None` if there is nothing to export.
pub fn full_framing(document: &Document, scale: f32) -> Option<Framing> {
    let graph = document.session().graph().bounds();
    let bounds = document.annotations().export_bounds(graph);
    let origin = pos2(-(bounds.x as f32) * scale, -(bounds.y as f32) * scale);
    is_exportable(bounds).then(|| sized(bounds, scale, origin))
}

/// "Limit to View"; `None` if the view shows nothing.
pub fn view_framing(view: View, scale: f32) -> Option<Framing> {
    let bounds = Bounds {
        x: 0,
        y: 0,
        width: (view.size.x / view.scale) as i32,
        height: (view.size.y / view.scale) as i32,
    };
    // As in C#, the scale is applied before the offsets, which are not scaled themselves.
    let origin = pos2(
        view.size.x / (view.scale * 2.0) + view.offset.x as f32,
        view.size.y / (view.scale * 2.0) + view.offset.y as f32,
    );
    is_exportable(bounds).then(|| sized(bounds, scale, origin))
}

/// Draws the graph into an image; `None` if it is too large for the memory.
pub fn render(
    document: &Document,
    settings: &Settings,
    graphics_dir: PathBuf,
    framing: Framing,
    transparent: bool,
) -> Option<RgbaImage> {
    let background = if transparent {
        egui::Color32::TRANSPARENT
    } else {
        GridColors::new(settings.flag_dark_mode).background
    };
    let mut target = raster::Target::new(framing.width, framing.height, background)?;

    // A context of its own: its textures are all handed to us, and the app's are untouched.
    let ctx = egui::Context::default();
    let area = Rect::from_min_size(egui::Pos2::ZERO, vec2(framing.width as f32, framing.height as f32));
    let input = egui::RawInput {
        screen_rect: Some(area),
        max_texture_side: Some(MAX_TEXTURE_SIDE),
        ..Default::default()
    };
    // A view of no size has its middle exactly at the origin.
    let view = Viewport::new(
        Point::default(),
        framing.scale,
        Rect::from_min_size(framing.origin, egui::Vec2::ZERO),
    );
    let mut icons = IconTextures::new(graphics_dir);
    let mut output = ctx.run_ui(input, |ui| {
        let painter = egui::Painter::new(ui.ctx().clone(), egui::LayerId::background(), area);
        let session = document.session();
        paint_full(&painter, view, session, document.annotations(), settings, &mut icons);
    });

    let mut textures = raster::Textures::default();
    textures.apply(&output.textures_delta);
    output.textures_delta.clear();
    target.draw(&ctx.tessellate(output.shapes, output.pixels_per_point), &textures);
    RgbaImage::from_raw(framing.width, framing.height, target.into_straight_rgba())
}

/// Writes the image as PNG, whatever the file is called.
pub fn save(image: &RgbaImage, path: &Path) -> image::ImageResult<()> {
    image.save_with_format(path, ImageFormat::Png)
}
