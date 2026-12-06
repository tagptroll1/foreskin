//! An object at a quality tier (`Models/QualityPairs.cs`).
//!
//! The C# "empty" pair (both parts null) is an `Option` of these.

use foreskin_data::model::{DataCache, DataObject, EntityId, Icon, ItemId, ModuleId, QualityId, RecipeId};

macro_rules! quality_pair {
    ($($(#[$doc:meta])* $name:ident { $field:ident: $id:ty })+) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name {
            pub $field: $id,
            pub quality: QualityId,
        }

        impl $name {
            pub fn new($field: $id, quality: QualityId) -> Self {
                Self { $field, quality }
            }

            /// The object's localized name, with the quality's unless it is the default one.
            pub fn friendly_name(&self, data: &DataCache) -> String {
                let name = data[self.$field].friendly_name();
                if self.quality == data.default_quality() {
                    name.to_string()
                } else {
                    format!("{name} ({})", data[self.quality].friendly_name())
                }
            }

            /// The object's icon and, unless the quality is the default one, the quality badge
            /// to draw over it (`IconCacheProcessor.CombinedQualityIcon`).
            pub fn icon_layers<'a>(&self, data: &'a DataCache) -> (&'a Icon, Option<&'a Icon>) {
                let badge = (self.quality != data.default_quality()).then(|| &data[self.quality].base().icon);
                (&data[self.$field].base().icon, badge)
            }
        }
    )+};
}

quality_pair! {
    ItemQualityPair { item: ItemId }
    ModuleQualityPair { module: ModuleId }
    AssemblerQualityPair { assembler: EntityId }
    BeaconQualityPair { beacon: EntityId }
    RecipeQualityPair { recipe: RecipeId }
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::Quality;

    use super::*;
    use crate::test_util::TestContext;

    #[test]
    fn friendly_name_adds_non_default_quality() {
        let mut ctx = TestContext::new();
        let rare = ctx.data.insert_quality(Quality::new("rare", "Rare", "c"));
        let iron = ctx.item("iron");

        assert_eq!(iron.friendly_name(&ctx.data), "iron");
        assert!(iron.icon_layers(&ctx.data).1.is_none());
        let rare_iron = ItemQualityPair::new(iron.item, rare);
        assert_eq!(rare_iron.friendly_name(&ctx.data), "iron (Rare)");
        assert!(rare_iron.icon_layers(&ctx.data).1.is_some());
        assert_ne!(rare_iron, iron);
    }
}
