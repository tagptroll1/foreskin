//! How completed (built) nodes stand back: washed out nodes with a check mark, and faded
//! links. Foreskin only, Foreman has nothing like it.

use eframe::egui::Color32;
use foreskin_graph::graph::Bounds;
use foreskin_graph::session::{NodeIcon, NodeView, NodeViewKind};

use super::grid::GridColors;
use super::layout::{NodeLayout, rect};
use super::link;
use super::paint::Brush;
use super::style::Style;

/// Opacity of the background colour laid over a completed node; low enough to stay readable.
const WASH_ALPHA: u8 = 100;
/// What is left of the colour of a completed node's links.
const LINK_FADE: f32 = 0.4;
pub const CHECK_COLOR: Color32 = Color32::from_rgb(60, 180, 75);
const CHECK_SIZE: i32 = 24;
const CHECK_WIDTH: f32 = 4.0;
const CHECK_INSET: i32 = 4;

/// What marks a completed node.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// Washed out, each with its corner radius: the node and what its tabs stick out of it.
    /// Empty where the node is only a line (which is faded itself) or has no picture.
    pub shade: Vec<(Bounds, f32)>,
    /// Where the check mark goes.
    pub tick: Bounds,
}

/// A link is as done as soon as either of its ends is.
pub fn link_dimmed(supplier_done: bool, consumer_done: bool) -> bool {
    supplier_done || consumer_done
}

pub fn dim(color: Color32) -> Color32 {
    color.gamma_multiply(LINK_FADE)
}

/// The colour of a link, or of the line of a simple-drawn passthrough node.
pub fn link_color(color: Color32, supplier_done: bool, consumer_done: bool) -> Color32 {
    if link_dimmed(supplier_done, consumer_done) {
        dim(color)
    } else {
        color
    }
}

fn centered(layout: &NodeLayout, size: i32) -> Bounds {
    rect(layout.center.x - size / 2, layout.center.y - size / 2, size, size)
}

fn top_right(area: Bounds) -> Bounds {
    rect(
        area.x + area.width - CHECK_SIZE - CHECK_INSET,
        area.y + CHECK_INSET,
        CHECK_SIZE,
        CHECK_SIZE,
    )
}

/// The parts of the tabs above and below the node's frame.
fn overhangs(layout: &NodeLayout) -> impl Iterator<Item = Bounds> {
    let area = layout.bounds();
    let bottom = area.y + area.height;
    let tabs = layout.inputs.iter().chain(&layout.outputs);
    tabs.filter_map(move |tab| {
        let tab = tab.bounds();
        if tab.y < area.y {
            Some(rect(tab.x, tab.y, tab.width, area.y - tab.y))
        } else if tab.y + tab.height > bottom {
            Some(rect(tab.x, bottom, tab.width, tab.y + tab.height - bottom))
        } else {
            None
        }
    })
}

/// `None` for a node that is not completed.
pub fn node_mark(view: &NodeView, layout: &NodeLayout, style: Style) -> Option<Mark> {
    if !view.completed {
        return None;
    }
    let bare = || Mark {
        shade: Vec::new(),
        tick: centered(layout, CHECK_SIZE),
    };
    if let Style::IconsOnly { size } = style {
        if view.icon == NodeIcon::None {
            return Some(bare());
        }
        let area = centered(layout, size);
        return Some(Mark {
            shade: vec![(area, 10.0)],
            tick: top_right(area),
        });
    }
    if let NodeViewKind::Passthrough { draw_as_line, .. } = view.kind
        && draw_as_line
    {
        return Some(bare());
    }
    let area = layout.bounds();
    let tabs = overhangs(layout).map(|part| (part, 5.0));
    Some(Mark {
        shade: std::iter::once((area, 10.0)).chain(tabs).collect(),
        tick: top_right(area),
    })
}

/// The canvas background, see-through.
pub fn wash(dark: bool) -> Color32 {
    let background = GridColors::new(dark).background;
    Color32::from_rgba_unmultiplied(background.r(), background.g(), background.b(), WASH_ALPHA)
}

pub fn draw_shade(brush: &Brush, mark: &Mark, dark: bool) {
    for &(area, radius) in &mark.shade {
        brush.fill_round(area, radius, wash(dark));
    }
}

pub fn draw_check(brush: &Brush, mark: &Mark) {
    let area = mark.tick;
    let at = |x: f32, y: f32| {
        (
            area.x as f32 + x * area.width as f32,
            area.y as f32 + y * area.height as f32,
        )
    };
    let points = [at(0.12, 0.55), at(0.38, 0.8), at(0.88, 0.22)];
    link::draw_line(brush, &points, CHECK_WIDTH, CHECK_COLOR);
}
