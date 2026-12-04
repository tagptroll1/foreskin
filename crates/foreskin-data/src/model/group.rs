//! Item groups and subgroups (`Group.cs`).

use super::object::impl_data_object;
use super::{GroupId, ItemId, ObjectBase, RecipeId, SubgroupId};

#[derive(Debug, Clone)]
pub struct Group {
    pub base: ObjectBase,
    pub available: bool,
    pub subgroups: Vec<SubgroupId>,
}

impl Group {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>, order: &str) -> Self {
        Self {
            base: ObjectBase::new(name, friendly_name, order),
            available: true,
            subgroups: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Subgroup {
    pub base: ObjectBase,
    pub available: bool,
    pub group: Option<GroupId>,
    pub recipes: Vec<RecipeId>,
    pub items: Vec<ItemId>,
}

impl Subgroup {
    /// The localized name of a subgroup is its internal name.
    pub fn new(name: impl Into<String>, order: &str) -> Self {
        let name = name.into();
        Self {
            base: ObjectBase::new(name.clone(), name, order),
            available: true,
            group: None,
            recipes: Vec::new(),
            items: Vec::new(),
        }
    }
}

impl_data_object!(Group);
impl_data_object!(Subgroup);
