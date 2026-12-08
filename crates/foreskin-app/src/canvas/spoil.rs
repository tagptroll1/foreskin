//! Spoil nodes (`SpoilNodeElement.DetailsDraw`).

use foreskin_graph::session::NodeView;

use super::Scene;
use super::layout::{NodeLayout, rect};
use super::paint::{VerticalAlign, points};
use super::style::Detail;

const FONT: f32 = points(10.0);
const COUNTER_FONT: f32 = points(14.0);

/// The count (the name at low detail) with the node's picture in front of it.
pub fn counted(scene: &mut Scene, view: &NodeView, layout: &NodeLayout, picture: &'static str) {
    let area = layout.bounds();
    let overproducing = view.outputs.iter().any(|tab| tab.overproducing);
    let (top, margin) = if overproducing { (32, 64) } else { (27, 54) };
    let text = rect(area.x + 40, area.y + top, area.width - 50, area.height - margin);
    let (label, size) = if scene.options.detail == Detail::Low {
        (&view.low_detail_text, FONT)
    } else {
        (&view.text, COUNTER_FONT)
    };
    let length = scene.brush.fitted_text(label, text, VerticalAlign::Center, size);
    let x = layout.center.x - (area.width / 2 - 10).min(length / 2 + 32);
    let texture = scene.graphic(picture, 96);
    scene.brush.image(texture, rect(x, layout.center.y - 16, 32, 32));
}

pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    counted(scene, view, layout, "SpoilAssembler.png");
}
