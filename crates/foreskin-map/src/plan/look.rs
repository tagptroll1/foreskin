//! How planned entities are drawn and told about, and which prototypes can be planned.

use super::model::PlannedEntity;
use super::settings::{Settings, UndergroundKind};
use crate::snapshot::{Entity, EntityDetails, MapSnapshot};
use crate::sprites::{Links, Variant};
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

/// The pictures of a planned entity, which has no neighbours to join.
pub fn plan_variants(kind: &str, entity: &PlannedEntity) -> Vec<Variant> {
    let facing = entity.direction.facing();
    let exit = matches!(entity.settings, Some(Settings::Underground { kind }) if kind == UndergroundKind::Output);
    vec![match kind {
        "transport-belt" => Variant::BeltStraight(facing),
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
    use super::super::model::PlanId;
    use super::super::testing::{at, map, new_entity};
    use super::*;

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
