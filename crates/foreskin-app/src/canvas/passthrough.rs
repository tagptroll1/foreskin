//! Passthrough nodes (`PassthroughNodeElement`): a small frame, or a plain line when
//! simple-drawn.

use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::NodeView;

use super::layout::{NodeLayout, TAB_WIDTH, rect};
use super::node::selection_overlay;
use super::paint::{VerticalAlign, points};
use super::style::Style;
use super::{Scene, completed, link};

const TITLE_FONT: f32 = points(9.2);
const FONT: f32 = points(10.0);

/// The limit of a manually limited node.
pub fn draw_details(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    let Some(title_text) = view.title else {
        return;
    };
    let area = layout.bounds();
    let y_offset = match view.direction {
        NodeDirection::Up => 28,
        NodeDirection::Down => 32,
    };
    let title = rect(area.x + 5, area.y + y_offset, area.width - 10, 18);
    let text = rect(title.x, title.y + 18, title.width, 20);
    let middle = title.x as f32 + title.width as f32 / 2.0;
    scene.brush.text(
        title_text,
        middle,
        title.y as f32,
        VerticalAlign::Top,
        TITLE_FONT,
        title.width as f32,
        true,
    );
    scene.brush.fitted_text(&view.text, text, VerticalAlign::Top, FONT);
}

pub fn draw_line(
    scene: &mut Scene,
    layout: &NodeLayout,
    item: ItemQualityPair,
    width: f32,
    highlighted: bool,
    done: bool,
) {
    let (Some(input), Some(output)) = (layout.inputs.first(), layout.outputs.first()) else {
        return;
    };
    let from = input.connection_point(layout.direction);
    let to = output.connection_point(layout.direction);
    // The line is the node: it fades like the links joining it.
    let color = completed::link_color(scene.item_color(item), done, done);
    let line = [(from.x as f32, from.y as f32), (to.x as f32, to.y as f32)];
    link::draw_line(&scene.brush, &line, width, color);
    // The simple view has the line alone.
    if scene.style != Style::Regular {
        return;
    }
    let top = from.y.min(to.y) + TAB_WIDTH / 2;
    let bottom = from.y.max(to.y) - TAB_WIDTH / 2;
    for y in [top, bottom] {
        let center = scene.brush.view.graph_to_screen(from.x as f32, y as f32);
        let radius = 6.0 * scene.brush.view.scale;
        scene.brush.painter.circle_filled(center, radius, color);
    }
    if highlighted {
        link::draw_line(&scene.brush, &line, (width + 10.0).max(30.0), selection_overlay());
    }
}
