//! One list of the summary window: header buttons that sort, and rows with an icon, on a white
//! (or, for unavailable objects, pink) background like the C# list views.

use eframe::egui::{self, Color32, Rect, RichText, Sense, Ui, pos2, vec2};
use foreskin_data::model::{DataCache, Icon};
use foreskin_graph::summary::{Row, RowIcon, Table};

use crate::icons::IconTextures;

const ROW_HEIGHT: f32 = 26.0;
const ICON: f32 = 24.0;
/// Share of an icon covered by its quality badge.
const QUALITY_BADGE: f32 = 0.5;
const AVAILABLE: Color32 = Color32::WHITE;
const UNAVAILABLE: Color32 = Color32::from_rgb(255, 192, 203);

pub struct Painting<'a> {
    pub data: &'a DataCache,
    pub textures: &'a mut IconTextures,
}

impl Painting<'_> {
    fn icon(&mut self, ui: &mut Ui, icon: RowIcon) {
        let data = self.data;
        let layers = match icon {
            RowIcon::Unknown => None,
            RowIcon::Item(pair) => Some(pair.icon_layers(data)),
            RowIcon::Assembler(pair) => Some(pair.icon_layers(data)),
            RowIcon::Beacon(pair) => Some(pair.icon_layers(data)),
            RowIcon::Recipe(pair) => Some(pair.icon_layers(data)),
        };
        self.layers(ui, layers);
    }

    /// An icon slot, with the icon and its quality badge if there are some.
    pub fn layers(&mut self, ui: &mut Ui, layers: Option<(&Icon, Option<&Icon>)>) {
        let (area, _) = ui.allocate_exact_size(vec2(ICON, ICON), Sense::hover());
        let Some((base, badge)) = layers else {
            return;
        };
        self.image(ui, base, area);
        if let Some(badge) = badge {
            let corner = Rect::from_min_max(area.max - area.size() * QUALITY_BADGE, area.max);
            self.image(ui, badge, corner);
        }
    }

    fn image(&mut self, ui: &Ui, icon: &Icon, area: Rect) {
        let texture = self.textures.icon(ui.ctx(), &self.data.icons, icon).id();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture, area, uv, Color32::WHITE);
    }
}

fn cell(ui: &mut Ui, width: f32, fill: Color32, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(fill).show(ui, |ui| {
        ui.set_min_size(vec2(width, ROW_HEIGHT));
        ui.set_max_width(width);
        ui.horizontal_centered(content);
    });
}

fn text(content: &str) -> egui::Label {
    egui::Label::new(RichText::new(content).color(Color32::BLACK)).truncate()
}

fn draw_row(ui: &mut Ui, widths: &[f32], row: &Row, painting: &mut Painting) {
    let fill = if row.available { AVAILABLE } else { UNAVAILABLE };
    for (column, (cell_data, &width)) in row.cells.iter().zip(widths).enumerate() {
        cell(ui, width, fill, |ui| {
            if column == 0 {
                painting.icon(ui, row.icon);
            }
            ui.add(text(&cell_data.text));
        });
    }
    ui.end_row();
}

/// Draws the table with the given rows (those the filter leaves); the column whose header was
/// clicked is returned, for the caller to sort by.
pub fn show(ui: &mut Ui, id: &str, table: &Table, rows: &[&Row], painting: &mut Painting) -> Option<usize> {
    let kind = table.kind();
    let widths = kind.widths();
    let mut clicked = None;
    egui::ScrollArea::both()
        .id_salt(id)
        .auto_shrink(false)
        .max_height(ui.available_height() - 60.0)
        .show(ui, |ui| {
            egui::Grid::new(id).spacing(vec2(0.0, 0.0)).show(ui, |ui| {
                for (column, (&header, &width)) in kind.headers().iter().zip(widths).enumerate() {
                    let title = RichText::new(header).strong();
                    let button = egui::Button::new(title).min_size(vec2(width, ROW_HEIGHT));
                    if ui.add(button).clicked() {
                        clicked = Some(column);
                    }
                }
                ui.end_row();
                for row in rows {
                    draw_row(ui, widths, row, painting);
                }
            });
        });
    clicked
}
