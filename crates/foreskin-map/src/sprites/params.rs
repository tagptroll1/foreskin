//! The game's `Sprite` and `Animation` tables: where frame 0 of a direction is in which image.

use serde_json::{Map, Value};

use super::Facing;

/// Pixels per tile at scale 1.
pub(super) const PIXELS_PER_TILE: f64 = 32.0;

/// How deeply definitions may nest, so a strange one cannot overflow the stack.
const MAX_DEPTH: u32 = 8;

/// One rectangle of a source image and how to place it.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// `__mod__/path`.
    pub filename: String,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    /// Centre relative to the entity's position, in tiles.
    pub shift: [f64; 2],
    /// Factors for red, green, blue and alpha.
    pub tint: Option<[f32; 4]>,
}

impl Layer {
    /// Width and height on the map.
    pub fn tile_size(&self) -> [f64; 2] {
        [self.width, self.height].map(|pixels| f64::from(pixels) * self.scale / PIXELS_PER_TILE)
    }
}

/// The layers, bottom first, of frame 0 of a sprite, animation or one of their 4-way forms.
/// Shadows and lights are left out. `None` if nothing in it is understood.
pub fn layers(value: &Value, facing: Facing) -> Option<Vec<Layer>> {
    let mut found = Vec::new();
    collect(value, facing, 0, &mut found)?;
    (!found.is_empty()).then_some(found)
}

/// `None` when a part is not understood, so no half picture is made.
fn collect(value: &Value, facing: Facing, depth: u32, out: &mut Vec<Layer>) -> Option<()> {
    if depth > MAX_DEPTH {
        return None;
    }
    let table = match value {
        // Variations: the first one.
        Value::Array(list) => return collect(list.first()?, facing, depth + 1, out),
        Value::Object(table) => table,
        _ => return None,
    };
    if let Some(list) = table.get("layers") {
        for layer in list.as_array()? {
            collect(layer, facing, depth + 1, out)?;
        }
        return Some(());
    }
    if flag(table, "draw_as_shadow") || flag(table, "draw_as_light") {
        return Some(());
    }
    if ["filename", "filenames", "stripes"]
        .iter()
        .any(|key| table.contains_key(*key))
    {
        let directions = number(table, "direction_count").unwrap_or(1.0) as u32;
        // A rotated picture counts its directions clockwise from north.
        let slot = facing.index() * directions / 4;
        out.push(frame(table, slot, directions)?);
        return Some(());
    }
    if let Some(turned) = table.get(facing.key()).or_else(|| table.get("north")) {
        return collect(turned, facing, depth + 1, out);
    }
    if let Some(sheet) = table.get("sheet") {
        return collect_sheet(sheet, facing, out);
    }
    if let Some(sheets) = table.get("sheets") {
        for sheet in sheets.as_array()? {
            collect_sheet(sheet, facing, out)?;
        }
        return Some(());
    }
    // Storage tanks wrap theirs in `picture`, boilers in `structure`.
    let inner = table.get("picture").or_else(|| table.get("structure"))?;
    collect(inner, facing, depth + 1, out)
}

/// A sheet holding the directions side by side, or variations of which the first is taken.
fn collect_sheet(sheet: &Value, facing: Facing, out: &mut Vec<Layer>) -> Option<()> {
    let table = sheet.as_object()?;
    if flag(table, "draw_as_shadow") || flag(table, "draw_as_light") {
        return Some(());
    }
    let frames = if table.contains_key("variation_count") {
        1
    } else {
        number(table, "frames").map_or(4, |n| n as u32).max(1)
    };
    out.push(frame(table, facing.index() % frames, frames)?);
    Some(())
}

/// Frame 0 of direction `slot` of a table naming image files.
pub(super) fn frame(table: &Map<String, Value>, slot: u32, directions: u32) -> Option<Layer> {
    let pixels = |key: &str, at: usize| {
        let size = table.get("size").and_then(|size| {
            let side = size.get(at).and_then(Value::as_f64);
            size.as_f64().or(side)
        });
        number(table, key).or(size).filter(|n| *n >= 1.0).map(|n| n as u32)
    };
    let width = pixels("width", 0)?;
    let height = pixels("height", 1)?;

    let frame_count = number(table, "frame_count").map_or(1, |n| n as u64).max(1);
    let mut index = u64::from(slot).saturating_mul(frame_count);
    let mut line_length = match number(table, "line_length").map_or(0, |n| n as u64) {
        // An animation with directions has one line for each.
        0 if frame_count > 1 && directions > 1 => frame_count,
        length => length,
    };

    // Where the frames are: the table itself, or the stripe holding the frame.
    let mut source = table;
    if let Some(stripes) = table.get("stripes") {
        let mut chosen = None;
        for stripe in stripes.as_array()? {
            let stripe = stripe.as_object()?;
            let columns = number(stripe, "width_in_frames")? as u64;
            let rows = number(stripe, "height_in_frames").map(|n| n as u64);
            chosen = Some((stripe, columns));
            match rows.map(|rows| columns.saturating_mul(rows)) {
                Some(held) if index >= held => index -= held,
                _ => break,
            }
        }
        let (stripe, columns) = chosen?;
        source = stripe;
        line_length = columns;
    }

    let (column, mut row) = match line_length {
        0 => (index, 0),
        length => (index % length, index / length),
    };
    let filename = match source.get("filename").and_then(Value::as_str) {
        Some(filename) => filename,
        None => {
            let files = table.get("filenames")?.as_array()?;
            let mut file = 0;
            if let Some(per_file) = number(table, "lines_per_file").map(|n| n as u64).filter(|n| *n > 0) {
                file = row / per_file;
                row %= per_file;
            }
            files.get(usize::try_from(file).ok()?)?.as_str()?
        }
    };

    let origin = |key: &str, at: usize| {
        let position = table.get("position").and_then(|p| p.get(at)).and_then(Value::as_f64);
        number(source, key).or(position).unwrap_or(0.0).max(0.0) as u64
    };
    let at = |origin: u64, cell: u64, size: u32| -> Option<u32> {
        let pixel = cell.checked_mul(u64::from(size))?.checked_add(origin)?;
        u32::try_from(pixel).ok()
    };
    Some(Layer {
        filename: filename.to_string(),
        x: at(origin("x", 0), column, width)?,
        y: at(origin("y", 1), row, height)?,
        width,
        height,
        scale: number(table, "scale").filter(|n| *n > 0.0).unwrap_or(1.0),
        shift: table.get("shift").map_or([0.0; 2], vector),
        tint: table.get("tint").and_then(tint),
    })
}

fn number(table: &Map<String, Value>, key: &str) -> Option<f64> {
    table.get(key).and_then(Value::as_f64)
}

fn flag(table: &Map<String, Value>, key: &str) -> bool {
    table.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// `{x, y}` or `{x = .., y = ..}`.
fn vector(value: &Value) -> [f64; 2] {
    let part = |at: usize, key: &str| {
        let found = value.get(at).or_else(|| value.get(key));
        found.and_then(Value::as_f64).unwrap_or(0.0)
    };
    [part(0, "x"), part(1, "y")]
}

/// `{r, g, b, a}` in 0..1 or 0..255.
fn tint(value: &Value) -> Option<[f32; 4]> {
    let parts: [Option<f64>; 4] = [(0_usize, "r"), (1, "g"), (2, "b"), (3, "a")]
        .map(|(at, key)| value.get(at).or_else(|| value.get(key)).and_then(Value::as_f64));
    if parts.iter().all(Option::is_none) {
        return None;
    }
    let largest = parts.iter().flatten().copied().fold(0.0, f64::max);
    let full = if largest > 1.0 { 255.0 } else { 1.0 };
    let [r, g, b, a] = parts;
    let part = |part: Option<f64>, missing: f64| (part.map_or(missing, |p| p / full)).clamp(0.0, 1.0) as f32;
    Some([part(r, 0.0), part(g, 0.0), part(b, 0.0), part(a, 1.0)])
}
