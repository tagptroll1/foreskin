//! Floating tooltips (`FloatingTooltipRenderer`, the `GetToolTips` of the elements): bubbles
//! pointing at a place in the graph, hints in the top left corner and the recipe card. They are
//! drawn in screen pixels, so zooming does not change their size.

use std::collections::BTreeSet;

use eframe::egui::{Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, TextureId, pos2, vec2};
use foreskin_data::model::{DataCache, DataObject, Icon, ItemId, RecipeId};
use foreskin_graph::links::{LinkType, temperature_range};
use foreskin_graph::nodes::{NodeDirection, NodeId, Point};
use foreskin_graph::session::{NodeView, NodeViewKind, Session};

use super::Scene;
use super::layout::{NodeLayout, TabBox, contains};
use super::paint::{Brush, points};
use super::recipe;

const BACKGROUND: Color32 = Color32::from_rgb(65, 65, 65);
const FONT: f32 = points(10.0);
const ARROW: f32 = 10.0;
const PADDING: f32 = 4.0;
const BORDER: f32 = 2.0;
/// Where the hints are, from the top left of the view.
const CORNER: f32 = 10.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tip {
    /// Where the arrow points, in graph coordinates.
    pub anchor: Point,
    pub above: bool,
    pub text: String,
}

impl Tip {
    pub fn above(anchor: Point, text: String) -> Self {
        Self {
            anchor,
            above: true,
            text,
        }
    }

    pub fn below(anchor: Point, text: String) -> Self {
        Self {
            anchor,
            above: false,
            text,
        }
    }
}

/// What hovering a place shows.
#[derive(Debug, Default, PartialEq)]
pub struct Hover {
    pub tip: Option<Tip>,
    /// The text in the top left corner.
    pub hint: Option<String>,
}

fn bubble(painter: &Painter, area: Rect) {
    painter.rect_filled(area.expand(BORDER), 3.0, Color32::BLACK);
    painter.rect_filled(area, 3.0, BACKGROUND);
}

pub fn draw(brush: &Brush, tip: &Tip) {
    let painter = brush.painter;
    let galley = painter.layout_no_wrap(tip.text.clone(), FontId::proportional(FONT), Color32::WHITE);
    let anchor = brush.view.graph_to_screen(tip.anchor.x as f32, tip.anchor.y as f32);
    let size = galley.size() + vec2(PADDING, PADDING) * 2.0;
    let away = if tip.above { -ARROW } else { ARROW };
    let top = if tip.above {
        anchor.y + away - size.y
    } else {
        anchor.y + away
    };
    let area = Rect::from_min_size(pos2(anchor.x - size.x / 2.0, top), size);
    painter.add(Shape::convex_polygon(
        vec![
            anchor,
            pos2(anchor.x - ARROW / 2.0, anchor.y + away),
            pos2(anchor.x + ARROW / 2.0, anchor.y + away),
        ],
        BACKGROUND,
        Stroke::NONE,
    ));
    bubble(painter, area);
    painter.galley(area.min + vec2(PADDING, PADDING), galley, Color32::WHITE);
}

pub fn draw_hint(brush: &Brush, text: &str) {
    let painter = brush.painter;
    let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(FONT), Color32::WHITE);
    let min = brush.view.rect.min + vec2(CORNER, CORNER);
    bubble(
        painter,
        Rect::from_min_size(min, galley.size() + vec2(PADDING, PADDING) * 2.0),
    );
    painter.galley(min + vec2(PADDING, PADDING), galley, Color32::WHITE);
}

/// The name on a tab: with the temperatures where they matter.
pub fn tab_text(session: &Session, node: &NodeView, tab: &TabBox) -> String {
    let data = session.data();
    let item = tab.item.item;
    let is_fluid = data[item].fluid.is_some();
    if let NodeViewKind::Recipe(shown) = &node.kind {
        return match tab.side {
            LinkType::Input if is_fluid => data.ingredient_friendly_name(shown.recipe.recipe, item),
            LinkType::Output if is_fluid => data.product_friendly_name(shown.recipe.recipe, item),
            _ => tab.item.friendly_name(data),
        };
    }
    if !data[item].fluid.as_ref().is_some_and(|f| f.is_temperature_dependent) {
        return tab.item.friendly_name(data);
    }
    let range = |side| temperature_range(data, session.graph(), Some(item), Some(node.id), side, true);
    // An input is the consuming end of its links, so it looks at what is produced, and back.
    let mut found = range(match tab.side {
        LinkType::Input => LinkType::Output,
        LinkType::Output => LinkType::Input,
    });
    if found.ignore && matches!(node.kind, NodeViewKind::Passthrough { .. }) {
        found = range(tab.side);
    }
    data[item].temperature_range_friendly_name(found)
}

fn node_hint(session: &Session, node: &NodeView) -> String {
    let data = session.data();
    let text = match &node.kind {
        NodeViewKind::Supplier(item) => {
            let name = item.friendly_name(data);
            format!("Left click on this node to edit quantity of {name} produced.")
        }
        NodeViewKind::Consumer(item) => {
            let name = item.friendly_name(data);
            format!("Left click on this node to edit quantity of {name} required.")
        }
        NodeViewKind::Passthrough { item, .. } => {
            let name = item.friendly_name(data);
            format!("Left click on this node to edit the throughput of {name}.")
        }
        NodeViewKind::Spoil { input, .. } => {
            let name = input.friendly_name(data);
            format!(
                "Left click on this node to edit the throughput of {name} Spoilage.\n\
                 xN quantity lists number of slots required for throughput."
            )
        }
        NodeViewKind::Plant { .. } => {
            let name = node.inputs.first().map(|tab| tab.item.friendly_name(data));
            format!(
                "Left click on this node to edit the throughput of {} Growth.\n\
                 xN quantity lists number of tiles required for throughput.",
                name.unwrap_or_default()
            )
        }
        NodeViewKind::Recipe(shown) => {
            let entity = data[shown.assembler.assembler].kind.type_name(false).to_lowercase();
            format!("Left click on this node to edit its {entity}, modules, beacon, etc.")
        }
    };
    format!("{text}\nRight click for options.")
}

/// The tooltips for `point` over `node`. `building` is the tooltip of an assembler, beacon or
/// module under it.
pub fn hover(
    session: &Session,
    node: &NodeView,
    layout: &NodeLayout,
    point: Point,
    building: impl FnOnce() -> Option<Tip>,
) -> Hover {
    let tab = layout
        .inputs
        .iter()
        .chain(&layout.outputs)
        .find(|tab| contains(tab.bounds(), point));
    if let Some(tab) = tab {
        let above = !matches!(
            (tab.side, node.direction),
            (LinkType::Input, NodeDirection::Up) | (LinkType::Output, NodeDirection::Down)
        );
        return Hover {
            tip: Some(Tip {
                anchor: tab.connection_point(node.direction),
                above,
                text: tab_text(session, node, tab),
            }),
            hint: Some("Drag to create a new connection.\nRight click for options.".to_string()),
        };
    }
    match recipe::notice_tip(node, layout, point).or_else(building) {
        Some(tip) => Hover {
            tip: Some(tip),
            hint: None,
        },
        None => Hover {
            tip: None,
            hint: Some(node_hint(session, node)),
        },
    }
}

/// `GraphicsStuff.DoubleToEnergy`.
pub fn energy(value: f64, unit: &str) -> String {
    let size = value.abs();
    let (scale, prefix) = [(1e12, "P"), (1e9, "G"), (1e6, "M"), (1e3, "K")]
        .into_iter()
        .find(|&(scale, _)| size >= scale)
        .unwrap_or((1.0, ""));
    format!("{} {prefix}{unit}", two_decimals(value / scale))
}

/// The C# format "0.##".
fn two_decimals(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The sums shown while a selection box is dragged.
pub fn selection_summary(nodes: &[NodeView], boxed: &BTreeSet<NodeId>) -> String {
    let (mut consumption, mut production, mut buildings) = (0.0, 0.0, 0.0);
    let (mut recipes, mut beacons) = (0, 0);
    for node in nodes.iter().filter(|node| boxed.contains(&node.id)) {
        let NodeViewKind::Recipe(shown) = &node.kind else {
            continue;
        };
        let totals = &shown.totals;
        consumption += totals.assembler_electrical_consumption + totals.beacon_electrical_consumption;
        production += totals.generator_electrical_production;
        buildings += node.actual_set_value;
        recipes += 1;
        beacons += totals.beacons;
    }
    format!(
        "Power consumption: {}\nPower production: {}\nRecipe count: {recipes}\nBuilding count: {}\nBeacon count: {beacons}",
        energy(consumption, "W"),
        energy(production, "W"),
        f64::ceil(buildings) as i64,
    )
}

const SECTION_WIDTH: f32 = 200.0;
const SECTION: Color32 = Color32::from_rgb(40, 40, 40);

/// `RecipePainter` for one recipe, to the right of `anchor` (screen coordinates).
pub(super) fn draw_recipe(scene: &mut Scene, node: &NodeView, anchor: Pos2, abbreviate: bool) {
    let NodeViewKind::Recipe(shown) = &node.kind else {
        return;
    };
    let data = scene.data;
    let painter = scene.brush.painter.clone();
    let mut icon = |icon: &Icon| scene.icon(icon);
    recipe_card(&painter, data, &mut icon, shown.recipe.recipe, anchor, abbreviate);
}

/// The science packs listed per alternative.
fn science_packs(data: &DataCache, id: RecipeId, abbreviate: bool) -> Vec<Vec<ItemId>> {
    data[id]
        .unlock_science_packs
        .iter()
        .map(|list| {
            // A pack another listed one needs is left out.
            let implied = |pack| {
                abbreviate
                    && list.iter().any(|other| {
                        let needed = data.science_pack_prerequisites().get(other);
                        needed.is_some_and(|set| set.contains(pack))
                    })
            };
            list.iter().copied().filter(|&pack| !implied(pack)).collect()
        })
        .collect()
}

fn pack_row_height(abbreviate: bool) -> f32 {
    if abbreviate { 40.0 } else { 30.0 }
}

pub fn recipe_card_height(data: &DataCache, id: RecipeId, abbreviate: bool) -> f32 {
    let recipe = &data[id];
    let rows = (recipe.ingredients.len() + recipe.products.len()) as f32;
    130.0 + rows * 40.0 + recipe.unlock_science_packs.len() as f32 * pack_row_height(abbreviate)
}

/// The recipe card, also shown by the recipe chooser (`RecipeToolTip`).
pub fn recipe_card(
    painter: &Painter,
    data: &DataCache,
    icon: &mut dyn FnMut(&Icon) -> TextureId,
    id: RecipeId,
    anchor: Pos2,
    abbreviate: bool,
) {
    let recipe = &data[id];
    let packs = science_packs(data, id, abbreviate);
    let pack_row = pack_row_height(abbreviate);
    let height = recipe_card_height(data, id, abbreviate);

    let min = pos2(anchor.x + ARROW, anchor.y - height / 2.0);
    painter.add(Shape::convex_polygon(
        vec![
            anchor,
            pos2(min.x, anchor.y - ARROW / 2.0),
            pos2(min.x, anchor.y + ARROW / 2.0),
        ],
        BACKGROUND,
        Stroke::NONE,
    ));
    bubble(painter, Rect::from_min_size(min, vec2(SECTION_WIDTH, height)));

    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let image = |texture, x: f32, y: f32, size: f32| {
        let area = Rect::from_min_size(pos2(min.x + x, min.y + y), vec2(size, size));
        painter.image(texture, area, uv, Color32::WHITE);
    };
    let section = |y: f32, tall: f32| {
        let area = Rect::from_min_size(pos2(min.x, min.y + y), vec2(SECTION_WIDTH, tall));
        painter.rect_filled(area, 0.0, SECTION);
    };
    let text = |content: &str, x: f32, y: f32, size: f32, width: f32| {
        let mut size = points(size);
        let galley = loop {
            let font = FontId::proportional(size);
            let galley = painter.layout_no_wrap(content.to_string(), font, Color32::WHITE);
            if galley.size().x <= width || size <= points(4.0) {
                break galley;
            }
            size -= points(0.5);
        };
        painter.galley(pos2(min.x + x, min.y + y), galley, Color32::WHITE);
    };

    section(0.0, 40.0);
    image(icon(&recipe.base.icon), 4.0, 4.0, 32.0);
    text(recipe.base.friendly_name(), 42.0, 13.0, 8.0, SECTION_WIDTH - 48.0);

    let mut y = 44.0;
    let ingredients = recipe.ingredients.iter().map(|i| {
        let name = data.ingredient_friendly_name(id, i.item);
        (i.item, i.amount, name)
    });
    let products = recipe.products.iter().map(|p| {
        let name = data.product_friendly_name(id, p.item);
        (p.item, p.amount, name)
    });
    let lists = [
        ("Ingredients:", ingredients.collect::<Vec<_>>()),
        ("Products:", products.collect()),
    ];
    for (title, list) in lists {
        section(y, 20.0);
        text(title, 4.0, y + 2.0, 8.0, SECTION_WIDTH);
        y += 22.0;
        for (item, amount, name) in list {
            image(icon(&data[item].base().icon), 14.0, y + 4.0, 32.0);
            text(&name, 52.0, y + 4.0, 7.8, SECTION_WIDTH - 58.0);
            let amount = format!("{}x", two_decimals(amount));
            text(&amount, 52.0, y + 20.0, 8.0, SECTION_WIDTH - 58.0);
            y += 40.0;
        }
    }

    section(y, 22.0);
    let any = if packs.len() > 1 { " (any)" } else { "" };
    let title = if abbreviate {
        format!("Key required science packs{any}:")
    } else {
        format!("Required science packs{any}:")
    };
    text(&title, 4.0, y + 4.0, 8.0, SECTION_WIDTH - 8.0);
    y += 22.0;
    let size = if abbreviate { 32.0 } else { 24.0 };
    for list in packs {
        let each = size_for(size, list.len());
        for (index, pack) in list.into_iter().enumerate() {
            image(icon(&data[pack].base().icon), 4.0 + index as f32 * each, y + 3.0, each);
        }
        y += pack_row;
    }
}

/// Icons shrink so that a row of science packs fits.
fn size_for(size: f32, count: usize) -> f32 {
    (SECTION_WIDTH as usize - 8)
        .checked_div(count)
        .map_or(size, |fit| size.min(fit as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_texts() {
        assert_eq!(energy(0.0, "W"), "0 W");
        assert_eq!(energy(999.0, "W"), "999 W");
        assert_eq!(energy(1500.0, "W"), "1.5 KW");
        assert_eq!(energy(-2_346_000.0, "W"), "-2.35 MW");
        assert_eq!(energy(3e12, "W"), "3 PW");
    }
}
