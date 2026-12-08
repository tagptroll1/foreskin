//! Icon textures, decoded from the preset's icon cache when first drawn.

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use foreskin_data::icons::{IconEntry, decode_png, get_icon, unknown_icon};
use foreskin_data::model::Icon;

/// The bitmap of the icon `name`; `None` if the cache has none that can be read.
pub fn decode(icons: &HashMap<String, IconEntry>, name: &str) -> Option<ColorImage> {
    let entry = icons.get(name).filter(|entry| !entry.png.is_empty())?;
    match decode_png(&entry.png) {
        Ok(image) => {
            let size = [image.width() as usize, image.height() as usize];
            Some(ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
        }
        Err(error) => {
            log::error!("Failed to decode icon '{name}': {error}");
            None
        }
    }
}

fn upload(ctx: &Context, name: &str, image: ColorImage) -> TextureHandle {
    ctx.load_texture(name, image, TextureOptions::LINEAR)
}

/// The textures of one preset; make a new one when the preset changes.
pub struct IconTextures {
    graphics_dir: PathBuf,
    /// `None` for names that show the unknown icon.
    textures: HashMap<String, Option<TextureHandle>>,
    unknown: Option<TextureHandle>,
}

impl IconTextures {
    pub fn new(graphics_dir: PathBuf) -> Self {
        Self {
            graphics_dir,
            textures: HashMap::new(),
            unknown: None,
        }
    }

    pub fn get(&mut self, ctx: &Context, icons: &HashMap<String, IconEntry>, name: &str) -> TextureHandle {
        let texture = self
            .textures
            .entry(name.to_string())
            .or_insert_with(|| decode(icons, name).map(|image| upload(ctx, name, image)));
        if let Some(texture) = texture {
            return texture.clone();
        }
        self.unknown(ctx)
    }

    /// The picture of a data object.
    pub fn icon(&mut self, ctx: &Context, icons: &HashMap<String, IconEntry>, icon: &Icon) -> TextureHandle {
        match icon {
            Icon::Cached(name) => self.get(ctx, icons, name),
            Icon::Graphic(file) => self.graphic(ctx, file, 32),
            // Only boiler and generator recipes are combined; they show their first icon.
            Icon::Combined { first, .. } => self.icon(ctx, icons, first),
            Icon::Unknown => self.unknown(ctx),
        }
    }

    /// One of the bundled graphics, at `size` x `size`.
    pub fn graphic(&mut self, ctx: &Context, file: &str, size: u32) -> TextureHandle {
        let key = format!("graphics/{file}@{size}");
        let texture = self.textures.entry(key.clone()).or_insert_with(|| {
            let image = get_icon(self.graphics_dir.join(file), size);
            let size = [image.width() as usize, image.height() as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
            Some(upload(ctx, &key, image))
        });
        match texture {
            Some(texture) => texture.clone(),
            None => self.unknown(ctx),
        }
    }

    fn unknown(&mut self, ctx: &Context) -> TextureHandle {
        self.unknown
            .get_or_insert_with(|| {
                let image = unknown_icon(&self.graphics_dir);
                let size = [image.width() as usize, image.height() as usize];
                let image = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                upload(ctx, "unknown-icon", image)
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::icons::read_foic;

    use super::*;

    #[test]
    fn decodes_cached_icons_and_falls_back() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/presets/Factorio 2.0 Vanilla.dat"
        );
        let icons = read_foic(path, |_, _| {}).unwrap();
        let name = icons.iter().find(|(_, e)| !e.png.is_empty()).unwrap().0;
        assert!(decode(&icons, name).is_some());
        assert_eq!(decode(&icons, "no such icon"), None);

        let ctx = Context::default();
        let graphics = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/graphics");
        let mut textures = IconTextures::new(graphics.into());
        let known = textures.get(&ctx, &icons, name).id();
        let unknown = textures.get(&ctx, &icons, "no such icon").id();
        assert_ne!(known, unknown);
        assert_eq!(textures.get(&ctx, &icons, "another").id(), unknown);
        assert_eq!(textures.get(&ctx, &icons, name).id(), known);
    }
}
