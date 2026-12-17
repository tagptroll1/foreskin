//! Factorio data model (port of `DataCaching/DataTypes` and `DataCache`).
//!
//! The C# object graph becomes arenas owned by [`DataCache`]; objects refer to each other by
//! typed ids. Anything that has to follow such a reference is a method on [`DataCache`].

mod cache;
mod collections;
mod entity;
mod filters;
mod group;
mod ids;
mod info;
mod item;
mod module;
mod object;
mod plant;
mod quality;
mod recipe;
mod short;
mod technology;

#[cfg(test)]
pub(crate) mod test_support;

pub use cache::{DataCache, HelperIds, ImportError, ROCKET_ASSEMBLER_PREFIX};
pub use collections::{IdSet, NameMap};
pub use entity::{AssemblerData, BeaconData, EnergySource, Entity, EntityData, EntityKind};
pub use filters::{fluid_limits, is_recipe_filtered, is_recycling_recipe_filtered};
pub use group::{Group, Subgroup};
pub use ids::{EntityId, GroupId, ItemId, ModuleId, PlantProcessId, QualityId, RecipeId, SubgroupId, TechnologyId};
pub use info::{Preset, PresetErrorPackage, PresetInfo, SaveFileInfo};
pub use item::{FluidData, Item};
pub use module::Module;
pub use object::{DataObject, Icon, ObjectBase, Rgb, graphics};
pub use plant::PlantProcess;
pub use quality::Quality;
pub use recipe::{FRange, Ingredient, Product, Recipe};
pub use short::{PlantShort, RecipeShort};
pub use technology::Technology;
