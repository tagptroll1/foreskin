//! Ports: made from a recipe, placed on the ring of tiles around the block's members.

use super::model::{Block, BlockError, BlockId, Port, PortKind, PortRef, RecipeIo};
use crate::geometry::{TilePosition, TileRect};
use crate::plan::model::{BeltPort, Plan, PlanId};

/// One input port per ingredient, then one output port per product.
pub fn generate_ports(io: &RecipeIo) -> Vec<Port> {
    let inputs = io.inputs.iter().map(|flow| (PortKind::Input, flow));
    let outputs = io.outputs.iter().map(|flow| (PortKind::Output, flow));
    inputs
        .chain(outputs)
        .map(|(kind, flow)| Port {
            kind,
            flow: flow.clone(),
            slot: None,
        })
        .collect()
}

/// The tiles just outside `bounds`, clockwise from the top left corner.
pub fn ring(bounds: TileRect) -> Vec<TilePosition> {
    let (left, top) = (bounds.min.x - 1, bounds.min.y - 1);
    let (right, bottom) = (bounds.max.x, bounds.max.y);
    let mut cells = Vec::new();
    cells.extend((left..=right).map(|x| TilePosition::new(x, top)));
    cells.extend((top + 1..=bottom).map(|y| TilePosition::new(right, y)));
    cells.extend((left..right).rev().map(|x| TilePosition::new(x, bottom)));
    cells.extend((top + 1..bottom).rev().map(|y| TilePosition::new(left, y)));
    cells
}

/// Where unplaced ports of a kind go: the west edge, then the top edge for inputs; the east
/// edge, then the bottom edge for outputs.
fn preferred(bounds: TileRect, kind: PortKind) -> Vec<TilePosition> {
    let (left, top) = (bounds.min.x - 1, bounds.min.y - 1);
    let (right, bottom) = (bounds.max.x, bounds.max.y);
    let rows = bounds.min.y..bounds.max.y;
    let columns = bounds.min.x..bounds.max.x;
    match kind {
        PortKind::Input => {
            let west = rows.map(|y| TilePosition::new(left, y));
            west.chain(columns.map(|x| TilePosition::new(x, top))).collect()
        }
        PortKind::Output => {
            let east = rows.map(|y| TilePosition::new(right, y));
            east.chain(columns.rev().map(|x| TilePosition::new(x, bottom)))
                .collect()
        }
    }
}

/// The tile of every port of the block, in port order.
pub fn port_tiles(block: &Block, bounds: TileRect) -> Vec<TilePosition> {
    let ring = ring(bounds);
    let count_of = |kind| block.ports.iter().filter(|port| port.kind == kind).count();
    let mut seen = [0usize; 2];
    block
        .ports
        .iter()
        .map(|port| {
            if let Some(slot) = port.slot
                && !ring.is_empty()
            {
                return ring[slot as usize % ring.len()];
            }
            let side = usize::from(port.kind == PortKind::Output);
            let edge = preferred(bounds, port.kind);
            let count = count_of(port.kind);
            // Centred on the edge when they all fit.
            let side_len = usize::try_from(bounds.max.y - bounds.min.y).unwrap_or(0);
            let first = if side_len > count { (side_len - count) / 2 } else { 0 };
            let at = first + seen[side];
            seen[side] += 1;
            if edge.is_empty() {
                ring[0]
            } else {
                edge[at % edge.len()]
            }
        })
        .collect()
}

impl Plan {
    /// Puts a port on a cell of the outline ring, or back at its default place.
    pub fn set_port_slot(&mut self, surface: &str, port: PortRef, slot: Option<u32>) -> Result<(), BlockError> {
        let found = self.surfaces.get_mut(surface).ok_or(BlockError::Unknown)?;
        let block = found.blocks.iter_mut().find(|block| block.id == port.block);
        let block = block.ok_or(BlockError::Unknown)?;
        let index = usize::try_from(port.port).map_err(|_| BlockError::Unknown)?;
        block.ports.get_mut(index).ok_or(BlockError::Unknown)?.slot = slot;
        // The whole block: a port given a slot shifts the default places of the ones after it.
        self.drop_parted_joins(surface, |joined| joined.port.block == port.block);
        Ok(())
    }

    /// The tile of a port of a block of the surface.
    pub fn port_tile(&self, surface: &str, port: PortRef) -> Option<TilePosition> {
        let block = self.block(surface, port.block)?;
        let bounds = self.block_bounds(surface, port.block)?;
        let index = usize::try_from(port.port).ok()?;
        port_tiles(block, bounds).get(index).copied()
    }

    /// The blocks that have any of these entries as a member.
    pub(in crate::plan) fn blocks_with(&self, surface: &str, ids: &[PlanId]) -> Vec<BlockId> {
        let blocks = self.blocks(surface).iter();
        let with = blocks.filter(|block| block.members.iter().any(|member| ids.contains(member)));
        with.map(|block| block.id).collect()
    }

    /// Drops those of the joins an edit touched whose belt is no longer on the port's tile, or
    /// the solver would go on feeding a loose belt.
    pub(in crate::plan) fn drop_parted_joins(&mut self, surface: &str, touched: impl Fn(&BeltPort) -> bool) {
        let joins = self
            .surfaces
            .get(surface)
            .into_iter()
            .flat_map(|found| &found.belt_ports);
        let parted: Vec<BeltPort> = joins
            .filter(|joined| touched(joined))
            .filter(|joined| {
                let belt = self.entity(surface, joined.belt).map(|belt| belt.position);
                self.port_tile(surface, joined.port) != belt
            })
            .copied()
            .collect();
        if let Some(found) = self.surfaces.get_mut(surface) {
            found.belt_ports.retain(|joined| !parted.contains(joined));
        }
    }
}

/// The ring cell nearest to a tile, to drop a dragged port on.
pub fn nearest_slot(bounds: TileRect, tile: TilePosition) -> u32 {
    let distance = |cell: &TilePosition| {
        let (dx, dy) = (i64::from(cell.x - tile.x), i64::from(cell.y - tile.y));
        dx * dx + dy * dy
    };
    let cells = ring(bounds);
    let nearest = cells.iter().enumerate().min_by_key(|(_, cell)| distance(cell));
    nearest.map_or(0, |(index, _)| index as u32)
}

#[cfg(test)]
mod tests {
    use super::super::model::Flow;
    use super::*;
    use crate::belts::{End, path_between};
    use crate::plan::testing::{at, map, new_entity};
    use crate::plan::{PlanDirection, PlanError, Site};
    use crate::snapshot::MapSnapshot;

    fn site(map: &MapSnapshot) -> Site<'_> {
        Site {
            surface: "nauvis",
            map: Some(map),
        }
    }

    /// Assemblers on these tiles as one block with these flows.
    fn assemblers(plan: &mut Plan, site: Site<'_>, spots: &[TilePosition], io: &RecipeIo) -> (Vec<PlanId>, BlockId) {
        let place = |&spot: &TilePosition| {
            let mut entry = new_entity("assembler", spot);
            entry.recipe = Some("gear".into());
            plan.place(site, entry).unwrap()
        };
        let ids: Vec<PlanId> = spots.iter().map(place).collect();
        let block = plan.group("nauvis", &ids, "Assembler", io).unwrap();
        (ids, block)
    }

    fn one_output() -> RecipeIo {
        RecipeIo {
            inputs: vec![],
            outputs: vec![Flow::item("gear")],
        }
    }

    /// A belt eastwards from an output port, or into an input port; the id of the joined piece.
    fn join(plan: &mut Plan, site: Site<'_>, port: PortRef, input: bool) -> PlanId {
        let tile = plan.port_tile("nauvis", port).unwrap();
        let (path, from, to) = if input {
            let start = End::free(at(tile.x - 3, tile.y));
            let path = path_between(start, End::port(tile, PlanDirection::East));
            (path, None, Some(port))
        } else {
            let end = End::free(at(tile.x + 3, tile.y));
            let path = path_between(End::port(tile, PlanDirection::West), end);
            (path, Some(port), None)
        };
        plan.place_belt_path(site, "belt", &path, from, to).unwrap();
        plan.belt_at("nauvis", tile, "belt").unwrap()
    }

    fn joins(plan: &Plan) -> Vec<BeltPort> {
        plan.surfaces["nauvis"].belt_ports.clone()
    }

    /// One assembler at 0,0 with a belt on its output port at 3,1.
    fn joined(plan: &mut Plan, site: Site<'_>) -> (PlanId, PlanId) {
        let (ids, block) = assemblers(plan, site, &[at(0, 0)], &one_output());
        let belt = join(plan, site, PortRef { block, port: 0 }, false);
        assert_eq!(joins(plan).len(), 1);
        (ids[0], belt)
    }

    #[test]
    fn a_join_goes_when_belt_or_machines_move_apart() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let (machine, belt) = joined(&mut plan, site);
        let mut moved = plan.clone();

        moved.move_by(site, &[belt], at(0, 3)).unwrap();
        assert!(joins(&moved).is_empty());

        plan.move_by(site, &[machine], at(0, 3)).unwrap();
        assert!(joins(&plan).is_empty());
    }

    #[test]
    fn a_join_stays_while_the_belt_is_on_the_port_tile() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let (machine, belt) = joined(&mut plan, site);
        let before = joins(&plan);

        plan.rotate(site, &[belt]).unwrap();
        plan.move_by(site, &[machine, belt], at(0, 3)).unwrap();
        assert_eq!(joins(&plan), before);
    }

    #[test]
    fn a_refused_move_keeps_the_join() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let (_, belt) = joined(&mut plan, site);
        let before = plan.clone();

        let refused = plan.move_by(site, &[belt], at(-1, 0));
        assert!(matches!(refused, Err(PlanError::Blocked { .. })));
        assert_eq!(plan, before);
    }

    #[test]
    fn moving_a_port_drops_only_its_join() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let io = RecipeIo {
            inputs: vec![Flow::item("iron-plate")],
            outputs: vec![Flow::item("gear")],
        };
        let (_, block) = assemblers(&mut plan, site, &[at(4, 0)], &io);
        let (into, out) = (PortRef { block, port: 0 }, PortRef { block, port: 1 });
        let fed = join(&mut plan, site, into, true);
        join(&mut plan, site, out, false);
        assert_eq!(joins(&plan).len(), 2);

        let bounds = plan.block_bounds("nauvis", block).unwrap();
        let slot = nearest_slot(bounds, at(5, 3));
        plan.set_port_slot("nauvis", out, Some(slot)).unwrap();
        assert_eq!(joins(&plan), [BeltPort { port: into, belt: fed }]);
    }

    #[test]
    fn moving_a_port_drops_the_join_of_a_port_it_shifts() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let (_, block) = assemblers(&mut plan, site, &[at(4, 0)], &io());
        let (first, second) = (PortRef { block, port: 0 }, PortRef { block, port: 1 });
        join(&mut plan, site, first, true);
        join(&mut plan, site, second, true);
        assert_eq!(joins(&plan).len(), 2);
        assert_eq!(plan.port_tile("nauvis", second), Some(at(3, 1)));

        let bounds = plan.block_bounds("nauvis", block).unwrap();
        let slot = nearest_slot(bounds, at(5, 3));
        plan.set_port_slot("nauvis", first, Some(slot)).unwrap();
        assert_eq!(plan.port_tile("nauvis", second), Some(at(3, 0)));
        assert!(joins(&plan).is_empty());
    }

    #[test]
    fn deleting_a_machine_that_shifts_the_port_drops_the_join() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let (ids, block) = assemblers(&mut plan, site, &[at(0, 0), at(0, 3)], &one_output());
        let port = PortRef { block, port: 0 };
        join(&mut plan, site, port, false);
        assert_eq!(plan.port_tile("nauvis", port), Some(at(3, 2)));

        plan.delete("nauvis", &[ids[1]]).unwrap();
        assert_eq!(plan.port_tile("nauvis", port), Some(at(3, 1)));
        assert!(joins(&plan).is_empty());
    }

    /// Two ingredients, one product.
    fn io() -> RecipeIo {
        RecipeIo {
            inputs: vec![Flow::item("iron-plate"), Flow::item("copper-plate")],
            outputs: vec![Flow::item("gear")],
        }
    }

    fn block(ports: Vec<Port>) -> Block {
        Block {
            id: super::super::model::BlockId(1),
            name: "x".into(),
            members: vec![],
            recipe: None,
            machine: None,
            graph_node: None,
            ports,
        }
    }

    #[test]
    fn one_port_per_ingredient_and_product() {
        let ports = generate_ports(&io());
        let kinds: Vec<_> = ports.iter().map(|p| (p.kind, p.flow.name.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (PortKind::Input, "iron-plate"),
                (PortKind::Input, "copper-plate"),
                (PortKind::Output, "gear")
            ]
        );
        assert!(ports.iter().all(|p| p.slot.is_none()));
    }

    #[test]
    fn defaults_inputs_west_outputs_east_and_dragging_moves_them() {
        // A 4 wide, 6 tall block at 10,10.
        let bounds = TileRect::new(at(10, 10), at(14, 16));
        let block = block(generate_ports(&io()));
        let tiles = port_tiles(&block, bounds);
        assert_eq!(tiles, [at(9, 12), at(9, 13), at(14, 12)]);

        let mut dragged = block.clone();
        let slot = nearest_slot(bounds, at(12, 17));
        dragged.ports[2].slot = Some(slot);
        assert_eq!(port_tiles(&dragged, bounds)[2], at(12, 16));
        assert_eq!(ring(bounds).len(), 2 * 6 + 2 * 8 - 4);
    }
}
