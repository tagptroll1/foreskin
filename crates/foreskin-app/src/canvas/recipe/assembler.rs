//! `AssemblerElement`: the module column, the building's icon, its percentages (high detail)
//! and how many are needed.

use eframe::egui::Color32;
use foreskin_data::model::DataCache;
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::Point;
use foreskin_graph::session::RecipeView;

use super::modules;
use crate::canvas::Scene;
use crate::canvas::layout::rect;
use crate::canvas::paint::points;
use crate::canvas::style::Detail;
use crate::canvas::tooltips::Tip;

const ICON_SIZE: i32 = 54;
const MODULE_SIZE: i32 = 13;
const SPACING: i32 = 12;
pub const WIDTH: i32 = ICON_SIZE + SPACING * 2 + 2;
pub const HEIGHT: i32 = ICON_SIZE;

/// Where up to six module icons go: the right column first.
const PLACES: [(i32, i32); 6] = [
    (SPACING, 0),
    (SPACING, SPACING),
    (SPACING, SPACING * 2),
    (0, 0),
    (0, SPACING),
    (0, SPACING * 2),
];
const OFFSET_Y: i32 = 5;
/// More modules than this are counted instead of drawn.
const MAX_DOTS: usize = 4 * 7;

const MODULE_FONT: f32 = points(6.0);
const INFO_FONT: f32 = points(5.0);
const COUNT_FONT: f32 = points(14.0);

pub fn draw(scene: &mut Scene, recipe: &RecipeView, area: Bounds, node_width: i32) {
    let (x, y) = (area.x, area.y);
    let (icon, badge) = recipe.assembler.icon_layers(scene.data);
    let icon_area = rect(x + SPACING * 2 + 2, y, ICON_SIZE, ICON_SIZE);
    let texture = scene.icon(icon);
    scene.brush.image(texture, icon_area);
    if let Some(badge) = badge {
        let texture = scene.icon(badge);
        let half = ICON_SIZE / 2;
        scene
            .brush
            .image(texture, rect(icon_area.x + half, y + half, half, half));
    }

    let installed = &recipe.assembler_modules;
    if installed.len() <= PLACES.len() {
        modules::icons(scene, installed, &PLACES, (x, y + OFFSET_Y), MODULE_SIZE);
    } else if installed.len() <= MAX_DOTS {
        modules::dots(scene, installed, 3, |i| {
            let (column, row) = (i / 7, i % 7);
            (x + SPACING + MODULE_SIZE - 3 - column * 7, y + OFFSET_Y + row * 7)
        });
    } else {
        for (row, (text, color)) in modules::counts(scene.data, installed).into_iter().enumerate() {
            let top = y + 10 * (row as i32 + 1);
            scene.brush.label(&text, x, top, MODULE_FONT, color, true);
        }
    }

    // The building count sits below whatever info text there is.
    let mut count_y = y + 10;
    if scene.options.detail == Detail::High && !recipe.info_labels.is_empty() {
        // Generators have a single line, lower down.
        let generator = recipe.info_labels == "Power:";
        let (left, top) = if generator {
            (x + WIDTH, y + 10)
        } else {
            (x + WIDTH + 2, y)
        };
        let info = |text: &str, left| scene.brush.label(text, left, top, INFO_FONT, Color32::BLACK, false);
        info(&recipe.info_labels, left);
        info(&recipe.info_values, x + WIDTH + 26);
        count_y = y + if generator { 24 } else { 28 };
    }
    let textbox = rect(x + WIDTH, count_y, node_width / 2 - 20, 30);
    let count = &recipe.assembler_count_text;
    scene.brush.single_line(count, textbox, COUNT_FONT);
}

/// The module list over the module column, otherwise the assembler's name.
pub fn tip(data: &DataCache, recipe: &RecipeView, area: Bounds, point: Point) -> Tip {
    let installed = &recipe.assembler_modules;
    if point.x - area.x < SPACING * 2 + 2 && !installed.is_empty() {
        let offset = match installed.len() {
            4..=6 => SPACING,
            _ => SPACING * 3 / 2,
        };
        Tip::above(
            Point::new(area.x + 1 + offset, area.y),
            modules::list(data, "Assembler Modules:", installed),
        )
    } else {
        Tip::above(
            Point::new(area.x + SPACING * 2 + 2 + ICON_SIZE / 2, area.y),
            recipe.assembler.friendly_name(data),
        )
    }
}
