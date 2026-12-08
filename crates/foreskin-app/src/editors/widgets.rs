//! Drawing pieces shared by the two editors.

use eframe::egui::{self, Color32, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use foreskin_data::model::{DataCache, DataObject, Icon, QualityId};

use super::number::decimals;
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
    (changed && edited != value).then_some(edited)
}

/// A line of a two column table.
pub fn row(ui: &mut Ui, label: &str, value: &str) {
    ui.label(label);
    ui.label(value);
    ui.end_row();
}
