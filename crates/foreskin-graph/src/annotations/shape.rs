//! Rectangle and ellipse annotations (`ShapeAnnotationElement`, drawing a new one).

use super::MIN_SIZE;
use crate::graph::Bounds;
use crate::nodes::Point;
use crate::save::{ColorData, ShapeAnnotation};

const NEW_WIDTH: i32 = 200;
const NEW_HEIGHT: i32 = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Rectangle,
    Ellipse,
}

impl ShapeKind {
    /// `Enum.TryParse`: the name or the number; anything else is a rectangle.
    pub fn from_name(name: &str) -> Self {
        match name.trim() {
            "Ellipse" | "1" => Self::Ellipse,
            _ => Self::Rectangle,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Rectangle => "Rectangle",
            Self::Ellipse => "Ellipse",
        }
    }
}

/// How new shapes look (the `AnnotShape*` settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeDefaults {
    pub kind: ShapeKind,
    pub fill_color: ColorData,
    pub border_color: ColorData,
    pub border_width: i32,
}

impl Default for ShapeDefaults {
    fn default() -> Self {
        Self {
            kind: ShapeKind::Rectangle,
            fill_color: ColorData::new(0, 80, 140, 255),
            border_color: ColorData::new(220, 60, 120, 220),
            border_width: 2,
        }
    }
}

pub(super) fn normalize(shape: &mut ShapeAnnotation) {
    shape.shape_type = ShapeKind::from_name(&shape.shape_type).name().to_string();
}

/// The shape for a box dragged out as `zone`; `origin` is where "Add Shape" was chosen or
/// the drag was last started, which a tiny box falls back to.
pub fn drawn_shape(defaults: &ShapeDefaults, zone: Bounds, origin: Point) -> ShapeAnnotation {
    let (x, y, width, height) = if zone.width >= MIN_SIZE || zone.height >= MIN_SIZE {
        let width = zone.width.max(MIN_SIZE);
        let height = zone.height.max(MIN_SIZE);
        (zone.x + width / 2, zone.y + height / 2, width, height)
    } else {
        (origin.x, origin.y, NEW_WIDTH, NEW_HEIGHT)
    };
    ShapeAnnotation {
        shape_type: defaults.kind.name().to_string(),
        fill_color: defaults.fill_color,
        border_color: defaults.border_color,
        border_width: defaults.border_width,
        x,
        y,
        width,
        height,
    }
}
