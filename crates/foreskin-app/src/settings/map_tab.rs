//! The "Map" tab: what the planning map assumes.

use eframe::egui;

use super::options::SettingsOptions;
use super::store::HAND_SIZES;

pub fn show(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Inserters");
        ui.horizontal(|ui| {
            ui.label("Inserter hand size");
            ui.add(egui::DragValue::new(&mut o.inserter_hand_size).range(HAND_SIZES));
        });
        ui.horizontal(|ui| {
            ui.label("Bulk inserter hand size");
            ui.add(egui::DragValue::new(&mut o.bulk_inserter_hand_size).range(HAND_SIZES));
        });
        ui.label("Items carried per swing; the throughput numbers on the map use it.");
    });
}
