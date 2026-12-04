//! Planting processes (`PlantProcess.cs`).

use std::sync::atomic::{AtomicI64, Ordering};

use super::object::impl_data_object;
use super::{IdSet, ItemId, ObjectBase, TechnologyId};

#[derive(Debug, Clone)]
pub struct PlantProcess {
    pub base: ObjectBase,
    pub available: bool,
    /// Process-wide unique id, written to saves to link nodes to plant processes.
    pub plant_id: i64,
    /// Seconds.
    pub grow_time: f64,
    pub is_missing: bool,
    /// One entry per item, in order of first addition.
    pub products: Vec<(ItemId, f64)>,
    pub seed: Option<ItemId>,
    pub unlock_technologies: IdSet<TechnologyId>,
}

static NEXT_PLANT_ID: AtomicI64 = AtomicI64::new(0);

impl PlantProcess {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            base: ObjectBase::new(name.clone(), name, "-"),
            available: true,
            plant_id: NEXT_PLANT_ID.fetch_add(1, Ordering::Relaxed),
            grow_time: 0.5,
            is_missing: false,
            products: Vec::new(),
            seed: None,
            unlock_technologies: IdSet::default(),
        }
    }

    pub fn product_amount(&self, item: ItemId) -> Option<f64> {
        self.products
            .iter()
            .find(|(product, _)| *product == item)
            .map(|(_, amount)| *amount)
    }

    pub fn add_product(&mut self, item: ItemId, amount: f64) {
        match self.products.iter_mut().find(|(product, _)| *product == item) {
            Some((_, total)) => *total += amount,
            None => self.products.push((item, amount)),
        }
    }

    pub fn delete_product(&mut self, item: ItemId) {
        self.products.retain(|(product, _)| *product != item);
    }
}

impl_data_object!(PlantProcess);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn products_accumulate_and_delete() {
        let mut plant = PlantProcess::new("tree");
        assert_eq!(plant.grow_time, 0.5);
        assert_eq!(plant.base.friendly_name(), "tree");
        plant.add_product(ItemId(1), 4.0);
        plant.add_product(ItemId(1), 1.0);
        assert_eq!(plant.product_amount(ItemId(1)), Some(5.0));
        plant.delete_product(ItemId(1));
        assert!(plant.products.is_empty());
    }
}
