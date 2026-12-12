//! What drawing belts changes in a plan: belt paths, the output end of an underground and a
//! splitter put on a belt.

use super::path::PathTile;
use super::tier::sibling;
use crate::geometry::{Position, TilePosition};
use crate::plan::{
    BeltPort, NewEntity, Plan, PlanDirection, PlanError, PlanId, PortRef, Settings, Site, UndergroundKind,
};

/// What a tile of a path would be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileState {
    Free,
    /// A planned belt of the tier is there already; the path joins it.
    Joins,
    Blocked,
}

/// What drawing a path did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drawn {
    pub placed: Vec<PlanId>,
    /// Tiles that had a belt of the tier already.
    pub joined: usize,
    /// Tiles something stands on or that cannot be built on.
    pub blocked: usize,
}

impl Drawn {
    /// What to tell the user when tiles were skipped.
    pub fn message(&self) -> Option<String> {
        (self.blocked > 0).then(|| format!("{} tiles blocked", self.blocked))
    }
}

/// The belt entry for a path tile; `None` if the map does not know the prototype.
fn belt_entry(site: Site<'_>, belt: &str, step: &PathTile) -> Option<NewEntity> {
    let middle = Position::new(f64::from(step.tile.x) + 0.5, f64::from(step.tile.y) + 0.5);
    let entry = NewEntity::at(site, belt, middle, step.direction)?;
    Some(NewEntity {
        position: step.tile,
        settings: None,
        ..entry
    })
}

/// The tile of the top left of a splitter that has `belt` on its left tile.
fn splitter_corner(belt: TilePosition, direction: PlanDirection) -> TilePosition {
    match direction {
        PlanDirection::North | PlanDirection::East => belt,
        PlanDirection::South => TilePosition::new(belt.x - 1, belt.y),
        PlanDirection::West => TilePosition::new(belt.x, belt.y - 1),
    }
}

/// The tile for the output of an underground that starts at `input`: `point` projected on the
/// way the input faces, at least one tile on.
pub fn underground_output_tile(
    input: TilePosition,
    direction: PlanDirection,
    point: TilePosition,
    max: u32,
) -> Result<TilePosition, PlanError> {
    let (dx, dy) = direction.delta();
    let along = (point.x - input.x) * dx + (point.y - input.y) * dy;
    let distance = along.max(1);
    if distance.unsigned_abs() > max {
        return Err(PlanError::TooFar(max));
    }
    Ok(TilePosition::new(input.x + dx * distance, input.y + dy * distance))
}

impl Plan {
    /// The planned belt of this prototype on a tile.
    pub fn belt_at(&self, surface: &str, tile: TilePosition, belt: &str) -> Option<PlanId> {
        let found = self
            .entities(surface)
            .iter()
            .find(|entity| entity.name == belt && entity.position == tile);
        found.map(|entity| entity.id)
    }

    /// Whether a belt may be put on the tile of a path step.
    pub fn belt_tile_state(&self, site: Site<'_>, belt: &str, step: &PathTile) -> TileState {
        if self.belt_at(site.surface, step.tile, belt).is_some() {
            return TileState::Joins;
        }
        let Some(entry) = belt_entry(site, belt, step) else {
            return TileState::Blocked;
        };
        let ghost = entry.planned(PlanId(0));
        match site.check(self, std::slice::from_ref(&ghost), &[]) {
            Ok(()) => TileState::Free,
            Err(_) => TileState::Blocked,
        }
    }

    /// Puts the belts of a path where they can stand; the others are counted, not an error.
    /// `start` and `end` are the ports the first and the last belt belong to.
    pub fn place_belt_path(
        &mut self,
        site: Site<'_>,
        belt: &str,
        path: &[PathTile],
        start: Option<PortRef>,
        end: Option<PortRef>,
    ) -> Result<Drawn, PlanError> {
        let map = site.map.ok_or(PlanError::Unknown)?;
        if map.prototype_id(belt).is_none() {
            return Err(PlanError::Unknown);
        }
        let mut drawn = Drawn::default();
        for step in path {
            match self.belt_tile_state(site, belt, step) {
                TileState::Joins => drawn.joined += 1,
                TileState::Blocked => drawn.blocked += 1,
                TileState::Free => {
                    let entry = belt_entry(site, belt, step).ok_or(PlanError::Unknown)?;
                    match self.add(site, &[entry]) {
                        Ok(ids) => drawn.placed.extend(ids),
                        Err(_) => drawn.blocked += 1,
                    }
                }
            }
        }
        if let (Some(port), Some(first)) = (start, path.first()) {
            self.join_port(site.surface, port, first.tile, belt);
        }
        if let (Some(port), Some(last)) = (end, path.last()) {
            self.join_port(site.surface, port, last.tile, belt);
        }
        Ok(drawn)
    }

    /// Records that the belt on `tile` leaves or enters the port.
    fn join_port(&mut self, surface: &str, port: PortRef, tile: TilePosition, belt: &str) {
        let Some(id) = self.belt_at(surface, tile, belt) else {
            return;
        };
        let joined = BeltPort { port, belt: id };
        let found = self.surfaces.entry(surface.to_string()).or_default();
        if !found.belt_ports.contains(&joined) {
            found.belt_ports.push(joined);
        }
    }

    /// Plans the output that goes with an underground input, at the tile in line with the input
    /// nearest to `point`. Refused when it would be out of the input's reach.
    pub fn place_underground_output(
        &mut self,
        site: Site<'_>,
        input: PlanId,
        point: TilePosition,
    ) -> Result<PlanId, PlanError> {
        let entity = self.entity(site.surface, input).cloned().ok_or(PlanError::Unknown)?;
        let kind = match &entity.settings {
            Some(Settings::Underground { kind }) => Some(*kind),
            _ => None,
        };
        if kind != Some(UndergroundKind::Input) {
            return Err(PlanError::Unknown);
        }
        let map = site.map.ok_or(PlanError::Unknown)?;
        let prototype = map.prototype(map.prototype_id(&entity.name).ok_or(PlanError::Unknown)?);
        let max = prototype.and_then(|found| found.max_underground_distance);
        let max = max.ok_or(PlanError::Unknown)?;
        let tile = underground_output_tile(entity.position, entity.direction, point, max)?;
        let kind = UndergroundKind::Output;
        let output = NewEntity {
            name: entity.name.clone(),
            size: entity.size,
            position: tile,
            direction: entity.direction,
            recipe: None,
            settings: Some(Settings::Underground { kind }),
        };
        self.place(site, output)
    }

    /// Puts a splitter of the belt's tier in its place, the belt's tile on the left of it.
    pub fn splitter_on_belt(&mut self, site: Site<'_>, belt: PlanId) -> Result<PlanId, PlanError> {
        let entity = self.entity(site.surface, belt).cloned().ok_or(PlanError::Unknown)?;
        let map = site.map.ok_or(PlanError::Unknown)?;
        let prototype = sibling(map, &entity.name, "splitter").ok_or(PlanError::Unknown)?;
        let splitter = NewEntity {
            name: prototype.name.clone(),
            size: (prototype.tile_width.max(1), prototype.tile_height.max(1)),
            position: splitter_corner(entity.position, entity.direction),
            direction: entity.direction,
            recipe: None,
            settings: Some(Settings::splitter()),
        };
        let before = self.clone();
        self.delete(site.surface, &[belt])?;
        match self.place(site, splitter) {
            Ok(id) => Ok(id),
            Err(error) => {
                *self = before;
                Err(error)
            }
        }
    }
}
