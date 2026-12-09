//! Comparison of two loaded presets (the logic of `PresetComparatorForm.ComparePresets` and
//! `UpdateUnfilteredLVIs`): what only one of them has, and how the shared objects differ.

mod details;
mod filter;
mod similarity;

pub use filter::{Filter, Filtered};
#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::collections::HashMap;

use crate::model::{DataCache, EntityId, EntityKind};

/// The tabs of the comparison, in the order of the C# form (qualities were added after).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Mods,
    Items,
    Recipes,
    Assemblers,
    Miners,
    Power,
    Beacons,
    Modules,
    Qualities,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Self::Mods,
        Self::Items,
        Self::Recipes,
        Self::Assemblers,
        Self::Miners,
        Self::Power,
        Self::Beacons,
        Self::Modules,
        Self::Qualities,
    ];

    /// The tab title.
    pub fn title(self) -> &'static str {
        match self {
            Self::Mods => "Mods",
            Self::Items => "Items",
            Self::Recipes => "Recipes",
            Self::Assemblers => "Assemblers",
            Self::Miners => "Miners",
            Self::Power => "Power",
            Self::Beacons => "Beacons",
            Self::Modules => "Modules",
            Self::Qualities => "Qualities",
        }
    }
}

/// One object of one preset, as the lists show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub friendly_name: String,
    /// Unavailable objects are shown in dark red italics and can be hidden.
    pub available: bool,
    /// The hover text; empty when there is none.
    pub details: String,
}

/// How alike the two sides of a shared object are (the row colors white, khaki and pink).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Match {
    Equal,
    /// Same values up to scale, or only the name differs.
    Similar,
    Different,
}

/// An object both presets have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub left: Entry,
    pub right: Entry,
    pub status: Match,
}

/// The four lists of a tab: left only, shared (left and right side by side), right only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Section {
    pub left_only: Vec<Entry>,
    pub both: Vec<Pair>,
    pub right_only: Vec<Entry>,
}

impl Section {
    /// Nothing is missing on either side and all shared objects are equal.
    pub fn is_identical(&self) -> bool {
        self.left_only.is_empty() && self.right_only.is_empty() && self.both.iter().all(|p| p.status == Match::Equal)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Comparison {
    sections: [Section; 9],
}

impl Comparison {
    pub fn section(&self, category: Category) -> &Section {
        &self.sections[category as usize]
    }

    pub fn is_identical(&self) -> bool {
        self.sections.iter().all(Section::is_identical)
    }
}

/// Compares two loaded presets.
pub fn compare_presets(left: &DataCache, right: &DataCache) -> Comparison {
    let mut result = Comparison::default();
    result.sections[Category::Mods as usize] = compare_mods(left, right);
    result.sections[Category::Items as usize] = compare_named(
        named(left.items().iter()),
        named(right.items().iter()),
        |&id| details::item(left, id),
        |&id| details::item(right, id),
        |&l, &r| similarity::item(left, l, right, r),
    );
    result.sections[Category::Recipes as usize] = compare_named(
        named(left.recipes().iter()),
        named(right.recipes().iter()),
        |&id| details::recipe(left, id),
        |&id| details::recipe(right, id),
        |&l, &r| similarity::recipe(left, l, right, r),
    );
    let machines = |kinds: &'static [EntityKind]| {
        let section = compare_named(
            entities(left, kinds),
            entities(right, kinds),
            |&id| details::machine(left, id),
            |&id| details::machine(right, id),
            |_, _| Match::Equal,
        );
        // `similarInternals` is always true for machines (quality update pending in C#), so
        // only the names decide.
        names_only(section)
    };
    result.sections[Category::Assemblers as usize] = machines(&[EntityKind::Assembler]);
    result.sections[Category::Miners as usize] = machines(&[EntityKind::Miner, EntityKind::OffshorePump]);
    result.sections[Category::Power as usize] = machines(&[
        EntityKind::Boiler,
        EntityKind::BurnerGenerator,
        EntityKind::Generator,
        EntityKind::Reactor,
    ]);
    result.sections[Category::Beacons as usize] = compare_named(
        named(left.beacons().iter()),
        named(right.beacons().iter()),
        |&id| details::beacon(left, id),
        |&id| details::beacon(right, id),
        |&l, &r| similarity::beacon(left, l, right, r),
    );
    result.sections[Category::Modules as usize] = compare_named(
        named(left.modules().iter()),
        named(right.modules().iter()),
        |&id| details::module(left, id),
        |&id| details::module(right, id),
        |&l, &r| similarity::module(left, l, right, r),
    );
    result.sections[Category::Qualities as usize] = compare_named(
        named(left.qualities().iter()),
        named(right.qualities().iter()),
        |&id| details::quality(left, id),
        |&id| details::quality(right, id),
        |&l, &r| similarity::quality(left, l, right, r),
    );
    result
}

/// Marks pairs whose friendly names differ (ignoring case); the rest are equal.
fn names_only(mut section: Section) -> Section {
    for pair in &mut section.both {
        pair.status = similarity::names_status(&pair.left, &pair.right);
    }
    section
}

fn named<'a, T: Copy + 'a>(map: impl Iterator<Item = (&'a str, &'a T)>) -> Vec<(&'a str, T)> {
    map.map(|(name, id)| (name, *id)).collect()
}

fn entities<'a>(cache: &'a DataCache, kinds: &[EntityKind]) -> Vec<(&'a str, EntityId)> {
    let kind_of = |id: EntityId| cache[id].kind;
    named(cache.assemblers().iter())
        .into_iter()
        .filter(|&(_, id)| kinds.contains(&kind_of(id)))
        .collect()
}

/// Mods are strings "name_version"; a mod in both with another version is a different pair.
fn compare_mods(left: &DataCache, right: &DataCache) -> Section {
    let text = |name: &str, version: &String| {
        let text = format!("{name}_{version}");
        Entry {
            name: text.clone(),
            friendly_name: text,
            available: true,
            details: String::new(),
        }
    };
    let mut section = Section::default();
    for (name, version) in left.included_mods().iter() {
        match right.included_mods().get(name) {
            Some(other) => {
                let (l, r) = (text(name, version), text(name, other));
                let status = if l.name == r.name {
                    Match::Equal
                } else {
                    Match::Different
                };
                section.both.push(Pair {
                    left: l,
                    right: r,
                    status,
                });
            }
            None => section.left_only.push(text(name, version)),
        }
    }
    for (name, version) in right.included_mods().iter() {
        if !left.included_mods().contains_key(name) {
            section.right_only.push(text(name, version));
        }
    }
    // Ordinal order of "name_version".
    section.left_only.sort_by(|a, b| a.name.cmp(&b.name));
    section.right_only.sort_by(|a, b| a.name.cmp(&b.name));
    section.both.sort_by(|a, b| a.left.name.cmp(&b.left.name));
    section
}

/// Splits two name-keyed object sets into left only, shared and right only. Available objects
/// come first, then by name (ordinal); a shared pair counts as available if either side is.
fn compare_named<T: Copy>(
    left: Vec<(&str, T)>,
    right: Vec<(&str, T)>,
    left_entry: impl Fn(&T) -> Entry,
    right_entry: impl Fn(&T) -> Entry,
    status: impl Fn(&T, &T) -> Match,
) -> Section {
    let right_by_name: HashMap<&str, T> = right.iter().copied().collect();
    let left_names: HashMap<&str, T> = left.iter().copied().collect();
    let mut section = Section::default();
    for (name, id) in &left {
        match right_by_name.get(name) {
            Some(other) => section.both.push(Pair {
                left: left_entry(id),
                right: right_entry(other),
                status: status(id, other),
            }),
            None => section.left_only.push(left_entry(id)),
        }
    }
    for (name, id) in &right {
        if !left_names.contains_key(name) {
            section.right_only.push(right_entry(id));
        }
    }
    section
        .left_only
        .sort_by_key(|e| (Reverse(e.available), e.name.clone()));
    section
        .right_only
        .sort_by_key(|e| (Reverse(e.available), e.name.clone()));
    section
        .both
        .sort_by_key(|p| (Reverse(p.left.available || p.right.available), p.left.name.clone()));
    section
}
