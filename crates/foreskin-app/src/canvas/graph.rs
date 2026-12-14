//! The graph itself (annotations, links, nodes), drawn the same way on screen and into an
//! exported image.

use std::collections::{BTreeSet, HashMap, HashSet};

use eframe::egui::Painter;
use foreskin_graph::annotations::AnnotationLayer;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::NodeId;
use foreskin_graph::session::{NodeView, Session};

use super::layout::{self, NodeLayout};
use super::paint::Brush;
use super::style::Style;
use super::transform::Viewport;
use super::{Options, Scene, annotations, completed, link, node};
use crate::icons::IconTextures;
use crate::settings::store::Settings;

/// Whether links end in arrows.
pub(super) fn link_arrows(scene: &Scene) -> bool {
    let options = scene.options;
    options.arrows_on_links && !options.dynamic_link_width && !matches!(scene.style, Style::IconsOnly { .. })
}

/// Draws the links, then the nodes over them.
pub(super) fn draw(
    scene: &mut Scene,
    session: &Session,
    nodes: &[NodeView],
    layouts: &[NodeLayout],
    highlighted: &BTreeSet<NodeId>,
) {
    let by_id: HashMap<_, _> = layouts.iter().map(|node| (node.id, node)).collect();
    let links = session.link_views();
    let widths = link::link_widths(session, &links, scene.options.dynamic_link_width);

    let icons_only = matches!(scene.style, Style::IconsOnly { .. });
    let arrows = link_arrows(scene);
    let done: HashSet<NodeId> = nodes.iter().filter(|n| n.completed).map(|n| n.id).collect();
    let mut widest: HashMap<_, f32> = HashMap::new();
    for (link, &width) in links.iter().zip(&widths) {
        for id in [link.supplier, link.consumer] {
            let entry = widest.entry(id).or_default();
            *entry = entry.max(width);
        }
        let (Some(supplier), Some(consumer)) = (by_id.get(&link.supplier), by_id.get(&link.consumer)) else {
            continue;
        };
        let from = supplier.tab(LinkType::Output, link.item);
        let to = consumer.tab(LinkType::Input, link.item);
        let (Some(from), Some(to)) = (from, to) else {
            continue;
        };
        // The icon view joins the icons.
        let (start, end) = if icons_only {
            (supplier.center, consumer.center)
        } else {
            (
                from.connection_point(link.supplier_direction),
                to.connection_point(link.consumer_direction),
            )
        };
        let (_, segments) = link::curve(start, end, link.supplier_direction, link.consumer_direction);
        let color = completed::link_color(
            scene.item_color(link.item),
            done.contains(&link.supplier),
            done.contains(&link.consumer),
        );
        link::draw(&scene.brush, &segments, width, color, arrows);
    }

    for (node_view, layout) in nodes.iter().zip(layouts) {
        let width = widest.get(&layout.id).copied().unwrap_or(0.0);
        node::draw(scene, node_view, layout, highlighted.contains(&layout.id), width);
    }
}

/// The whole graph as `ProductionGraphViewer.Paint` draws it with `FullGraph`: in print
/// style, without background, grid, selection, tooltips or arrows to off screen nodes.
pub fn paint_full(
    painter: &Painter,
    view: Viewport,
    session: &Session,
    layer: &AnnotationLayer,
    settings: &Settings,
    textures: &mut IconTextures,
) {
    let options = Options::new(settings);
    let nodes = layout::node_views(session, options.round_assemblers, options.detail);
    let layouts: Vec<NodeLayout> = nodes
        .iter()
        .map(|node| NodeLayout::with_badge_rows(node, options.badge_rows()))
        .collect();
    let brush = Brush { painter, view };
    annotations::draw::draw(&brush, layer, &BTreeSet::new());
    let mut scene = Scene {
        brush,
        options: Options {
            rate_unit: session.graph().rate_unit,
            ..options
        },
        style: Style::Print,
        data: session.data(),
        textures,
    };
    draw(&mut scene, session, &nodes, &layouts, &BTreeSet::new());
}
