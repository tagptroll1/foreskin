//! Layer compositing with small synthetic icons. Expected values follow the arithmetic of
//! `IconCacheProcessor.cs`.

use std::io::Write;

use flate2::Compression;
use flate2::write::DeflateEncoder;
use image::{Rgba, RgbaImage};
use serde_json::{Value, json};

use super::{TempDir, png, solid};
use crate::icons::decode_png;
use crate::import::CancelToken;
use crate::import::icons::*;

/// A processor over the mod folder `m` and an empty game data folder.
fn processor(tree: &TempDir) -> IconProcessor {
    let mut processor = IconProcessor::default();
    let mods = mod_set(&json!({"mods": [{"name": "M", "version": "1.0.0"}]}));
    std::fs::create_dir_all(tree.join("mods/m_1.0.0")).unwrap();
    assert!(processor.prepare_mod_paths(&mods, &tree.join("mods"), &tree.join("data"), &CancelToken::new()));
    processor
}

fn add(tree: &TempDir, name: &str, image: &RgbaImage) -> String {
    tree.write(&format!("mods/m_1.0.0/{name}"), png(image));
    format!("__m__/{name}")
}

fn pixel(image: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    image.get_pixel(x, y).0
}

#[test]
fn single_icon_fills_the_doubled_item_canvas() {
    let tree = TempDir::new("single");
    let mut processor = processor(&tree);
    let path = add(&tree, "a.png", &solid(64, 64, [200, 100, 50, 255]));
    let icon = processor.compose(&IconLayer::new(path, 32), &[], 32);
    let image = icon.image.unwrap();
    assert_eq!(image.dimensions(), (64, 64));
    assert_eq!(pixel(&image, 0, 0), [200, 100, 50, 255]);
    assert_eq!(pixel(&image, 63, 63), [200, 100, 50, 255]);
    // The divisor of the average starts at 1.
    assert_eq!(icon.color, [255, 199, 99, 49]);
}

#[test]
fn layers_are_tinted_shifted_and_stacked() {
    let tree = TempDir::new("layers");
    let mut processor = processor(&tree);
    let grey = add(&tree, "grey.png", &solid(64, 64, [100, 100, 100, 255]));
    let white = add(&tree, "white.png", &solid(32, 32, [255; 4]));
    let bottom = IconLayer::new(grey, 64);
    let mut top = IconLayer::new(white, 32);
    top.offset = (8, -8);
    top.set_tint(0.5, 0.0, 0.0, 1.0);
    assert_eq!(top.tint, [127, 0, 0, 255]);

    let icon = processor.compose(&bottom, &[bottom.clone(), top], 64);
    let image = icon.image.unwrap();
    // 32 pixels centred on 64, shifted: x 24..56, y 8..40.
    assert_eq!(pixel(&image, 24, 8), [127, 0, 0, 255]);
    assert_eq!(pixel(&image, 55, 39), [127, 0, 0, 255]);
    for (x, y) in [(23, 8), (24, 7), (56, 8), (24, 40)] {
        assert_eq!(pixel(&image, x, y), [100, 100, 100, 255], "{x},{y}");
    }
}

#[test]
fn translucent_tint_lets_the_canvas_through() {
    let tree = TempDir::new("tint");
    let mut processor = processor(&tree);
    let grey = add(&tree, "grey.png", &solid(64, 64, [100, 100, 100, 255]));
    let white = add(&tree, "white.png", &solid(64, 64, [255; 4]));
    let bottom = IconLayer::new(grey, 64);
    let mut top = IconLayer::new(white, 64);
    top.set_tint(0.5, 0.25, 0.0, 0.5);
    assert_eq!(top.tint, [127, 63, 0, 127]);

    let icon = processor.compose(&bottom, &[bottom.clone(), top], 64);
    // keep = 255 - 127 = 128: 100 * 128 / 255 = 50 shows through, added to the tinted layer.
    assert_eq!(pixel(&icon.image.unwrap(), 10, 10), [177, 113, 50, 255]);
}

#[test]
fn byte_tints_are_taken_as_they_are() {
    let mut layer = IconLayer::new("", 32);
    layer.set_tint(200.0, 0.5, 2.0, 1.0);
    assert_eq!(layer.tint, [200, 127, 2, 255]);
}

#[test]
fn translucent_pixels_are_premultiplied_and_back() {
    let tree = TempDir::new("alpha");
    let mut processor = processor(&tree);
    let path = add(&tree, "a.png", &solid(64, 64, [200, 100, 50, 128]));
    let icon = processor.compose(&IconLayer::new(path, 64), &[], 64);
    assert_eq!(pixel(&icon.image.unwrap(), 5, 5), [199, 100, 50, 128]);
    assert_eq!(icon.color, [255, 198, 99, 49]);
}

#[test]
fn bright_icons_get_a_border_and_a_darker_color() {
    let tree = TempDir::new("bright");
    let mut processor = processor(&tree);
    let path = add(&tree, "dot.png", &solid(10, 10, [255; 4]));
    let mut layer = IconLayer::new(path, 10);
    layer.scale = 1.0;
    let icon = processor.compose(&layer, &[], 64);
    let image = icon.image.unwrap();
    // Drawn at 27..37.
    assert_eq!(pixel(&image, 27, 27), [255; 4]);
    assert_eq!(pixel(&image, 26, 27), [64; 4]);
    assert_eq!(pixel(&image, 37, 37), [64; 4]);
    assert_eq!(pixel(&image, 25, 27), [0; 4]);
    // Average 100 * 255 / 101 = 252, then 70 %.
    assert_eq!(icon.color, [255, 176, 176, 176]);
}

#[test]
fn light_icons_only_get_a_darker_color() {
    let tree = TempDir::new("light");
    let mut processor = processor(&tree);
    let path = add(&tree, "a.png", &solid(64, 64, [200, 200, 200, 255]));
    let icon = processor.compose(&IconLayer::new(path, 64), &[], 64);
    assert_eq!(pixel(&icon.image.unwrap(), 0, 0), [200, 200, 200, 255]);
    assert_eq!(icon.color, [255, 139, 139, 139]);
}

#[test]
fn mipmaps_to_the_right_are_cut_off() {
    let mut strip = solid(96, 64, [0, 0, 255, 255]);
    for y in 0..64 {
        for x in 0..64 {
            strip.put_pixel(x, y, Rgba([255, 0, 0, 255]));
        }
    }
    let scaled = scale_to_height(&strip, 64);
    assert_eq!(scaled.dimensions(), (64, 64));
    assert!(scaled.pixels().all(|p| p.0 == [255, 0, 0, 255]));
}

#[test]
fn icons_without_files_are_blank_and_black() {
    let tree = TempDir::new("blank");
    let mut processor = processor(&tree);
    let icon = processor.compose(&IconLayer::new("", 32), &[], 32);
    assert_eq!(icon.image, None);
    assert_eq!(icon.color, [255, 0, 0, 0]);
    assert_eq!(processor.total_path_count(), 0);
}

fn create(processor: &mut IconProcessor, data: &Value) -> std::collections::HashMap<String, crate::icons::IconEntry> {
    let icons = processor.create_icons(data, 30, 100, &CancelToken::new(), &mut |_, _| {});
    icons.unwrap()
}

#[test]
fn icon_data_is_read_with_foremans_defaults() {
    let tree = TempDir::new("data");
    let mut processor = processor(&tree);
    let red = add(&tree, "red.png", &solid(40, 40, [200, 0, 0, 255]));
    let object = |name: &str, data: Value| json!({"icon_name": name, "icon_data": data});
    let data = json!({
        "items": [
            // 32 / 20 is 1 in integers: drawn at 40 on the 64 canvas, not stretched to 64.
            object("quirk", json!({"icon": red, "icon_size": 20})),
            object("layered", json!({"icon": "__m__/unused.png", "icon_size": 40, "icons": [
                {"icon": red, "scale": 0.5, "shift": [10.9, 0], "tint": [0, 1, 1, 1]},
                {"icon": "__m__/skipped.png", "shift": [0, 0]}
            ]})),
            object("quirk", json!({"icon": "__m__/second.png"})),
            object("nothing", json!({})),
            {"icon_name": "no data"}
        ],
        "fluids": [object("gone", json!({"icon": "__m__/gone.png", "icon_size": 32}))],
        "entities": [object("again", json!({"icon": "__M__//GONE.png", "icon_size": 64}))]
    });
    let icons = create(&mut processor, &data);
    let mut names: Vec<&str> = icons.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["again", "gone", "layered", "quirk"]);

    let quirk = decode_png(&icons["quirk"].png).unwrap();
    assert_eq!(pixel(&quirk, 12, 12), [200, 0, 0, 255]);
    assert_eq!(pixel(&quirk, 51, 51), [200, 0, 0, 255]);
    assert_eq!(pixel(&quirk, 11, 12), [0; 4]);

    // 40 * 0.5 * 2 = 40 pixels, shifted by the truncated 10; red tinted away.
    let layered = decode_png(&icons["layered"].png).unwrap();
    assert_eq!(pixel(&layered, 22, 12), [0, 0, 0, 255]);
    assert_eq!(pixel(&layered, 21, 12), [0; 4]);

    // The same missing file, spelled differently, is counted once.
    assert_eq!(processor.total_path_count(), 2);
    assert_eq!(processor.failed_path_count(), 1);
}

/// A zip of `(name, content, deflate)` entries, without checksums.
fn zip(entries: &[(&str, Vec<u8>, bool)]) -> Vec<u8> {
    fn put(out: &mut Vec<u8>, values: &[(u32, usize)]) {
        for &(value, bytes) in values {
            out.extend_from_slice(&value.to_le_bytes()[..bytes]);
        }
    }
    let mut out = Vec::new();
    let mut directory = Vec::new();
    for (name, content, deflate) in entries {
        let (method, data) = if *deflate {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(content).unwrap();
            (8, encoder.finish().unwrap())
        } else {
            (0, content.clone())
        };
        let offset = out.len() as u32;
        let sizes = [
            (data.len() as u32, 4),
            (content.len() as u32, 4),
            (name.len() as u32, 2),
        ];
        put(
            &mut out,
            &[(0x0403_4b50, 4), (20, 2), (0, 2), (method, 2), (0, 4), (0, 4)],
        );
        put(&mut out, &sizes);
        put(&mut out, &[(0, 2)]);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&data);

        put(
            &mut directory,
            &[(0x0201_4b50, 4), (20, 2), (20, 2), (0, 2), (method, 2), (0, 4), (0, 4)],
        );
        put(&mut directory, &sizes);
        put(&mut directory, &[(0, 2), (0, 2), (0, 2), (0, 2), (0, 4), (offset, 4)]);
        directory.extend_from_slice(name.as_bytes());
    }
    let offset = out.len() as u32;
    let count = entries.len() as u32;
    out.extend_from_slice(&directory);
    put(&mut out, &[(0x0605_4b50, 4), (0, 2), (0, 2), (count, 2), (count, 2)]);
    put(&mut out, &[(directory.len() as u32, 4), (offset, 4), (0, 2)]);
    out
}

#[test]
fn images_come_from_zips_folders_and_game_data() {
    let tree = TempDir::new("sources");
    let color = |c: u8| png(&solid(8, 8, [c, 0, 0, 255]));
    tree.write(
        "mods/Zipped_0.02.1.zip",
        zip(&[
            ("anything/", Vec::new(), false),
            ("anything/Graphics/Stored.png", color(1), false),
            ("anything/graphics/deflated.png", color(2), true),
        ]),
    );
    tree.write("mods/plain/Graphics/Icon.png", color(3));
    tree.write("data/base/graphics/base.png", color(4));
    let mods = mod_set(&json!({"mods": [
        {"name": "base", "version": "2.0.28"},
        {"name": "Zipped", "version": "0.2.1"},
        {"name": "plain", "version": "9.9.9"}
    ]}));
    let cancel = CancelToken::new();
    let mut sources = ModSources::prepare(&mods, &tree.join("mods"), &tree.join("data"), &cancel).unwrap();
    let mut red = |path: &str| sources.read(path).map(|i| i.get_pixel(0, 0).0[0]);

    assert_eq!(red("__zipped__/graphics/stored.png"), Ok(1));
    assert_eq!(red("__Zipped__//graphics//Deflated.png"), Ok(2));
    assert_eq!(red("__plain__/graphics/icon.png"), Ok(3));
    assert_eq!(red("__base__/graphics/base.png"), Ok(4));
    assert!(red("__zipped__/graphics/none.png").is_err());
    assert!(red("__unknown__/a.png").is_err());
    assert!(red("no-mod.png").is_err());

    let absent = mod_set(&json!({"mods": [{"name": "absent", "version": "1.0.0"}]}));
    assert!(ModSources::prepare(&absent, &tree.join("mods"), &tree.join("data"), &cancel).is_none());
}
