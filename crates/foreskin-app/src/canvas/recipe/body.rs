//! The inside of the node itself (`RecipeNodeElement.DetailsDraw`): at low detail the name,
//! the assembler and the productivity markers.

use eframe::egui::Color32;
use foreskin_graph::session::{NodeView, NodeViewKind, RecipeView};

use crate::canvas::Scene;
use crate::canvas::layout::{NodeLayout, rect};
use crate::canvas::paint::{VerticalAlign, points};
use crate::canvas::style::Detail;

const FONT: f32 = points(10.0);
const PRODUCTIVITY: Color32 = Color32::from_rgb(139, 0, 0);
const EXTRA_PRODUCTIVITY: Color32 = Color32::from_rgb(220, 20, 60);
const SHOWN_TICKS: usize = 6;

pub fn draw(scene: &mut Scene, view: &NodeView, layout: &NodeLayout) {
    let NodeViewKind::Recipe(recipe) = &view.kind else {
        return;
    };
    if scene.options.detail == Detail::Low {
        name_only(scene, view, recipe, layout);
    } else if recipe.has_extra_productivity {
        tick(scene, layout, 0, EXTRA_PRODUCTIVITY);
    }
}

/// The `index`th productivity marker on the left edge.
fn tick(scene: &Scene, layout: &NodeLayout, index: i32, color: Color32) {
    let area = layout.bounds();
    scene
        .brush
        .ring(rect(area.x - 1, area.y + 10 + index * 12, 6, 6), 6.0, color);
}

fn name_only(scene: &mut Scene, view: &NodeView, recipe: &RecipeView, layout: &NodeLayout) {
    let area = layout.bounds();
    let overproducing = view.outputs.iter().any(|tab| tab.overproducing);
    let (top, margin) = if overproducing { (32, 64) } else { (27, 54) };
    let text = rect(area.x + 40, area.y + top, area.width - 50, area.height - margin);
    let length = scene.brush.fitted_text(&view.text, text, VerticalAlign::Center, FONT);

    let x = layout.center.x - (area.width / 2 - 10).min(length / 2 + 32);
    let (icon, badge) = recipe.assembler.icon_layers(scene.data);
    let texture = scene.icon(icon);
    scene.brush.image(texture, rect(x, layout.center.y - 16, 32, 32));
    if let Some(badge) = badge {
        let texture = scene.icon(badge);
        scene.brush.image(texture, rect(x + 16, layout.center.y, 16, 16));
    }

    for i in 0..recipe.productivity_ticks.min(SHOWN_TICKS) {
        let extra = recipe.has_extra_productivity && i == 0;
        let color = if extra { EXTRA_PRODUCTIVITY } else { PRODUCTIVITY };
        tick(scene, layout, i as i32, color);
    }
    if recipe.productivity_ticks > SHOWN_TICKS {
        let y = area.y + 84;
        let across = rect(area.x - 4, y - 1, 12, 2);
        let down = rect(area.x + 1, y - 6, 2, 12);
        for bar in [across, down] {
            scene.brush.fill_round(bar, 0.0, PRODUCTIVITY);
        }
    }
}
