//! Bounds and pixel size of a full graph image (`GraphExportBounds`).

use crate::graph::Bounds;

/// Padding of an image of annotations only; graph bounds have their own border.
pub const ANNOTATION_ONLY_PADDING: i32 = 50;

pub fn is_exportable(bounds: Bounds) -> bool {
    bounds.width > 0 && bounds.height > 0
}

/// The graph's bounds grown to hold the annotations.
pub fn export_bounds(graph: Bounds, annotations: impl IntoIterator<Item = Bounds>) -> Bounds {
    let annotations: Vec<Bounds> = annotations.into_iter().filter(|&r| is_exportable(r)).collect();
    let has_graph = is_exportable(graph);
    if annotations.is_empty() {
        return if has_graph { graph } else { Bounds::default() };
    }

    let (mut left, mut top, mut right, mut bottom) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for area in has_graph.then_some(graph).into_iter().chain(annotations) {
        left = left.min(area.x);
        top = top.min(area.y);
        right = right.max(area.x.saturating_add(area.width));
        bottom = bottom.max(area.y.saturating_add(area.height));
    }
    let padding = if has_graph { 0 } else { ANNOTATION_ONLY_PADDING };
    Bounds {
        x: left.saturating_sub(padding),
        y: top.saturating_sub(padding),
        width: right.saturating_sub(left).saturating_add(2 * padding),
        height: bottom.saturating_sub(top).saturating_add(2 * padding),
    }
}

fn scaled(length: i32, scale: f32) -> i32 {
    ((length as f32 * scale).ceil() as i32).max(1)
}

pub fn scaled_width(bounds: Bounds, scale: f32) -> i32 {
    scaled(bounds.width, scale)
}

pub fn scaled_height(bounds: Bounds, scale: f32) -> i32 {
    scaled(bounds.height, scale)
}
