//! The "Enabled Objects" tab: filterable lists with a check box per object.

use eframe::egui::{self, Color32};
use foreskin_data::enabled::{EnabledObject, EnabledSet, ObjectList, listed_objects};
use foreskin_data::model::DataCache;

use crate::icons::IconTextures;

const ICON: f32 = 24.0;
const UNAVAILABLE: Color32 = Color32::from_rgb(255, 192, 203);
const NOT_YET: &str = "Not ported yet";

const LISTS: [(ObjectList, &str); 7] = [
    (ObjectList::Assemblers, "Assemblers"),
    (ObjectList::Miners, "Miners"),
    (ObjectList::Power, "Power"),
    (ObjectList::Beacons, "Beacons"),
    (ObjectList::Modules, "Modules"),
    (ObjectList::Recipes, "Recipes"),
    (ObjectList::Qualities, "Qualities"),
];

/// What the tab asks for.
pub(super) enum EnabledAction {
    /// Open the science pack selection.
    SciencePacks,
}

pub(super) struct EnabledState {
    list: ObjectList,
    filter: String,
    show_unavailable: bool,
    /// The rows for the list, filter and checkbox they were made with.
    rows: Option<((ObjectList, String, bool), Vec<EnabledObject>)>,
}

impl EnabledState {
    pub(super) fn new() -> Self {
        Self {
            list: ObjectList::Assemblers,
            filter: String::new(),
            show_unavailable: false,
            rows: None,
        }
    }

    fn rows(&mut self, data: &DataCache) -> &[EnabledObject] {
        let key = (self.list, self.filter.clone(), self.show_unavailable);
        if self.rows.as_ref().is_none_or(|(made, _)| *made != key) {
            let rows = listed_objects(data, key.0, key.2, &key.1);
            self.rows = Some((key, rows));
        }
        self.rows.as_ref().map_or(&[], |(_, rows)| rows.as_slice())
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        data: &DataCache,
        enabled: &mut EnabledSet,
        textures: &mut IconTextures,
    ) -> Option<EnabledAction> {
        let mut action = None;
        ui.horizontal(|ui| {
            if ui.button("Enable All").clicked() {
                *enabled = EnabledSet::all_available(data);
            }
            if ui.button("Assign based on science packs").clicked() {
                action = Some(EnabledAction::SciencePacks);
            }
            // Reading a save file comes with a later task.
            ui.add_enabled(false, egui::Button::new("Load from save"))
                .on_disabled_hover_text(NOT_YET);
        });
        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.filter);
            ui.checkbox(&mut self.show_unavailable, "Show Unavailables");
        });
        ui.horizontal(|ui| {
            for (list, name) in LISTS {
                ui.selectable_value(&mut self.list, list, name);
            }
        });
        ui.separator();

        let rows = self.rows(data).to_vec();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, ICON + 4.0, rows.len(), |ui, range| {
                for &object in &rows[range] {
                    row(ui, ctx, data, object, enabled, textures);
                }
            });
        action
    }
}

fn row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    data: &DataCache,
    object: EnabledObject,
    enabled: &mut EnabledSet,
    textures: &mut IconTextures,
) {
    let base = object.base(data);
    ui.horizontal(|ui| {
        let mut on = enabled.contains(object);
        if ui.checkbox(&mut on, "").changed() {
            enabled.set(object, on);
        }
        let texture = textures.icon(ctx, &data.icons, &base.icon);
        ui.image((texture.id(), egui::vec2(ICON, ICON)));
        let mut text = egui::RichText::new(base.friendly_name());
        if !object.is_available(data) {
            text = text.color(Color32::BLACK).background_color(UNAVAILABLE);
        }
        ui.label(text);
    });
}
