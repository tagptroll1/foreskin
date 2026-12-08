//! `BeaconElement`: the beacon's modules, its icon and how many there are per assembler (at
//! high detail also in total).

use foreskin_data::model::DataCache;
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::Point;
use foreskin_graph::session::BeaconView;

use super::modules;
use crate::canvas::Scene;
use crate::canvas::layout::rect;
use crate::canvas::paint::points;
use crate::canvas::style::Detail;
use crate::canvas::tooltips::Tip;

const ICON_SIZE: i32 = 28;
const MODULE_SIZE: i32 = 12;
const SPACING: i32 = 11;
pub const WIDTH: i32 = ICON_SIZE + SPACING * 3 + 12;
pub const HEIGHT: i32 = ICON_SIZE;

/// Where up to six module icons go: pairs from the right.
const PLACES: [(i32, i32); 6] = [
    (SPACING * 2, 0),
    (SPACING * 2, SPACING),
    (SPACING, 0),
    (SPACING, SPACING),
    (0, 0),
    (0, SPACING),
];
const OFFSET: (i32, i32) = (10, 3);
/// More modules than this are counted instead of drawn.
const MAX_DOTS: usize = 8 * 4;
/// Where the counts per kind go: speed, efficiency, productivity, quality, unknown.
const COUNT_PLACES: [(i32, i32); 5] = [(0, 5), (0, 15), (22, 5), (22, 15), (0, 25)];

const MODULE_FONT: f32 = points(5.0);
const COUNT_FONT: f32 = points(8.0);

pub fn draw(scene: &mut Scene, beacon: &BeaconView, area: Bounds, node_width: i32) {
    let (x, y) = (area.x, area.y);
    let (icon, badge) = beacon.beacon.icon_layers(scene.data);
    let icon_area = rect(x + OFFSET.0 + SPACING * 3 + 2, y, ICON_SIZE, ICON_SIZE);
    let texture = scene.icon(icon);
    scene.brush.image(texture, icon_area);
    if let Some(badge) = badge {
        let texture = scene.icon(badge);
        let half = ICON_SIZE / 2;
        scene
            .brush
            .image(texture, rect(icon_area.x + half, y + half, half, half));
    }

    let installed = &beacon.modules;
    if installed.len() <= PLACES.len() {
        let origin = (x + OFFSET.0, y + OFFSET.1);
        modules::icons(scene, installed, &PLACES, origin, MODULE_SIZE);
    } else if installed.len() <= MAX_DOTS {
        modules::dots(scene, installed, 2, |i| {
            let (column, row) = (i / 4, i % 4);
            (
                x + OFFSET.0 + SPACING * 2 + MODULE_SIZE - 5 - column * 5,
                y + OFFSET.1 + 2 + row * 5,
            )
        });
    } else {
        let counts = modules::counts(scene.data, installed);
        for ((text, color), (dx, dy)) in counts.into_iter().zip(COUNT_PLACES) {
            scene.brush.label(&text, x + dx, y + dy, MODULE_FONT, color, true);
        }
    }

    let textbox = rect(x + WIDTH, y + 5, node_width / 2 - 12, 18);
    let text = if scene.options.detail == Detail::Medium {
        &beacon.count_text
    } else {
        &beacon.total_text
    };
    scene.brush.single_line(text, textbox, COUNT_FONT);
}

/// The module list over the module columns, otherwise the beacon's name.
pub fn tip(data: &DataCache, beacon: &BeaconView, area: Bounds, point: Point) -> Tip {
    let installed = &beacon.modules;
    let bottom = area.y + area.height;
    if !installed.is_empty() && point.x - area.x < SPACING * 3 + 2 {
        let offset = match installed.len() {
            3..=4 => SPACING * 4 / 2,
            5..=6 => SPACING * 3 / 2,
            _ => SPACING * 5 / 2,
        };
        Tip::below(
            Point::new(area.x + 1 + OFFSET.0 + offset, bottom),
            modules::list(data, "Beacon Modules:", installed),
        )
    } else {
        Tip::below(
            Point::new(area.x + OFFSET.0 + SPACING * 3 + 2 + ICON_SIZE / 2, bottom),
            beacon.beacon.friendly_name(data),
        )
    }
}
