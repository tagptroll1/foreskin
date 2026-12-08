//! Item tabs (`ItemTabElement.Draw`).

use eframe::egui::Color32;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::session::TabView;

use super::Scene;
use super::layout::{TabBox, rect};
use super::paint::{VerticalAlign, color, points};
use super::style::Style;

const ICON_SIZE: i32 = 32;
const BORDER: i32 = 3;
/// The height of a line of text the C# element measures.
const TEXT_HEIGHT: i32 = 11;
const FONT: f32 = points(6.0);

pub fn draw(scene: &mut Scene, tab: &TabView, area: &TabBox, direction: NodeDirection) {
    let bounds = area.bounds();
    let (x, y) = (area.center.x, area.center.y);
    let (half_width, half_height) = (bounds.width / 2, bounds.height / 2);
    scene.brush.fill_round(bounds, BORDER as f32, Color32::WHITE);

    // The direction sign, unless arrows on the links show it.
    if scene.options.dynamic_link_width || !scene.options.arrows_on_links {
        let (base, tip) = match direction {
            NodeDirection::Up => (y + half_height, y - half_height),
            NodeDirection::Down => (y - half_height, y + half_height),
        };
        let corners = [(x - half_width, base), (x + half_width, base), (x, tip)];
        scene.brush.polygon(&corners, Color32::from_black_alpha(40));
    }

    scene
        .brush
        .stroke_round(bounds, BORDER as f32, 3.0, color(tab.border.color()));

    // The simple view has no rate texts or icons.
    if scene.style != Style::Regular {
        return;
    }
    let offset = (TEXT_HEIGHT + BORDER - bounds.height - 10) / 2;
    let icon_x = x - half_width + BORDER * 3 / 2;
    let (text_y, align, icon_y) = match tab.side {
        LinkType::Output => (y + offset, VerticalAlign::Top, y + half_height - BORDER - ICON_SIZE),
        LinkType::Input => (y - offset, VerticalAlign::Bottom, y - half_height + BORDER),
    };
    scene
        .brush
        .text(&tab.text, x as f32, text_y as f32, align, FONT, f32::INFINITY, false);
    scene.item_icon(tab.item, rect(icon_x, icon_y, ICON_SIZE, ICON_SIZE));
}
