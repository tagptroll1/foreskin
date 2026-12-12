//! How planned entities are drawn and told about, and which prototypes can be planned.

use std::collections::HashMap;

use super::model::PlannedEntity;
use super::settings::{Settings, UndergroundKind};
use crate::geometry::TilePosition;
use crate::snapshot::{Entity, EntityDetails, MapSnapshot};
use crate::sprites::{Facing, Links, Variant, belt_body, feeding_travel, is_belt_like};
use crate::view::{NameKind, describe, direction_name};

/// Prototype types on a map that are not buildings to plan.
const NOT_PLANNABLE: [&str; 9] = [
    "resource",
    "cliff",
    "entity-ghost",
    "tile-ghost",
    "item-request-proxy",
    "construction-robot",
    "logistic-robot",
    "combat-robot",
    "rocket-silo-rocket",
];

pub fn is_plannable(kind: &str) -> bool {
    !NOT_PLANNABLE.contains(&kind)
}

/// Whether entities of this type are given a recipe.
pub fn is_crafter(kind: &str) -> bool {
    matches!(kind, "assembling-machine" | "furnace" | "rocket-silo")
}

/// The belt-like planned entities of a surface by the tiles they cover, built once per paint.
pub struct BeltTiles<'a> {
    by_tile: HashMap<TilePosition, Vec<(&'a str, &'a PlannedEntity)>>,
}

impl<'a> BeltTiles<'a> {
    /// `kind_of` gives the prototype type of an entity name; unknown names are left out.
    pub fn new(entities: &'a [PlannedEntity], kind_of: impl Fn(&str) -> Option<&'a str>) -> Self {
        let mut by_tile: HashMap<TilePosition, Vec<(&'a str, &'a PlannedEntity)>> = HashMap::new();
        for entity in entities {
            let Some(kind) = kind_of(&entity.name) else {
                continue;
            };
            if !is_belt_like(kind) {
                continue;
            }
            for tile in entity.footprint().tiles() {
                by_tile.entry(tile).or_default().push((kind, entity));
            }
        }
        Self { by_tile }
    }

    /// The travel of a planned belt-like entity on `side` of `tile` that outputs onto it.
    fn feeder(&self, tile: TilePosition, side: Facing) -> Option<Facing> {
        let (dx, dy) = side.step();
        let next = TilePosition::new(tile.x + dx, tile.y + dy);
        self.by_tile.get(&next)?.iter().find_map(|(kind, other)| {
            let entrance = is_entrance(other);
            feeding_travel(kind, entrance, other.direction.facing(), side)
        })
    }
}

fn is_entrance(entity: &PlannedEntity) -> bool {
    matches!(entity.settings, Some(Settings::Underground { kind }) if kind == UndergroundKind::Input)
}

/// The pictures of a planned entity. Planned belts turn corners when `tiles` has the planned
/// neighbours feeding them; without, they stay straight.
pub fn plan_variants(kind: &str, entity: &PlannedEntity, tiles: Option<&BeltTiles<'_>>) -> Vec<Variant> {
    let facing = entity.direction.facing();
    let exit = matches!(entity.settings, Some(Settings::Underground { kind }) if kind == UndergroundKind::Output);
    vec![match kind {
        "transport-belt" => match tiles {
            Some(tiles) => {
                let tile = entity.position;
                let behind = tiles.feeder(tile, facing.opposite());
                let right = tiles.feeder(tile, facing.turned(1));
                let left = tiles.feeder(tile, facing.turned(3));
                belt_body(facing, behind, left, right)
            }
            None => Variant::BeltStraight(facing),
        },
        "underground-belt" if exit => Variant::UndergroundOut(facing),
        "underground-belt" => Variant::UndergroundIn(facing),
        "pipe" | "infinity-pipe" => Variant::Pipe(Links::NONE),
        _ => Variant::Facing(facing),
    }]
}

/// The tooltip lines: "Planned", then what is said of a built entity.
pub fn describe_planned(
    map: Option<&MapSnapshot>,
    entity: &PlannedEntity,
    display: &dyn Fn(NameKind, &str) -> Option<String>,
) -> Vec<String> {
    let center = entity.footprint().center();
    let mut lines = vec!["Planned".to_string()];
    match map.and_then(|map| Some((map, map.prototype_id(&entity.name)?))) {
        Some((map, prototype)) => {
            let details = match &entity.recipe {
                Some(recipe) => EntityDetails::Crafter { recipe: recipe.clone() },
                None => EntityDetails::Plain,
            };
            let built = Entity {
                prototype,
                position: center,
                direction: entity.direction.direction(),
                details,
            };
            lines.extend(describe(map, &built, display));
        }
        None => {
            let name = |kind: NameKind, internal: &str| display(kind, internal).unwrap_or_else(|| internal.into());
            lines.push(name(NameKind::Entity, &entity.name));
            lines.push(format!("Position: {}, {}", center.x, center.y));
            lines.push(format!("Direction: {}", direction_name(entity.direction.direction())));
            if let Some(recipe) = &entity.recipe {
                lines.push(format!("Recipe: {}", name(NameKind::Recipe, recipe)));
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::model::{PlanDirection, PlanId};
    use super::super::testing::{at, map, new_entity};
    use super::*;

    fn planned(name: &str, x: i32, y: i32, direction: PlanDirection, settings: Option<Settings>) -> PlannedEntity {
        PlannedEntity {
            id: PlanId(1),
            name: name.into(),
            position: at(x, y),
            direction,
            recipe: None,
            size: (1, 1),
            settings,
        }
    }

    fn belt(x: i32, y: i32, direction: PlanDirection) -> PlannedEntity {
        planned("transport-belt", x, y, direction, None)
    }

    fn underground(x: i32, y: i32, direction: PlanDirection, kind: UndergroundKind) -> PlannedEntity {
        planned(
            "underground-belt",
            x,
            y,
            direction,
            Some(Settings::Underground { kind }),
        )
    }

    /// The pictures of the belt at (0, 0) facing north among `others`.
    fn centre(others: Vec<PlannedEntity>) -> Vec<Variant> {
        let mut entities = vec![belt(0, 0, PlanDirection::North)];
        entities.extend(others);
        let kinds = |name: &str| match name {
            "transport-belt" => Some("transport-belt"),
            "underground-belt" => Some("underground-belt"),
            _ => None,
        };
        let tiles = BeltTiles::new(&entities, kinds);
        plan_variants("transport-belt", &entities[0], Some(&tiles))
    }

    use PlanDirection::{East, North, West};

    #[test]
    fn planned_belt_fed_from_its_left_turns() {
        let variants = centre(vec![belt(-1, 0, East)]);
        assert_eq!(
            variants,
            [Variant::BeltCurve {
                from: Facing::East,
                to: Facing::North
            }]
        );
    }

    #[test]
    fn planned_belt_fed_from_its_right_turns() {
        let variants = centre(vec![belt(1, 0, West)]);
        assert_eq!(
            variants,
            [Variant::BeltCurve {
                from: Facing::West,
                to: Facing::North
            }]
        );
    }

    #[test]
    fn planned_belt_fed_from_behind_and_side_or_both_sides_stays_straight() {
        let straight = [Variant::BeltStraight(Facing::North)];
        assert_eq!(centre(vec![belt(0, 1, North), belt(-1, 0, East)]), straight);
        assert_eq!(centre(vec![belt(-1, 0, East), belt(1, 0, West)]), straight);
        assert_eq!(centre(Vec::new()), straight);
    }

    #[test]
    fn planned_belt_ignores_an_entrance_and_follows_an_exit() {
        let entrance = underground(-1, 0, East, UndergroundKind::Input);
        assert_eq!(centre(vec![entrance]), [Variant::BeltStraight(Facing::North)]);
        let exit = underground(-1, 0, East, UndergroundKind::Output);
        assert_eq!(
            centre(vec![exit]),
            [Variant::BeltCurve {
                from: Facing::East,
                to: Facing::North
            }]
        );
    }

    #[test]
    fn planned_belt_without_neighbours_lookup_is_straight() {
        let entity = belt(0, 0, North);
        assert_eq!(
            plan_variants("transport-belt", &entity, None),
            [Variant::BeltStraight(Facing::North)]
        );
    }

    #[test]
    fn planned_lines_with_and_without_a_map() {
        let snapshot = map();
        let mut entry = new_entity("assembler", at(1, 1));
        entry.recipe = Some("gear".into());
        let entity = entry.planned(PlanId(1));
        let none = |_: NameKind, _: &str| None;
        let expected = [
            "Planned",
            "assembler",
            "Position: 2.5, 2.5",
            "Direction: North",
            "Recipe: gear",
        ];
        assert_eq!(describe_planned(Some(&snapshot), &entity, &none), expected);
        assert_eq!(describe_planned(None, &entity, &none), expected);
    }
}
