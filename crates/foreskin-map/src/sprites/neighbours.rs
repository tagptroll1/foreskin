//! Belts and pipes look different depending on what is next to them.

use super::{Facing, Links, Variant};
use crate::geometry::{TilePosition, TileRect};
use crate::snapshot::{Entity, EntityDetails, EntityId, MapSnapshot, SurfaceId, UndergroundKind};

const BELT_LIKE: [&str; 6] = [
    "transport-belt",
    "underground-belt",
    "splitter",
    "loader",
    "loader-1x1",
    "linked-belt",
];

/// The pictures of a placed entity, in drawing order. Empty for an unknown entity.
pub fn variants_of(snapshot: &MapSnapshot, surface: SurfaceId, id: EntityId) -> Vec<Variant> {
    let Some(entity) = snapshot.surface(surface).and_then(|s| s.entity(id)) else {
        return Vec::new();
    };
    let Some(prototype) = snapshot.prototype(entity.prototype) else {
        return Vec::new();
    };
    let map = Map { snapshot, surface };
    let facing = Facing::of(entity.direction);
    match prototype.kind.as_str() {
        "transport-belt" => map.belt(entity, facing),
        "underground-belt" => vec![match entity.details {
            EntityDetails::UndergroundBelt {
                kind: UndergroundKind::Output,
            } => Variant::UndergroundOut(facing),
            _ => Variant::UndergroundIn(facing),
        }],
        "pipe" | "infinity-pipe" => vec![Variant::Pipe(map.links(entity))],
        "resource" => vec![Variant::Facing(Facing::North)],
        _ => vec![Variant::Facing(facing)],
    }
}

struct Map<'a> {
    snapshot: &'a MapSnapshot,
    surface: SurfaceId,
}

impl<'a> Map<'a> {
    /// The entities covering the tile next to `from`, with their prototype types.
    fn next_to(&self, from: TilePosition, side: Facing) -> impl Iterator<Item = (&'a str, &'a Entity)> {
        let (dx, dy) = side.step();
        let min = TilePosition::new(from.x + dx, from.y + dy);
        let rect = TileRect::new(min, TilePosition::new(min.x + 1, min.y + 1));
        let snapshot = self.snapshot;
        snapshot
            .entities_in(self.surface, rect)
            .into_iter()
            .filter_map(move |(_, entity)| {
                let prototype = snapshot.prototype(entity.prototype)?;
                Some((prototype.kind.as_str(), entity))
            })
    }

    /// The direction of travel of a belt on `side` of `tile` that outputs onto it.
    fn feeder(&self, tile: TilePosition, side: Facing) -> Option<Facing> {
        self.next_to(tile, side).find_map(|(kind, other)| {
            let travel = Facing::of(other.direction);
            let outputs = BELT_LIKE.contains(&kind) && !is_underground(other, UndergroundKind::Input);
            (outputs && travel == side.opposite()).then_some(travel)
        })
    }

    /// Whether the belt on `tile` running `travel` has something to hand its items to.
    fn feeds(&self, tile: TilePosition, travel: Facing) -> bool {
        self.next_to(tile, travel).any(|(kind, other)| {
            let facing = Facing::of(other.direction);
            match kind {
                "transport-belt" => facing != travel.opposite(),
                // The back of an exit is the tunnel.
                "underground-belt" => {
                    let into_tunnel = facing == travel && is_underground(other, UndergroundKind::Output);
                    facing != travel.opposite() && !into_tunnel
                }
                _ => BELT_LIKE.contains(&kind) && facing == travel,
            }
        })
    }

    /// As in the game: a belt fed from exactly one side and not from behind turns the corner.
    fn belt(&self, entity: &Entity, facing: Facing) -> Vec<Variant> {
        let tile = entity.position.tile();
        let behind = self.feeder(tile, facing.opposite());
        let right = self.feeder(tile, facing.turned(1));
        let left = self.feeder(tile, facing.turned(3));
        let body = match (behind, left, right) {
            (None, Some(from), None) | (None, None, Some(from)) => Variant::BeltCurve { from, to: facing },
            _ => Variant::BeltStraight(facing),
        };
        let mut variants = vec![body];
        if behind.or(left).or(right).is_none() {
            variants.push(Variant::BeltStart(facing));
        }
        if !self.feeds(tile, facing) {
            variants.push(Variant::BeltEnd(facing));
        }
        variants
    }

    /// Pipes join adjacent pipes, and pipes to ground whose open end faces them.
    fn links(&self, entity: &Entity) -> Links {
        let tile = entity.position.tile();
        let sides: Vec<Facing> = Facing::ALL
            .into_iter()
            .filter(|&side| self.is_joined(tile, side))
            .collect();
        Links::new(&sides)
    }

    fn is_joined(&self, tile: TilePosition, side: Facing) -> bool {
        self.next_to(tile, side).any(|(kind, other)| match kind {
            "pipe" | "infinity-pipe" => true,
            "pipe-to-ground" => Facing::of(other.direction) == side.opposite(),
            _ => false,
        })
    }
}

fn is_underground(entity: &Entity, wanted: UndergroundKind) -> bool {
    matches!(entity.details, EntityDetails::UndergroundBelt { kind } if kind == wanted)
}
