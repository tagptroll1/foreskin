//! The contents of the settings dialog's enabled-object lists (`SettingsForm.LoadUnfilteredList`
//! and `UpdateFilteredList`).

use super::{EnabledObject, assemblers, beacons, modules, qualities, recipes};
use crate::model::{DataCache, EntityKind};

/// The tabs of the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectList {
    Assemblers,
    /// Mining drills and offshore pumps.
    Miners,
    /// Boilers, generators and reactors.
    Power,
    Beacons,
    Modules,
    Recipes,
    Qualities,
}

impl ObjectList {
    fn contains(self, cache: &DataCache, object: EnabledObject) -> bool {
        let EnabledObject::Assembler(id) = object else {
            return true;
        };
        let kind = cache[id].kind;
        match self {
            Self::Assemblers => kind == EntityKind::Assembler,
            Self::Miners => matches!(kind, EntityKind::Miner | EntityKind::OffshorePump),
            Self::Power => matches!(
                kind,
                EntityKind::Boiler | EntityKind::BurnerGenerator | EntityKind::Generator | EntityKind::Reactor
            ),
            _ => true,
        }
    }
}

/// Objects of one tab, available ones first, then by name (qualities by their order).
/// Unavailable ones are left out unless `show_unavailable` ("Show unavailable items");
/// `filter` matches the localized name, ignoring case.
pub fn listed_objects(cache: &DataCache, list: ObjectList, show_unavailable: bool, filter: &str) -> Vec<EnabledObject> {
    let all: Vec<EnabledObject> = match list {
        ObjectList::Assemblers | ObjectList::Miners | ObjectList::Power => assemblers(cache).collect(),
        ObjectList::Beacons => beacons(cache).collect(),
        ObjectList::Modules => modules(cache).collect(),
        ObjectList::Recipes => recipes(cache).collect(),
        ObjectList::Qualities => qualities(cache).collect(),
    };
    let filter = filter.to_lowercase();
    let mut shown: Vec<(bool, EnabledObject)> = all
        .into_iter()
        .filter(|&o| list.contains(cache, o))
        .map(|o| (o.is_available(cache), o))
        .filter(|&(available, o)| {
            (show_unavailable || available) && o.base(cache).friendly_name().to_lowercase().contains(&filter)
        })
        .collect();
    shown.sort_by(|&(a_available, a), &(b_available, b)| {
        let (a, b) = (a.base(cache), b.base(cache));
        b_available.cmp(&a_available).then_with(|| {
            if list == ObjectList::Qualities {
                a.compare_order(b)
            } else {
                a.lower_friendly_name()
                    .cmp(b.lower_friendly_name())
                    .then_with(|| a.friendly_name().cmp(b.friendly_name()))
            }
        })
    });
    shown.into_iter().map(|(_, o)| o).collect()
}
