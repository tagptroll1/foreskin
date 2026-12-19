//! How much of the graph is drawn: the level of detail, and the simple and icon views
//! (`ProductionGraphViewer.{LOD, NodeDrawingStyle, Paint, IconsDrawSize}`).

use foreskin_graph::graph::Bounds;

use super::layout::{BadgeRows, NodeLayout};

/// Zoomed out further than this, nodes are drawn without their insides.
const SIMPLE_VIEW_SCALE: f32 = 0.2;
/// The largest icon of the icon view, in graph units.
const MAX_ICON_SIZE: i32 = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// Only names.
    Low,
    /// Assemblers, beacons, modules and building counts.
    Medium,
    /// Also the assembler percentages and the total beacons.
    High,
}

impl Detail {
    /// From the `LevelOfDetail` setting.
    pub fn from_setting(value: i32) -> Self {
        match value {
            0 => Self::Low,
            2 => Self::High,
            _ => Self::Medium,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Regular,
    /// `PrintStyle`, of exported images: regular without the passthrough circles.
    Print,
    /// Frames, tabs and links only.
    Simple,
    /// One icon per node, `size` graph units wide.
    IconsOnly {
        size: i32,
    },
}

impl Style {
    /// Whether nodes show their texts and icons.
    pub fn detailed(self) -> bool {
        matches!(self, Self::Regular | Self::Print)
    }
}

/// Whether the node counts as on screen; item tabs stick out above and below it.
fn visible(node: &NodeLayout, zone: Bounds) -> bool {
    let x = zone.x - node.center.x;
    let y = zone.y - node.center.y;
    let (half_width, half_height) = (node.width / 2, node.height / 2);
    half_width > x && -half_width < x + zone.width && half_height > y - 30 && -half_height < y + zone.height + 30
}

/// The size of the icon view's icons: `setting` screen pixels, but at most 96 graph units.
pub fn icon_size(setting: i32, scale: f32) -> i32 {
    if f64::from(scale) > f64::from(setting) / f64::from(MAX_ICON_SIZE) {
        MAX_ICON_SIZE
    } else {
        (setting as f32 / scale) as i32
    }
}

pub fn style(
    nodes: &[NodeLayout],
    zone: Bounds,
    scale: f32,
    icons_only: bool,
    icons_size: i32,
    node_limit: i32,
) -> Style {
    if icons_only {
        return Style::IconsOnly {
            size: icon_size(icons_size, scale),
        };
    }
    let shown = nodes.iter().filter(|node| visible(node, zone)).count();
    if i64::try_from(shown).unwrap_or(i64::MAX) > i64::from(node_limit) || scale < SIMPLE_VIEW_SCALE {
        Style::Simple
    } else {
        Style::Regular
    }
}

/// What decides the style and the room for badges on tabs.
#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutOptions {
    /// Rows of belt and inserter badges on each tab; a tab's own choices may add to them.
    pub badge_rows: BadgeRows,
    pub icons_only: bool,
    pub icons_size: i32,
    pub node_limit: i32,
}

/// The layouts of `nodes` and the style they are drawn in. Badges only take room in a detailed
/// style; the drawing and the mouse handling both use this, so they agree.
pub fn layouts_and_style(
    nodes: &[foreskin_graph::session::NodeView],
    zone: Bounds,
    scale: f32,
    options: LayoutOptions,
) -> (Vec<NodeLayout>, Style) {
    let with_badges: Vec<NodeLayout> = nodes
        .iter()
        .map(|node| NodeLayout::with_badge_rows(node, options.badge_rows))
        .collect();
    let found = style(
        &with_badges,
        zone,
        scale,
        options.icons_only,
        options.icons_size,
        options.node_limit,
    );
    if found.detailed() {
        (with_badges, found)
    } else {
        (nodes.iter().map(NodeLayout::new).collect(), found)
    }
}

#[cfg(test)]
mod tests {
    use foreskin_graph::nodes::{NodeDirection, NodeId, Point};

    use super::*;
    use crate::canvas::layout::rect;

    fn node(x: i32) -> NodeLayout {
        NodeLayout {
            id: NodeId(x),
            center: Point::new(x, 0),
            width: 144,
            height: 144,
            direction: NodeDirection::Up,
            inputs: Vec::new(),
            outputs: Vec::new(),
            notice: false,
        }
    }

    #[test]
    fn levels_of_detail_follow_the_setting() {
        assert_eq!(Detail::from_setting(0), Detail::Low);
        assert_eq!(Detail::from_setting(1), Detail::Medium);
        assert_eq!(Detail::from_setting(2), Detail::High);
    }

    #[test]
    fn simple_view_when_zoomed_out_or_crowded() {
        let nodes = [node(0), node(200), node(5000)];
        let zone = rect(-500, -500, 1000, 1000);
        let pick = |scale, limit| style(&nodes, zone, scale, false, 24, limit);
        // The third node is off screen, so two are counted.
        assert_eq!(pick(1.0, 2), Style::Regular);
        assert_eq!(pick(1.0, 1), Style::Simple);
        assert_eq!(pick(0.2, 300), Style::Regular);
        assert_eq!(pick(0.19, 300), Style::Simple);
    }

    #[test]
    fn icon_view_wins_over_the_simple_view() {
        let zone = rect(-500, -500, 1000, 1000);
        assert_eq!(
            style(&[node(0)], zone, 0.125, true, 24, 0),
            Style::IconsOnly { size: 192 }
        );
        assert_eq!(icon_size(24, 1.0), 96);
        assert_eq!(icon_size(24, 0.25), 96);
    }
}
