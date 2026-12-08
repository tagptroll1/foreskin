//! Supplier nodes (`SupplierNodeElement.DetailsDraw`).

use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::session::NodeView;

use super::Scene;
use super::layout::{NodeLayout, rect};
use super::paint::{VerticalAlign, points};

const TITLE_FONT: f32 = points(9.2);
const FONT: f32 = points(10.0);

/// The bold title ("Exact Input:") over the item's name, `y_offset` below the node's top.
pub fn titled(scene: &mut Scene, view: &NodeView, layout: &NodeLayout, y_offset: i32) {
    let area = layout.bounds();
    let title = rect(area.x + 5, area.y + y_offset, area.width - 10, 20);
    let text = rect(title.x, title.y + 20, title.width, area.height / 2 - 5);
    let middle = title.x as f32 + title.width as f32 / 2.0;
    scene.brush.text(
        view.title.unwrap_or_default(),
        middle,
        title.y as f32,
        VerticalAlign::Top,
        TITLE_FONT,
        title.width as f32,
        true,
    );
    scene.brush.fitted_text(&view.text, text, VerticalAlign::Top, FONT);
}

pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    let y_offset = match view.direction {
        NodeDirection::Up => 32,
        NodeDirection::Down => 5,
    };
    titled(scene, view, layout, y_offset);
}
