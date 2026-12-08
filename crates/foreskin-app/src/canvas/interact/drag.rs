//! The link dragged from an item tab (`DraggedLinkElement`).

use std::collections::BTreeSet;

use eframe::egui::Pos2;
use foreskin_data::model::FRange;
use foreskin_graph::links::{LinkType, is_possible_connection, temperature_range};
use foreskin_graph::nodes::{NodeDirection, NodeId, NodeKind, Point};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::{Connect, NewNode, Session, linked_direction};

use super::ChooserRequest;
use crate::canvas::layout::{NodeLayout, node_at};

/// Half the height of a passthrough node.
const PASSTHROUGH_HALF_HEIGHT: i32 = 48;

/// One line to draw: its ends and the directions at them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragLine {
    pub item: ItemQualityPair,
    pub supplier: Point,
    pub consumer: Point,
    pub supplier_direction: NodeDirection,
    pub consumer_direction: NodeDirection,
}

/// What letting go did.
#[derive(Debug, Clone, PartialEq)]
pub enum Dropped {
    /// The two ends were linked.
    Linked,
    /// The multi-passthrough bus: these nodes are the new selection.
    Bus(Vec<NodeId>),
    /// Ctrl over empty space: one passthrough node.
    Passthrough(NodeId),
    /// A recipe chooser is wanted.
    Choose(ChooserRequest),
    /// The origin or item is gone.
    Nothing,
}

/// The settings the drag depends on.
#[derive(Debug, Clone, Copy)]
pub struct DragSettings {
    pub smart_direction: bool,
    /// The icon view joins node centres instead of tabs.
    pub icons_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDrag {
    pub origin: NodeId,
    /// The side of the tab dragged from.
    pub side: LinkType,
    pub item: ItemQualityPair,
    /// The node that would be linked.
    pub target: Option<NodeId>,
    /// Where the loose end is.
    pub end: Point,
    /// The other passthrough nodes of a bus.
    pub bus: Vec<NodeId>,
}

fn flipped(direction: NodeDirection) -> NodeDirection {
    match direction {
        NodeDirection::Up => NodeDirection::Down,
        NodeDirection::Down => NodeDirection::Up,
    }
}

fn find(layouts: &[NodeLayout], id: NodeId) -> Option<&NodeLayout> {
    layouts.iter().find(|node| node.id == id)
}

fn passthrough_item(session: &Session, id: NodeId) -> Option<ItemQualityPair> {
    match session.graph().node(id)?.kind() {
        NodeKind::Passthrough(node) => Some(node.item()),
        _ => None,
    }
}

impl LinkDrag {
    pub fn new(origin: NodeId, side: LinkType, item: ItemQualityPair, end: Point) -> Self {
        Self {
            origin,
            side,
            item,
            target: None,
            end,
            bus: Vec::new(),
        }
    }

    fn ends(&self, other: NodeId) -> (NodeId, NodeId) {
        match self.side {
            LinkType::Input => (other, self.origin),
            LinkType::Output => (self.origin, other),
        }
    }

    /// The pointer moved to `point`: a node that can take the other end is held on to until
    /// the pointer is over no node at all.
    pub fn hover(&mut self, session: &Session, layouts: &[NodeLayout], point: Point) {
        let Some(under) = node_at(layouts, point) else {
            self.target = None;
            return;
        };
        let takes = session.graph().node(under.id).is_some_and(|node| match self.side {
            LinkType::Input => node.outputs().contains(&self.item),
            LinkType::Output => node.inputs().contains(&self.item),
        });
        if takes {
            self.target = Some(under.id);
        }
        // The temperatures have to fit as well.
        if let Some(target) = self.target {
            let (supplier, consumer) = self.ends(target);
            if !is_possible_connection(session.data(), session.graph(), self.item, supplier, consumer) {
                self.target = None;
            }
        }
        if self.target.is_some() {
            self.bus.clear();
        }
    }

    /// Run every frame: Ctrl on a selection of passthrough nodes makes a bus of them, letting
    /// go of it drops the bus; `end` follows the pointer.
    pub fn update(&mut self, session: &Session, ctrl: bool, selected: &BTreeSet<NodeId>, end: Point) {
        self.end = end;
        if self.target.is_some() {
            return;
        }
        let all_passthrough = || selected.iter().all(|&id| passthrough_item(session, id).is_some());
        if !ctrl {
            self.bus.clear();
        } else if self.bus.is_empty() && selected.len() > 1 && selected.contains(&self.origin) && all_passthrough() {
            self.bus = selected.iter().copied().filter(|&id| id != self.origin).collect();
        }
    }

    /// The supplier and consumer directions of the line from `anchor` to `end`.
    fn directions_from(
        &self,
        anchor: &NodeLayout,
        item: ItemQualityPair,
        end: Point,
        default: NodeDirection,
        settings: DragSettings,
    ) -> (NodeDirection, NodeDirection) {
        let own = anchor.direction;
        let from = self.anchor_point(anchor, item, settings);
        // Whether the loose end lies on the far side of the tab, so the line has to turn.
        let turn = match (self.side, own) {
            (LinkType::Input, NodeDirection::Up) | (LinkType::Output, NodeDirection::Down) => from.y > end.y,
            _ => from.y < end.y,
        };
        let loose = match (settings.smart_direction, turn) {
            (false, _) => default,
            (true, true) => flipped(own),
            (true, false) => own,
        };
        match self.side {
            LinkType::Input => (loose, own),
            LinkType::Output => (own, loose),
        }
    }

    fn anchor_point(&self, node: &NodeLayout, item: ItemQualityPair, settings: DragSettings) -> Point {
        match node.tab(self.side, item) {
            Some(tab) if !settings.icons_only => tab.connection_point(node.direction),
            _ => node.center,
        }
    }

    /// The directions of the main line.
    fn directions(
        &self,
        session: &Session,
        layouts: &[NodeLayout],
        settings: DragSettings,
    ) -> Option<(NodeDirection, NodeDirection)> {
        let origin = find(layouts, self.origin)?;
        if let Some(target) = self.target.and_then(|id| find(layouts, id)) {
            return Some(match self.side {
                LinkType::Input => (target.direction, origin.direction),
                LinkType::Output => (origin.direction, target.direction),
            });
        }
        let default = session.graph().default_node_direction;
        Some(self.directions_from(origin, self.item, self.end, default, settings))
    }

    /// The lines to draw: the dragged one, then those of the bus.
    pub fn lines(&self, session: &Session, layouts: &[NodeLayout], settings: DragSettings) -> Vec<DragLine> {
        let Some(origin) = find(layouts, self.origin) else {
            return Vec::new();
        };
        let Some(directions) = self.directions(session, layouts, settings) else {
            return Vec::new();
        };
        let line = |node: &NodeLayout, item, other: Point, (up, down): (NodeDirection, NodeDirection)| {
            let anchor = self.anchor_point(node, item, settings);
            let (supplier, consumer) = match self.side {
                LinkType::Input => (other, anchor),
                LinkType::Output => (anchor, other),
            };
            DragLine {
                item,
                supplier,
                consumer,
                supplier_direction: up,
                consumer_direction: down,
            }
        };
        let end = match self.target.and_then(|id| find(layouts, id)) {
            Some(target) => match target.tab(opposite(self.side), self.item) {
                Some(tab) if !settings.icons_only => tab.connection_point(target.direction),
                _ => target.center,
            },
            None => self.end,
        };
        let mut lines = vec![line(origin, self.item, end, directions)];
        for node in self.bus.iter().filter_map(|&id| find(layouts, id)) {
            let Some(item) = passthrough_item(session, node.id) else {
                continue;
            };
            let end = Point::new(
                node.center.x + self.end.x - origin.center.x,
                node.center.y + self.end.y - origin.center.y,
            );
            // A bus line follows the main one, turned at its own node if that faces the
            // other way.
            let (up, down) = directions;
            let turned = match self.side {
                LinkType::Input if down == node.direction => (up, down),
                LinkType::Input => (flipped(up), node.direction),
                LinkType::Output if up == node.direction => (up, down),
                LinkType::Output => (node.direction, flipped(down)),
            };
            lines.push(line(node, item, end, turned));
        }
        lines
    }

    /// The button was let go.
    #[allow(clippy::too_many_arguments)]
    pub fn release(
        &self,
        session: &mut Session,
        layouts: &[NodeLayout],
        settings: DragSettings,
        grid: foreskin_graph::session::Grid,
        ctrl: bool,
        selected: &BTreeSet<NodeId>,
        screen: Pos2,
    ) -> Dropped {
        let Some(origin) = find(layouts, self.origin) else {
            return Dropped::Nothing;
        };
        if let Some(target) = self.target {
            let (supplier, consumer) = self.ends(target);
            // The link was checked while hovering; an error leaves the graph as it was.
            return match session.create_link(supplier, consumer, self.item) {
                Ok(_) => Dropped::Linked,
                Err(error) => {
                    log::error!("{error}");
                    Dropped::Nothing
                }
            };
        }
        let u_shaped = self
            .directions(session, layouts, settings)
            .is_some_and(|(up, down)| up != down);
        if !self.bus.is_empty() {
            let ids: Vec<NodeId> = selected.iter().copied().collect();
            let offset = Point::new(self.end.x - origin.center.x, self.end.y - origin.center.y);
            let smart = settings.smart_direction;
            let added = session.add_passthrough_nodes(&ids, self.side, offset, smart, Some(u_shaped));
            return match added {
                Ok(added) => Dropped::Bus(added),
                Err(error) => {
                    log::error!("{error}");
                    Dropped::Nothing
                }
            };
        }

        let location = grid.align_point(self.end);
        let direction = linked_direction(
            session.graph().default_node_direction,
            origin.direction,
            settings.smart_direction,
            Some(u_shaped),
        );
        let connect = match self.side {
            LinkType::Input => Connect::Supplier(self.origin),
            LinkType::Output => Connect::Consumer(self.origin),
        };
        if ctrl {
            let mut offset = match connect {
                Connect::Consumer(_) => -PASSTHROUGH_HALF_HEIGHT,
                _ => PASSTHROUGH_HALF_HEIGHT,
            };
            if direction == NodeDirection::Down {
                offset = -offset;
            }
            let at = Point::new(location.x, location.y + offset);
            return match session.add_node(NewNode::Passthrough(self.item), Some(self.item), connect, at, direction) {
                Ok(id) => Dropped::Passthrough(id),
                Err(error) => {
                    log::error!("{error}");
                    Dropped::Nothing
                }
            };
        }

        let data = session.data();
        let fluid = data[self.item.item].fluid.as_ref();
        let temperature = if fluid.is_some_and(|f| f.is_temperature_dependent) {
            // A new consumer takes what comes down to the origin, a new supplier makes what
            // the nodes above it accept.
            temperature_range(
                data,
                session.graph(),
                Some(self.item.item),
                Some(self.origin),
                self.side,
                true,
            )
        } else {
            FRange {
                min: 0.0,
                max: 0.0,
                ignore: true,
            }
        };
        Dropped::Choose(ChooserRequest::Recipe {
            screen,
            location,
            item: Some(self.item),
            temperature,
            connect,
            direction,
            offset_to_tabs: true,
        })
    }
}

fn opposite(side: LinkType) -> LinkType {
    match side {
        LinkType::Input => LinkType::Output,
        LinkType::Output => LinkType::Input,
    }
}
