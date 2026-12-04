//! Typed indices into the arenas of [`DataCache`](super::DataCache). An id is only meaningful
//! for the cache that created it, and is invalidated by `DataCache::clear` unless it names a
//! helper object.

macro_rules! typed_id {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub u32);

        impl $name {
            pub fn index(self) -> usize {
                self.0 as usize
            }
        }
    )+};
}

typed_id!(
    GroupId,
    SubgroupId,
    /// Solid items and fluids.
    ItemId,
    RecipeId,
    QualityId,
    TechnologyId,
    /// Assemblers (every crafting-like entity) and beacons.
    EntityId,
    ModuleId,
    PlantProcessId,
);
