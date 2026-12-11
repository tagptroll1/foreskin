//! Ports: made from a recipe, placed on the ring of tiles around the block's members.

use super::model::{Block, BlockError, Port, PortKind, PortRef, RecipeIo};
use crate::geometry::{TilePosition, TileRect};
use crate::plan::model::Plan;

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
        Ok(())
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
    use crate::plan::testing::at;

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
