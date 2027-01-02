//! Blocks on the map: grouping what is selected, the tool that places a block from a graph
//! node, and dragging from a port to link it or (with Shift) to move it along the outline.

use std::collections::HashMap;

use foreskin_data::model::DataCache;
use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::inserter::HandSizes;
use foreskin_map::plan::block::{default_columns, grid, grid_size, nearest_slot, port_tiles};
use foreskin_map::plan::footprint::turned_size;
use foreskin_map::plan::{
    BlockId, GridSpec, LinkTarget, NewEntity, Plan, PlanDirection, PlanError, PlanId, PlanLink, PlannedEntity, PortRef,
    Site,
};
use foreskin_map::view::NameKind;

use super::{Drag, Edit, Planner, Tool};
use crate::map::graph_link::{NodePlacement, recipe_io};
use crate::map::hover::display_name;

/// What the graph says about the blocks, worked out by the app each frame: the rate of every
/// port and the note of a linked block whose machine count is off.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GraphInfo {
    pub rates: HashMap<BlockId, Vec<f64>>,
    pub mismatch: HashMap<BlockId, String>,
    /// The hand size settings, for the inserters' throughput.
    pub hands: HandSizes,
}

impl GraphInfo {
    pub fn rate(&self, port: PortRef) -> f64 {
        let rates = self.rates.get(&port.block);
        let rate = rates.and_then(|rates| rates.get(port.port as usize));
        rate.copied().unwrap_or(0.0)
    }
}

/// The tool that places a node's machines as a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockTool {
    pub placement: NodePlacement,
    pub columns: u32,
    pub gap: bool,
}

impl BlockTool {
    fn spec(&self) -> GridSpec {
        GridSpec {
            columns: self.columns,
            gap: self.gap,
        }
    }
}

/// The port whose tile holds the point.
pub(super) fn port_at(plan: &Plan, surface: &str, point: Position) -> Option<PortRef> {
    let tile = point.tile();
    for block in plan.blocks(surface) {
        let Some(bounds) = plan.block_bounds(surface, block.id) else {
            continue;
        };
        let tiles = port_tiles(block, bounds);
        if let Some(index) = tiles.iter().position(|&at| at == tile) {
            return Some(PortRef {
                block: block.id,
                port: index as u32,
            });
        }
    }
    None
}

/// The tile of a port of a block of the surface.
pub(super) fn port_tile(plan: &Plan, surface: &str, port: PortRef) -> Option<TilePosition> {
    let block = plan.block(surface, port.block)?;
    let bounds = plan.block_bounds(surface, port.block)?;
    port_tiles(block, bounds).get(port.port as usize).copied()
}

/// The tiles a link goes between, from the port to the other end.
pub(super) fn link_tiles(plan: &Plan, surface: &str, link: &PlanLink) -> Option<(TilePosition, TilePosition)> {
    let from = port_tile(plan, surface, link.from)?;
    let to = match &link.to {
        LinkTarget::Port(port) => port_tile(plan, surface, *port)?,
        LinkTarget::Sink(marker) | LinkTarget::Source(marker) => marker.position,
    };
    Some((from, to))
}

/// The link whose end marker or middle is on the tile of the point.
pub(super) fn link_index_at(plan: &Plan, surface: &str, point: Position) -> Option<usize> {
    let tile = point.tile();
    let hit = |link: &PlanLink| {
        let Some((from, to)) = link_tiles(plan, surface, link) else {
            return false;
        };
        let middle = TilePosition::new((from.x + to.x) / 2, (from.y + to.y) / 2);
        to == tile || middle == tile
    };
    plan.links(surface).iter().position(hit)
}

impl Planner {
    pub fn set_info(&mut self, info: GraphInfo) {
        self.info = info;
    }

    /// The inserter hand size settings.
    pub fn hands(&self) -> HandSizes {
        self.info.hands
    }

    /// Takes up the tool that places the machines of a graph node.
    pub fn arm_block(&mut self, placement: NodePlacement) {
        let columns = default_columns(placement.count);
        self.tool = Tool::PlaceBlock(Box::new(BlockTool {
            placement,
            columns,
            gap: false,
        }));
        self.selection.clear();
        self.drag = None;
        self.status = None;
    }

    /// The blocks the selected machines are in.
    pub(super) fn selected_blocks(&self, plan: &Plan) -> Vec<BlockId> {
        let mut blocks = Vec::new();
        for &id in &self.selection {
            if let Some(block) = plan.block_of(&self.surface, id)
                && !blocks.contains(&block)
            {
                blocks.push(block);
            }
        }
        blocks
    }

    /// Ctrl+G: the selected machines become a block.
    pub fn group(&mut self, edit: &mut Edit<'_>, data: Option<&DataCache>) -> bool {
        let selected = self.selection.clone();
        let first = selected.first().and_then(|&id| edit.plan.entity(&self.surface, id));
        let kind = first.map(|entity| (entity.name.clone(), entity.recipe.clone()));
        let (machine, recipe) = kind.unzip();
        let recipe = recipe.flatten();
        let io = recipe.and_then(|recipe| recipe_io(data?, &recipe)).unwrap_or_default();
        let machine = machine.unwrap_or_default();
        let name = data.and_then(|data| display_name(data, NameKind::Entity, &machine));
        let name = name.unwrap_or(machine);
        let result = edit.apply(|plan, site| Ok(plan.group(site.surface, &selected, &name, &io)?));
        self.report(result).is_some()
    }

    /// Ctrl+Shift+G: the blocks of the selection are machines again.
    pub fn ungroup(&mut self, edit: &mut Edit<'_>) -> bool {
        let blocks = self.selected_blocks(edit.plan);
        let mut changed = false;
        for id in blocks {
            let result = edit.apply(|plan, site| Ok(plan.ungroup(site.surface, id)?));
            changed |= self.report(result).is_some();
        }
        changed
    }

    /// Plus, minus and G while a block is in hand.
    pub(super) fn tune_block(&mut self, plus: bool, minus: bool, gap: bool) {
        let Tool::PlaceBlock(tool) = &mut self.tool else {
            return;
        };
        if plus {
            tool.columns = (tool.columns + 1).min(tool.placement.count.max(1));
        }
        if minus {
            tool.columns = tool.columns.saturating_sub(1).max(1);
        }
        if gap {
            tool.gap = !tool.gap;
        }
    }

    /// The machines of the block tool with the grid centred on `point`.
    fn block_entries(&self, site: Site<'_>, point: Position) -> Option<Vec<NewEntity>> {
        let Tool::PlaceBlock(tool) = &self.tool else {
            return None;
        };
        let mut first = NewEntity::at(site, &tool.placement.machine, point, PlanDirection::North)?;
        first.recipe = Some(tool.placement.recipe.clone());
        let size = turned_size(first.size, first.direction);
        let (width, height) = grid_size(tool.placement.count, tool.spec(), size);
        first.position.x -= (width.saturating_sub(size.0) / 2) as i32;
        first.position.y -= (height.saturating_sub(size.1) / 2) as i32;
        let offsets = grid(tool.placement.count, tool.spec(), size);
        let at = |offset: &TilePosition| NewEntity {
            position: TilePosition::new(first.position.x + offset.x, first.position.y + offset.y),
            ..first.clone()
        };
        Some(offsets.iter().map(at).collect())
    }

    /// What the block tool would put at `point`, and whether it may stand there.
    pub(super) fn block_ghost(
        &self,
        plan: &Plan,
        site: Site<'_>,
        point: Position,
    ) -> Option<(Vec<PlannedEntity>, bool)> {
        let entries = self.block_entries(site, point)?;
        let ids = (0..).map(PlanId);
        let pairs = entries.iter().zip(ids);
        let ghosts: Vec<PlannedEntity> = pairs.map(|(entry, id)| entry.planned(id)).collect();
        let free = site.check(plan, &ghosts, &[]).is_ok();
        Some((ghosts, free))
    }

    /// A click with the block tool: the block is placed, tied to its node.
    pub(super) fn place_block_at(&mut self, edit: &mut Edit<'_>, point: Position) -> bool {
        let Tool::PlaceBlock(tool) = &self.tool else {
            return false;
        };
        let Some(entries) = self.block_entries(edit.site, point) else {
            return false;
        };
        let Some(machine) = entries.first().cloned() else {
            return false;
        };
        let (placement, spec) = (tool.placement.clone(), tool.spec());
        // The first machine is the grid's top left; the grid is laid out from it.
        let result = edit.apply(|plan, site| {
            let label = &placement.machine_label;
            let id = plan.place_block(site, &machine, placement.count, spec, label, &placement.io)?;
            // Only once placed: a refused click must leave the older block tied to the node.
            plan.unlink_node(placement.node);
            plan.set_graph_node(site.surface, id, Some(placement.node))?;
            Ok::<BlockId, PlanError>(id)
        });
        let Some(block) = self.report(result) else {
            return false;
        };
        self.tool = Tool::Select;
        let placed = edit.plan.block(&self.surface, block);
        self.selection = placed.map(|block| block.members.clone()).unwrap_or_default();
        true
    }

    /// A drag that starts on a port: a link, or with Shift the port moving along the outline.
    pub(super) fn press_port(&mut self, port: PortRef, shift: bool, point: Position) {
        self.status = None;
        self.drag = Some(if shift {
            Drag::Port { port, to: point }
        } else {
            Drag::Link { from: port, to: point }
        });
    }

    /// A link drag ends: on a port of another block, else on the ground.
    pub(super) fn finish_link(&mut self, edit: &mut Edit<'_>, from: PortRef, point: Position) -> bool {
        let target = port_at(edit.plan, edit.site.surface, point);
        let result = edit.apply(|plan, site| match target {
            Some(to) if to == from => Ok(false),
            Some(to) => {
                let linked = plan.link_ports(site.surface, from, to);
                linked.map(|()| true).map_err(PlanError::from)
            }
            None => {
                let linked = plan.link_ground(site.surface, from, point.tile());
                linked.map(|()| true).map_err(PlanError::from)
            }
        });
        self.report(result).unwrap_or(false)
    }

    /// A port drag ends: it sits at the outline cell nearest to the pointer.
    pub(super) fn finish_port_move(&mut self, edit: &mut Edit<'_>, port: PortRef, point: Position) -> bool {
        let Some(bounds) = edit.plan.block_bounds(edit.site.surface, port.block) else {
            return false;
        };
        let slot = nearest_slot(bounds, point.tile());
        let result = edit.apply(|plan, site| Ok(plan.set_port_slot(site.surface, port, Some(slot))?));
        self.report(result).is_some()
    }

    /// Delete with no selection removes the link whose marker or middle is under the pointer.
    pub(super) fn delete_link_at(&mut self, edit: &mut Edit<'_>, point: Position) -> bool {
        let surface = edit.site.surface;
        let tile = point.tile();
        let hit = |link: &PlanLink| {
            let Some((from, to)) = link_tiles(edit.plan, surface, link) else {
                return false;
            };
            let middle = TilePosition::new((from.x + to.x) / 2, (from.y + to.y) / 2);
            to == tile || middle == tile
        };
        let Some(index) = edit.plan.links(surface).iter().position(hit) else {
            return false;
        };
        edit.apply(|plan, site| Ok::<bool, PlanError>(plan.remove_link(site.surface, index)))
            .unwrap_or(false)
    }
}
