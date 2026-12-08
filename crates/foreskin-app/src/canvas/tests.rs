//! The whole canvas drawn without a window.

use eframe::egui::{Pos2, Shape, vec2};
use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_graph::nodes::Point;

use super::*;

#[derive(Default)]
struct Drawn {
    texts: Vec<String>,
    fills: Vec<Color32>,
    strokes: Vec<Color32>,
    lines: usize,
}

impl Drawn {
    fn add(&mut self, shape: &Shape) {
        match shape {
            Shape::Text(text) => self.texts.push(text.galley.text().to_string()),
            Shape::Rect(rect) => {
                self.fills.push(rect.fill);
                self.strokes.push(rect.stroke.color);
            }
            Shape::Path(path) if path.stroke.width == link::MIN_LINK_WIDTH => self.lines += 1,
            Shape::Vec(shapes) => shapes.iter().for_each(|s| self.add(s)),
            _ => {}
        }
    }
}

fn space_age() -> DataCache {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let preset = Preset::new("Factorio 2.0 Space Age", dir);
    load_preset(&preset, options, |_, _| {}).unwrap()
}

#[test]
fn simple_nodes_tabs_and_links_are_drawn() {
    let settings = Settings::default();
    let mut document = Document::new(space_age(), &settings, false);
    document.edit(|session| {
        let data = session.data();
        let quality = data.default_quality();
        let item = |name: &str| data.items().get(name).copied().unwrap();
        let iron = ItemQualityPair::new(item("iron-plate"), quality);
        let fruit = ItemQualityPair::new(item("yumako"), quality);
        let spoiled = data[fruit.item].spoil_result.unwrap();
        let process = data[item("yumako-seed")].plant_result.unwrap();

        let supplier = session.create_supplier_node(iron, Point::new(-300, 200));
        let consumer = session.create_consumer_node(iron, Point::new(-300, -200));
        session.create_link(supplier, consumer, iron).unwrap();
        session.create_passthrough_node(iron, Point::new(0, 0));
        session.create_spoil_node(fruit, spoiled, Point::new(200, 0));
        session.create_plant_node(process, quality, Point::new(450, 0)).unwrap();
    });

    let ctx = egui::Context::default();
    let graphics = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/graphics");
    let mut canvas = Canvas::new(graphics.into());
    let mut drawn = Drawn::default();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| canvas.show(ui, &mut document, &settings, true));
    // There is no painter to hand the font textures to.
    output.textures_delta.clear();
    for clipped in &output.shapes {
        drawn.add(&clipped.shape);
    }

    // The default level of detail is low: spoil and plant nodes show their names.
    for view in document.session().node_views(false) {
        let title: Option<&str> = view.title;
        for text in title.into_iter().chain([view.low_detail_text.as_str()]) {
            assert!(
                text.is_empty() || drawn.texts.iter().any(|t| t == text),
                "{text} is not drawn: {:?}",
                drawn.texts
            );
        }
    }
    for title in ["Infinite Source:", "Infinite Sink:"] {
        assert!(drawn.texts.iter().any(|t| t == title), "{title} is not drawn");
    }
    // Supplier, consumer, passthrough and spoil/plant bodies.
    for (r, g, b) in [(231, 214, 224), (249, 237, 195), (200, 200, 200), (190, 217, 212)] {
        assert!(drawn.fills.contains(&Color32::from_rgb(r, g, b)), "{r} {g} {b}");
    }
    // Connected and unconnected tab borders.
    for (r, g, b) in [(105, 105, 105), (139, 0, 0)] {
        assert!(drawn.strokes.contains(&Color32::from_rgb(r, g, b)), "{r} {g} {b}");
    }
    assert_eq!(drawn.lines, 1);
    assert_eq!(document.view(), (Point::new(0, 0), 1.0));
}
