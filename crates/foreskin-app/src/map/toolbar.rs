//! The row on top of the map: loading and the surface list.

use eframe::egui;
use foreskin_map::snapshot::{MapSnapshot, SurfaceId};
use foreskin_map::view::SurfaceEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarAction {
    Load,
    Refresh,
    Surface(SurfaceId),
}

/// The loaded map's surfaces, in list order, and the one shown.
pub type Surfaces<'a> = (&'a MapSnapshot, &'a [SurfaceEntry], SurfaceId);

fn label(snapshot: &MapSnapshot, id: SurfaceId) -> &str {
    snapshot.surface(id).map_or("", |surface| &surface.label)
}

pub fn show(ui: &mut egui::Ui, loaded: Option<Surfaces<'_>>) -> Option<ToolbarAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        if ui.button("Load map...").clicked() {
            action = Some(ToolbarAction::Load);
        }
        if ui.add_enabled(loaded.is_some(), egui::Button::new("Refresh")).clicked() {
            action = Some(ToolbarAction::Refresh);
        }
        let Some((snapshot, entries, shown)) = loaded else {
            return;
        };
        ui.label("Surface:");
        egui::ComboBox::from_id_salt("map-surface")
            .width(220.0)
            .height(400.0)
            .selected_text(label(snapshot, shown))
            .show_ui(ui, |ui| {
                for entry in entries {
                    let indent = "    ".repeat(usize::from(entry.depth));
                    let text = format!("{indent}{}", label(snapshot, entry.id));
                    if ui.selectable_label(entry.id == shown, text).clicked() {
                        action = Some(ToolbarAction::Surface(entry.id));
                    }
                }
            });
    });
    action
}
