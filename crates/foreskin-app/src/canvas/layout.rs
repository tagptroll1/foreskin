//! Where nodes, item tabs and error notices are, in graph coordinates, and what is hit
//! (`BaseNodeElement.{UpdateTabOrder, ContainsPoint}`, `ItemTabElement`, `GraphElement`).

use foreskin_graph::graph::Bounds;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::{NodeDirection, NodeId, NodeState, Point};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::{NodeView, NodeViewKind, Session, TabView};

use super::style::Detail;
use crate::settings::carrier::{BeltTier, InserterKind};

/// Recipe nodes at low detail are as high as the others (`BaseSimpleHeight`).
const LOW_DETAIL_HEIGHT: i32 = 96;

/// The session's node views at the sizes the level of detail gives them.
pub fn node_views(session: &Session, round_assemblers: bool, detail: Detail) -> Vec<NodeView> {
    let mut views = session.node_views(round_assemblers);
    if detail == Detail::Low {
        for view in &mut views {
            if matches!(view.kind, NodeViewKind::Recipe(_)) {
                view.height = LOW_DETAIL_HEIGHT;
            }
        }
    }
    views
}

pub const TAB_WIDTH: i32 = 41;
const TAB_PADDING: i32 = 7;
const TAB_HEIGHT: i32 = 48;
/// With the used rate on a second line.
const TALL_TAB_HEIGHT: i32 = 58;
/// The height of one belt or inserter badge row on a tab.
pub const BADGE_HEIGHT: i32 = 10;
pub const NOTICE_SIZE: i32 = 24;

pub fn rect(x: i32, y: i32, width: i32, height: i32) -> Bounds {
    Bounds { x, y, width, height }
}

/// `Rectangle.Contains`: the right and bottom edges are outside.
pub fn contains(area: Bounds, point: Point) -> bool {
    point.x >= area.x && point.x < area.x + area.width && point.y >= area.y && point.y < area.y + area.height
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabBox {
    pub item: ItemQualityPair,
    pub side: LinkType,
    pub center: Point,
    /// With the strip for the belt and inserter badges.
    pub height: i32,
    /// The part of the height that is that strip, on the side facing away from the node.
    pub badge_strip: i32,
}

impl TabBox {
    /// Whether the side facing away from the node is below the tab.
    pub fn far_side_below(&self, direction: NodeDirection) -> bool {
        matches!(
            (self.side, direction),
            (LinkType::Input, NodeDirection::Up) | (LinkType::Output, NodeDirection::Down)
        )
    }

    pub fn bounds(&self) -> Bounds {
        rect(
            self.center.x - TAB_WIDTH / 2,
            self.center.y - self.height / 2,
            TAB_WIDTH,
            self.height,
        )
    }

    /// Where links start and end: the side facing away from the node.
    pub fn connection_point(&self, direction: NodeDirection) -> Point {
        let below = self.far_side_below(direction);
        let half = self.height / 2;
        Point::new(self.center.x, self.center.y + if below { half } else { -half })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeLayout {
    pub id: NodeId,
    pub center: Point,
    pub width: i32,
    pub height: i32,
    pub direction: NodeDirection,
    /// In the order of the view's tabs.
    pub inputs: Vec<TabBox>,
    pub outputs: Vec<TabBox>,
    /// Whether the error or warning icon is shown.
    pub notice: bool,
}

/// The belt and inserter a tab counts in instead of the global ones; names the app does not
/// know (or the preset lacks) are no override.
pub fn tab_overrides(tab: &TabView) -> (Option<BeltTier>, Option<InserterKind>) {
    (
        tab.belt_override.as_deref().and_then(BeltTier::from_item_name),
        tab.inserter_override.as_deref().and_then(InserterKind::from_item_name),
    )
}

/// Which badge rows the settings give every item tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BadgeRows {
    pub belt: bool,
    pub inserter: bool,
}

impl BadgeRows {
    pub fn new(belt: bool, inserter: bool) -> Self {
        Self { belt, inserter }
    }

    /// The rows of `tab`: a row of the settings, or one its own choice asks for.
    pub fn for_tab(self, tab: &TabView) -> i32 {
        let (belt, inserter) = tab_overrides(tab);
        i32::from(self.belt || belt.is_some()) + i32::from(self.inserter || inserter.is_some())
    }
}

/// A row of tabs, centred on the node, at height `y`.
fn row(tabs: &[TabView], center: Point, y: i32, rows: BadgeRows) -> Vec<TabBox> {
    let total = TAB_PADDING + tabs.len() as i32 * (TAB_WIDTH + TAB_PADDING);
    let mut x = -total / 2;
    tabs.iter()
        .map(|tab| {
            let strip = rows.for_tab(tab) * BADGE_HEIGHT;
            x += TAB_PADDING;
            let position = Point::new(center.x + x + TAB_WIDTH / 2, center.y + y);
            x += TAB_WIDTH;
            TabBox {
                item: tab.item,
                side: tab.side,
                center: position,
                height: strip + if tab.overproducing { TALL_TAB_HEIGHT } else { TAB_HEIGHT },
                badge_strip: strip,
            }
        })
        .collect()
}

impl NodeLayout {
    pub fn new(view: &NodeView) -> Self {
        Self::with_badge_rows(view, BadgeRows::default())
    }

    /// With room for the belt and inserter badges of `rows` on every tab, and a tab's own.
    pub fn with_badge_rows(view: &NodeView, rows: BadgeRows) -> Self {
        let half = view.height / 2;
        let (output_y, input_y) = match view.direction {
            NodeDirection::Up => (-half + 1, half - 1),
            NodeDirection::Down => (half - 1, -half + 1),
        };
        Self {
            id: view.id,
            center: view.location,
            width: view.width,
            height: view.height,
            direction: view.direction,
            inputs: row(&view.inputs, view.location, input_y, rows),
            outputs: row(&view.outputs, view.location, output_y, rows),
            notice: matches!(view.state, NodeState::Error | NodeState::Warning),
        }
    }

    pub fn bounds(&self) -> Bounds {
        rect(
            self.center.x - self.width / 2,
            self.center.y - self.height / 2,
            self.width,
            self.height,
        )
    }

    /// The icon sits on the top left corner of the node.
    pub fn notice_bounds(&self) -> Bounds {
        let corner = self.bounds();
        rect(
            corner.x - NOTICE_SIZE / 2,
            corner.y - NOTICE_SIZE / 2,
            NOTICE_SIZE,
            NOTICE_SIZE,
        )
    }

    pub fn tab(&self, side: LinkType, item: ItemQualityPair) -> Option<&TabBox> {
        let tabs = match side {
            LinkType::Input => &self.inputs,
            LinkType::Output => &self.outputs,
        };
        tabs.iter().find(|tab| tab.item == item)
    }

    pub fn on_tab(&self, point: Point) -> bool {
        self.inputs
            .iter()
            .chain(&self.outputs)
            .any(|tab| contains(tab.bounds(), point))
    }

    pub fn contains(&self, point: Point) -> bool {
        contains(self.bounds(), point) || self.on_tab(point) || (self.notice && contains(self.notice_bounds(), point))
    }

    /// Whether a selection box takes the node: it has to reach 20 units into it.
    pub fn intersects(&self, zone: Bounds) -> bool {
        let x = zone.x - self.center.x;
        let y = zone.y - self.center.y;
        let (half_width, half_height) = (self.width / 2, self.height / 2);
        half_width > x + 20
            && -half_width < x + zone.width - 20
            && half_height > y + 20
            && -half_height < y + zone.height - 20
    }
}

/// The first node at `point` (`GetNodeAtPoint`).
pub fn node_at(nodes: &[NodeLayout], point: Point) -> Option<&NodeLayout> {
    nodes.iter().find(|node| node.contains(point))
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::{ItemId, QualityId};

    use super::*;

    fn node(id: i32, x: i32, y: i32) -> NodeLayout {
        NodeLayout {
            id: NodeId(id),
            center: Point::new(x, y),
            width: 144,
            height: 96,
            direction: NodeDirection::Up,
            inputs: Vec::new(),
            outputs: Vec::new(),
            notice: false,
        }
    }

    #[test]
    fn hit_test_takes_the_first_node_and_excludes_the_far_edges() {
        let nodes = [node(1, 0, 0), node(2, 50, 0)];
        let hit = |x, y| node_at(&nodes, Point::new(x, y)).map(|n| n.id);
        assert_eq!(hit(0, 0), Some(NodeId(1)));
        assert_eq!(hit(-72, -48), Some(NodeId(1)));
        assert_eq!(hit(72, 0), Some(NodeId(2)));
        assert_eq!(hit(0, 48), None);
    }

    #[test]
    fn the_notice_is_part_of_the_node_only_when_shown() {
        let mut warned = node(1, 0, 0);
        let corner = Point::new(-80, -56);
        assert!(!warned.contains(corner));
        warned.notice = true;
        assert!(warned.contains(corner));
    }

    #[test]
    fn a_selection_box_has_to_reach_into_the_node() {
        let node = node(1, 0, 0);
        // The node spans -72..72: the box must pass -52.
        assert!(!node.intersects(rect(-200, -10, 148, 20)));
        assert!(node.intersects(rect(-200, -30, 149, 60)));
        assert!(node.intersects(rect(-500, -500, 1000, 1000)));
    }

    #[test]
    fn badge_rows_make_the_tabs_taller() {
        let tab = |strip| TabBox {
            item: ItemQualityPair::new(ItemId(0), QualityId(0)),
            side: LinkType::Input,
            center: Point::new(0, 0),
            height: TAB_HEIGHT + strip,
            badge_strip: strip,
        };
        assert_eq!(tab(2 * BADGE_HEIGHT).bounds().height, TAB_HEIGHT + 2 * BADGE_HEIGHT);
        assert!(tab(0).far_side_below(NodeDirection::Up));
        assert!(!tab(0).far_side_below(NodeDirection::Down));
    }

    fn tab_view(belt: Option<&str>, inserter: Option<&str>) -> TabView {
        TabView {
            item: ItemQualityPair::new(ItemId(0), QualityId(0)),
            side: LinkType::Input,
            rate: 1.0,
            used_rate: 0.0,
            overproducing: false,
            links: Vec::new(),
            border: foreskin_graph::session::TabBorder::Regular,
            text: String::new(),
            belt_override: belt.map(str::to_string),
            inserter_override: inserter.map(str::to_string),
            per_machine_rate: None,
        }
    }

    #[test]
    fn the_badge_strip_is_per_tab() {
        let none = BadgeRows::default();
        let belts = BadgeRows::new(true, false);
        let plain = tab_view(None, None);
        let belt = tab_view(Some("fast-transport-belt"), None);
        let both = tab_view(Some("fast-transport-belt"), Some("stack-inserter"));
        // Not known to the app: no override.
        let unknown = tab_view(Some("mystery-belt"), None);
        assert_eq!(
            [plain.clone(), belt.clone(), both.clone()].map(|t| none.for_tab(&t)),
            [0, 1, 2]
        );
        // The global flag or the override, not both.
        assert_eq!([plain, belt, both, unknown].map(|t| belts.for_tab(&t)), [1, 1, 2, 1]);

        let tabs = [tab_view(None, None), tab_view(None, Some("inserter"))];
        let boxes = row(&tabs, Point::new(0, 0), 0, none);
        assert_eq!(boxes[0].badge_strip, 0);
        assert_eq!(boxes[1].badge_strip, BADGE_HEIGHT);
        assert_eq!(boxes[1].height, TAB_HEIGHT + BADGE_HEIGHT);
    }

    #[test]
    fn connection_points_face_away_from_the_node() {
        let mut tab = TabBox {
            item: ItemQualityPair::new(ItemId(0), QualityId(0)),
            side: LinkType::Output,
            center: Point::new(5, -47),
            height: 48,
            badge_strip: 0,
        };
        assert_eq!(tab.connection_point(NodeDirection::Up), Point::new(5, -71));
        assert_eq!(tab.connection_point(NodeDirection::Down), Point::new(5, -23));
        tab.side = LinkType::Input;
        assert_eq!(tab.connection_point(NodeDirection::Up), Point::new(5, -23));
        assert_eq!(tab.bounds(), rect(-15, -71, 41, 48));
    }
}
