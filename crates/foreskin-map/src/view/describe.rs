//! What the hover tooltip says about an entity.

use crate::geometry::{Direction, Position};
use crate::snapshot::{Entity, EntityDetails, MapSnapshot, Priority, UndergroundKind};

/// What an internal name names, for looking up its display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Entity,
    Recipe,
    Item,
}

/// Items per second of a belt, both lanes, per tile per tick of its speed.
const ITEMS_PER_BELT_SPEED: f64 = 480.0;

pub fn direction_name(direction: Direction) -> &'static str {
    const NAMES: [&str; 16] = [
        "North",
        "North-northeast",
        "Northeast",
        "East-northeast",
        "East",
        "East-southeast",
        "Southeast",
        "South-southeast",
        "South",
        "South-southwest",
        "Southwest",
        "West-southwest",
        "West",
        "West-northwest",
        "Northwest",
        "North-northwest",
    ];
    NAMES[usize::from(direction.0 % 16)]
}

/// `123456` as `123,456`.
pub fn group_digits(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn point(position: Position) -> String {
    let round = |value: f64| (value * 100.0).round() / 100.0;
    format!("{}, {}", round(position.x), round(position.y))
}

fn priority(priority: Priority) -> &'static str {
    match priority {
        Priority::None => "none",
        Priority::Left => "left",
        Priority::Right => "right",
    }
}

/// The lines of the tooltip, the name first. `display` gives the name shown for an internal
/// one, `None` where it knows none.
pub fn describe(
    snapshot: &MapSnapshot,
    entity: &Entity,
    display: &dyn Fn(NameKind, &str) -> Option<String>,
) -> Vec<String> {
    let name = |kind: NameKind, internal: &str| display(kind, internal).unwrap_or_else(|| internal.to_string());
    let prototype = snapshot.prototype(entity.prototype);
    let title = match prototype {
        Some(prototype) => name(NameKind::Entity, &prototype.name),
        None => "Unknown".into(),
    };
    let mut lines = vec![title, format!("Position: {}", point(entity.position))];
    // Ore has no direction worth telling.
    if !matches!(entity.details, EntityDetails::Resource { .. }) {
        lines.push(format!("Direction: {}", direction_name(entity.direction)));
    }
    if let Some(speed) = prototype.and_then(|p| p.belt_speed) {
        let rate = (speed * ITEMS_PER_BELT_SPEED * 100.0).round() / 100.0;
        lines.push(format!("Speed: {rate} items/s (both lanes)"));
    }
    match &entity.details {
        EntityDetails::Plain => {}
        EntityDetails::Crafter { recipe } => lines.push(format!("Recipe: {}", name(NameKind::Recipe, recipe))),
        EntityDetails::UndergroundBelt { kind } => lines.push(match kind {
            UndergroundKind::Input => "Underground: input".into(),
            UndergroundKind::Output => "Underground: output".into(),
        }),
        EntityDetails::Splitter {
            input_priority,
            output_priority,
            filter,
        } => {
            lines.push(format!("Input priority: {}", priority(*input_priority)));
            lines.push(format!("Output priority: {}", priority(*output_priority)));
            let filter = match filter {
                Some(item) => name(NameKind::Item, item),
                None => "none".into(),
            };
            lines.push(format!("Filter: {filter}"));
        }
        EntityDetails::Inserter { pickup, drop, .. } => {
            lines.push(format!("Pickup: {}", point(*pickup)));
            lines.push(format!("Drop: {}", point(*drop)));
        }
        EntityDetails::Resource { amount } => lines.push(format!("Amount: {}", group_digits(*amount))),
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::testing::{entity, snapshot};
    use super::*;

    #[test]
    fn lines_for_an_entity() {
        assert_eq!(group_digits(7), "7");
        assert_eq!(group_digits(123_456), "123,456");
        assert_eq!(group_digits(1_000_000), "1,000,000");

        let mut ore = entity("ore", 1.5, -2.5);
        ore.2 = EntityDetails::Resource { amount: 123_456 };
        let snapshot = snapshot(vec![ore, entity("belt", 0.5, 0.5)]);
        let surface = &snapshot.surfaces[0];
        let display = |kind: NameKind, internal: &str| {
            let known = kind == NameKind::Entity && internal == "belt";
            known.then(|| "Transport belt".to_string())
        };
        assert_eq!(
            describe(&snapshot, &surface.entities[0], &display),
            ["ore", "Position: 1.5, -2.5", "Amount: 123,456"]
        );
        assert_eq!(
            describe(&snapshot, &surface.entities[1], &display),
            [
                "Transport belt",
                "Position: 0.5, 0.5",
                "Direction: North",
                "Speed: 15 items/s (both lanes)"
            ]
        );
    }
}
