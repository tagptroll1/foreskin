//! Pointer and keys on the map: left click and drag select, place and move; R rotates, Delete
//! removes, Ctrl+C and Ctrl+V copy and paste, Esc and a right click put the tool down. Panning
//! (middle and right drag) and zooming are `map::input`.

use eframe::egui::{self, Event, Key, PointerButton, Pos2, Rect};
use foreskin_map::geometry::Position;

use super::{Edit, Planner, Tool};
use crate::map::camera::Camera;

/// Where on the screen the map is.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub camera: Camera,
    pub area: Rect,
}

/// What a key or clipboard event does; whether the plan changed.
fn apply_event(
    planner: &mut Planner,
    ctx: &egui::Context,
    edit: &mut Edit<'_>,
    event: &Event,
    at: Option<Position>,
) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } => match key {
            Key::Delete | Key::Backspace => planner.delete(edit),
            Key::R if modifiers.is_none() => planner.rotate(edit),
            Key::Escape => {
                planner.escape();
                false
            }
            _ => false,
        },
        Event::Copy => {
            if let Some(text) = planner.copy(edit.plan) {
                ctx.copy_text(text);
            }
            false
        }
        Event::Cut => match planner.copy(edit.plan) {
            Some(text) => {
                ctx.copy_text(text);
                planner.delete(edit)
            }
            None => false,
        },
        Event::Paste(text) => planner.paste(edit, text, at),
        _ => false,
    }
}

/// Applies this frame's input; `keys` is off while something else takes the keyboard. Returns
/// whether the plan changed.
pub fn handle(
    planner: &mut Planner,
    ui: &egui::Ui,
    response: &egui::Response,
    view: View,
    edit: &mut Edit<'_>,
    keys: bool,
) -> bool {
    let world = |pos: Pos2| view.camera.to_world(view.area, pos);
    let (modifiers, origin) = ui.input(|i| (i.modifiers, i.pointer.press_origin()));
    let extend = modifiers.command || modifiers.shift;
    let pointer = response.interact_pointer_pos().map(world);
    let mut changed = false;

    if response.drag_started_by(PointerButton::Primary)
        && let Some(from) = origin.map(world).or(pointer)
    {
        planner.press(edit.plan, from);
    }
    if response.dragged_by(PointerButton::Primary)
        && let Some(to) = pointer
    {
        planner.drag_to(to);
    }
    if response.drag_stopped_by(PointerButton::Primary) {
        if let Some(to) = pointer {
            changed |= planner.release(edit, to, extend);
        }
    } else if response.clicked()
        && let Some(at) = pointer
    {
        changed |= planner.click(edit, at, extend);
    }
    if response.secondary_clicked() && planner.tool != Tool::Select {
        planner.escape();
    }

    if keys && ui.memory(|m| m.focused().is_none()) {
        let at = response.hover_pos().map(world);
        for found in ui.input(|i| i.events.clone()) {
            changed |= apply_event(planner, ui.ctx(), edit, &found, at);
        }
    }
    changed
}
