//! What changes a plan. A command either does all it was asked to or leaves the plan as it
//! was and says why.

use super::footprint::{snap, turned_back_position, turned_position};
use super::model::{Plan, PlanDirection, PlanId, PlannedEntity};
use super::rules::{PlanError, Site};
use super::settings::Settings;
use crate::geometry::{Position, TilePosition};
use crate::view::WorldRect;

/// A building about to be planned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEntity {
    pub name: String,
    /// Width and height facing north.
    pub size: (u32, u32),
    /// The top left tile of the footprint.
    pub position: TilePosition,
    pub direction: PlanDirection,
    pub recipe: Option<String>,
    /// Underground kind or splitter settings.
    pub settings: Option<Settings>,
}

impl NewEntity {
    /// An entity of this prototype centred as close to `point` as the grid allows; `None` if
    /// the map does not know it.
    pub fn at(site: Site<'_>, name: &str, point: Position, direction: PlanDirection) -> Option<Self> {
        let map = site.map?;
        let prototype = map.prototype(map.prototype_id(name)?)?;
        let size = (prototype.tile_width.max(1), prototype.tile_height.max(1));
        Some(Self {
            name: name.into(),
            size,
            position: snap(point, size, direction),
            direction,
            recipe: None,
            settings: Settings::for_kind(&prototype.kind),
        })
    }

    pub fn planned(&self, id: PlanId) -> PlannedEntity {
        PlannedEntity {
            id,
            name: self.name.clone(),
            position: self.position,
            direction: self.direction,
            recipe: self.recipe.clone(),
            size: self.size,
            settings: self.settings.clone(),
        }
    }
}

impl Plan {
    /// Adds new entries, all or none.
    pub(crate) fn add(&mut self, site: Site<'_>, entries: &[NewEntity]) -> Result<Vec<PlanId>, PlanError> {
        let first = self.next_id();
        let added: Vec<PlannedEntity> = entries
            .iter()
            .zip(first..)
            .map(|(entry, id)| entry.planned(PlanId(id)))
            .collect();
        site.check(self, &added, &[])?;
        let ids = added.iter().map(|entity| entity.id).collect();
        if !added.is_empty() {
            let surface = self.surfaces.entry(site.surface.to_string()).or_default();
            surface.entities.extend(added);
        }
        Ok(ids)
    }

    /// The entries with these ids, in plan order.
    pub(super) fn selected(&self, surface: &str, ids: &[PlanId]) -> Vec<PlannedEntity> {
        let entities = self.entities(surface).iter();
        entities.filter(|entity| ids.contains(&entity.id)).cloned().collect()
    }

    /// Puts changed copies in place of the entries with their ids, if they may all stand
    /// where they are.
    fn replace(&mut self, site: Site<'_>, changed: Vec<PlannedEntity>) -> Result<(), PlanError> {
        let ids: Vec<PlanId> = changed.iter().map(|entity| entity.id).collect();
        site.check(self, &changed, &ids)?;
        if let Some(surface) = self.surfaces.get_mut(site.surface) {
            for new in changed {
                if let Some(old) = surface.entities.iter_mut().find(|old| old.id == new.id) {
                    *old = new;
                }
            }
        }
        let blocks = self.blocks_with(site.surface, &ids);
        self.drop_parted_joins(site.surface, |joined| {
            ids.contains(&joined.belt) || blocks.contains(&joined.port.block)
        });
        Ok(())
    }

    pub fn place(&mut self, site: Site<'_>, entry: NewEntity) -> Result<PlanId, PlanError> {
        let ids = self.add(site, &[entry])?;
        ids.first().copied().ok_or(PlanError::Unknown)
    }

    /// Places many entries at once, all or none; the ids are in the order of `entries`.
    pub fn place_all(&mut self, site: Site<'_>, entries: &[NewEntity]) -> Result<Vec<PlanId>, PlanError> {
        self.add(site, entries)
    }

    /// Moves entries by whole tiles.
    pub fn move_by(&mut self, site: Site<'_>, ids: &[PlanId], delta: TilePosition) -> Result<(), PlanError> {
        let moved = self.moved(site.surface, ids, delta);
        if moved.is_empty() {
            return Err(PlanError::Unknown);
        }
        self.replace(site, moved)
    }

    /// The entries as [`Plan::move_by`] would put them, to preview a move.
    pub fn moved(&self, surface: &str, ids: &[PlanId], delta: TilePosition) -> Vec<PlannedEntity> {
        let mut moved = self.selected(surface, ids);
        for entity in &mut moved {
            entity.position.x = entity.position.x.saturating_add(delta.x);
            entity.position.y = entity.position.y.saturating_add(delta.y);
        }
        moved
    }

    /// A quarter turn clockwise of each entry about its own centre.
    pub fn rotate(&mut self, site: Site<'_>, ids: &[PlanId]) -> Result<(), PlanError> {
        let mut turned = self.selected(site.surface, ids);
        if turned.is_empty() {
            return Err(PlanError::Unknown);
        }
        for entity in &mut turned {
            entity.position = turned_position(entity.position, entity.size, entity.direction);
            entity.direction = entity.direction.turned();
        }
        self.replace(site, turned)
    }

    /// A quarter turn counter-clockwise of each entry about its own centre; refused as a whole
    /// when any would not fit, like [`Plan::rotate`].
    pub fn rotate_back(&mut self, site: Site<'_>, ids: &[PlanId]) -> Result<(), PlanError> {
        let mut turned = self.selected(site.surface, ids);
        if turned.is_empty() {
            return Err(PlanError::Unknown);
        }
        for entity in &mut turned {
            entity.position = turned_back_position(entity.position, entity.size, entity.direction);
            entity.direction = entity.direction.turned_back();
        }
        self.replace(site, turned)
    }

    /// Removes entries; how many there were.
    pub fn delete(&mut self, surface: &str, ids: &[PlanId]) -> Result<usize, PlanError> {
        let found = self.surfaces.get_mut(surface).ok_or(PlanError::Unknown)?;
        let before = found.entities.len();
        found.entities.retain(|entity| !ids.contains(&entity.id));
        found.belt_ports.retain(|joined| !ids.contains(&joined.belt));
        let removed = before - found.entities.len();
        let shrunk = self.blocks_with(surface, ids);
        self.forget_members(surface, ids);
        self.drop_parted_joins(surface, |joined| shrunk.contains(&joined.port.block));
        if self
            .surfaces
            .get(surface)
            .is_some_and(|found| found.entities.is_empty())
        {
            self.surfaces.remove(surface);
        }
        if removed == 0 {
            return Err(PlanError::Unknown);
        }
        Ok(removed)
    }

    pub fn set_recipe(&mut self, surface: &str, id: PlanId, recipe: Option<String>) -> Result<(), PlanError> {
        let found = self.surfaces.get_mut(surface);
        let mut entities = found.into_iter().flat_map(|found| &mut found.entities);
        let entity = entities.find(|entity| entity.id == id);
        entity.ok_or(PlanError::Unknown)?.recipe = recipe;
        Ok(())
    }

    /// Replaces the settings of an underground belt or splitter. A filter puts the output
    /// priority on a side, see [`Settings::normalized`].
    pub fn set_settings(&mut self, surface: &str, id: PlanId, settings: Option<Settings>) -> Result<(), PlanError> {
        let found = self.surfaces.get_mut(surface);
        let mut entities = found.into_iter().flat_map(|found| &mut found.entities);
        let entity = entities.find(|entity| entity.id == id);
        entity.ok_or(PlanError::Unknown)?.settings = settings.map(Settings::normalized);
        Ok(())
    }

    /// The entry covering a point.
    pub fn entity_at(&self, surface: &str, point: Position) -> Option<PlanId> {
        let tile = point.tile();
        let covers = |entity: &&PlannedEntity| {
            let rect = entity.footprint().rect();
            tile.x >= rect.min.x && tile.x < rect.max.x && tile.y >= rect.min.y && tile.y < rect.max.y
        };
        let mut topmost = self.entities(surface).iter().rev();
        topmost.find(covers).map(|entity| entity.id)
    }

    /// The entries whose footprint reaches into the rectangle.
    pub fn entities_in(&self, surface: &str, rect: WorldRect) -> Vec<PlanId> {
        let reaches = |entity: &&PlannedEntity| entity.footprint().world().intersects(rect);
        let entities = self.entities(surface).iter();
        entities.filter(reaches).map(|entity| entity.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{at, map, new_entity};
    use super::*;
    use crate::snapshot::MapSnapshot;

    fn site(map: &MapSnapshot) -> Site<'_> {
        Site {
            surface: "nauvis",
            map: Some(map),
        }
    }

    fn positions(plan: &Plan) -> Vec<(i32, i32)> {
        let entities = plan.entities("nauvis").iter();
        entities.map(|e| (e.position.x, e.position.y)).collect()
    }

    #[test]
    fn place_centres_on_the_point() {
        let snapshot = map();
        let site = site(&snapshot);
        let point = Position::new(2.4, 2.6);
        let entry = NewEntity::at(site, "assembler", point, PlanDirection::North).unwrap();
        assert_eq!((entry.position, entry.size), (at(1, 1), (3, 3)));
        assert_eq!(NewEntity::at(site, "no-such", point, PlanDirection::North), None);
        let mut plan = Plan::default();
        assert_eq!(plan.place(site, entry), Ok(PlanId(1)));
        assert_eq!(plan.place(site, new_entity("belt", at(4, 1))), Ok(PlanId(2)));
    }

    #[test]
    fn move_all_or_none() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let a = plan.place(site, new_entity("belt", at(0, 0))).unwrap();
        let b = plan.place(site, new_entity("belt", at(1, 0))).unwrap();
        // Over each other's old tiles.
        plan.move_by(site, &[a, b], at(1, 0)).unwrap();
        assert_eq!(positions(&plan), [(1, 0), (2, 0)]);

        let error = plan.move_by(site, &[a, b], at(18, 0)).unwrap_err();
        assert_eq!(error.to_string(), "Blocked by cliff at 20, 0");
        let error = plan.move_by(site, &[a], at(1, 0)).unwrap_err();
        assert_eq!(error.to_string(), "Blocked by belt at 2, 0");
        let error = plan.move_by(site, &[a], at(0, 8)).unwrap_err();
        assert_eq!(error.to_string(), "Water at 1, 8");
        assert_eq!(plan.move_by(site, &[PlanId(99)], at(1, 0)), Err(PlanError::Unknown));
        assert_eq!(positions(&plan), [(1, 0), (2, 0)]);
    }

    #[test]
    fn rotate_in_place_or_not_at_all() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let splitter = plan.place(site, new_entity("splitter", at(0, 0))).unwrap();
        plan.rotate(site, &[splitter]).unwrap();
        let entity = plan.entity("nauvis", splitter).unwrap();
        assert_eq!((entity.position, entity.direction), (at(0, 0), PlanDirection::East));
        assert_eq!(entity.footprint().height, 2);

        plan.rotate(site, &[splitter]).unwrap();
        plan.place(site, new_entity("belt", at(0, 1))).unwrap();
        let error = plan.rotate(site, &[splitter]).unwrap_err();
        assert_eq!(error.to_string(), "Blocked by belt at 0, 1");
        let direction = plan.entity("nauvis", splitter).unwrap().direction;
        assert_eq!(direction, PlanDirection::South);
    }

    #[test]
    fn rotate_back_undoes_rotate_or_not_at_all() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let splitter = plan.place(site, new_entity("splitter", at(0, 0))).unwrap();
        plan.rotate(site, &[splitter]).unwrap();
        plan.rotate_back(site, &[splitter]).unwrap();
        let entity = plan.entity("nauvis", splitter).unwrap();
        assert_eq!((entity.position, entity.direction), (at(0, 0), PlanDirection::North));

        plan.rotate_back(site, &[splitter]).unwrap();
        let entity = plan.entity("nauvis", splitter).unwrap();
        assert_eq!(entity.direction, PlanDirection::West);
        plan.rotate_back(site, &[splitter]).unwrap();
        plan.rotate_back(site, &[splitter]).unwrap();
        plan.rotate(site, &[splitter]).unwrap();
        // Facing south again; a belt where the turn back to east would not fit.
        plan.place(site, new_entity("belt", at(0, 1))).unwrap();
        let before = plan.entity("nauvis", splitter).unwrap().clone();
        let error = plan.rotate_back(site, &[splitter]).unwrap_err();
        assert_eq!(error.to_string(), "Blocked by belt at 0, 1");
        assert_eq!(plan.entity("nauvis", splitter), Some(&before));
        assert_eq!(plan.rotate_back(site, &[PlanId(99)]), Err(PlanError::Unknown));
    }

    #[test]
    fn delete_recipe_and_lookups() {
        let snapshot = map();
        let site = site(&snapshot);
        let mut plan = Plan::default();
        let a = plan.place(site, new_entity("assembler", at(0, 0))).unwrap();
        let b = plan.place(site, new_entity("belt", at(4, 0))).unwrap();

        assert_eq!(plan.entity_at("nauvis", Position::new(2.9, 2.9)), Some(a));
        assert_eq!(plan.entity_at("nauvis", Position::new(3.1, 0.5)), None);
        let rect = |x: f64| WorldRect::new(Position::new(2.5, 0.2), Position::new(x, 0.8));
        assert_eq!(plan.entities_in("nauvis", rect(3.5)), [a]);
        assert_eq!(plan.entities_in("nauvis", rect(4.5)), [a, b]);

        plan.set_recipe("nauvis", a, Some("iron-gear-wheel".into())).unwrap();
        let recipe = plan.entity("nauvis", a).unwrap().recipe.as_deref();
        assert_eq!(recipe, Some("iron-gear-wheel"));
        assert_eq!(plan.set_recipe("nauvis", PlanId(9), None), Err(PlanError::Unknown));

        assert_eq!(plan.delete("nauvis", &[a]), Ok(1));
        assert_eq!(plan.delete("nauvis", &[a]), Err(PlanError::Unknown));
        assert_eq!(plan.delete("vulcanus", &[b]), Err(PlanError::Unknown));
        assert_eq!(plan.delete("nauvis", &[b]), Ok(1));
        assert!(plan.surfaces.is_empty());
    }
}
