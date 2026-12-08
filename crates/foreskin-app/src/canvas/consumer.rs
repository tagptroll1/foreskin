//! Consumer nodes (`ConsumerNodeElement.DetailsDraw`).

use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::session::NodeView;

use super::Scene;
use super::layout::NodeLayout;
use super::supplier::titled;

pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    let y_offset = match view.direction {
        NodeDirection::Up => 5,
        NodeDirection::Down => 28,
    };
    titled(scene, view, layout, y_offset);
}
