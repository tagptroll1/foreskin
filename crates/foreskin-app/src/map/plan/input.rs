//! Pointer and keys on the map: left click and drag select, place and move; R rotates and
//! Shift+R rotates back, Q puts the tool down and clears the selection, or else picks the
//! planned or built entity under the pointer into hand, Delete removes, Ctrl+G and
//! Ctrl+Shift+G group and ungroup a block, Ctrl+C, Ctrl+X and Ctrl+V put a copy in hand (a
//! click places all of it, again and again; R and Shift+R turn it, F and G flip it left-right
//! and top-bottom; a template picked in the Build panel is held the same way, a turn also
//! swaps its repeat axis, and "Save as template" stores the copy in hand), with a block in hand + and - change its columns and G its gap, Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z
//! redoes the last builder edit. A right click removes the planned entity under the pointer
//! and a right drag everything it passes over (one undo step), whatever the tool; on empty
//! ground a right click on a link opens its menu, else puts the tool down; Esc puts the tool
//! down. Alt+D (or the "Deconstruction planner" button of the Build panel) takes the
//! deconstruction tool: a left drag draws a box and every planned entity it reaches is removed
//! on release (one undo step), a click removes the one under the pointer; Q, Esc, a right
//! click on empty ground or Alt+D again put it down. The splitter is in the Build panel only.
//! Panning (middle drag, WASD) and zooming are `map::input`.

use eframe::egui::{self, Event, Key, PointerButton, Pos2, Rect};
use foreskin_data::model::DataCache;
use foreskin_map::geometry::Position;

use super::remove::RightClick;
use super::{Edit, Planner, belt};
use crate::map::camera::Camera;

/// Where on the screen the map is.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub camera: Camera,
    pub area: Rect,
}

/// Whether the event is undo (`Some(false)`) or redo (`Some(true)`): Ctrl+Z, Ctrl+Y, Ctrl+Shift+Z.
fn history_key(event: &Event) -> Option<bool> {
    match event {
        Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } if modifiers.command && !modifiers.alt => match key {
            Key::Z => Some(modifiers.shift),
            Key::Y if !modifiers.shift => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// What a key or clipboard event does; whether the plan changed.
pub(super) fn apply_event(
    planner: &mut Planner,
    ctx: &egui::Context,
    edit: &mut Edit<'_>,
    event: &Event,
    at: Option<Position>,
    data: Option<&DataCache>,
) -> bool {
    match event {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } => match key {
            Key::Delete | Key::Backspace => {
                planner.delete(edit) || at.is_some_and(|at| planner.delete_link_at(edit, at))
            }
            Key::D if modifiers.alt && !modifiers.command && !modifiers.shift => {
                planner.toggle_decon();
                false
            }
            Key::R if modifiers.is_none() => planner.rotate(edit),
            Key::R if modifiers.shift && !modifiers.command && !modifiers.alt => planner.rotate_back(edit),
            Key::Q if modifiers.is_none() => {
                planner.clear_or_pipette(edit.plan, edit.site, at);
                false
            }
            Key::F if modifiers.is_none() => {
                planner.flip_copy(true);
                false
            }
            // G flips only with a copy or template in hand, else it is the block gap.
            Key::G if modifiers.is_none() && planner.holds_blueprint() => {
                planner.flip_copy(false);
                false
            }
            Key::G if planner.no_blocks => false,
            Key::G if modifiers.command && modifiers.shift => planner.ungroup(edit),
            Key::G if modifiers.command => planner.group(edit, data),
            Key::G if modifiers.is_none() => {
                planner.tune_block(false, false, true);
                false
            }
            Key::Plus | Key::Equals if !modifiers.command => {
                planner.tune_block(true, false, false);
                false
            }
            Key::Minus if !modifiers.command => {
                planner.tune_block(false, true, false);
                false
            }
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
        Event::Cut => {
            let (text, changed) = planner.cut(edit);
            if let Some(text) = text {
                ctx.copy_text(text);
            }
            changed
        }
        Event::Paste(text) => {
            planner.paste(text);
            false
        }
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
    data: Option<&DataCache>,
    keys: bool,
) -> bool {
    let world = |pos: Pos2| view.camera.to_world(view.area, pos);
    let (modifiers, origin) = ui.input(|i| (i.modifiers, i.pointer.press_origin()));
    let extend = modifiers.command || modifiers.shift;
    let pointer = response.interact_pointer_pos().map(world);
    let mut changed = false;
    planner.history_sync(edit.plan);

    if response.drag_started_by(PointerButton::Primary)
        && let Some(from) = origin.map(world).or(pointer)
    {
        planner.press(edit.plan, from, modifiers.shift);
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
    if changed {
        planner.history_commit(edit.plan);
    }

    // Right drag: everything the pointer passes over is removed, as one undo step.
    if response.drag_started_by(PointerButton::Secondary)
        && let Some(from) = origin.map(world).or(pointer)
    {
        planner.remove_begin(from);
    }
    let right_stopped = response.drag_stopped_by(PointerButton::Secondary);
    if (response.dragged_by(PointerButton::Secondary) || right_stopped)
        && let Some(to) = pointer
        && planner.remove_drag(edit, to)
    {
        planner.history_commit(edit.plan);
        changed = true;
    }
    // Also closes a drag that ended without a stop event (the view changed mid-drag).
    if right_stopped || !response.dragged_by(PointerButton::Secondary) {
        planner.remove_end();
    }
    if response.secondary_clicked()
        && let Some(at) = pointer
    {
        match planner.right_click(edit, at) {
            RightClick::Removed => {
                planner.history_commit(edit.plan);
                changed = true;
            }
            RightClick::LinkMenu => {
                if let Some(screen) = response.interact_pointer_pos() {
                    planner.open_link_menu(edit.plan, at, screen);
                }
            }
            RightClick::Refused | RightClick::PutDown => {}
        }
    }

    if keys && ui.memory(|m| m.focused().is_none()) {
        let at = response.hover_pos().map(world);
        for found in ui.input(|i| i.events.clone()) {
            if let Some(redo) = history_key(&found) {
                changed |= if redo {
                    planner.redo(edit.plan)
                } else {
                    planner.undo(edit.plan)
                };
                continue;
            }
            let did = apply_event(planner, ui.ctx(), edit, &found, at, data);
            if did {
                planner.history_commit(edit.plan);
            }
            changed |= did;
        }
    }
    belt::show_link_menu(planner, ui.ctx(), edit.plan);
    changed
}
