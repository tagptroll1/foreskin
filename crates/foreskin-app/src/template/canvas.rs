//! The centre of the template editor: a tile grid on a dark ground with the planned entities
//! over it, drawn and edited by the map's planner.

use eframe::egui::{self, Color32, Painter, Rect, Sense, Stroke};
use foreskin_data::model::DataCache;
use foreskin_map::geometry::Position;
use foreskin_map::plan::{Plan, Site};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_template::Repeat;

use super::overlay::{self, Look, Overlay, Toggles, ghost_offsets};
use super::session::SURFACE;
use crate::map::camera::Camera;
use crate::map::entities::{Frame, SpriteTextures};
use crate::map::job::LoadedMap;
use crate::map::plan::{self, Edit, Planner, View};
use crate::map::{hover, input};

const BACKGROUND: Color32 = Color32::from_rgb(24, 26, 30);
const GRID: Color32 = Color32::from_rgb(44, 48, 54);
const AXIS: Color32 = Color32::from_rgb(80, 90, 105);
/// Grid lines are never closer than this many points.
const MIN_GAP: f64 = 8.0;
const MIN_SCALE: f64 = 2.0;

pub struct Canvas {
    camera: Camera,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            camera: Camera::new(Position::new(8.0, 8.0)),
        }
    }
}

/// What the canvas is drawn with.
pub struct CanvasContext<'a> {
    pub map: &'a LoadedMap,
    pub sprites: &'a mut SpriteTextures,
    pub data: Option<&'a DataCache>,
    pub keys: bool,
    pub overlay: &'a Overlay,
    pub toggles: Toggles,
    pub repeat: Option<Repeat>,
}

/// Multiplied onto the pictures of the neighbour copies: the planned tint at about 35% alpha.
const NEIGHBOUR: Color32 = Color32::from_rgba_premultiplied(60, 72, 89, 89);

/// The tiles between grid lines: a power of two that keeps the lines apart.
pub fn grid_step(scale: f64) -> i32 {
    let mut step = 1;
    while f64::from(step) * scale < MIN_GAP && step < 1 << 20 {
        step *= 2;
    }
    step
}

fn paint_grid(painter: &Painter, camera: Camera, area: Rect) {
    painter.rect_filled(area, 0.0, BACKGROUND);
    let step = grid_step(camera.scale);
    let view = camera.visible(area);
    let first = |from: f64| (from.floor() as i32).div_euclid(step) * step;
    let line = |at: i32| if at == 0 { AXIS } else { GRID };
    let mut x = first(view.min.x);
    while f64::from(x) <= view.max.x {
        let screen = camera.to_screen(area, Position::new(f64::from(x), 0.0)).x;
        painter.vline(screen, area.y_range(), Stroke::new(1.0, line(x)));
        x += step;
    }
    let mut y = first(view.min.y);
    while f64::from(y) <= view.max.y {
        let screen = camera.to_screen(area, Position::new(0.0, f64::from(y))).y;
        painter.hline(area.x_range(), screen, Stroke::new(1.0, line(y)));
        y += step;
    }
}

impl Canvas {
    fn site(snapshot: &MapSnapshot) -> Site<'_> {
        Site {
            surface: SURFACE,
            map: Some(snapshot),
        }
    }

    /// Draws the grid and the plan and takes the input; whether the plan changed.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        planner: &mut Planner,
        plan: &mut Plan,
        context: CanvasContext<'_>,
    ) -> bool {
        let CanvasContext {
            map,
            sprites,
            data,
            keys,
            overlay,
            toggles,
            repeat,
        } = context;
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        planner.set_surface(SURFACE);
        input::apply(ui, &response, area, &mut self.camera, MIN_SCALE, keys);
        let camera = self.camera;
        let site = Self::site(&map.snapshot);
        let mut edit = Edit {
            plan: &mut *plan,
            site,
            save: None,
        };
        let view = View { camera, area };
        let changed = plan::handle(planner, ui, &response, view, &mut edit, data, keys);

        let painter = ui.painter_at(area);
        paint_grid(&painter, camera, area);
        let frame = Frame {
            painter: &painter,
            camera,
            area,
            data,
        };
        let pointer = response.hover_pos().map(|cursor| camera.to_world(area, cursor));
        if let Some(repeat) = repeat {
            for shift in ghost_offsets(repeat) {
                let pictures = (Some(map), Some(&mut *sprites));
                plan::paint_copy(planner, frame, pictures, plan.entities(SURFACE), shift, NEIGHBOUR);
            }
        }
        plan::paint(planner, frame, Some(map), Some(sprites), plan, site, pointer);
        let look = Look {
            camera,
            area,
            toggles,
            pointer,
            selection: planner.selection(),
        };
        overlay::paint(&painter, &look, overlay);
        plan::paint_status(planner, &painter, area);
        if let Some(point) = pointer {
            let lines = plan::tooltip(planner, plan, site, point, data);
            hover::show(response, lines.unwrap_or_default());
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lines_keep_their_distance() {
        assert_eq!(grid_step(16.0), 1);
        assert_eq!(grid_step(8.0), 1);
        assert_eq!(grid_step(4.0), 2);
        assert_eq!(grid_step(0.5), 16);
    }
}
