//! Which layers make up each variant of an entity.

use serde_json::{Map, Value};

use super::params::frame;
use super::{Definition, Facing, Layer, Links, Variant, layers};

/// `TransportBeltAnimationSet`: the 1-based row of `animation_set` for each piece, unless the
/// prototype's `<name>_index` says otherwise.
///
/// Assumption: the corner rows (`east_to_north` and so on, named by the direction of travel
/// before and after) are not in the 2.0 documentation; these are the rows 5 to 12 that older
/// versions used.
fn belt_row(variant: Variant) -> Option<(&'static str, u32)> {
    use Facing::{East, North, South, West};
    Some(match variant {
        Variant::BeltStraight(East) => ("east", 1),
        Variant::BeltStraight(West) => ("west", 2),
        Variant::BeltStraight(North) => ("north", 3),
        Variant::BeltStraight(South) => ("south", 4),
        // The names are the side the items enter by and the side they leave by, so a belt
        // that is fed travelling west enters by its east side.
        Variant::BeltCurve { from: West, to: North } => ("east_to_north", 5),
        Variant::BeltCurve { from: South, to: East } => ("north_to_east", 6),
        Variant::BeltCurve { from: East, to: North } => ("west_to_north", 7),
        Variant::BeltCurve { from: South, to: West } => ("north_to_west", 8),
        Variant::BeltCurve { from: North, to: East } => ("south_to_east", 9),
        Variant::BeltCurve { from: West, to: South } => ("east_to_south", 10),
        Variant::BeltCurve { from: North, to: West } => ("south_to_west", 11),
        Variant::BeltCurve { from: East, to: South } => ("west_to_south", 12),
        Variant::BeltStart(South) => ("starting_south", 13),
        Variant::BeltEnd(South) => ("ending_south", 14),
        Variant::BeltStart(West) => ("starting_west", 15),
        Variant::BeltEnd(West) => ("ending_west", 16),
        Variant::BeltStart(North) => ("starting_north", 17),
        Variant::BeltEnd(North) => ("ending_north", 18),
        Variant::BeltStart(East) => ("starting_east", 19),
        Variant::BeltEnd(East) => ("ending_east", 20),
        _ => return None,
    })
}

fn belt_variants() -> impl Iterator<Item = Variant> {
    let straight_and_caps = Facing::ALL.into_iter().flat_map(|facing| {
        [
            Variant::BeltStraight(facing),
            Variant::BeltStart(facing),
            Variant::BeltEnd(facing),
        ]
    });
    let curves = Facing::ALL.into_iter().flat_map(|to| {
        [to.turned(1), to.turned(3)]
            .into_iter()
            .map(move |from| Variant::BeltCurve { from, to })
    });
    straight_and_caps.chain(curves)
}

fn belt_layer(set: &Value, variant: Variant) -> Option<Layer> {
    let (name, default) = belt_row(variant)?;
    let index = set.get(format!("{name}_index")).and_then(Value::as_f64);
    let row = index.map_or(default, |n| n as u32).max(1);
    let sheet = set.get("animation_set")?;
    // The sheet is one animation with a direction per row.
    let sheet = sheet.get("layers").and_then(|layers| layers.get(0)).unwrap_or(sheet);
    let sheet = sheet.as_object()?;
    let directions = sheet.get("direction_count").and_then(Value::as_f64);
    let directions = directions.map_or(20, |n| n as u32).max(2);
    let mut sheet = sheet.clone();
    // One row per direction, also for a belt with a single frame.
    let line_length = sheet.get("line_length").and_then(Value::as_f64);
    if line_length.is_none_or(|n| n < 1.0) {
        let frames = sheet.get("frame_count").cloned().unwrap_or_else(|| Value::from(1));
        sheet.insert("line_length".into(), frames);
    }
    frame(&sheet, row - 1, directions)
}

/// The straight belt under a hood, if the entity has one.
fn belt_under(graphics: &Map<String, Value>, facing: Facing, shift: [f64; 2]) -> Option<Layer> {
    let mut layer = belt_layer(graphics.get("belt_animation_set")?, Variant::BeltStraight(facing))?;
    layer.shift = [layer.shift[0] + shift[0], layer.shift[1] + shift[1]];
    Some(layer)
}

/// The variants of an entity and their layers, bottom first. Empty when there is no picture to
/// be made of the definition.
pub fn plan(definition: &Definition) -> Vec<(Variant, Vec<Layer>)> {
    let graphics = &definition.graphics;
    let part = |key: &str, facing: Facing| graphics.get(key).and_then(|value| layers(value, facing));
    let mut variants = Vec::new();
    let mut add = |variant: Variant, found: Option<Vec<Layer>>| {
        if let Some(found) = found {
            variants.push((variant, found));
        }
    };

    match definition.kind.as_str() {
        "transport-belt" => {
            if let Some(set) = graphics.get("belt_animation_set") {
                for variant in belt_variants() {
                    add(variant, belt_layer(set, variant).map(|layer| vec![layer]));
                }
            }
        }
        kind @ ("underground-belt" | "loader" | "loader-1x1") => {
            let structure = graphics.get("structure");
            // The belt under it runs in `facing`; the structure frame is `frame`.
            let hood = |key: &str, facing: Facing, frame: Facing| -> Option<Vec<Layer>> {
                let mut found: Vec<Layer> = belt_under(graphics, facing, [0.0; 2]).into_iter().collect();
                found.extend(layers(structure?.get(key)?, frame)?);
                Some(found)
            };
            for facing in Facing::ALL {
                if kind == "underground-belt" {
                    // Assumption: the structure frames are keyed by the side the hood is on:
                    // the entrance's hood is on the travel side, the exit's on the back side.
                    add(Variant::UndergroundIn(facing), hood("direction_in", facing, facing));
                    add(
                        Variant::UndergroundOut(facing),
                        hood("direction_out", facing, facing.turned(2)),
                    );
                } else {
                    // The export does not tell which way a loader moves items.
                    add(Variant::Facing(facing), hood("direction_in", facing, facing));
                }
            }
        }
        "splitter" => {
            for facing in Facing::ALL {
                let (dx, dy) = facing.turned(1).step();
                let (x, y) = (f64::from(dx) / 2.0, f64::from(dy) / 2.0);
                let found = part("structure", facing).map(|structure| {
                    let belts = [[-x, -y], [x, y]];
                    let mut found: Vec<Layer> = belts
                        .into_iter()
                        .filter_map(|shift| belt_under(graphics, facing, shift))
                        .collect();
                    found.extend(part("structure_patch", facing).into_iter().flatten());
                    found.extend(structure);
                    found
                });
                add(Variant::Facing(facing), found);
            }
        }
        "inserter" => {
            for facing in Facing::ALL {
                add(Variant::Facing(facing), part("platform_picture", facing));
            }
            add(Variant::HandBase, part("hand_base_picture", Facing::North));
            add(Variant::HandOpen, part("hand_open_picture", Facing::North));
        }
        "pipe" | "infinity-pipe" => {
            let pictures = graphics.get("pictures");
            for links in Links::all() {
                let picture = pictures.and_then(|pictures| {
                    // Only a lone pipe has a name some mods leave out.
                    let lone = links == Links::NONE;
                    let fallback = pictures.get("straight_vertical").filter(|_| lone);
                    pictures.get(links.picture_name()).or(fallback)
                });
                add(Variant::Pipe(links), picture.and_then(|p| layers(p, Facing::North)));
            }
        }
        // Stage 1, the richest, is the first row of the sheet.
        "resource" => add(Variant::Facing(Facing::North), part("stages", Facing::North)),
        _ => {
            for facing in Facing::ALL {
                add(Variant::Facing(facing), part("main", facing));
            }
        }
    }
    variants
}
