//! The row on top of the map: loading and the surface list.

use eframe::egui;
use foreskin_map::snapshot::{MapSnapshot, SurfaceId};
use foreskin_map::view::SurfaceEntry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolbarAction {
    Load,
    Refresh,
    Surface(SurfaceId),
    /// A surface of the plan, while no map is loaded.
    PlanSurface(String),
    /// The Templates button.
    Templates,
}

pub const TEMPLATES_DISABLED: &str = "Load a map first: templates use its buildings.";

/// The look of the Templates button.
#[derive(Debug, Clone, Copy)]
pub struct TemplatesToggle {
    /// A map is loaded.
    pub enabled: bool,
    /// The template editor is shown.
    pub open: bool,
}

/// The loaded map's surfaces, in list order, and the one shown.
pub type Surfaces<'a> = (&'a MapSnapshot, &'a [SurfaceEntry], SurfaceId);

/// The surfaces something is planned on, and the one shown.
pub type PlanSurfaces<'a> = (Vec<&'a str>, &'a str);

fn label(snapshot: &MapSnapshot, id: SurfaceId) -> &str {
    snapshot.surface(id).map_or("", |surface| &surface.label)
}

fn surface_box(selected: &str) -> egui::ComboBox<'_> {
    egui::ComboBox::from_id_salt("map-surface")
        .width(220.0)
        .height(400.0)
        .selected_text(selected)
}

pub fn show(
    ui: &mut egui::Ui,
    loaded: Option<Surfaces<'_>>,
    planned: Option<PlanSurfaces<'_>>,
    throughput: &mut bool,
    templates: TemplatesToggle,
) -> Option<ToolbarAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.checkbox(throughput, "Show throughput");
        let button = egui::Button::new("Templates").selected(templates.open);
        let button = ui.add_enabled(templates.enabled, button);
        if button.on_disabled_hover_text(TEMPLATES_DISABLED).clicked() {
            action = Some(ToolbarAction::Templates);
        }
        if ui.button("Load map...").clicked() {
            action = Some(ToolbarAction::Load);
        }
        if ui.add_enabled(loaded.is_some(), egui::Button::new("Refresh")).clicked() {
            action = Some(ToolbarAction::Refresh);
        }
        if let Some((snapshot, entries, shown)) = loaded {
            ui.label("Surface:");
            surface_box(label(snapshot, shown)).show_ui(ui, |ui| {
                for entry in entries {
                    let indent = "    ".repeat(usize::from(entry.depth));
                    let text = format!("{indent}{}", label(snapshot, entry.id));
                    if ui.selectable_label(entry.id == shown, text).clicked() {
                        action = Some(ToolbarAction::Surface(entry.id));
                    }
                }
            });
        } else if let Some((names, shown)) = &planned {
            ui.label("Surface:");
            surface_box(shown).show_ui(ui, |ui| {
                for &name in names {
                    if ui.selectable_label(name == *shown, name).clicked() {
                        action = Some(ToolbarAction::PlanSurface(name.to_string()));
                    }
                }
            });
        }
    });
    action
}
