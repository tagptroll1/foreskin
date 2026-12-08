//! Links as chains of cubic beziers (`BaseLinkElement`, `LinkElement` and the link width pass
//! of `ProductionGraphViewer.Paint`).

use eframe::egui::{Color32, Pos2, Shape, Stroke, Vec2};
use foreskin_data::model::DataObject;
use foreskin_graph::nodes::{NodeDirection, Point};
use foreskin_graph::session::{LinkView, Session};

use super::paint::Brush;

pub const MIN_LINK_WIDTH: f32 = 3.0;
const MAX_LINK_WIDTH: f32 = 35.0;
const CIRCLE_PULL: i32 = 100;
/// Points per bezier segment.
const STEPS: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineType {
    /// Same directions, flowing the way they point.
    Simple,
    /// Opposite directions.
    UShape,
    /// Same directions, flowing against them.
    NShape,
}

/// Start, two control points and end.
pub type Segment = [Point; 4];

pub fn curve(
    supplier: Point,
    consumer: Point,
    supplier_direction: NodeDirection,
    consumer_direction: NodeDirection,
) -> (LineType, Vec<Segment>) {
    let up = supplier_direction == NodeDirection::Up;
    // Away from the supplier's output side.
    let sign = if up { -1 } else { 1 };
    let p = Point::new;
    if supplier_direction != consumer_direction {
        let x_offset = (CIRCLE_PULL * 2).min((consumer.x - supplier.x).abs()) * (consumer.x - supplier.x).signum() / 2;
        let base = if up {
            supplier.y.min(consumer.y)
        } else {
            supplier.y.max(consumer.y)
        };
        let a = p(supplier.x, base);
        let b = p(a.x + x_offset, base + sign * CIRCLE_PULL);
        let d = p(consumer.x, base);
        let c = p(d.x - x_offset, b.y);
        let pull1 = p(supplier.x, base + sign * (CIRCLE_PULL / 2));
        let pull2 = p(supplier.x + x_offset / 2, b.y);
        let pull3 = p(consumer.x - x_offset / 2, b.y);
        let pull4 = p(consumer.x, base + sign * (CIRCLE_PULL / 2));
        let segments = vec![
            [supplier, supplier, a, a],
            [a, pull1, pull2, b],
            [b, b, c, c],
            [c, pull3, pull4, d],
            [d, d, consumer, consumer],
        ];
        return (LineType::UShape, segments);
    }

    let backwards = if up {
        consumer.y > supplier.y
    } else {
        consumer.y < supplier.y
    };
    if !backwards {
        let reach = (sign * (consumer.y - supplier.y) / 2).max(20);
        let segment = [
            supplier,
            p(supplier.x, supplier.y + sign * reach),
            p(consumer.x, consumer.y - sign * reach),
            consumer,
        ];
        return (LineType::Simple, vec![segment]);
    }

    let mid = if (supplier.x - consumer.x).abs() > 2 * CIRCLE_PULL {
        (supplier.x + consumer.x) / 2
    } else if supplier.x > consumer.x {
        supplier.x + CIRCLE_PULL * 3 / 2
    } else {
        supplier.x - CIRCLE_PULL * 3 / 2
    };
    let offset_a = (CIRCLE_PULL * 2).min((supplier.x - mid).abs()) * (mid - supplier.x).signum() / 2;
    let offset_b = (CIRCLE_PULL * 2).min((mid - consumer.x).abs()) * (consumer.x - mid).signum() / 2;
    let c = p(mid, supplier.y);
    let d = p(mid, consumer.y);
    let a = p(supplier.x + offset_a, supplier.y + sign * CIRCLE_PULL);
    let b = p(c.x - offset_a, a.y);
    let e = p(d.x + offset_b, consumer.y - sign * CIRCLE_PULL);
    let f = p(consumer.x - offset_b, e.y);
    let pull1 = p(supplier.x, supplier.y + sign * (CIRCLE_PULL / 2));
    let pull2 = p(supplier.x + offset_a / 2, a.y);
    let pull3 = p(c.x - offset_a / 2, a.y);
    let pull4 = p(c.x, pull1.y);
    let pull5 = p(c.x, consumer.y - sign * (CIRCLE_PULL / 2));
    let pull6 = p(c.x + offset_b / 2, e.y);
    let pull7 = p(consumer.x - offset_b / 2, e.y);
    let pull8 = p(consumer.x, pull5.y);
    let segments = vec![
        [supplier, pull1, pull2, a],
        [a, a, b, b],
        [b, pull3, pull4, c],
        [c, c, d, d],
        [d, pull5, pull6, e],
        [e, e, f, f],
        [f, pull7, pull8, consumer],
    ];
    (LineType::NShape, segments)
}

/// The width of a link carrying `throughput`, where the busiest link of its sort carries `max`.
pub fn link_width(throughput: f64, max: f64) -> f32 {
    let (min_width, max_width) = (f64::from(MIN_LINK_WIDTH), f64::from(MAX_LINK_WIDTH));
    (min_width + (max_width - min_width) * (throughput / max)).min(max_width) as f32
}

/// The width of every link, in the order of `links`.
pub fn link_widths(session: &Session, links: &[LinkView], dynamic: bool) -> Vec<f32> {
    if !dynamic {
        return vec![MIN_LINK_WIDTH; links.len()];
    }
    let data = session.data();
    let (mut item_max, mut fluid_max) = (0.0f64, 0.0f64);
    for link in links {
        let item = &data[link.item.item];
        let rate = session.graph().consume_rate(link.consumer, link.item).unwrap_or(0.0);
        // Foreman's own "§§" fluids count as items here, but are scaled as fluids below.
        if item.is_fluid() && !item.name().starts_with("§§") {
            fluid_max = fluid_max.max(rate);
        } else {
            item_max = item_max.max(rate);
        }
    }
    if item_max == 0.0 {
        item_max = 1.0;
    }
    if fluid_max == 0.0 {
        fluid_max = 1.0;
    }
    links
        .iter()
        .map(|link| {
            let max = if data[link.item.item].is_fluid() {
                fluid_max
            } else {
                item_max
            };
            link_width(link.throughput, max)
        })
        .collect()
}

/// The points of the whole curve, in graph coordinates.
pub fn sample(segments: &[Segment]) -> Vec<(f32, f32)> {
    let mut points: Vec<(f32, f32)> = Vec::new();
    for segment in segments {
        for step in 0..=STEPS {
            let t = step as f32 / STEPS as f32;
            let u = 1.0 - t;
            let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            let mut point = (0.0, 0.0);
            for (control, weight) in segment.iter().zip(weights) {
                point.0 += control.x as f32 * weight;
                point.1 += control.y as f32 * weight;
            }
            if points.last() != Some(&point) {
                points.push(point);
            }
        }
    }
    points
}

/// A line with round ends, `width` in graph units.
pub(super) fn draw_line(brush: &Brush, points: &[(f32, f32)], width: f32, color: Color32) {
    let screen: Vec<Pos2> = points.iter().map(|&(x, y)| brush.view.graph_to_screen(x, y)).collect();
    let (Some(&first), Some(&last)) = (screen.first(), screen.last()) else {
        return;
    };
    let width = width * brush.view.scale;
    brush.painter.add(Shape::line(screen, Stroke::new(width, color)));
    brush.painter.circle_filled(first, width / 2.0, color);
    brush.painter.circle_filled(last, width / 2.0, color);
}

/// `AdjustableArrowCap(4, 3)`: sizes are in line widths.
fn draw_arrow(brush: &Brush, points: &[(f32, f32)], width: f32, color: Color32) {
    let Some((&(x, y), rest)) = points.split_last() else {
        return;
    };
    // The direction of the last piece long enough to have one.
    let Some(direction) = rest
        .iter()
        .rev()
        .map(|&(from_x, from_y)| Vec2::new(x - from_x, y - from_y))
        .find(|d| d.length() >= 1.0)
        .map(Vec2::normalized)
    else {
        return;
    };
    let normal = Vec2::new(-direction.y, direction.x);
    let base = Vec2::new(x, y) - direction * (3.0 * width);
    let corners = [
        Vec2::new(x, y),
        base + normal * (2.0 * width),
        base - normal * (2.0 * width),
    ];
    let screen = corners.map(|c| brush.view.graph_to_screen(c.x, c.y)).to_vec();
    brush.painter.add(Shape::convex_polygon(screen, color, Stroke::NONE));
}

pub(super) fn draw(brush: &Brush, segments: &[Segment], width: f32, color: Color32, arrow: bool) {
    let points = sample(segments);
    draw_line(brush, &points, width, color);
    if arrow {
        draw_arrow(brush, &points, width, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: NodeDirection = NodeDirection::Up;
    const DOWN: NodeDirection = NodeDirection::Down;

    fn p(x: i32, y: i32) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn simple_links_pull_half_the_height_but_at_least_20() {
        let (kind, segments) = curve(p(0, 0), p(50, -200), UP, UP);
        assert_eq!(kind, LineType::Simple);
        assert_eq!(segments, [[p(0, 0), p(0, -100), p(50, -100), p(50, -200)]]);
        let (_, segments) = curve(p(0, 0), p(50, 10), DOWN, DOWN);
        assert_eq!(segments, [[p(0, 0), p(0, 20), p(50, -10), p(50, 10)]]);
    }

    #[test]
    fn opposite_directions_make_a_u() {
        let (kind, segments) = curve(p(0, 0), p(400, 50), UP, DOWN);
        assert_eq!(kind, LineType::UShape);
        assert_eq!(segments.len(), 5);
        assert_eq!(segments[1], [p(0, 0), p(0, -50), p(50, -100), p(100, -100)]);
        assert_eq!(segments[3], [p(300, -100), p(350, -100), p(400, -50), p(400, 0)]);
    }

    #[test]
    fn links_against_their_direction_make_an_n() {
        let (kind, segments) = curve(p(0, 0), p(40, 300), UP, UP);
        assert_eq!(kind, LineType::NShape);
        assert_eq!(segments.len(), 7);
        // Too close sideways: the middle goes 150 to the side of the supplier.
        assert_eq!(segments[0], [p(0, 0), p(0, -50), p(-37, -100), p(-75, -100)]);
        assert_eq!(segments[3], [p(-150, 0), p(-150, 0), p(-150, 300), p(-150, 300)]);
        assert_eq!(segments[6][3], p(40, 300));

        let (_, wide) = curve(p(0, 0), p(600, -300), DOWN, DOWN);
        assert_eq!(wide[3][0], p(300, 0));
    }

    #[test]
    fn width_grows_with_throughput_up_to_35() {
        assert_eq!(link_width(0.0, 10.0), 3.0);
        assert_eq!(link_width(5.0, 10.0), 19.0);
        assert_eq!(link_width(10.0, 10.0), 35.0);
        assert_eq!(link_width(20.0, 10.0), 35.0);
    }

    #[test]
    fn samples_start_and_end_at_the_ends() {
        let (_, segments) = curve(p(0, 0), p(400, 50), UP, DOWN);
        let points = sample(&segments);
        assert_eq!(points.first(), Some(&(0.0, 0.0)));
        assert_eq!(points.last(), Some(&(400.0, 50.0)));
    }
}
