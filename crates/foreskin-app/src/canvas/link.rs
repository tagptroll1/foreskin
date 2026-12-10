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
    stroke(brush, points, width, color, true);
}

/// A line with a round start, and a round end if `round_end`.
fn stroke(brush: &Brush, points: &[(f32, f32)], width: f32, color: Color32, round_end: bool) {
    let screen: Vec<Pos2> = points.iter().map(|&(x, y)| brush.view.graph_to_screen(x, y)).collect();
    let (Some(&first), Some(&last)) = (screen.first(), screen.last()) else {
        return;
    };
    let width = width * brush.view.scale;
    brush.painter.add(Shape::line(screen, Stroke::new(width, color)));
    brush.painter.circle_filled(first, width / 2.0, color);
    if round_end {
        brush.painter.circle_filled(last, width / 2.0, color);
    }
}

/// How far the line reaches into the arrowhead, so that no seam shows between them.
const ARROW_OVERLAP: f32 = 1.0;

/// Where an arrowhead and the line leading into it go, in graph coordinates.
#[derive(Debug)]
struct Arrow {
    /// The line, ending just inside the base of the head. Empty if the head covers the whole link.
    line: Vec<(f32, f32)>,
    /// The tip, then the two corners of the base.
    head: [(f32, f32); 3],
}

/// `AdjustableArrowCap(4, 3)`: sizes are in line widths. The middle of the base is where the
/// link is the arrow's length away from its end, so that the line enters the head there even
/// where it bends. `None` if the points are all in one place, which gives no direction.
fn arrow(points: &[(f32, f32)], width: f32) -> Option<Arrow> {
    let tip_point = *points.last()?;
    let tip = Vec2::new(tip_point.0, tip_point.1);
    let at = |(x, y): (f32, f32)| Vec2::new(x, y);
    let length = 3.0 * width;
    // The last sample outside the arrow's length; the base is between it and the next one.
    let outside = points.iter().rposition(|&p| (at(p) - tip).length() >= length);
    let (direction, mut line) = match outside {
        Some(index) => {
            let outer = at(points[index]);
            let inner = points.get(index + 1).map_or(tip, |&p| at(p));
            // Where the piece from `inner` to `outer` crosses the circle around the tip.
            let from_tip = inner - tip;
            let piece = outer - inner;
            let (a, b) = (piece.length_sq(), from_tip.dot(piece));
            let c = from_tip.length_sq() - length * length;
            let t = ((b * b - a * c).max(0.0).sqrt() - b) / a;
            let base = inner + piece * t.clamp(0.0, 1.0);
            let direction = (tip - base).normalized();
            // A sample all but at the base would give the last piece no direction.
            let mut line: Vec<(f32, f32)> = points[..=index]
                .iter()
                .copied()
                .filter(|&p| (at(p) - base).length() > 0.1)
                .collect();
            line.push((base.x, base.y));
            (direction, line)
        }
        // Shorter than the arrow: point away from the start.
        None => {
            let from = points.iter().map(|&p| at(p)).find(|&p| (tip - p).length() > 0.0)?;
            ((tip - from).normalized(), Vec::new())
        }
    };
    if let Some(&(x, y)) = line.last() {
        line.push((x + direction.x * ARROW_OVERLAP, y + direction.y * ARROW_OVERLAP));
    }
    let normal = Vec2::new(-direction.y, direction.x);
    let base = tip - direction * length;
    let corners = [base + normal * (2.0 * width), base - normal * (2.0 * width)];
    Some(Arrow {
        line,
        head: [tip_point, (corners[0].x, corners[0].y), (corners[1].x, corners[1].y)],
    })
}

pub(super) fn draw(brush: &Brush, segments: &[Segment], width: f32, color: Color32, arrowed: bool) {
    let points = sample(segments);
    let Some(Arrow { line, head }) = arrowed.then(|| arrow(&points, width)).flatten() else {
        draw_line(brush, &points, width, color);
        return;
    };
    stroke(brush, &line, width, color, false);
    let screen = head.map(|(x, y)| brush.view.graph_to_screen(x, y)).to_vec();
    brush.painter.add(Shape::convex_polygon(screen, color, Stroke::NONE));
}

#[cfg(test)]
mod tests {
    use eframe::egui::{self, Rect};

    use super::super::transform::Viewport;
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

    fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
        (a.0 - b.0).hypot(a.1 - b.1)
    }

    fn distance_to_curve(point: (f32, f32), curve: &[(f32, f32)]) -> f32 {
        curve
            .windows(2)
            .map(|piece| {
                let (a, b) = (piece[0], piece[1]);
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let t = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                distance(point, (a.0 + dx * t, a.1 + dy * t))
            })
            .fold(f32::INFINITY, f32::min)
    }

    fn base_center(head: [(f32, f32); 3]) -> (f32, f32) {
        ((head[1].0 + head[2].0) / 2.0, (head[1].1 + head[2].1) / 2.0)
    }

    /// Short, wide, U and N shaped links, with nodes facing both ways.
    fn shapes() -> Vec<Vec<(f32, f32)>> {
        let mut shapes = Vec::new();
        for (direction, sign) in [(UP, -1), (DOWN, 1)] {
            let other = if direction == UP { DOWN } else { UP };
            for (end, end_direction) in [
                (p(0, 30 * sign), direction),
                (p(15, 20 * sign), direction),
                (p(300, 20 * sign), direction),
                (p(-600, 40 * sign), direction),
                (p(300, 20), other),
                (p(0, 20), other),
                (p(40, -300 * sign), direction),
                (p(600, -300 * sign), direction),
            ] {
                shapes.push(sample(&curve(p(0, 0), end, direction, end_direction).1));
            }
        }
        shapes
    }

    #[test]
    fn the_line_enters_the_arrow_at_the_middle_of_its_base() {
        let (kind, segments) = curve(p(0, 0), p(300, -20), UP, UP);
        assert_eq!(kind, LineType::Simple);
        let sharp = sample(&segments);
        for points in shapes().into_iter().chain([sharp]) {
            let Arrow { line, head } = arrow(&points, MIN_LINK_WIDTH).unwrap();
            let base = base_center(head);
            assert!(distance_to_curve(base, &points) < 0.5, "{base:?}");
            assert!((distance(base, head[0]) - 9.0).abs() < 0.01);
            assert_eq!(line.first(), points.first());
            let end = line[line.len() - 1];
            assert!(distance(line[line.len() - 2], base) < 0.01);
            assert!((distance(end, base) - ARROW_OVERLAP).abs() < 0.01);
        }
    }

    #[test]
    fn the_arrow_tip_is_the_end_and_the_line_stops_short_of_it() {
        for points in shapes() {
            let Arrow { line, head } = arrow(&points, MIN_LINK_WIDTH).unwrap();
            let tip = head[0];
            assert_eq!(Some(&tip), points.last());
            let end = line[line.len() - 1];
            assert!((distance(end, tip) - (9.0 - ARROW_OVERLAP)).abs() < 0.01);
            // Nothing from the curve's final approach is drawn. A U shape may pass its own end
            // earlier on, so the whole line need not stay away from the tip.
            let approach = points.iter().rposition(|&p| distance(p, tip) >= 9.0).unwrap();
            let samples = &line[..line.len() - 2];
            assert!(samples.iter().all(|p| points[..=approach].contains(p)));
        }
    }

    #[test]
    fn a_straight_link_has_a_symmetric_arrow() {
        let (_, segments) = curve(p(0, 0), p(0, -200), UP, UP);
        let Arrow { line, head } = arrow(&sample(&segments), MIN_LINK_WIDTH).unwrap();
        assert_eq!(head, [(0.0, -200.0), (6.0, -191.0), (-6.0, -191.0)]);
        assert!(line.iter().all(|&(x, _)| x == 0.0));
    }

    #[test]
    fn a_link_shorter_than_its_arrow_has_only_the_head() {
        let short = arrow(&[(0.0, 0.0), (0.0, -2.0), (0.0, -4.0)], MIN_LINK_WIDTH).unwrap();
        assert_eq!(short.head, [(0.0, -4.0), (6.0, 5.0), (-6.0, 5.0)]);
        assert!(short.line.is_empty());
        // Without any length there is no direction.
        assert!(arrow(&[(5.0, 5.0)], MIN_LINK_WIDTH).is_none());
        assert!(arrow(&[], MIN_LINK_WIDTH).is_none());
    }

    fn painted(segments: &[Segment], arrowed: bool) -> Vec<Shape> {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let brush = Brush {
                painter: ui.painter(),
                view: Viewport::new(p(0, 0), 1.0, Rect::ZERO),
            };
            draw(&brush, segments, MIN_LINK_WIDTH, Color32::RED, arrowed);
        });
        // No textures are wanted, but egui insists that they are dealt with.
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .filter(|shape| *shape != Shape::Noop)
            .collect()
    }

    #[test]
    fn only_a_plain_link_has_a_round_end() {
        let (_, segments) = curve(p(0, 0), p(0, -200), UP, UP);
        let caps = |shapes: &[Shape]| -> Vec<Pos2> {
            shapes
                .iter()
                .filter_map(|shape| match shape {
                    Shape::Circle(circle) => Some(circle.center),
                    _ => None,
                })
                .collect()
        };
        let (start, end) = (Pos2::new(0.0, 0.0), Pos2::new(0.0, -200.0));
        assert_eq!(caps(&painted(&segments, false)), [start, end]);
        let arrowed = painted(&segments, true);
        assert_eq!(caps(&arrowed), [start]);
        // The line, its start and the head.
        assert_eq!(arrowed.len(), 3);
    }
}
