//! Recipe nodes: only the recipe's name until their insides are ported.

use foreskin_graph::session::NodeView;

use super::Scene;
use super::layout::{NodeLayout, rect};
use super::paint::{VerticalAlign, points};

const FONT: f32 = points(10.0);

pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    let area = layout.bounds();
    let text = rect(area.x + 5, area.y + 30, area.width - 10, area.height - 60);
    scene.brush.fitted_text(&view.text, text, VerticalAlign::Center, FONT);
}
