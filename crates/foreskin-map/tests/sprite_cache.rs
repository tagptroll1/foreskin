//! Sprites cut from a mod folder, stored and loaded again.

mod common;

use std::collections::BTreeMap;
use std::io::Cursor;

use common::TempDir;
use foreskin_data::import::CancelToken;
use foreskin_map::sprites::{Facing, SpriteSet, Variant, build, cache};
use image::{ImageFormat, Rgba, RgbaImage};
use serde_json::json;

const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

/// 128x64 pixels: red left half, blue right half.
fn png() -> Vec<u8> {
    let image = RgbaImage::from_fn(128, 64, |x, _| if x < 64 { RED } else { BLUE });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

fn mods() -> BTreeMap<String, String> {
    [("base", "2.0.60"), ("Test-Mod", "1.0.0")]
        .map(|(name, version)| (name.to_string(), version.to_string()))
        .into()
}

fn built(tree: &TempDir) -> SpriteSet {
    let sheet = json!({"sheet": {"filename": "__Test-Mod__/graphics/Machine.png", "size": 64,
        "frames": 2, "scale": 0.5, "shift": [0, -0.25]}});
    let definitions = [
        json!({"name": "machine", "type": "container", "graphics": {"main": sheet}}),
        json!({"name": "ghost", "type": "container",
            "graphics": {"main": {"filename": "__Test-Mod__/none.png", "size": 64}}}),
        json!({"name": "outside", "type": "container",
            "graphics": {"main": {"filename": "__Test-Mod__/graphics/Machine.png", "size": 200}}}),
        json!({"name": "blank", "type": "container", "graphics": {}}),
    ]
    .map(|line| line.to_string())
    .join("\n");
    build(
        &definitions,
        &mods(),
        &tree.join("mods"),
        &tree.join("data"),
        &CancelToken::new(),
        &|_| {},
    )
    .unwrap()
}

#[test]
fn sprites_survive_the_cache() {
    let tree = TempDir::new("sprites");
    tree.write("mods/test-mod_1.0.0/graphics/machine.png", png());
    let set = built(&tree);

    let north = set.get("machine", Variant::Facing(Facing::North)).unwrap();
    assert_eq!((north.width, north.height), (64, 64));
    assert_eq!((north.size, north.shift), ([1.0, 1.0], [0.0, -0.25]));
    let pixel = |facing| {
        let sprite = set.get("machine", Variant::Facing(facing)).unwrap();
        let image = image::load_from_memory(&sprite.png).unwrap().into_rgba8();
        *image.get_pixel(0, 0)
    };
    assert_eq!([pixel(Facing::North), pixel(Facing::East)], [RED, BLUE]);
    // A missing image, a frame outside it or no definition: no sprite, no error.
    for name in ["ghost", "outside", "blank", "unknown"] {
        assert_eq!(set.get(name, Variant::Facing(Facing::North)), None, "{name}");
    }

    let data = tree.join("app");
    assert_eq!(cache::load(&data, &mods()), None);
    cache::store(&data, &mods(), &set).unwrap();
    assert_eq!(cache::load(&data, &mods()), Some(set));

    let path = cache::path(&data, &mods());
    assert_eq!(path.parent(), Some(data.join("maps/sprites").as_path()));
    assert_eq!(path.extension().unwrap(), "fsprites");
    let mut other = mods();
    other.insert("Test-Mod".into(), "1.0.1".into());
    assert_ne!(cache::path(&data, &other), path);

    std::fs::write(&path, "damaged").unwrap();
    assert_eq!(cache::load(&data, &mods()), None);
}

#[test]
fn a_missing_mod_gives_no_sprites() {
    let tree = TempDir::new("no-mod");
    tree.write("mods/other_1.0.0/info.json", "{}");
    assert!(built(&tree).is_empty());
}
