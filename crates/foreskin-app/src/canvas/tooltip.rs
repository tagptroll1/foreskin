//! A floating tooltip pointing at a place in the graph (`FloatingTooltipRenderer`). It is
//! drawn in screen pixels, so zooming does not change its size.

use eframe::egui::{Color32, FontId, Rect, Shape, Stroke, pos2, vec2};
use foreskin_graph::nodes::Point;

use super::paint::{Brush, points};

const BACKGROUND: Color32 = Color32::from_rgb(65, 65, 65);
const FONT: f32 = points(10.0);
const ARROW: f32 = 10.0;
const PADDING: f32 = 4.0;
const BORDER: f32 = 2.0;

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
    painter.rect_filled(area.expand(BORDER), 3.0, Color32::BLACK);
    painter.rect_filled(area, 3.0, BACKGROUND);
    painter.galley(area.min + vec2(PADDING, PADDING), galley, Color32::WHITE);
}
