//! Technologies (`Technology.cs`).

use super::object::impl_data_object;
use super::{IdSet, ItemId, ObjectBase, QualityId, RecipeId, TechnologyId};

#[derive(Debug, Clone)]
pub struct Technology {
    pub base: ObjectBase,
    pub available: bool,
    pub prerequisites: IdSet<TechnologyId>,
    pub post_techs: IdSet<TechnologyId>,
    pub unlocked_recipes: IdSet<RecipeId>,
    pub unlocked_qualities: IdSet<QualityId>,
    /// Science packs and amounts; post-load sorts this list by pack tier.
    pub science_packs: Vec<(ItemId, f64)>,
    pub research_cost: f64,
    /// Furthest distance from the starting technology.
    pub tier: i32,
}

impl Technology {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>) -> Self {
        Self {
            base: ObjectBase::new(name, friendly_name, "-"),
            available: true,
            prerequisites: IdSet::default(),
            post_techs: IdSet::default(),
            unlocked_recipes: IdSet::default(),
            unlocked_qualities: IdSet::default(),
            science_packs: Vec::new(),
            research_cost: 0.0,
            tier: 0,
        }
    }

    pub fn science_pack_amount(&self, pack: ItemId) -> Option<f64> {
        self.science_packs
            .iter()
            .find(|(item, _)| *item == pack)
            .map(|(_, amount)| *amount)
    }

    pub fn add_science_pack(&mut self, pack: ItemId, amount: f64) {
        match self.science_packs.iter_mut().find(|(item, _)| *item == pack) {
            Some((_, total)) => *total += amount,
            None => self.science_packs.push((pack, amount)),
        }
    }
}

impl_data_object!(Technology);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn science_pack_amounts_accumulate() {
        let mut tech = Technology::new("t", "T");
        tech.add_science_pack(ItemId(1), 1.0);
        tech.add_science_pack(ItemId(2), 0.0);
        tech.add_science_pack(ItemId(1), 2.0);
        assert_eq!(tech.science_packs, [(ItemId(1), 3.0), (ItemId(2), 0.0)]);
        assert_eq!(tech.science_pack_amount(ItemId(1)), Some(3.0));
        assert_eq!(tech.science_pack_amount(ItemId(3)), None);
    }
}
