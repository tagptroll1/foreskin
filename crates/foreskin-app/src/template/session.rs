//! The template being edited, without egui: the scratch plan, the name and repeat, what was
//! last saved, and the questions asked before changes are thrown away.

use std::collections::BTreeMap;

use foreskin_map::plan::{Plan, PlanSurface, PlannedEntity};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_template::{Axis, Library, LibraryError, PrototypeFacts, Repeat, Template};

/// The one surface of the scratch plan.
pub const SURFACE: &str = "template";
pub const NEW_NAME: &str = "New template";
pub const MAX_PERIOD: u32 = 1000;

/// What would replace the template being edited.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Open {
        stem: String,
        template: Template,
    },
    New,
    /// Leave the editor.
    Close,
}

/// What was last saved or loaded.
#[derive(Debug, Clone, PartialEq)]
struct Saved {
    name: String,
    entities: Vec<PlannedEntity>,
    repeat: Option<Repeat>,
}

#[derive(Debug)]
pub struct Session {
    pub name: String,
    pub repeat: Option<Repeat>,
    /// One surface, [`SURFACE`].
    pub plan: Plan,
    /// The file the template is kept in; `None` until it is saved.
    stem: Option<String>,
    saved: Saved,
    /// Waits for the answer to "Discard changes".
    pending: Option<Change>,
}

fn scratch(entities: Vec<PlannedEntity>) -> Plan {
    let surface = PlanSurface {
        entities,
        ..PlanSurface::default()
    };
    let mut plan = Plan::default();
    plan.surfaces.insert(SURFACE.into(), surface);
    plan
}

/// What the statistics need of the prototypes of `entities`, as far as the map knows them.
pub fn prototype_facts(snapshot: &MapSnapshot, entities: &[PlannedEntity]) -> BTreeMap<String, PrototypeFacts> {
    let mut facts = BTreeMap::new();
    for entity in entities {
        if facts.contains_key(&entity.name) {
            continue;
        }
        let id = snapshot.prototype_id(&entity.name);
        let Some(prototype) = id.and_then(|id| snapshot.prototype(id)) else {
            continue;
        };
        let beacon = prototype.beacon.as_ref();
        let pole = prototype.pole.as_ref();
        facts.insert(
            entity.name.clone(),
            PrototypeFacts {
                kind: prototype.kind.clone(),
                electric: prototype.electric,
                beacon_supply_distance: beacon.map(|beacon| beacon.supply_area_distance),
                module_slots: beacon.map(|beacon| beacon.module_slots),
                pole_supply_distance: pole.map(|pole| pole.supply_area_distance),
                pole_wire_distance: pole.map(|pole| pole.max_wire_distance),
            },
        );
    }
    facts
}

/// A template of `entities` with the facts of their prototypes, positions as given. Shared by
/// the editor and the map's "Save as template".
pub fn build_template(
    snapshot: &MapSnapshot,
    name: &str,
    entities: Vec<PlannedEntity>,
    repeat: Option<Repeat>,
) -> Template {
    Template {
        name: name.to_string(),
        prototypes: prototype_facts(snapshot, &entities),
        entities,
        repeat,
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    /// An empty template, not saved.
    pub fn new() -> Self {
        Self {
            name: NEW_NAME.into(),
            repeat: None,
            plan: scratch(Vec::new()),
            stem: None,
            saved: Saved {
                name: NEW_NAME.into(),
                entities: Vec::new(),
                repeat: None,
            },
            pending: None,
        }
    }

    pub fn stem(&self) -> Option<&str> {
        self.stem.as_deref()
    }

    pub fn entities(&self) -> &[PlannedEntity] {
        self.plan.entities(SURFACE)
    }

    /// Whether anything differs from what was last saved or loaded.
    pub fn is_dirty(&self) -> bool {
        self.name != self.saved.name || self.repeat != self.saved.repeat || self.entities() != self.saved.entities
    }

    /// Starts over with an empty template.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Puts the entities of a library template into the scratch plan as they were saved.
    pub fn load(&mut self, stem: &str, template: Template) {
        self.saved = Saved {
            name: template.name,
            entities: template.entities,
            repeat: template.repeat,
        };
        self.stem = Some(stem.into());
        self.revert();
    }

    /// Goes back to what was last saved or loaded; the same template stays open.
    pub fn revert(&mut self) {
        self.name = self.saved.name.clone();
        self.repeat = self.saved.repeat;
        self.plan = scratch(self.saved.entities.clone());
        self.pending = None;
    }

    /// The template as it would be saved: normalized, with the facts of the prototypes.
    pub fn to_template(&self, snapshot: &MapSnapshot) -> Template {
        let mut template = self.canvas_template(snapshot);
        template.normalize();
        template
    }

    /// The template with the positions of the canvas, not moved to the origin: what the
    /// overlays are drawn from. The numbers do not depend on the shift.
    pub fn canvas_template(&self, snapshot: &MapSnapshot) -> Template {
        build_template(snapshot, &self.name, self.entities().to_vec(), self.repeat)
    }

    /// Writes the template to the library: a new file the first time, then the same one.
    pub fn save(&mut self, library: &Library, snapshot: &MapSnapshot) -> Result<(), LibraryError> {
        let template = self.to_template(snapshot);
        let stem = match &self.stem {
            Some(stem) => {
                library.save_as(stem, &template)?;
                stem.clone()
            }
            None => library.save(&template)?,
        };
        self.stem = Some(stem);
        self.saved = Saved {
            name: self.name.clone(),
            entities: self.entities().to_vec(),
            repeat: self.repeat,
        };
        Ok(())
    }

    /// The shortest period that keeps copies apart along `axis`, within the allowed range.
    fn default_period(&self, axis: Axis) -> u32 {
        let template = Template {
            entities: self.entities().to_vec(),
            ..Template::default()
        };
        template.default_period(axis).clamp(1, MAX_PERIOD)
    }

    /// The `Repeats` checkbox.
    pub fn set_repeating(&mut self, on: bool) {
        self.repeat = on.then(|| {
            let axis = self.repeat.map_or(Axis::Horizontal, |repeat| repeat.axis);
            Repeat {
                axis,
                period: self.default_period(axis),
            }
        });
    }

    /// The axis choice: the period goes back to the default of the axis.
    pub fn set_axis(&mut self, axis: Axis) {
        if self.repeat.is_some() {
            self.repeat = Some(Repeat {
                axis,
                period: self.default_period(axis),
            });
        }
    }

    pub fn set_period(&mut self, period: u32) {
        if let Some(repeat) = &mut self.repeat {
            repeat.period = period.clamp(1, MAX_PERIOD);
        }
    }

    /// Asks to replace the template. Without changes to lose it comes back to be done now;
    /// else it waits for [`Session::answer`].
    pub fn request(&mut self, change: Change) -> Option<Change> {
        if self.is_dirty() {
            self.pending = Some(change);
            None
        } else {
            Some(change)
        }
    }

    /// The question to show while a change waits.
    pub fn question(&self) -> Option<String> {
        self.pending.as_ref()?;
        Some(format!("Discard changes to {}?", self.name))
    }

    /// Yes returns the change that waited, No drops it.
    pub fn answer(&mut self, discard: bool) -> Option<Change> {
        let pending = self.pending.take();
        pending.filter(|_| discard)
    }
}

#[cfg(test)]
mod tests;
