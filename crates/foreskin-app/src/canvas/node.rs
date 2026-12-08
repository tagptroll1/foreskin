//! The frame all nodes share (`BaseNodeElement.Draw`, `ErrorNoticeElement.Draw`).

use eframe::egui::Color32;
use foreskin_graph::nodes::{NodeState, RateType};
use foreskin_graph::session::{FlowState, NodeIcon, NodeView, NodeViewKind};

use super::layout::{NodeLayout, rect};
use super::paint::color;
use super::style::Style;
use super::{Scene, consumer, passthrough, plant, recipe, spoil, supplier, tab};

const BORDER_SPACING: i32 = 1;

pub fn selection_overlay() -> Color32 {
    Color32::from_rgba_unmultiplied(100, 100, 200, 100)
}

fn frame(scene: &mut Scene, view: &NodeView, layout: &NodeLayout, highlighted: bool) {
    let area = layout.bounds();
    let (x, y, width, height) = (area.x, area.y, area.width, area.height);
    let border = color(view.flow.color());
    let inner = rect(
        x + BORDER_SPACING,
        y + BORDER_SPACING,
        width - 2 * BORDER_SPACING,
        height - 2 * BORDER_SPACING,
    );
    scene.brush.fill_round(inner, 10.0, border);

    let is_consumer = matches!(view.kind, NodeViewKind::Consumer(_));
    let is_supplier = matches!(view.kind, NodeViewKind::Supplier(_));
    let y_offset = if view.key_node && !is_consumer { 15 } else { 0 };
    let height_offset = match view.key_node {
        false => 0,
        true if is_consumer || is_supplier => 15,
        true => 30,
    };
    let body = rect(
        inner.x + 3,
        inner.y + 3 + y_offset,
        inner.width - 6,
        inner.height - 6 - height_offset,
    );
    scene.brush.fill_round(body, 7.0, color(view.background));
    if view.rate_type == RateType::Manual {
        let shade = rect(x + 3, y + 3, width - 6, height - 6);
        scene.brush.fill_round(shade, 7.0, Color32::from_black_alpha(50));
    }

    let flag = rect(x + 3, y + 3, width / 2 - 6, height / 2 - 6);
    if scene.options.flag_ou_supplied_nodes && view.flow != FlowState::Equal {
        scene.brush.flag(flag, 7.0, border);
    }
    if view.state == NodeState::Warning {
        scene.brush.flag(flag, 7.0, Color32::from_rgb(255, 127, 80));
    }

    if scene.style == Style::Regular {
        match view.kind {
            NodeViewKind::Supplier(_) => supplier::draw(scene, view, layout),
            NodeViewKind::Consumer(_) => consumer::draw(scene, view, layout),
            NodeViewKind::Passthrough { .. } => passthrough::draw_details(scene, view, layout),
            NodeViewKind::Recipe(_) => recipe::draw_body(scene, view, layout),
            NodeViewKind::Spoil { .. } => spoil::draw(scene, view, layout),
            NodeViewKind::Plant { .. } => plant::draw(scene, view, layout),
        }
    }

    if highlighted {
        scene.brush.fill_round(area, 8.0, selection_overlay());
    }
}

/// The icon view's picture of a node; passthrough nodes have none.
fn icon_only(scene: &mut Scene, view: &NodeView, layout: &NodeLayout, size: i32) {
    let center = layout.center;
    let area = rect(center.x - size / 2, center.y - size / 2, size, size);
    let texture = match view.icon {
        NodeIcon::None => return,
        NodeIcon::Item(item) => return scene.item_icon(item, area),
        NodeIcon::Recipe(recipe) => {
            let (icon, badge) = recipe.icon_layers(scene.data);
            let texture = scene.icon(icon);
            scene.brush.image(texture, area);
            let Some(badge) = badge else {
                return;
            };
            let texture = scene.icon(badge);
            let half = size / 2;
            let corner = rect(area.x + half, area.y + half, half, half);
            return scene.brush.image(texture, corner);
        }
        NodeIcon::Spoilage => scene.graphic("SpoilAssembler.png", 96),
        NodeIcon::Planting => scene.graphic("PlantAssembler.png", 96),
    };
    scene.brush.image(texture, area);
}

/// The node with its notice and tabs. `link_width` is that of its widest link.
pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout, highlighted: bool, link_width: f32) {
    if let Style::IconsOnly { size } = scene.style {
        icon_only(scene, view, layout, size);
        return;
    }
    if let NodeViewKind::Passthrough {
        item,
        draw_as_line: true,
        ..
    } = view.kind
    {
        passthrough::draw_line(scene, layout, item, link_width, highlighted);
        recipe::draw_notice(scene, layout);
        return;
    }
    frame(scene, view, layout, highlighted);
    recipe::draw_notice(scene, layout);
    let tabs = view.inputs.iter().zip(&layout.inputs);
    for (tab_view, area) in tabs.chain(view.outputs.iter().zip(&layout.outputs)) {
        tab::draw(scene, tab_view, area, view.direction);
    }
    if let NodeViewKind::Recipe(shown) = &view.kind
        && scene.style == Style::Regular
    {
        recipe::draw_buildings(scene, view, shown, layout);
    }
}
