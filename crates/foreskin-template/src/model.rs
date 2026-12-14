//! What a template is: planned entities relative to an origin, the facts of their prototypes
//! and how the segment repeats.

use std::collections::{BTreeMap, BTreeSet};

use foreskin_map::geometry::TilePosition;
use foreskin_map::plan::{Footprint, PlannedEntity, is_crafter};
use serde::{Deserialize, Serialize};

/// What the statistics need to know of a prototype, so they work without a loaded map.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PrototypeFacts {
    /// The prototype type, eg. "beacon".
    pub kind: String,
    /// Needs power.
    #[serde(default)]
    pub electric: bool,
    #[serde(default)]
    pub beacon_supply_distance: Option<f64>,
    #[serde(default)]
    pub module_slots: Option<u32>,
    #[serde(default)]
    pub pole_supply_distance: Option<f64>,
    #[serde(default)]
    pub pole_wire_distance: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Copies of the template sit every `period` tiles along `axis`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeat {
    pub axis: Axis,
    /// In tiles, at least 1.
    pub period: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub name: String,
    /// Positions are relative to the template origin; after [`Template::normalize`] the top
    /// left of all footprints is (0, 0).
    #[serde(default)]
    pub entities: Vec<PlannedEntity>,
    /// Facts of every prototype name used by `entities`.
    #[serde(default)]
    pub prototypes: BTreeMap<String, PrototypeFacts>,
    #[serde(default)]
    pub repeat: Option<Repeat>,
}

impl Template {
    /// The top left corner of all footprints, `None` for an empty template.
    fn min_corner(&self) -> Option<(i32, i32)> {
        let mut corner: Option<(i32, i32)> = None;
        for rect in self.footprints().map(Footprint::rect) {
            let (x, y) = corner.unwrap_or((rect.min.x, rect.min.y));
            corner = Some((x.min(rect.min.x), y.min(rect.min.y)));
        }
        corner
    }

    fn footprints(&self) -> impl Iterator<Item = Footprint> + '_ {
        self.entities.iter().map(PlannedEntity::footprint)
    }

    /// Shifts everything so the minimum x and y of the footprints are 0.
    pub fn normalize(&mut self) {
        let Some((min_x, min_y)) = self.min_corner() else {
            return;
        };
        for entity in &mut self.entities {
            let at = entity.position;
            entity.position = TilePosition::new(at.x.saturating_sub(min_x), at.y.saturating_sub(min_y));
        }
    }

    /// Width and height in tiles of the box around all footprints.
    pub fn bounds(&self) -> (u32, u32) {
        let Some((min_x, min_y)) = self.min_corner() else {
            return (0, 0);
        };
        let (mut max_x, mut max_y) = (min_x, min_y);
        for rect in self.footprints().map(Footprint::rect) {
            max_x = max_x.max(rect.max.x);
            max_y = max_y.max(rect.max.y);
        }
        (max_x.abs_diff(min_x), max_y.abs_diff(min_y))
    }

    /// The extent along `axis`: the shortest period that keeps copies apart.
    pub fn default_period(&self, axis: Axis) -> u32 {
        let (width, height) = self.bounds();
        match axis {
            Axis::Horizontal => width,
            Axis::Vertical => height,
        }
    }

    fn is_kind(&self, name: &str, test: impl Fn(&PrototypeFacts) -> bool) -> bool {
        self.prototypes.get(name).is_some_and(test)
    }

    fn crafters(&self) -> impl Iterator<Item = &PlannedEntity> {
        self.entities
            .iter()
            .filter(|entity| self.is_kind(&entity.name, |facts| is_crafter(&facts.kind)))
    }

    /// The prototype shared by all crafters; `None` without crafters or with mixed ones.
    pub fn machine(&self) -> Option<&str> {
        let mut names = self.crafters().map(|entity| entity.name.as_str());
        let first = names.next()?;
        names.all(|name| name == first).then_some(first)
    }

    /// The recipe shared by all crafters; `None` when one has none or they differ.
    pub fn recipe(&self) -> Option<&str> {
        let mut recipes = self.crafters().map(|entity| entity.recipe.as_deref());
        let first = recipes.next()??;
        recipes.all(|recipe| recipe == Some(first)).then_some(first)
    }

    /// The distinct beacon prototype names, sorted.
    pub fn beacon_types(&self) -> Vec<&str> {
        let names: BTreeSet<&str> = self
            .entities
            .iter()
            .filter(|entity| self.is_kind(&entity.name, |facts| facts.beacon_supply_distance.is_some()))
            .map(|entity| entity.name.as_str())
            .collect();
        names.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{assembler, beacon_facts, crafter_facts, entity, pole_facts};

    #[test]
    fn normalize_moves_the_top_left_to_the_origin() {
        let mut template = Template {
            entities: vec![assembler(1, 4, -2, "gear"), assembler(2, 7, 1, "gear")],
            ..Template::default()
        };
        template.normalize();
        assert_eq!(template.entities[0].position, TilePosition::new(0, 0));
        assert_eq!(template.entities[1].position, TilePosition::new(3, 3));
        assert_eq!(template.bounds(), (6, 6));
        assert_eq!(template.default_period(Axis::Horizontal), 6);
        assert_eq!(template.default_period(Axis::Vertical), 6);
        assert_eq!(Template::default().bounds(), (0, 0));
    }

    fn with_facts(entities: Vec<PlannedEntity>) -> Template {
        let prototypes = BTreeMap::from([
            ("assembling-machine-2".to_string(), crafter_facts()),
            ("assembling-machine-3".to_string(), crafter_facts()),
            ("beacon".to_string(), beacon_facts(3.0)),
            ("se-beacon".to_string(), beacon_facts(9.0)),
            ("small-electric-pole".to_string(), pole_facts(2.5, 7.5)),
        ]);
        Template {
            entities,
            prototypes,
            ..Template::default()
        }
    }

    #[test]
    fn machine_and_recipe_need_all_crafters_to_agree() {
        let same = with_facts(vec![assembler(1, 0, 0, "gear"), assembler(2, 3, 0, "gear")]);
        assert_eq!(same.machine(), Some("assembling-machine-2"));
        assert_eq!(same.recipe(), Some("gear"));

        let other_recipe = with_facts(vec![assembler(1, 0, 0, "gear"), assembler(2, 3, 0, "pipe")]);
        assert_eq!(other_recipe.machine(), Some("assembling-machine-2"));
        assert_eq!(other_recipe.recipe(), None);

        let mut mixed = with_facts(vec![assembler(1, 0, 0, "gear"), assembler(2, 3, 0, "gear")]);
        mixed.entities[1].name = "assembling-machine-3".into();
        assert_eq!(mixed.machine(), None);
        assert_eq!(mixed.recipe(), Some("gear"));

        let mut unset = with_facts(vec![assembler(1, 0, 0, "gear")]);
        unset.entities[0].recipe = None;
        assert_eq!(unset.recipe(), None);

        let none = with_facts(vec![entity(1, "beacon", 0, 0, (3, 3))]);
        assert_eq!((none.machine(), none.recipe()), (None, None));
    }

    #[test]
    fn beacon_types_are_distinct_and_sorted() {
        let template = with_facts(vec![
            entity(1, "se-beacon", 0, 0, (3, 3)),
            entity(2, "beacon", 3, 0, (3, 3)),
            entity(3, "beacon", 6, 0, (3, 3)),
            entity(4, "small-electric-pole", 9, 0, (1, 1)),
            entity(5, "unknown", 10, 0, (1, 1)),
        ]);
        assert_eq!(template.beacon_types(), ["beacon", "se-beacon"]);
    }
}
