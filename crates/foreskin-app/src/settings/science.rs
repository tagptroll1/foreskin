//! The science pack selection (`SciencePacksLoadForm`): toggle the packs that are researched.

use eframe::egui::{self, Color32};
use foreskin_data::enabled::{EnabledSet, SciencePackSelection};
use foreskin_data::model::{DataCache, DataObject};

use crate::icons::IconTextures;

const ENABLED: Color32 = Color32::from_rgb(0, 191, 255);
const DISABLED: Color32 = Color32::from_rgb(139, 0, 0);
const ICON: f32 = 48.0;
const MAX_COLUMNS: usize = 14;

/// What the dialog was closed with.
pub(super) enum ScienceOutcome {
    Confirm(EnabledSet),
    Cancel,
}

/// The columns of the grid: as many rows as `MAX_COLUMNS` needs, spread evenly.
pub(super) fn grid_columns(packs: usize) -> usize {
    if packs == 0 {
        return 1;
    }
    let rows = packs.div_ceil(MAX_COLUMNS);
    packs.div_ceil(rows)
}

pub(super) fn show(
    ctx: &egui::Context,
    data: &DataCache,
    selection: &mut SciencePackSelection,
    textures: &mut IconTextures,
) -> Option<ScienceOutcome> {
    let response = egui::Modal::new(egui::Id::unique("science-packs")).show(ctx, |ui| {
        ui.strong("Select researched science packs");
        let columns = grid_columns(data.science_packs().len());
        let grid = egui::Grid::new("science-pack-grid").spacing([0.0, 0.0]);
        grid.show(ui, |ui| {
            for (i, &pack) in data.science_packs().iter().enumerate() {
                let item = &data[pack];
                let texture = textures.icon(ctx, &data.icons, &item.base().icon);
                let fill = if selection.is_selected(pack) { ENABLED } else { DISABLED };
                let image = egui::Image::new((texture.id(), egui::vec2(ICON, ICON)));
                let button = egui::Button::image(image).fill(fill);
                if ui.add(button).on_hover_text(item.base().friendly_name()).clicked() {
                    selection.toggle(data, pack);
                }
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
        let mut outcome = None;
        ui.horizontal(|ui| {
            if ui.button("Confirm").clicked() {
                outcome = Some(ScienceOutcome::Confirm(selection.enabled_set(data)));
            }
            if ui.button("Cancel").clicked() {
                outcome = Some(ScienceOutcome::Cancel);
            }
        });
        outcome
    });
    let cancelled = response.should_close().then_some(ScienceOutcome::Cancel);
    response.inner.or(cancelled)
}
