//! Where something may stand.
//!
//! Refused: overlapping the collision box of a built entity, overlapping another planned one,
//! and standing on a tile that is not charted, is water (`water` in its name) or is SE's empty
//! space (`se-space`). The exceptions, which are the whole list:
//!
//! - Built entities of [`NOT_BLOCKING`] types do not block: resources (drills stand on them),
//!   ghosts and flying things. Cliffs do block.
//! - Offshore pumps may overlap water.
//! - On SE space surfaces (zones other than planets and moons) water and `se-space` are not
//!   checked: floor is laid there under what is built. Charting and collisions still are.
//!
//! Without a map only planned entities can be checked.

use thiserror::Error;

use super::footprint::Footprint;
use super::model::{Plan, PlanId, PlannedEntity};
use crate::geometry::{TilePosition, TileRect};
use crate::snapshot::{MapSnapshot, Surface, SurfaceId};
use crate::view::turned_box;

/// Prototype types of built entities that can be built over.
pub const NOT_BLOCKING: [&str; 7] = [
    "resource",
    "entity-ghost",
    "tile-ghost",
    "item-request-proxy",
    "construction-robot",
    "logistic-robot",
    "combat-robot",
];

const OFFSHORE_PUMP: &str = "offshore-pump";
const SPACE_TILE: &str = "se-space";

/// Why a command was refused, as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlanError {
    /// `by` is the entity in the way, `at` its top left tile.
    #[error("Blocked by {by} at {}, {}", at.x, at.y)]
    Blocked { by: String, at: TilePosition },
    #[error("Water at {}, {}", .0.x, .0.y)]
    Water(TilePosition),
    #[error("Empty space at {}, {}", .0.x, .0.y)]
    Space(TilePosition),
    #[error("Uncharted at {}, {}", .0.x, .0.y)]
    Uncharted(TilePosition),
    #[error("Too far: max {0} tiles")]
    TooFar(u32),
    #[error("No such planned building")]
    Unknown,
    #[error(transparent)]
    Block(#[from] super::block::BlockError),
}

/// The surface commands work on.
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    /// The surface name, the key in the plan.
    pub surface: &'a str,
    /// `None` while the save's map is not loaded.
    pub map: Option<&'a MapSnapshot>,
}

impl<'a> Site<'a> {
    /// The map and its surface of this name.
    pub fn charted(self) -> Option<(&'a MapSnapshot, SurfaceId, &'a Surface)> {
        let map = self.map?;
        let at = map.surfaces.iter().position(|surface| surface.name == self.surface)?;
        Some((map, SurfaceId(at as u32), &map.surfaces[at]))
    }

    /// The prototype type of `name`, if the map knows it.
    pub fn kind(self, name: &str) -> Option<&'a str> {
        let map = self.map?;
        Some(map.prototype(map.prototype_id(name)?)?.kind.as_str())
    }

    /// The first built entity whose collision box the footprint overlaps.
    fn built_in(self, footprint: Footprint) -> Option<PlanError> {
        let (map, id, _) = self.charted()?;
        let rect = footprint.rect();
        // A collision box may reach a little past the tiles of its entity.
        let around = TileRect::new(
            TilePosition::new(rect.min.x.saturating_sub(2), rect.min.y.saturating_sub(2)),
            TilePosition::new(rect.max.x.saturating_add(2), rect.max.y.saturating_add(2)),
        );
        let area = footprint.world();
        map.entities_in(id, around).into_iter().find_map(|(_, entity)| {
            let prototype = map.prototype(entity.prototype)?;
            if NOT_BLOCKING.contains(&prototype.kind.as_str()) {
                return None;
            }
            let (relative, at) = (turned_box(prototype, entity.direction), entity.position);
            let overlaps = at.x + relative.right_bottom.x > area.min.x
                && at.x + relative.left_top.x < area.max.x
                && at.y + relative.right_bottom.y > area.min.y
                && at.y + relative.left_top.y < area.max.y;
            overlaps.then(|| {
                let (mut width, mut height) = (prototype.tile_width, prototype.tile_height);
                if entity.direction.is_sideways() {
                    std::mem::swap(&mut width, &mut height);
                }
                PlanError::Blocked {
                    by: prototype.name.clone(),
                    at: TilePosition::new(
                        (at.x - f64::from(width) / 2.0).floor() as i32,
                        (at.y - f64::from(height) / 2.0).floor() as i32,
                    ),
                }
            })
        })
    }

    /// The first tile under the footprint that cannot be built on.
    fn bad_tile(self, name: &str, footprint: Footprint) -> Option<PlanError> {
        let (map, id, surface) = self.charted()?;
        let in_space = surface
            .zone
            .as_ref()
            .is_some_and(|zone| zone.kind != "planet" && zone.kind != "moon");
        let on_water = self.kind(name) == Some(OFFSHORE_PUMP);
        footprint.tiles().find_map(|at| {
            let Some(tile) = map.tile_at(id, at) else {
                return Some(PlanError::Uncharted(at));
            };
            if in_space {
                None
            } else if tile.name.contains("water") && !on_water {
                Some(PlanError::Water(at))
            } else if tile.name == SPACE_TILE {
                Some(PlanError::Space(at))
            } else {
                None
            }
        })
    }

    /// Whether `entity` may stand where it is, among `others` of the plan.
    fn check_among<'p>(
        self,
        entity: &PlannedEntity,
        mut others: impl Iterator<Item = &'p PlannedEntity>,
    ) -> Result<(), PlanError> {
        let footprint = entity.footprint();
        if let Some(error) = self.built_in(footprint) {
            return Err(error);
        }
        if let Some(other) = others.find(|other| other.footprint().overlaps(footprint)) {
            return Err(PlanError::Blocked {
                by: other.name.clone(),
                at: other.position,
            });
        }
        self.bad_tile(&entity.name, footprint).map_or(Ok(()), Err)
    }

    /// Whether the `changed` entries, new or moved, may all stand where they are, beside each
    /// other and the rest of the plan. The entries they replace are those with the ids in
    /// `replaced`.
    pub fn check(self, plan: &Plan, changed: &[PlannedEntity], replaced: &[PlanId]) -> Result<(), PlanError> {
        for (index, entity) in changed.iter().enumerate() {
            let all = plan.entities(self.surface).iter();
            let kept = all.filter(|other| !replaced.contains(&other.id));
            self.check_among(entity, kept.chain(&changed[..index]))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::commands::NewEntity;
    use super::super::model::PlanDirection;
    use super::super::testing::{at, map, new_entity};
    use super::*;

    fn place(snapshot: &MapSnapshot, plan: &mut Plan, name: &str, x: i32, y: i32) -> Result<PlanId, PlanError> {
        let site = Site {
            surface: "nauvis",
            map: Some(snapshot),
        };
        plan.place(site, new_entity(name, at(x, y)))
    }

    fn blocked(by: &str, x: i32, y: i32) -> PlanError {
        PlanError::Blocked {
            by: by.into(),
            at: at(x, y),
        }
    }

    #[test]
    fn built_entities_block_but_resources_do_not() {
        // A furnace on tiles 10..12 x -4..-2, a cliff on 20..22 x 0..2, ore on tile 5, 5.
        let snapshot = map();
        let mut plan = Plan::default();
        let error = place(&snapshot, &mut plan, "assembler", 8, -5).unwrap_err();
        assert_eq!(error, blocked("stone-furnace", 10, -4));
        assert_eq!(error.to_string(), "Blocked by stone-furnace at 10, -4");
        let error = place(&snapshot, &mut plan, "belt", 11, -3).unwrap_err();
        assert_eq!(error, blocked("stone-furnace", 10, -4));
        let error = place(&snapshot, &mut plan, "belt", 21, 1).unwrap_err();
        assert_eq!(error, blocked("cliff", 20, 0));
        assert!(plan.is_empty());
        // Next to the furnace, and on top of the ore.
        assert!(place(&snapshot, &mut plan, "assembler", 7, -5).is_ok());
        assert!(place(&snapshot, &mut plan, "belt", 12, -3).is_ok());
        assert!(place(&snapshot, &mut plan, "belt", 5, 5).is_ok());
    }

    #[test]
    fn planned_entities_block() {
        let snapshot = map();
        let mut plan = Plan::default();
        place(&snapshot, &mut plan, "assembler", 0, 0).unwrap();
        let error = place(&snapshot, &mut plan, "belt", 2, 2).unwrap_err();
        assert_eq!(error, blocked("assembler", 0, 0));
        assert!(place(&snapshot, &mut plan, "belt", 3, 2).is_ok());
    }

    #[test]
    fn water_space_and_uncharted_tiles() {
        // Row 8 of the surface is water, row 9 `se-space`.
        let snapshot = map();
        let mut plan = Plan::default();
        let error = place(&snapshot, &mut plan, "assembler", 0, 6).unwrap_err();
        assert_eq!(error, PlanError::Water(at(0, 8)));
        assert_eq!(error.to_string(), "Water at 0, 8");
        assert_eq!(
            place(&snapshot, &mut plan, "belt", 0, 9),
            Err(PlanError::Space(at(0, 9)))
        );
        assert_eq!(
            place(&snapshot, &mut plan, "belt", -1, 0),
            Err(PlanError::Uncharted(at(-1, 0)))
        );
        assert!(place(&snapshot, &mut plan, "offshore-pump", 0, 8).is_ok());
        assert_eq!(
            place(&snapshot, &mut plan, "offshore-pump", 1, 9),
            Err(PlanError::Space(at(1, 9)))
        );
    }

    #[test]
    fn space_surfaces_skip_the_tile_names_only() {
        let mut snapshot = map();
        snapshot.surfaces[0].zone = Some(crate::snapshot::Zone {
            name: "Nauvis Orbit".into(),
            kind: "orbit".into(),
            index: 4,
            parent_index: None,
            parent_name: None,
        });
        let mut plan = Plan::default();
        assert!(place(&snapshot, &mut plan, "belt", 0, 9).is_ok());
        let error = place(&snapshot, &mut plan, "belt", 11, -3).unwrap_err();
        assert_eq!(error, blocked("stone-furnace", 10, -4));
        assert_eq!(
            place(&snapshot, &mut plan, "belt", -1, 0),
            Err(PlanError::Uncharted(at(-1, 0)))
        );
    }

    #[test]
    fn without_a_map_only_the_plan_is_checked() {
        let site = Site {
            surface: "nauvis",
            map: None,
        };
        let mut plan = Plan::default();
        let entity = |x| NewEntity {
            direction: PlanDirection::North,
            ..new_entity("belt", at(x, 100))
        };
        plan.place(site, entity(0)).unwrap();
        assert_eq!(plan.place(site, entity(0)), Err(blocked("belt", 0, 100)));
        assert!(plan.place(site, entity(1)).is_ok());
    }
}
