//! Making and breaking blocks, and keeping them true when their members go.

use super::layout::{GridSpec, grid};
use super::model::{Block, BlockError, BlockId, RecipeIo};
use super::ports::generate_ports;
use crate::geometry::{TilePosition, TileRect};
use crate::plan::commands::NewEntity;
use crate::plan::model::{Plan, PlanId, PlannedEntity};
use crate::plan::rules::{PlanError, Site};

impl Plan {
    pub fn blocks(&self, surface: &str) -> &[Block] {
        self.surfaces.get(surface).map_or(&[], |found| &found.blocks)
    }

    pub fn block(&self, surface: &str, id: BlockId) -> Option<&Block> {
        self.blocks(surface).iter().find(|block| block.id == id)
    }

    /// The block a planned machine belongs to.
    pub fn block_of(&self, surface: &str, member: PlanId) -> Option<BlockId> {
        let blocks = self.blocks(surface);
        let found = blocks.iter().find(|block| block.members.contains(&member));
        found.map(|block| block.id)
    }

    /// The tiles the members of a block cover together.
    pub fn block_bounds(&self, surface: &str, id: BlockId) -> Option<TileRect> {
        let block = self.block(surface, id)?;
        let mut bounds: Option<TileRect> = None;
        for &member in &block.members {
            let rect = self.entity(surface, member)?.footprint().rect();
            bounds = Some(match bounds {
                None => rect,
                Some(old) => TileRect::new(
                    TilePosition::new(old.min.x.min(rect.min.x), old.min.y.min(rect.min.y)),
                    TilePosition::new(old.max.x.max(rect.max.x), old.max.y.max(rect.max.y)),
                ),
            });
        }
        bounds
    }

    /// An id no block of any surface has.
    fn next_block_id(&self) -> BlockId {
        let ids = self.surfaces.values().flat_map(|surface| &surface.blocks);
        let highest = ids.map(|block| block.id.0).max();
        BlockId(highest.map_or(1, |max| max.saturating_add(1)))
    }

    /// Groups planned machines of one kind with one recipe into a block with the ports of
    /// that recipe. `name` is how the machine is called to the user.
    pub fn group(&mut self, surface: &str, ids: &[PlanId], name: &str, io: &RecipeIo) -> Result<BlockId, BlockError> {
        let entities = self.entities(surface).iter();
        let chosen: Vec<&PlannedEntity> = entities.filter(|e| ids.contains(&e.id)).collect();
        if chosen.len() != ids.len() || chosen.is_empty() {
            return Err(if chosen.is_empty() {
                BlockError::NotOneKind
            } else {
                BlockError::Unknown
            });
        }
        let first = chosen[0];
        let same = |entity: &&PlannedEntity| entity.name == first.name && entity.recipe == first.recipe;
        if first.recipe.is_none() || !chosen.iter().all(same) {
            return Err(BlockError::NotOneKind);
        }
        if chosen.iter().any(|entity| self.block_of(surface, entity.id).is_some()) {
            return Err(BlockError::Taken);
        }
        let block = Block {
            id: self.next_block_id(),
            name: name.to_string(),
            members: chosen.iter().map(|entity| entity.id).collect(),
            recipe: first.recipe.clone(),
            machine: Some(first.name.clone()),
            graph_node: None,
            ports: generate_ports(io),
        };
        let id = block.id;
        self.surfaces.entry(surface.to_string()).or_default().blocks.push(block);
        Ok(id)
    }

    /// Dissolves a block and the links on its ports; the machines stay.
    pub fn ungroup(&mut self, surface: &str, id: BlockId) -> Result<(), BlockError> {
        let found = self.surfaces.get_mut(surface).ok_or(BlockError::Unknown)?;
        let before = found.blocks.len();
        found.blocks.retain(|block| block.id != id);
        if found.blocks.len() == before {
            return Err(BlockError::Unknown);
        }
        self.drop_links_of(id);
        Ok(())
    }

    /// Ties a block to a graph node, or cuts the tie.
    pub fn set_graph_node(&mut self, surface: &str, id: BlockId, node: Option<u32>) -> Result<(), BlockError> {
        let found = self.surfaces.get_mut(surface).ok_or(BlockError::Unknown)?;
        let block = found.blocks.iter_mut().find(|block| block.id == id);
        block.ok_or(BlockError::Unknown)?.graph_node = node;
        Ok(())
    }

    /// The graph node was deleted: its blocks keep their machines but lose the tie. How many
    /// blocks that was.
    pub fn unlink_node(&mut self, node: u32) -> usize {
        let blocks = self.surfaces.values_mut().flat_map(|surface| &mut surface.blocks);
        let mut cut = 0;
        for block in blocks.filter(|block| block.graph_node == Some(node)) {
            block.graph_node = None;
            cut += 1;
        }
        cut
    }

    /// Where a graph node is placed, if it is.
    pub fn block_for_node(&self, node: u32) -> Option<(&str, &Block)> {
        for (name, surface) in &self.surfaces {
            let found = surface.blocks.iter().find(|block| block.graph_node == Some(node));
            if let Some(block) = found {
                return Some((name.as_str(), block));
            }
        }
        None
    }

    /// Places machines in a grid and groups them, all or none.
    pub fn place_block(
        &mut self,
        site: Site<'_>,
        machine: &NewEntity,
        count: u32,
        spec: GridSpec,
        name: &str,
        io: &RecipeIo,
    ) -> Result<BlockId, PlanError> {
        let size = crate::plan::footprint::turned_size(machine.size, machine.direction);
        let offsets = grid(count, spec, size);
        let at = |offset: &TilePosition| {
            let x = machine.position.x.saturating_add(offset.x);
            let y = machine.position.y.saturating_add(offset.y);
            NewEntity {
                position: TilePosition::new(x, y),
                ..machine.clone()
            }
        };
        let entries: Vec<NewEntity> = offsets.iter().map(at).collect();
        let before = self.clone();
        let result = self
            .add(site, &entries)
            .and_then(|ids| Ok(self.group(site.surface, &ids, name, io)?));
        if result.is_err() {
            *self = before;
        }
        result
    }

    /// Takes machines out of their blocks; a block left empty goes, with its links.
    pub(in crate::plan) fn forget_members(&mut self, surface: &str, ids: &[PlanId]) {
        let Some(found) = self.surfaces.get_mut(surface) else {
            return;
        };
        for block in &mut found.blocks {
            block.members.retain(|member| !ids.contains(member));
        }
        let empty = found.blocks.iter().filter(|block| block.members.is_empty());
        let gone: Vec<BlockId> = empty.map(|block| block.id).collect();
        found.blocks.retain(|block| !block.members.is_empty());
        for id in gone {
            self.drop_links_of(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{Flow, PortRef};
    use super::*;
    use crate::plan::testing::{at, map, new_entity};

    fn io() -> RecipeIo {
        RecipeIo {
            inputs: vec![Flow::item("iron-ore")],
            outputs: vec![Flow::item("iron-plate")],
        }
    }

    fn site(map: &crate::snapshot::MapSnapshot) -> Site<'_> {
        Site {
            surface: "nauvis",
            map: Some(map),
        }
    }

    fn furnace(plan: &mut Plan, site: Site<'_>, x: i32, recipe: Option<&str>) -> PlanId {
        let mut entry = new_entity("stone-furnace", at(x, 0));
        entry.recipe = recipe.map(Into::into);
        plan.place(site, entry).unwrap()
    }

    #[test]
    fn grouping_needs_one_kind_and_one_recipe() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let a = furnace(&mut plan, site, 0, Some("iron-plate"));
        let b = furnace(&mut plan, site, 2, Some("iron-plate"));
        let c = furnace(&mut plan, site, 4, Some("copper-plate"));
        let d = plan.place(site, new_entity("assembler", at(8, 0))).unwrap();
        let e = furnace(&mut plan, site, 12, None);
        let message = "A block needs machines of one kind with one recipe";

        for refused in [&[a, c][..], &[a, d], &[e], &[]] {
            let error = plan.group("nauvis", refused, "Stone furnace", &io()).unwrap_err();
            assert_eq!(error.to_string(), message);
        }
        assert!(plan.blocks("nauvis").is_empty());

        let block = plan.group("nauvis", &[a, b], "Stone furnace", &io()).unwrap();
        assert_eq!(plan.block_of("nauvis", b), Some(block));
        assert_eq!(plan.block("nauvis", block).unwrap().ports.len(), 2);
        assert_eq!(
            plan.block_bounds("nauvis", block),
            Some(TileRect::new(at(0, 0), at(4, 2)))
        );
        let taken = plan.group("nauvis", &[b], "Stone furnace", &io());
        assert_eq!(taken, Err(BlockError::Taken));

        plan.ungroup("nauvis", block).unwrap();
        assert_eq!(plan.ungroup("nauvis", block), Err(BlockError::Unknown));
        assert_eq!(plan.entities("nauvis").len(), 5);
    }

    #[test]
    fn deleting_machines_shrinks_then_removes_the_block() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let a = furnace(&mut plan, site, 0, Some("iron-plate"));
        let b = furnace(&mut plan, site, 2, Some("iron-plate"));
        let block = plan.group("nauvis", &[a, b], "Stone furnace", &io()).unwrap();
        plan.set_graph_node("nauvis", block, Some(7)).unwrap();
        assert_eq!(plan.block_for_node(7).map(|(s, b)| (s, b.id)), Some(("nauvis", block)));

        plan.delete("nauvis", &[a]).unwrap();
        assert_eq!(plan.block("nauvis", block).unwrap().members, [b]);
        assert_eq!(plan.unlink_node(7), 1);
        assert_eq!(plan.block("nauvis", block).unwrap().graph_node, None);
        assert_eq!(plan.unlink_node(7), 0);
        plan.delete("nauvis", &[b]).unwrap();
        assert!(plan.surfaces.is_empty());
    }

    /// Two iron plate furnaces in one block with a graph node and a link.
    fn linked_pair() -> (Plan, BlockId, PlanId, PlanId) {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let a = furnace(&mut plan, site, 0, Some("iron-plate"));
        let b = furnace(&mut plan, site, 2, Some("iron-plate"));
        let block = plan.group("nauvis", &[a, b], "Stone furnace", &io()).unwrap();
        plan.set_graph_node("nauvis", block, Some(7)).unwrap();
        plan.link_ground("nauvis", PortRef { block, port: 1 }, at(9, 9))
            .unwrap();
        (plan, block, a, b)
    }

    #[test]
    fn a_machine_given_another_recipe_or_none_leaves_its_block() {
        for recipe in [Some("copper-plate"), None] {
            let (mut plan, block, a, b) = linked_pair();
            let before = plan.block("nauvis", block).unwrap().clone();
            let links = plan.links("nauvis").to_vec();

            plan.set_recipe("nauvis", a, recipe.map(Into::into)).unwrap();

            let after = plan.block("nauvis", block).unwrap();
            assert_eq!(after.members, [b]);
            assert_eq!(after.recipe, before.recipe);
            assert_eq!(after.graph_node, Some(7));
            assert_eq!(after.ports, before.ports);
            assert_eq!(plan.links("nauvis"), links);
            assert_eq!(plan.entity("nauvis", a).unwrap().recipe.as_deref(), recipe);
        }
    }

    #[test]
    fn the_blocks_own_recipe_or_an_unknown_id_changes_nothing() {
        let (mut plan, _, a, _) = linked_pair();
        let before = plan.clone();
        plan.set_recipe("nauvis", a, Some("iron-plate".into())).unwrap();
        assert_eq!(plan, before);

        for (surface, id) in [("nauvis", PlanId(99)), ("vulcanus", a)] {
            assert_eq!(plan.set_recipe(surface, id, None), Err(PlanError::Unknown));
        }
        assert_eq!(plan, before);
    }

    #[test]
    fn the_last_member_takes_its_block_and_links_along() {
        let (mut plan, _, a, b) = linked_pair();
        plan.set_recipe("nauvis", a, None).unwrap();
        plan.set_recipe("nauvis", b, Some("copper-plate".into())).unwrap();

        assert!(plan.blocks("nauvis").is_empty());
        assert!(plan.links("nauvis").is_empty());
        assert_eq!(plan.entities("nauvis").len(), 2);
    }

    #[test]
    fn placing_a_block_is_all_or_none() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let mut machine = new_entity("stone-furnace", at(0, 0));
        machine.recipe = Some("iron-plate".into());
        let spec = GridSpec { columns: 2, gap: false };
        let id = plan
            .place_block(site, &machine, 3, spec, "Stone furnace", &io())
            .unwrap();
        assert_eq!(plan.block("nauvis", id).unwrap().members.len(), 3);
        let spots: Vec<_> = plan
            .entities("nauvis")
            .iter()
            .map(|e| (e.position.x, e.position.y))
            .collect();
        assert_eq!(spots, [(0, 0), (2, 0), (0, 2)]);

        // Overlapping the first block: nothing is added.
        let again = plan.place_block(site, &machine, 2, spec, "Stone furnace", &io());
        assert!(again.is_err());
        assert_eq!(plan.entities("nauvis").len(), 3);
        assert_eq!(plan.blocks("nauvis").len(), 1);
    }
}
