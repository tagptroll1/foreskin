//! Icon textures of the map: entities without a sprite, and the recipes of crafting machines.

use std::collections::HashMap;

use eframe::egui::{Context, TextureHandle, TextureId, TextureOptions};
use foreskin_data::icons::IconEntry;
use foreskin_data::model::{DataCache, Icon};

/// Icons of the entities without a sprite, from the current preset's icon cache.
#[derive(Default)]
pub struct EntityIcons {
    preset: Option<String>,
    /// By entity name.
    textures: HashMap<String, Option<TextureHandle>>,
}

/// The name of an entity's icon in a preset: the entity's, else the item's of the same name.
fn icon_name(icons: &HashMap<String, IconEntry>, entity: &str) -> Option<String> {
    ["icon.e.", "icon.i."]
        .into_iter()
        .map(|prefix| format!("{prefix}{entity}"))
        .find(|name| icons.get(name).is_some_and(|icon| !icon.png.is_empty()))
}

impl EntityIcons {
    pub(super) fn get(&mut self, ctx: &Context, data: &DataCache, entity: &str) -> Option<TextureId> {
        if self.preset != data.preset_name {
            self.preset.clone_from(&data.preset_name);
            self.textures.clear();
        }
        if !self.textures.contains_key(entity) {
            let texture = icon_name(&data.icons, entity).and_then(|name| {
                let image = crate::icons::decode(&data.icons, &name)?;
                Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
            });
            self.textures.insert(entity.to_string(), texture);
        }
        self.textures.get(entity)?.as_ref().map(TextureHandle::id)
    }
}

/// The cached icon a recipe shows. Machines never use bundled graphics, so those give `None`.
fn recipe_icon_name(
    icon_of: &dyn Fn(&str) -> Option<Icon>,
    icons: &HashMap<String, IconEntry>,
    recipe: &str,
) -> Option<String> {
    fn cached(icon: &Icon, icons: &HashMap<String, IconEntry>) -> Option<String> {
        match icon {
            Icon::Cached(name) => icons.get(name).is_some_and(|e| !e.png.is_empty()).then(|| name.clone()),
            // As on the graph canvas, a combined icon shows its first.
            Icon::Combined { first, .. } => cached(first, icons),
            Icon::Graphic(_) | Icon::Unknown => None,
        }
    }
    cached(&icon_of(recipe)?, icons)
}

/// Icons of the recipes of crafting machines, from the current preset.
#[derive(Default)]
pub struct RecipeIcons {
    preset: Option<String>,
    /// By recipe name; misses are kept too, so they are not looked up every frame.
    textures: HashMap<String, Option<TextureHandle>>,
}

impl RecipeIcons {
    pub(super) fn get(&mut self, ctx: &Context, data: &DataCache, recipe: &str) -> Option<TextureId> {
        if self.preset != data.preset_name {
            self.preset.clone_from(&data.preset_name);
            self.textures.clear();
        }
        if !self.textures.contains_key(recipe) {
            let icon_of = |name: &str| {
                let id = data.recipes().get(name).copied()?;
                Some(data[id].base.icon.clone())
            };
            let texture = recipe_icon_name(&icon_of, &data.icons, recipe).and_then(|name| {
                let image = crate::icons::decode(&data.icons, &name)?;
                Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
            });
            if texture.is_none() {
                log::debug!("No icon for recipe '{recipe}'");
            }
            self.textures.insert(recipe.to_string(), texture);
        }
        self.textures.get(recipe)?.as_ref().map(TextureHandle::id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(png: &[u8]) -> IconEntry {
        IconEntry {
            png: png.to_vec(),
            color: [0; 4],
        }
    }

    #[test]
    fn entity_icons_before_item_icons() {
        let icons = HashMap::from([
            ("icon.e.a".to_string(), entry(&[1])),
            ("icon.i.a".to_string(), entry(&[1])),
            ("icon.e.b".to_string(), entry(&[])),
            ("icon.i.b".to_string(), entry(&[1])),
        ]);
        assert_eq!(icon_name(&icons, "a").as_deref(), Some("icon.e.a"));
        assert_eq!(icon_name(&icons, "b").as_deref(), Some("icon.i.b"));
        assert_eq!(icon_name(&icons, "c"), None);
    }

    #[test]
    fn recipe_icons_are_cached_with_misses_and_cleared_on_preset_change() {
        let mut png = Vec::new();
        image::RgbaImage::new(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let mut data = crate::chooser::test_support::vanilla();
        let id = crate::chooser::test_support::recipe(&data, "iron-gear-wheel");
        data[id].base.icon = Icon::Cached("icon.r.test".to_string());
        data.icons.insert("icon.r.test".to_string(), entry(&png));

        let mut icons = RecipeIcons::default();
        let ctx = Context::default();
        let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            assert!(icons.get(ui.ctx(), &data, "iron-gear-wheel").is_some());
            assert!(icons.get(ui.ctx(), &data, "no-such-recipe").is_none());
            assert_eq!(icons.textures.len(), 2);
            assert!(icons.textures["iron-gear-wheel"].is_some());
            assert!(icons.textures["no-such-recipe"].is_none());

            // The cached texture is reused, not decoded again.
            let first = icons.get(ui.ctx(), &data, "iron-gear-wheel");
            data.icons.clear();
            assert_eq!(icons.get(ui.ctx(), &data, "iron-gear-wheel"), first);

            data.preset_name = Some("other".to_string());
            assert!(icons.get(ui.ctx(), &data, "iron-gear-wheel").is_none());
            assert_eq!(icons.textures.len(), 1);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn recipe_icons_resolve_cached_and_combined() {
        let cached = |name: &str| Icon::Cached(name.to_string());
        let recipes = HashMap::from([
            ("plain", cached("icon.r.plain")),
            (
                "combined",
                Icon::Combined {
                    first: Box::new(cached("icon.r.first")),
                    second: Box::new(cached("icon.r.second")),
                    diagonal_slice: false,
                },
            ),
            ("empty", cached("icon.r.empty")),
            ("graphic", Icon::Graphic("x.png")),
            ("unknown", Icon::Unknown),
        ]);
        let icons = HashMap::from([
            ("icon.r.plain".to_string(), entry(&[1])),
            ("icon.r.first".to_string(), entry(&[1])),
            ("icon.r.second".to_string(), entry(&[1])),
            ("icon.r.empty".to_string(), entry(&[])),
        ]);
        let icon_of = |name: &str| recipes.get(name).cloned();
        let resolve = |name| recipe_icon_name(&icon_of, &icons, name);
        assert_eq!(resolve("plain").as_deref(), Some("icon.r.plain"));
        assert_eq!(resolve("combined").as_deref(), Some("icon.r.first"));
        assert_eq!(resolve("missing"), None);
        assert_eq!(resolve("empty"), None);
        assert_eq!(resolve("graphic"), None);
        assert_eq!(resolve("unknown"), None);
    }
}
