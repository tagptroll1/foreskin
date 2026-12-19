//! Turning what was picked into nodes (`ProductionGraphViewer.AddNewNode`: `ProcessNodeRequest`
//! and `FinalizeNodePosition`).

use foreskin_data::model::ItemId;
use foreskin_graph::nodes::{NodeDirection, NodeId, Point};
use foreskin_graph::quality::{ItemQualityPair, RecipeQualityPair};
use foreskin_graph::session::{Connect, Grid, NewNode, Session};

use crate::canvas::layout::{BadgeRows, NodeLayout, node_views};
use crate::canvas::style::Detail;

/// How nodes are measured and snapped.
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub grid: Grid,
    pub round_assemblers: bool,
    pub detail: Detail,
    /// Rows of belt and inserter badges on item tabs.
    pub badge_rows: BadgeRows,
}

/// A button or icon of a recipe chooser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Recipe(RecipeQualityPair),
    /// "Source".
    Source,
    /// "Output".
    Output,
    Passthrough,
    Spoil,
    Unspoil,
    Plant,
    Unplant,
}

/// What has several origins, one of which is to be chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginKind {
    Spoil,
    Plant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Added(NodeId),
    Origin(OriginKind, Vec<ItemId>),
    Nothing,
}

/// Where and how the next node goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// The item the chooser is for.
    pub item: Option<ItemQualityPair>,
    pub connect: Connect,
    pub location: Point,
    /// Used by nodes connected to another.
    pub direction: NodeDirection,
    /// A dragged link ends at the new node's item tabs.
    pub offset_to_tabs: bool,
    /// Width of the node added last: with Shift, the next one goes beside it.
    pub last_width: i32,
}

impl Placement {
    fn add(&mut self, session: &mut Session, new: NewNode, metrics: Metrics) -> Picked {
        match session.add_node(new, self.item, self.connect, self.location, self.direction) {
            Ok(id) => {
                self.place(session, id, metrics);
                Picked::Added(id)
            }
            Err(error) => {
                log::error!("{error}");
                Picked::Nothing
            }
        }
    }

    fn place(&mut self, session: &mut Session, id: NodeId, metrics: Metrics) {
        let views = node_views(session, metrics.round_assemblers, metrics.detail);
        let Some(view) = views.iter().find(|view| view.id == id) else {
            return;
        };
        let node = NodeLayout::with_badge_rows(view, metrics.badge_rows);

        let mut offset = self.last_width / 2;
        self.last_width = node.width;
        if offset > 0 {
            offset += node.width / 2;
            let mut aligned = metrics.grid.align(offset);
            if aligned < offset {
                aligned += metrics.grid.unit;
            }
            offset = aligned;
        }
        self.location.x += offset;

        let mut y = match self.connect {
            Connect::Consumer(_) if self.offset_to_tabs => -node.height / 2,
            Connect::Supplier(_) if self.offset_to_tabs => node.height / 2,
            _ => 0,
        };
        if self.direction == NodeDirection::Down {
            y = -y;
        }
        session.set_location(id, Point::new(self.location.x, self.location.y + y));
    }

    pub fn pick(&mut self, session: &mut Session, pick: Pick, metrics: Metrics) -> Picked {
        if let Pick::Recipe(recipe) = pick {
            return self.add(session, NewNode::Recipe(recipe), metrics);
        }
        let Some(pair) = self.item else {
            return Picked::Nothing;
        };
        let item = &session.data()[pair.item];
        let new = match pick {
            Pick::Recipe(_) => return Picked::Nothing,
            Pick::Source => NewNode::Supplier(pair),
            Pick::Output => NewNode::Consumer(pair),
            Pick::Passthrough => NewNode::Passthrough(pair),
            Pick::Spoil => match item.spoil_result {
                Some(output) => NewNode::Spoil { input: pair, output },
                None => return Picked::Nothing,
            },
            Pick::Plant => match item.plant_result {
                Some(process) => NewNode::Plant {
                    process,
                    quality: pair.quality,
                },
                None => return Picked::Nothing,
            },
            Pick::Unspoil | Pick::Unplant => {
                let (kind, origins) = if pick == Pick::Unspoil {
                    (OriginKind::Spoil, &item.spoil_origins)
                } else {
                    (OriginKind::Plant, &item.plant_origins)
                };
                let origins = origins.as_slice().to_vec();
                return match origins.as_slice() {
                    [] => Picked::Nothing,
                    &[only] => self.pick_origin(session, kind, ItemQualityPair::new(only, pair.quality), metrics),
                    _ => Picked::Origin(kind, origins),
                };
            }
        };
        self.add(session, new, metrics)
    }

    /// Adds the spoiling or growing of `origin` into the chooser's item.
    pub fn pick_origin(
        &mut self,
        session: &mut Session,
        kind: OriginKind,
        origin: ItemQualityPair,
        metrics: Metrics,
    ) -> Picked {
        let Some(pair) = self.item else {
            return Picked::Nothing;
        };
        let new = match kind {
            OriginKind::Spoil => NewNode::Spoil {
                input: origin,
                output: pair.item,
            },
            OriginKind::Plant => {
                let data = session.data();
                match data[origin.item].plant_result {
                    // Plants are always grown at the default quality.
                    Some(process) => NewNode::Plant {
                        process,
                        quality: data.default_quality(),
                    },
                    None => return Picked::Nothing,
                }
            }
        };
        self.add(session, new, metrics)
    }
}
