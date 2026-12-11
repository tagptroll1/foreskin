//! Blocks over the planned machines: a rounded outline with the name, the ports on it as item
//! icons, and the links between ports with their rates.

use eframe::egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, StrokeKind, vec2};
use foreskin_data::model::DataCache;
use foreskin_map::geometry::{Position, TilePosition, TileRect};
use foreskin_map::plan::block::{link_rates, port_tiles};
use foreskin_map::plan::{LinkTarget, Plan, PortKind, Site};
use foreskin_map::view::{NameKind, WorldRect};

use super::blocks::{GraphInfo, link_tiles, port_at};
use super::{Drag, Planner};
use crate::map::entities::{Frame, full_uv};
use crate::map::hover::display_name;

const OUTLINE: Color32 = Color32::from_rgb(130, 190, 255);
const LINKED: Color32 = Color32::from_rgb(110, 220, 120);
const WARNING: Color32 = Color32::from_rgb(255, 150, 40);
const INPUT: Color32 = Color32::from_rgb(90, 150, 255);
const OUTPUT: Color32 = Color32::from_rgb(255, 170, 60);
const LINK: Color32 = Color32::from_rgb(210, 210, 210);

/// `15` for 15.0, `1.875` for 1.875.
pub(super) fn rate_text(rate: f64) -> String {
    let text = format!("{rate:.3}");
    format!("{}/s", text.trim_end_matches('0').trim_end_matches('.'))
}

fn tile_world(tile: TilePosition) -> WorldRect {
    let min = Position::new(f64::from(tile.x), f64::from(tile.y));
    WorldRect::new(min, Position::new(min.x + 1.0, min.y + 1.0))
}

fn bounds_world(bounds: TileRect) -> WorldRect {
    let min = Position::new(f64::from(bounds.min.x), f64::from(bounds.min.y));
    WorldRect::new(min, Position::new(f64::from(bounds.max.x), f64::from(bounds.max.y)))
}

fn center(frame: Frame<'_>, tile: TilePosition) -> Pos2 {
    frame.camera.screen_rect(frame.area, tile_world(tile)).center()
}

fn paint_icon(planner: &mut Planner, frame: Frame<'_>, name: &str, at: Rect, fallback: Color32) {
    let icon = frame
        .data
        .and_then(|data| planner.icons.get(frame.painter.ctx(), data, name));
    match icon {
        Some(icon) => {
            frame.painter.image(icon, at, full_uv(), Color32::WHITE);
        }
        None => {
            frame.painter.circle_filled(at.center(), at.width() / 2.0, fallback);
        }
    }
}

fn arrow_head(frame: Frame<'_>, from: Pos2, to: Pos2) {
    let along = (to - from).normalized();
    if !along.is_finite() {
        return;
    }
    let side = vec2(-along.y, along.x);
    let back = to - along * 10.0;
    let points = vec![to, back + side * 5.0, back - side * 5.0];
    frame.painter.add(Shape::convex_polygon(points, LINK, Stroke::NONE));
}

fn paint_links(planner: &mut Planner, frame: Frame<'_>, plan: &Plan, surface: &str) {
    let links = plan.links(surface);
    let info = planner.info.clone();
    let rates = link_rates(links, |port| info.rate(port));
    for (link, rate) in links.iter().zip(rates) {
        let Some((port, other)) = link_tiles(plan, surface, link) else {
            continue;
        };
        // A source feeds its port, everything else leaves it.
        let (from, to) = match link.to {
            LinkTarget::Source(_) => (center(frame, other), center(frame, port)),
            _ => (center(frame, port), center(frame, other)),
        };
        frame.painter.line_segment([from, to], Stroke::new(2.0, LINK));
        arrow_head(frame, from, to);
        let middle = from.lerp(to, 0.5);
        let flow = match &link.to {
            LinkTarget::Port(port) => plan.block(surface, port.block).and_then(|b| b.port(port.port)),
            _ => plan
                .block(surface, link.from.block)
                .and_then(|b| b.port(link.from.port)),
        };
        if let Some(flow) = flow.map(|port| port.flow.name.clone()) {
            let side = (frame.camera.scale as f32 * 0.8).clamp(10.0, 24.0);
            let icon = Rect::from_center_size(middle, vec2(side, side));
            paint_icon(planner, frame, &flow, icon, LINK);
        }
        let font = FontId::proportional(12.0);
        let label = rate_text(rate);
        frame.painter.text(
            middle + vec2(0.0, 14.0),
            Align2::CENTER_TOP,
            label,
            font,
            Color32::WHITE,
        );
        if let LinkTarget::Sink(marker) | LinkTarget::Source(marker) = &link.to {
            let at = frame.camera.screen_rect(frame.area, tile_world(marker.position));
            frame
                .painter
                .rect_stroke(at, 3.0, Stroke::new(2.0, LINK), StrokeKind::Inside);
        }
    }
}

/// Draws the blocks and links of the surface, and a link being dragged.
pub(super) fn paint(planner: &mut Planner, frame: Frame<'_>, plan: &Plan, site: Site<'_>) {
    let surface = site.surface;
    for block in plan.blocks(surface) {
        let Some(bounds) = plan.block_bounds(surface, block.id) else {
            continue;
        };
        let rect = frame.camera.screen_rect(frame.area, bounds_world(bounds)).expand(2.0);
        let color = if block.graph_node.is_some() { LINKED } else { OUTLINE };
        frame
            .painter
            .rect_stroke(rect, 6.0, Stroke::new(2.0, color), StrokeKind::Outside);
        let font = FontId::proportional(13.0);
        let title = format!("{}x {}", block.members.len(), block.name);
        frame.painter.text(
            rect.left_top() + vec2(0.0, -4.0),
            Align2::LEFT_BOTTOM,
            title,
            font.clone(),
            Color32::WHITE,
        );
        if let Some(note) = planner.info.mismatch.get(&block.id) {
            let at = rect.left_top() + vec2(0.0, -20.0);
            frame.painter.text(at, Align2::LEFT_BOTTOM, note, font, WARNING);
        }
        let tiles = port_tiles(block, bounds);
        for (port, tile) in block.ports.iter().zip(tiles) {
            let at = frame.camera.screen_rect(frame.area, tile_world(tile));
            let edge = if port.kind == PortKind::Input { INPUT } else { OUTPUT };
            frame
                .painter
                .rect_filled(at.shrink(1.0), 3.0, Color32::from_black_alpha(170));
            frame
                .painter
                .rect_stroke(at.shrink(1.0), 3.0, Stroke::new(1.5, edge), StrokeKind::Inside);
            paint_icon(planner, frame, &port.flow.name, at.shrink(at.width() * 0.2), edge);
        }
    }
    paint_links(planner, frame, plan, surface);
    if let Some(Drag::Link { from, to }) = planner.drag {
        let tiles = plan
            .block(surface, from.block)
            .zip(plan.block_bounds(surface, from.block));
        let start = tiles.and_then(|(block, bounds)| port_tiles(block, bounds).get(from.port as usize).copied());
        if let Some(start) = start {
            let end = frame.camera.to_screen(frame.area, to);
            frame
                .painter
                .line_segment([center(frame, start), end], Stroke::new(2.0, Color32::WHITE));
        }
    }
}

/// What the tooltip says over a port.
pub(super) fn port_lines(
    planner: &Planner,
    plan: &Plan,
    surface: &str,
    point: Position,
    data: Option<&DataCache>,
) -> Option<Vec<String>> {
    let port_ref = port_at(plan, surface, point)?;
    let block = plan.block(surface, port_ref.block)?;
    let port = block.port(port_ref.port)?;
    let named = data.and_then(|data| display_name(data, NameKind::Item, &port.flow.name));
    let name = named.unwrap_or_else(|| port.flow.name.clone());
    let kind = if port.kind == PortKind::Input {
        "Input"
    } else {
        "Output"
    };
    let info: &GraphInfo = &planner.info;
    Some(vec![format!("{kind}: {name}"), rate_text(info.rate(port_ref))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_drop_trailing_zeros() {
        assert_eq!(rate_text(15.0), "15/s");
        assert_eq!(rate_text(1.875), "1.875/s");
        assert_eq!(rate_text(0.0), "0/s");
        assert_eq!(rate_text(0.30000001), "0.3/s");
    }
}
