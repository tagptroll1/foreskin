use eframe::egui::vec2;
use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_graph::nodes::Point;
use foreskin_graph::quality::ItemQualityPair;

use super::*;

const GRAPHICS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/graphics");

fn empty_document(settings: &Settings) -> Document {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let options = LoadOptions {
        load_icons: true,
        filter_recipes: true,
    };
    let preset = Preset::new("Factorio 2.0 Vanilla", dir);
    let data = load_preset(&preset, options, |_, _| {}).unwrap();
    Document::new(data, settings, false)
}

/// A supplier and a consumer of iron plates, linked.
fn small_graph(settings: &Settings) -> Document {
    let mut document = empty_document(settings);
    document.edit(|session| {
        let data = session.data();
        let item = data.items().get("iron-plate").copied().unwrap();
        let item = ItemQualityPair::new(item, data.default_quality());
        let supplier = session.create_supplier_node(item, Point::new(0, 300));
        let consumer = session.create_consumer_node(item, Point::new(0, 0));
        session.create_link(supplier, consumer, item).unwrap();
    });
    document
}

fn exported(document: &Document, settings: &Settings, scale: f32, transparent: bool) -> RgbaImage {
    let framing = full_framing(document, scale).unwrap();
    let image = render(document, settings, GRAPHICS.into(), framing, transparent).unwrap();
    // Through a file, as the window does it.
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("graph.png");
    save(&image, &path).unwrap();
    image::open(&path).unwrap().into_rgba8()
}

fn corners(image: &RgbaImage) -> [[u8; 4]; 4] {
    let (right, bottom) = (image.width() - 1, image.height() - 1);
    [(0, 0), (right, 0), (0, bottom), (right, bottom)].map(|(x, y)| image.get_pixel(x, y).0)
}

#[test]
fn the_png_is_the_graph_times_the_scale() {
    let settings = Settings::default();
    let document = small_graph(&settings);
    let bounds = document.session().graph().bounds();
    let (width, height) = (bounds.width as u32, bounds.height as u32);
    assert!(width > 0 && height > 300);
    for scale in [1, 2] {
        let image = exported(&document, &settings, scale as f32, false);
        assert_eq!(image.dimensions(), (width * scale, height * scale));
    }
}

#[test]
fn corners_are_transparent_only_if_asked() {
    for dark in [false, true] {
        let settings = Settings {
            flag_dark_mode: dark,
            ..Settings::default()
        };
        let document = small_graph(&settings);
        let background = GridColors::new(dark).background.to_array();

        let opaque = exported(&document, &settings, 1.0, false);
        assert_eq!(corners(&opaque), [background; 4]);
        assert!(opaque.pixels().all(|p| p.0[3] == 255));
        // The nodes are drawn over the background.
        assert!(opaque.pixels().any(|p| p.0 != background));

        let transparent = exported(&document, &settings, 1.0, true);
        assert!(corners(&transparent).iter().all(|pixel| pixel[3] == 0));
        assert!(transparent.pixels().any(|p| p.0[3] == 255));
    }
}

#[test]
fn an_empty_graph_has_nothing_to_export() {
    let settings = Settings::default();
    let document = empty_document(&settings);
    assert_eq!(full_framing(&document, 1.0), None);

    let folder = tempfile::tempdir().unwrap();
    let mut window = ExportWindow::open(None, folder.path().into());
    assert_eq!(window.size_label(&document), "Image Size: — (nothing to export)");
    window.file = folder.path().join("empty.png").to_string_lossy().into_owned();
    let shown = window.export(&document, &settings, GRAPHICS.into());
    assert_eq!(shown.message, Some(NOTHING_TO_EXPORT));
    assert!(!shown.closed);
}

#[test]
fn the_window_writes_the_file_and_closes() {
    let settings = Settings::default();
    let document = small_graph(&settings);
    let folder = tempfile::tempdir().unwrap();
    let mut window = ExportWindow::open(None, folder.path().into());
    assert_eq!((SCALES[window.scale].1, window.transparent), ("1", false));

    for file in ["", "graph.png", "/no/such/folder/graph.png"] {
        window.file = file.into();
        let shown = window.export(&document, &settings, GRAPHICS.into());
        assert_eq!(shown.message, Some(MISSING_DIRECTORY), "{file}");
        assert!(!shown.exporting && !shown.closed);
    }

    let path = folder.path().join("graph.png");
    window.file = path.to_string_lossy().into_owned();
    window.scale = 3;
    let shown = window.export(&document, &settings, GRAPHICS.into());
    assert_eq!((shown.message, shown.closed), (None, true));
    let bounds = document.session().graph().bounds();
    let half = |length: i32| (length as u32).div_ceil(2);
    assert_eq!(
        image::image_dimensions(&path).unwrap(),
        (half(bounds.width), half(bounds.height))
    );
}

#[test]
fn limited_to_the_view_the_image_follows_the_canvas() {
    let view = View {
        size: vec2(800.0, 600.0),
        scale: 0.5,
        offset: Point::new(10, -20),
    };
    let framing = view_framing(view, 1.0).unwrap();
    assert_eq!((framing.width, framing.height), (1600, 1200));
    assert_eq!(framing.origin, pos2(810.0, 580.0));
    // The C# offsets do not follow the chosen scale.
    let doubled = view_framing(view, 2.0).unwrap();
    assert_eq!((doubled.width, doubled.height), (3200, 2400));
    assert_eq!(doubled.origin, framing.origin);
}
