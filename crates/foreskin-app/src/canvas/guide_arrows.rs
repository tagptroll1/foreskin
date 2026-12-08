//! Arrows at the border of the view pointing to nodes outside it (`PointingArrowRenderer`).
//! All in screen pixels relative to the view.

use eframe::egui::{Color32, Shape, Stroke, pos2, vec2};
use foreskin_graph::nodes::{NodeState, Point};
use foreskin_graph::session::Session;

use super::transform::Viewport;
use crate::settings::store::Settings;

const SCALE: f32 = 8.0;
const LENGTH: f32 = SCALE * 4.0;
const PADDING: i32 = 10;

const DARK_RED: Color32 = Color32::from_rgb(139, 0, 0);
const DARK_ORANGE: Color32 = Color32::from_rgb(255, 140, 0);
const GOLDENROD: Color32 = Color32::from_rgb(218, 165, 32);

/// Which sorts of nodes get arrows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArrowSettings {
    pub errors: bool,
    pub warnings: bool,
    pub disconnected: bool,
    /// Over- or undersupplied nodes.
    pub over_under: bool,
}

impl ArrowSettings {
    pub fn new(settings: &Settings) -> Self {
        Self {
            errors: settings.show_error_arrows,
            warnings: settings.show_warning_arrows,
            disconnected: settings.show_disconnected_arrows,
            over_under: settings.show_ou_supplied_arrows,
        }
    }
}

/// Where the line from `a` to `b` crosses `y = c` (`horizontal`) or `x = c`.
fn intersection(a: Point, b: Point, c: i32, horizontal: bool) -> Point {
    // In i64: a node can be far enough away to overflow the products.
    let along = |a1: i32, b1: i32, a2: i32, b2: i32| {
        let (rise, run) = (i64::from(b2) - i64::from(a2), i64::from(b1) - i64::from(a1));
        (i64::from(a1) + run * (i64::from(c) - i64::from(a2)) / rise) as i32
    };
    if horizontal {
        Point::new(along(a.x, b.x, a.y, b.y), c)
    } else {
        Point::new(c, along(a.y, b.y, a.x, b.x))
    }
}

/// The point on the border an arrow to `node` ends at; `None` if the node is in view.
pub fn border_point(node: Point, width: i32, height: i32) -> Option<Point> {
    if node.x > -PADDING && node.x < width + PADDING && node.y > -PADDING && node.y < height + PADDING {
        return None;
    }
    let center = Point::new(width / 2, height / 2);
    // Top, bottom, left and right, in that order.
    let sides = [
        (node.y < PADDING, PADDING, true),
        (node.y > height - PADDING, height - PADDING, true),
        (node.x < PADDING, PADDING, false),
        (node.x > width - PADDING, width - PADDING, false),
    ];
    let on_side = |(beyond, at, horizontal): (bool, i32, bool)| {
        // Also keeps `intersection` from dividing by zero.
        if !beyond {
            return None;
        }
        let point = intersection(node, center, at, horizontal);
        let (along, limit) = if horizontal {
            (point.x, width)
        } else {
            (point.y, height)
        };
        (along >= PADDING && along <= limit - PADDING).then_some(point)
    };
    sides.into_iter().find_map(on_side)
}

/// The arrows to draw, as a colour and a node's place in the graph, in drawing order.
pub fn targets(session: &Session, settings: ArrowSettings) -> Vec<(Color32, Point)> {
    let graph = session.graph();
    let mut found = Vec::new();
    let states = [
        (settings.errors, NodeState::Error, DARK_RED),
        (settings.warnings, NodeState::Warning, DARK_ORANGE),
        (settings.disconnected, NodeState::MissingLink, GOLDENROD),
    ];
    for (shown, state, color) in states {
        if shown {
            let nodes = graph.nodes().filter(|n| n.state() == state);
            found.extend(nodes.map(|n| (color, n.location)));
        }
    }
    if settings.over_under {
        let data = session.data();
        let nodes = graph
            .nodes()
            .filter(|n| graph.is_overproducing(n.id()) || graph.manual_rate_not_met(data, n.id()));
        found.extend(nodes.map(|n| (GOLDENROD, n.location)));
    }
    found
}

pub fn draw(painter: &eframe::egui::Painter, view: Viewport, session: &Session, settings: ArrowSettings) {
    let (width, height) = (view.rect.width() as i32, view.rect.height() as i32);
    let origin = view.rect.min;
    let center = pos2((width / 2) as f32, (height / 2) as f32);
    for (color, location) in targets(session, settings) {
        let screen = view.graph_to_screen(location.x as f32, location.y as f32) - origin;
        let Some(end) = border_point(Point::new(screen.x as i32, screen.y as i32), width, height) else {
            continue;
        };
        let end = pos2(end.x as f32, end.y as f32);
        let back = (center - end).normalized();
        let side = vec2(-back.y, back.x) * SCALE;
        let start = origin + (end + back * LENGTH).to_vec2();
        let tip = origin + end.to_vec2();
        let base = tip + back * (SCALE * 2.0);
        painter.line_segment([start, base], Stroke::new(SCALE, color));
        let head = vec![tip, base + side, base - side];
        painter.add(Shape::convex_polygon(head, color, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use foreskin_data::load::{LoadOptions, Preset, load_preset};
    use foreskin_data::model::DataObject;
    use foreskin_graph::graph::Graph;
    use foreskin_graph::nodes::RateType;
    use foreskin_graph::quality::{BeaconQualityPair, ItemQualityPair, ModuleQualityPair, RecipeQualityPair};
    use foreskin_graph::session::ModuleTarget;

    use super::*;

    #[test]
    fn each_setting_shows_its_own_nodes_in_its_colour() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        let mut data = load_preset(&Preset::new("Factorio 2.0 Vanilla", dir), options, |_, _| {}).unwrap();
        let disabled = data.items().get("copper-plate").copied().unwrap();
        data[disabled].set_enabled(false);
        let quality = data.default_quality();
        let iron = ItemQualityPair::new(data.items().get("iron-plate").copied().unwrap(), quality);
        let copper = ItemQualityPair::new(disabled, quality);
        let recipe = RecipeQualityPair::new(data.recipes().get("iron-gear-wheel").copied().unwrap(), quality);
        let beacon = BeaconQualityPair::new(data.beacons().get("beacon").copied().unwrap(), quality);
        let module = data.modules().get("speed-module").copied().unwrap();
        let module = ModuleQualityPair::new(module, quality);
        let mut graph = Graph::new();
        graph.default_assembler_quality = Some(quality);
        let mut session = Session::new(graph, Arc::new(data));

        let (error, warning) = (Point::new(0, 0), Point::new(240, 0));
        let (disconnected, supplier, consumer) = (Point::new(480, 0), Point::new(720, 240), Point::new(720, 0));
        let node = session.create_recipe_node(recipe, error).unwrap();
        session
            .edit_recipe(node, |_, node, _| node.set_beacon(Some(beacon)))
            .unwrap();
        for _ in 0..9 {
            session.add_module(node, ModuleTarget::Beacon, module).unwrap();
        }
        session.create_supplier_node(copper, warning);
        session.create_supplier_node(iron, disconnected);
        // Linked, so only short of supply: it asks for more than is given.
        let supplier = session.create_supplier_node(iron, supplier);
        let consumer_id = session.create_consumer_node(iron, consumer);
        session.create_link(supplier, consumer_id, iron).unwrap();
        for (id, value) in [(supplier, 60.0), (consumer_id, 300.0)] {
            session.set_rate_type(id, RateType::Manual);
            session.set_desired_set_value(id, value);
        }

        let none = ArrowSettings::default();
        assert_eq!(targets(&session, none), []);
        let errors = ArrowSettings { errors: true, ..none };
        assert_eq!(targets(&session, errors), [(DARK_RED, error)]);
        let warnings = ArrowSettings { warnings: true, ..none };
        assert_eq!(targets(&session, warnings), [(DARK_ORANGE, warning)]);
        let missing = ArrowSettings {
            disconnected: true,
            ..none
        };
        assert_eq!(targets(&session, missing), [(GOLDENROD, disconnected)]);
        let over_under = ArrowSettings {
            over_under: true,
            ..none
        };
        assert_eq!(targets(&session, over_under), [(GOLDENROD, consumer)]);
    }

    #[test]
    fn arrows_end_on_the_border_the_node_is_beyond() {
        let at = |x, y| border_point(Point::new(x, y), 800, 600);
        assert_eq!(at(400, 300), None);
        // Just outside the view still counts as in view.
        assert_eq!(at(-9, 300), None);
        assert_eq!(at(400, -280), Some(Point::new(400, 10)));
        assert_eq!(at(400, 900), Some(Point::new(400, 590)));
        assert_eq!(at(-380, 300), Some(Point::new(10, 300)));
        assert_eq!(at(1200, 300), Some(Point::new(790, 300)));
        // Far to the side of the top: the left border takes it.
        assert_eq!(at(-3600, -100), Some(Point::new(10, 261)));
        assert_eq!(at(i32::MIN, 300), Some(Point::new(10, 300)));
    }
}
