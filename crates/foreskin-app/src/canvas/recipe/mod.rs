//! Recipe nodes (`RecipeNodeElement`): the body, the assembler and beacon with their modules,
//! and the error notice shown on any node.

mod assembler;
mod beacon;
mod body;
mod error_notice;
mod modules;

use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::{NodeDirection, Point};
use foreskin_graph::session::{NodeView, RecipeView};

use super::Scene;
use super::layout::{NodeLayout, contains, rect};
use super::style::Detail;
use super::tooltips::Tip;

pub use body::draw as draw_body;
pub use error_notice::{draw as draw_notice, tip as notice_tip};

/// How far the insides move to make room for the item tabs of only one side.
fn y_offset(view: &NodeView) -> i32 {
    let (inputs, outputs) = (!view.inputs.is_empty(), !view.outputs.is_empty());
    let up = view.direction == NodeDirection::Up;
    // The shift of a node pointing up.
    let shift = match (inputs, outputs) {
        (false, true) => 10,
        (true, false) => -10,
        _ => 0,
    };
    if up { shift + 4 } else { -shift }
}

fn centered(x: i32, y: i32, width: i32, height: i32) -> Bounds {
    rect(x - width / 2, y - height / 2, width, height)
}

fn assembler_bounds(view: &NodeView, layout: &NodeLayout) -> Bounds {
    let center = layout.center;
    centered(
        center.x - 26,
        center.y - 14 + y_offset(view),
        assembler::WIDTH,
        assembler::HEIGHT,
    )
}

fn beacon_bounds(view: &NodeView, layout: &NodeLayout) -> Bounds {
    let center = layout.center;
    centered(
        center.x - 30,
        center.y + 27 + y_offset(view),
        beacon::WIDTH,
        beacon::HEIGHT,
    )
}

/// The assembler and beacon, drawn over the node (and its highlight) except at low detail.
pub fn draw_buildings(scene: &mut Scene, view: &NodeView, recipe: &RecipeView, layout: &NodeLayout) {
    if scene.options.detail == Detail::Low {
        return;
    }
    assembler::draw(scene, recipe, assembler_bounds(view, layout), layout.width);
    if let Some(shown) = &recipe.beacon {
        beacon::draw(scene, shown, beacon_bounds(view, layout), layout.width);
    }
}

/// The tooltip of the assembler, the beacon or their modules under `point`.
pub fn building_tip(
    scene: &Scene,
    view: &NodeView,
    recipe: &RecipeView,
    layout: &NodeLayout,
    point: Point,
) -> Option<Tip> {
    if scene.options.detail == Detail::Low {
        return None;
    }
    let area = assembler_bounds(view, layout);
    if contains(area, point) {
        return Some(assembler::tip(scene.data, recipe, area, point));
    }
    let area = beacon_bounds(view, layout);
    let shown = recipe.beacon.as_ref().filter(|_| contains(area, point))?;
    Some(beacon::tip(scene.data, shown, area, point))
}
