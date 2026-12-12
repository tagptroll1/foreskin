//! Links between ports: an item going from where it is made to where it is used. Belts that
//! carry it are drawn later; a link only says that it goes.

use std::collections::HashMap;

use super::model::{BlockError, BlockId, LinkTarget, Marker, PlanLink, PortKind, PortRef};
use crate::geometry::TilePosition;
use crate::plan::model::Plan;

impl Plan {
    pub fn links(&self, surface: &str) -> &[PlanLink] {
        self.surfaces.get(surface).map_or(&[], |found| &found.links)
    }

    fn port_kind(&self, surface: &str, port: PortRef) -> Result<PortKind, BlockError> {
        let block = self.block(surface, port.block).ok_or(BlockError::Unknown)?;
        Ok(block.port(port.port).ok_or(BlockError::Unknown)?.kind)
    }

    fn port_flow(&self, surface: &str, port: PortRef) -> Result<super::model::Flow, BlockError> {
        let block = self.block(surface, port.block).ok_or(BlockError::Unknown)?;
        Ok(block.port(port.port).ok_or(BlockError::Unknown)?.flow.clone())
    }

    fn push_link(&mut self, surface: &str, link: PlanLink) -> Result<(), BlockError> {
        if self.links(surface).contains(&link) {
            return Err(BlockError::Duplicate);
        }
        self.surfaces.entry(surface.to_string()).or_default().links.push(link);
        Ok(())
    }

    /// Links an output port to an input port of another block carrying the same item. Either
    /// order of arguments is taken.
    pub fn link_ports(&mut self, surface: &str, a: PortRef, b: PortRef) -> Result<(), BlockError> {
        let (from, to) = match (self.port_kind(surface, a)?, self.port_kind(surface, b)?) {
            (PortKind::Output, PortKind::Input) => (a, b),
            (PortKind::Input, PortKind::Output) => (b, a),
            _ => return Err(BlockError::Direction),
        };
        if from.block == to.block {
            return Err(BlockError::SameBlock);
        }
        if self.port_flow(surface, from)? != self.port_flow(surface, to)? {
            return Err(BlockError::ItemMismatch);
        }
        self.push_link(
            surface,
            PlanLink {
                from,
                to: LinkTarget::Port(to),
            },
        )
    }

    /// Links a port to empty ground: an output to a sink there, an input to a source.
    pub fn link_ground(&mut self, surface: &str, port: PortRef, position: TilePosition) -> Result<(), BlockError> {
        let kind = self.port_kind(surface, port)?;
        let marker = Marker {
            flow: self.port_flow(surface, port)?,
            position,
        };
        let to = match kind {
            PortKind::Output => LinkTarget::Sink(marker),
            PortKind::Input => LinkTarget::Source(marker),
        };
        self.push_link(surface, PlanLink { from: port, to })
    }

    pub fn remove_link(&mut self, surface: &str, index: usize) -> bool {
        let Some(found) = self.surfaces.get_mut(surface) else {
            return false;
        };
        if index >= found.links.len() {
            return false;
        }
        found.links.remove(index);
        true
    }

    /// Drops every link that touches a block.
    pub(in crate::plan) fn drop_links_of(&mut self, block: BlockId) {
        let touches = |link: &PlanLink| {
            link.from.block == block || matches!(&link.to, LinkTarget::Port(port) if port.block == block)
        };
        for surface in self.surfaces.values_mut() {
            surface.links.retain(|link| !touches(link));
            surface.belt_ports.retain(|joined| joined.port.block != block);
        }
    }
}

/// The rate of every link, in the order given, from what each port makes (output) or wants
/// (input) per second: the smaller of what the output offers and the input takes, where a port
/// with several links shares its rate evenly among them.
pub fn link_rates(links: &[PlanLink], port_rate: impl Fn(PortRef) -> f64) -> Vec<f64> {
    let mut count: HashMap<PortRef, u32> = HashMap::new();
    for link in links {
        *count.entry(link.from).or_default() += 1;
        if let LinkTarget::Port(to) = link.to {
            *count.entry(to).or_default() += 1;
        }
    }
    let share = |port: PortRef| port_rate(port) / f64::from(count.get(&port).copied().unwrap_or(1).max(1));
    links
        .iter()
        .map(|link| match link.to {
            LinkTarget::Port(to) => share(link.from).min(share(to)),
            LinkTarget::Source(_) | LinkTarget::Sink(_) => share(link.from),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::model::{Flow, RecipeIo};
    use super::*;
    use crate::plan::testing::{at, map, new_entity};
    use crate::plan::{PlanId, Site};

    /// Two blocks: furnaces (ore -> plate) and assemblers (plate, gear-input -> gear).
    fn setup() -> (Plan, BlockId, BlockId) {
        let snapshot = map();
        let site = Site {
            surface: "nauvis",
            map: Some(&snapshot),
        };
        let mut plan = Plan::default();
        let mut machine = |name: &str, x: i32, recipe: &str| -> PlanId {
            let mut entry = new_entity(name, at(x, 0));
            entry.recipe = Some(recipe.into());
            plan.place(site, entry).unwrap()
        };
        let furnace = machine("stone-furnace", 0, "iron-plate");
        let assembler = machine("assembler", 8, "iron-gear-wheel");
        let smelt = RecipeIo {
            inputs: vec![Flow::item("iron-ore")],
            outputs: vec![Flow::item("iron-plate")],
        };
        let gears = RecipeIo {
            inputs: vec![Flow::item("iron-plate"), Flow::fluid("water")],
            outputs: vec![Flow::item("iron-gear-wheel")],
        };
        let a = plan.group("nauvis", &[furnace], "Stone furnace", &smelt).unwrap();
        let b = plan.group("nauvis", &[assembler], "Assembler", &gears).unwrap();
        (plan, a, b)
    }

    fn port(block: BlockId, port: u32) -> PortRef {
        PortRef { block, port }
    }

    #[test]
    fn links_join_an_output_to_an_input_of_the_same_item() {
        let (mut plan, smelter, maker) = setup();
        let (ore_in, plate_out) = (port(smelter, 0), port(smelter, 1));
        let (plate_in, water_in, gear_out) = (port(maker, 0), port(maker, 1), port(maker, 2));

        assert_eq!(
            plan.link_ports("nauvis", plate_out, water_in),
            Err(BlockError::ItemMismatch)
        );
        assert_eq!(plan.link_ports("nauvis", plate_out, ore_in), Err(BlockError::SameBlock));
        assert_eq!(
            plan.link_ports("nauvis", plate_in, water_in),
            Err(BlockError::Direction)
        );
        assert_eq!(
            plan.link_ports("nauvis", plate_out, port(maker, 9)),
            Err(BlockError::Unknown)
        );
        assert!(plan.links("nauvis").is_empty());

        // Dragged from the input end: stored output first.
        plan.link_ports("nauvis", plate_in, plate_out).unwrap();
        assert_eq!(
            plan.link_ports("nauvis", plate_out, plate_in),
            Err(BlockError::Duplicate)
        );
        plan.link_ground("nauvis", gear_out, at(20, 3)).unwrap();
        plan.link_ground("nauvis", ore_in, at(-5, 3)).unwrap();
        let kinds: Vec<_> = plan.links("nauvis").iter().map(|l| l.to.clone()).collect();
        assert_eq!(kinds[0], LinkTarget::Port(plate_in));
        assert!(matches!(&kinds[1], LinkTarget::Sink(m) if m.flow == Flow::item("iron-gear-wheel")));
        assert!(matches!(&kinds[2], LinkTarget::Source(m) if m.flow == Flow::item("iron-ore")));

        // Ungrouping takes its links along.
        plan.ungroup("nauvis", maker).unwrap();
        assert_eq!(plan.links("nauvis").len(), 1);
        assert!(plan.remove_link("nauvis", 0));
        assert!(!plan.remove_link("nauvis", 0));
    }

    #[test]
    fn a_link_carries_the_smaller_rate_and_shared_ports_split() {
        let (mut plan, smelter, maker) = setup();
        let (plate_out, plate_in) = (port(smelter, 1), port(maker, 0));
        plan.link_ports("nauvis", plate_out, plate_in).unwrap();
        plan.link_ground("nauvis", plate_out, at(0, 9)).unwrap();
        let rate = |p: PortRef| if p == plate_out { 1.875 } else { 1.0 };
        let rates = link_rates(plan.links("nauvis"), rate);
        // The output's 1.875 splits in two; the input wants only 1.
        assert_eq!(rates, [0.9375, 0.9375]);
        let alone = link_rates(&plan.links("nauvis")[..1], rate);
        assert_eq!(alone, [1.0]);
    }
}
