//! The belt-like things on a surface, planned or built, as the belt graph takes them.
//!
//! Assumption: a belt is one flow of up to both lanes at the tier's speed. Lanes are not
//! modelled: a side-load is recorded as one, but not which lane it fills.

use crate::geometry::TilePosition;
use crate::plan::{Footprint, PlanDirection, PlanId, PlannedEntity, Priority, Settings, UndergroundKind};
use crate::snapshot::{EntityDetails, EntityId, EntityPrototype, MapSnapshot, Surface};

/// Items per second of a belt on both lanes, per tile per tick of the prototype.
pub const ITEMS_PER_SPEED: f64 = 480.0;

/// Where a piece comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    Planned(PlanId),
    Built(EntityId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Belt,
    Underground(UndergroundKind),
    Splitter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub origin: Origin,
    pub kind: Kind,
    /// The tiles taken; a splitter is two wide across its direction.
    pub footprint: Footprint,
    pub direction: PlanDirection,
    /// Same tier, same belt speed: the belt speed in millionths of a tile per tick.
    pub tier: u64,
    /// Items per second.
    pub speed: f64,
    /// How far an underground input reaches: tiles from it to its output.
    pub max_distance: u32,
    pub input_priority: Priority,
    pub output_priority: Priority,
    /// Item name of a splitter's filter.
    pub filter: Option<String>,
}

/// The tier of a belt speed in tiles per tick.
pub fn tier_of(belt_speed: f64) -> u64 {
    (belt_speed * 1e6).round().max(0.0) as u64
}

/// The belt-like kind of a prototype type.
fn kind_of(prototype_kind: &str) -> Option<Kind> {
    match prototype_kind {
        "transport-belt" => Some(Kind::Belt),
        "underground-belt" => Some(Kind::Underground(UndergroundKind::Input)),
        "splitter" => Some(Kind::Splitter),
        _ => None,
    }
}

fn piece(origin: Origin, prototype: &EntityPrototype, footprint: Footprint, direction: PlanDirection) -> Option<Piece> {
    let kind = kind_of(&prototype.kind)?;
    let belt_speed = prototype.belt_speed?;
    Some(Piece {
        origin,
        kind,
        footprint,
        direction,
        tier: tier_of(belt_speed),
        speed: belt_speed * ITEMS_PER_SPEED,
        max_distance: prototype.max_underground_distance.unwrap_or(0),
        input_priority: Priority::None,
        output_priority: Priority::None,
        filter: None,
    })
}

/// The belt-like entries of a plan; the map says what they are.
pub fn planned_pieces(map: &MapSnapshot, entities: &[PlannedEntity]) -> Vec<Piece> {
    entities
        .iter()
        .filter_map(|entity| {
            let prototype = map.prototype(map.prototype_id(&entity.name)?)?;
            let mut made = piece(
                Origin::Planned(entity.id),
                prototype,
                entity.footprint(),
                entity.direction,
            )?;
            match (&entity.settings, made.kind) {
                (Some(Settings::Underground { kind }), Kind::Underground(_)) => made.kind = Kind::Underground(*kind),
                (
                    Some(Settings::Splitter {
                        input_priority,
                        output_priority,
                        filter,
                    }),
                    Kind::Splitter,
                ) => {
                    made.input_priority = *input_priority;
                    made.output_priority = *output_priority;
                    made.filter = filter.clone();
                }
                _ => {}
            }
            Some(made)
        })
        .collect()
}

/// The belt-like entities a surface has built.
pub fn built_pieces(map: &MapSnapshot, surface: &Surface) -> Vec<Piece> {
    let mut pieces = Vec::new();
    for (index, entity) in surface.entities.iter().enumerate() {
        let Some(prototype) = map.prototype(entity.prototype) else {
            continue;
        };
        if kind_of(&prototype.kind).is_none() {
            continue;
        }
        let direction = PlanDirection::of_game(entity.direction);
        let size = (prototype.tile_width.max(1), prototype.tile_height.max(1));
        // A first guess at the top left from the middle; the footprint turns the size.
        let probe = Footprint::new(TilePosition::default(), size, direction);
        let corner = TilePosition::new(
            (entity.position.x - f64::from(probe.width) / 2.0).round() as i32,
            (entity.position.y - f64::from(probe.height) / 2.0).round() as i32,
        );
        let footprint = Footprint::new(corner, size, direction);
        let origin = Origin::Built(EntityId(index as u32));
        let Some(mut made) = piece(origin, prototype, footprint, direction) else {
            continue;
        };
        match (&entity.details, made.kind) {
            (EntityDetails::UndergroundBelt { kind }, Kind::Underground(_)) => made.kind = Kind::Underground(*kind),
            (
                EntityDetails::Splitter {
                    input_priority,
                    output_priority,
                    filter,
                },
                Kind::Splitter,
            ) => {
                made.input_priority = *input_priority;
                made.output_priority = *output_priority;
                made.filter = filter.clone();
            }
            _ => {}
        }
        pieces.push(made);
    }
    pieces
}
