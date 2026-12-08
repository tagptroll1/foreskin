//! Plant nodes (`PlantNodeElement.DetailsDraw`).

use foreskin_graph::session::NodeView;

use super::Scene;
use super::layout::NodeLayout;
use super::spoil::counted;

pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    counted(scene, view, layout, "PlantAssembler.png");
}
