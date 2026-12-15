//! Drawing pieces shared by the two editors.

use eframe::egui::{self, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use foreskin_data::model::{DataCache, DataObject, Icon, QualityId};

use super::number::{decimals, trimmed};
use crate::icons::IconTextures;

pub const SELECTED: Color32 = Color32::from_rgb(255, 140, 0);
pub const ISSUE: Color32 = Color32::from_rgb(139, 0, 0);
/// Side of an icon button.
pub const CELL: f32 = 32.0;
/// Share of an icon covered by its quality badge.
const QUALITY_BADGE: f32 = 0.5;

pub struct Painting<'a> {
    pub data: &'a DataCache,
    pub textures: &'a mut IconTextures,
}

impl Painting<'_> {
    fn image(&mut self, ui: &Ui, icon: &Icon, area: Rect) {
        let texture = self.textures.icon(ui.ctx(), &self.data.icons, icon).id();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture, area, uv, Color32::WHITE);
    }

    /// An icon button; qualities other than the default one are badged.
    pub fn button(&mut self, ui: &mut Ui, icon: &Icon, quality: Option<QualityId>, fill: Option<Color32>) -> Response {
        let (area, response) = ui.allocate_exact_size(vec2(CELL, CELL), Sense::click());
        if let Some(fill) = fill {
            ui.painter().rect_filled(area, 0.0, fill);
        }
        self.image(ui, icon, area.shrink(1.0));
        if let Some(quality) = quality.filter(|&q| q != self.data.default_quality()) {
            let badge = Rect::from_min_max(area.max - area.size() * QUALITY_BADGE, area.max);
            let data = self.data;
            self.image(ui, &data[quality].base().icon, badge);
        }
        if response.hovered() {
            let outline = Stroke::new(1.0, Color32::GRAY);
            ui.painter().rect_stroke(area, 0.0, outline, StrokeKind::Inside);
        }
        response
    }
}

/// One step of a number field: `None` when clamping to `0..=max` leaves the value unchanged.
/// Rounded to `places` so that repeated 0.05 steps never show binary noise.
fn step_value(value: f64, step: f64, max: f64, places: usize, up: bool) -> Option<f64> {
    let raw = if up { value + step } else { value - step };
    let scale = 10f64.powi(places as i32);
    let stepped = ((raw * scale).round() / scale).clamp(0.0, max);
    (stepped != value).then_some(stepped)
}

/// Tooltip of a step button, e.g. "Increase by 0.05".
fn hover_text(up: bool, step: f64, places: usize) -> String {
    let verb = if up { "Increase" } else { "Decrease" };
    format!("{verb} by {}", trimmed(step, places))
}

/// A numeric up-down: the new value, if it was changed.
pub fn number(ui: &mut Ui, value: f64, max: f64, step: f64, places: usize) -> Option<f64> {
    let mut edited = value;
    let widget = egui::DragValue::new(&mut edited)
        .range(0.0..=max)
        .speed(step)
        .update_while_editing(false)
        .custom_formatter(move |n, _| {
            let shown = decimals(n, places);
            format!("{n:.shown$}")
        });
    let changed = ui.add(widget).changed();
    let typed = (changed && edited != value).then_some(edited);
    // Drawn in the caller's ui so that `add_enabled_ui(false, ..)` disables them too.
    let side = ui.spacing().interact_size.y;
    let mut stepped = None;
    for up in [true, false] {
        let button = egui::Button::new("").min_size(vec2(side, side));
        let response = ui.add(button).on_hover_text(hover_text(up, step, places));
        // Painted rather than a font glyph: the default fonts have no triangles.
        let colour = ui.style().interact(&response).fg_stroke.color;
        let points = arrow_points(response.rect, up);
        ui.painter()
            .add(egui::Shape::convex_polygon(points.to_vec(), colour, Stroke::NONE));
        if response.clicked() {
            stepped = step_value(value, step, max, places, up);
        }
    }
    typed.or(stepped)
}

/// Corners of a filled triangle centred in `rect`, pointing up or down.
fn arrow_points(rect: Rect, up: bool) -> [egui::Pos2; 3] {
    let half = rect.width().min(rect.height()) * 0.25;
    let c = rect.center();
    let dir = if up { -1.0 } else { 1.0 };
    let (tip, base) = (c.y + dir * half, c.y - dir * half);
    [pos2(c.x, tip), pos2(c.x - half, base), pos2(c.x + half, base)]
}

/// A line of a two column table.
pub fn row(ui: &mut Ui, label: &str, value: &str) {
    ui.label(label);
    ui.label(value);
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_up_and_down() {
        assert_eq!(step_value(5.0, 1.0, 10.0, 0, true), Some(6.0));
        assert_eq!(step_value(5.0, 1.0, 10.0, 0, false), Some(4.0));
    }

    #[test]
    fn clamps_and_reports_no_change() {
        assert_eq!(step_value(0.0, 1.0, 10.0, 0, false), None);
        assert_eq!(step_value(10.0, 1.0, 10.0, 0, true), None);
        assert_eq!(step_value(0.5, 1.0, 10.0, 1, false), Some(0.0));
        assert_eq!(step_value(95.0, 10.0, 100.0, 0, true), Some(100.0));
    }

    #[test]
    fn small_steps_stay_exact() {
        let first = step_value(0.25, 0.05, 1.0, 2, true);
        assert_eq!(first, Some(0.3));
        assert_eq!(step_value(first.unwrap(), 0.05, 1.0, 2, true), Some(0.35));
    }

    #[test]
    fn arrows_point_the_right_way_inside_the_button() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(24.0, 24.0));
        for up in [true, false] {
            let [tip, left, right] = arrow_points(rect, up);
            assert!(arrow_points(rect, up).iter().all(|&p| rect.contains(p)));
            assert_eq!(left.y, right.y);
            assert!(left.x < tip.x && tip.x < right.x);
            assert_eq!(tip.y < left.y, up);
        }
    }

    #[test]
    fn hover_text_names_the_step() {
        assert_eq!(hover_text(true, 0.05, 2), "Increase by 0.05");
        assert_eq!(hover_text(false, 10.0, 0), "Decrease by 10");
        assert_eq!(hover_text(true, 1.0, 0), "Increase by 1");
    }

    /// Runs one frame of a lone number field; returns its result, the row's rect, the button
    /// side and the item gap.
    fn frame(ctx: &egui::Context, events: Vec<egui::Event>, enabled: bool) -> (Option<f64>, Rect, f32, f32) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))),
            events,
            ..Default::default()
        };
        let mut result = (None, Rect::NOTHING, 0.0, 0.0);
        let mut output = ctx.run_ui(input, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    result.0 = number(ui, 3.0, 10.0, 1.0, 0);
                });
                result.1 = ui.min_rect();
                result.2 = ui.spacing().interact_size.y;
                result.3 = ui.spacing().item_spacing.x;
            });
        });
        // Font texture uploads nobody applies; egui panics if they are dropped unhandled.
        output.textures_delta.clear();
        result
    }

    /// Clicks the up button (or the down one) over four frames (one layout, then move, press, release) and returns the last result.
    fn click(enabled: bool, up: bool) -> Option<f64> {
        let ctx = egui::Context::default();
        let (_, row, side, gap) = frame(&ctx, vec![], enabled);
        let right = row.right();
        let x = if up {
            right - side * 1.5 - gap
        } else {
            right - side / 2.0
        };
        let pos = pos2(x, row.center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&ctx, vec![egui::Event::PointerMoved(pos)], enabled);
        frame(&ctx, vec![button(true)], enabled);
        frame(&ctx, vec![button(false)], enabled).0
    }

    #[test]
    fn clicking_the_buttons_steps_the_value() {
        assert_eq!(click(true, true), Some(4.0));
        assert_eq!(click(true, false), Some(2.0));
    }

    #[test]
    fn disabled_buttons_do_nothing() {
        assert_eq!(click(false, true), None);
    }
}
