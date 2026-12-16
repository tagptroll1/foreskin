//! The whole canvas drawn without a window.

use eframe::egui::{Pos2, Shape};
use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_graph::nodes::{NodeState, Point, RateType};
use foreskin_graph::quality::{BeaconQualityPair, ModuleQualityPair, RecipeQualityPair};
use foreskin_graph::session::ModuleTarget;

use super::layout::NodeLayout;
use super::*;

#[derive(Default)]
struct Drawn {
    texts: Vec<String>,
    fills: Vec<Color32>,
    strokes: Vec<Color32>,
    rings: Vec<Color32>,
    dots: Vec<Color32>,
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
            Shape::Circle(circle) => {
                self.rings.push(circle.stroke.color);
                self.dots.push(circle.fill);
            }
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

const SCREEN: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2::new(1600.0, 1000.0),
};

/// What the canvas draws with the pointer, if any, over a graph point.
fn draw(canvas: &mut Canvas, document: &mut Document, settings: &Settings, pointer: Option<Point>) -> Drawn {
    let ctx = egui::Context::default();
    let (offset, scale) = document.view();
    let view = Viewport::new(offset, scale, SCREEN);
    let events: Vec<Event> = pointer
        .map(|p| Event::PointerMoved(view.graph_to_screen(p.x as f32, p.y as f32)))
        .into_iter()
        .collect();
    let mut drawn = Drawn::default();
    // Hovering is known from the second frame on.
    for _ in 0..2 {
        let input = egui::RawInput {
            screen_rect: Some(SCREEN),
            events: events.clone(),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| canvas.show(ui, document, settings, true));
        // There is no painter to hand the font textures to.
        output.textures_delta.clear();
        drawn = Drawn::default();
        for clipped in &output.shapes {
            drawn.add(&clipped.shape);
        }
    }
    drawn
}

fn canvas() -> Canvas {
    Canvas::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/graphics").into())
}

impl Drawn {
    fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t == text)
    }
}

#[test]
fn links_fade_when_either_end_is_completed() {
    let color = Color32::from_rgb(200, 100, 50);
    assert!(!completed::link_dimmed(false, false));
    assert_eq!(completed::link_color(color, false, false), color);
    for (supplier, consumer) in [(true, false), (false, true), (true, true)] {
        assert!(completed::link_dimmed(supplier, consumer));
        assert_eq!(completed::link_color(color, supplier, consumer), completed::dim(color));
    }
    assert!(completed::dim(color).a() < color.a());
}

#[test]
fn completed_nodes_are_washed_out_and_ticked() {
    let settings = Settings::default();
    let mut document = Document::new(space_age(), &settings, false);
    let mut made = None;
    document.edit(|session| {
        let data = session.data();
        let quality = data.default_quality();
        let iron = ItemQualityPair::new(data.items().get("iron-plate").copied().unwrap(), quality);
        let supplier = session.create_supplier_node(iron, Point::new(0, 300));
        let through = session.create_passthrough_node(iron, Point::new(0, 0));
        let consumer = session.create_consumer_node(iron, Point::new(0, -300));
        session.create_link(supplier, through, iron).unwrap();
        session.create_link(through, consumer, iron).unwrap();
        session.set_simple_draw(&[through], true);
        made = Some((supplier, through, iron));
    });
    let (supplier, through, iron) = made.unwrap();
    let color = document.session().data()[iron.item].base().average_color;
    let faded = completed::dim(Color32::from_rgb(color.r, color.g, color.b));
    let wash = completed::wash(settings.flag_dark_mode);
    let mark = |document: &Document, id, style| {
        let view = document.session().node_view(id, false).unwrap();
        let layout = NodeLayout::new(&view);
        (completed::node_mark(&view, &layout, style), layout)
    };

    assert_eq!(mark(&document, supplier, Style::Regular).0, None);
    let mut canvas = canvas();
    let drawn = draw(&mut canvas, &mut document, &settings, None);
    assert!(!drawn.fills.contains(&wash));
    for color in [completed::CHECK_COLOR, faded] {
        assert!(!drawn.dots.contains(&color), "{color:?}");
    }

    document.edit(|session| session.set_completed(&[supplier, through], true));
    let drawn = draw(&mut canvas, &mut document, &settings, None);
    assert!(drawn.fills.contains(&wash));
    for color in [completed::CHECK_COLOR, faded] {
        assert!(drawn.dots.contains(&color), "{color:?}");
    }

    // The wash covers the node, the tick is in its top right corner.
    let (found, layout) = mark(&document, supplier, Style::Regular);
    let (found, area) = (found.unwrap(), layout.bounds());
    assert_eq!(found.shade[0].0, area);
    let tick = found.tick;
    assert!(tick.x > layout.center.x);
    assert!(tick.x + tick.width <= area.x + area.width);
    assert!(tick.y >= area.y);
    assert!(tick.y + tick.height < layout.center.y);

    // The icon view washes the icon alone.
    let (found, layout) = mark(&document, supplier, Style::IconsOnly { size: 96 });
    let icon = rect(layout.center.x - 48, layout.center.y - 48, 96, 96);
    assert_eq!(found.unwrap().shade, [(icon, 10.0)]);

    // A line fades by its colour, with the tick on the middle of the node.
    let (found, layout) = mark(&document, through, Style::Regular);
    let found = found.unwrap();
    assert!(found.shade.is_empty());
    let middle = (
        found.tick.x + found.tick.width / 2,
        found.tick.y + found.tick.height / 2,
    );
    assert_eq!(middle, (layout.center.x, layout.center.y));
}

/// `BeaconElement_Draw_WithMoreThanSixBeaconModules_DoesNotThrow`, with the values and
/// layout it leads to.
#[test]
fn recipe_nodes_with_more_than_six_modules_are_drawn() {
    let mut data = space_age();
    let beacon = data.beacons().get("beacon").copied().unwrap();
    data[beacon].module_slots = 8;
    let mut settings = Settings {
        level_of_detail: 2,
        ..Settings::default()
    };
    let mut document = Document::new(data, &settings, false);
    let mut id = None;
    document.edit(|session| {
        let data = session.data();
        let quality = data.default_quality();
        let recipe = data.recipes().get("iron-gear-wheel").copied().unwrap();
        let module = ModuleQualityPair::new(data.modules().get("speed-module").copied().unwrap(), quality);
        let node = session
            .create_recipe_node(RecipeQualityPair::new(recipe, quality), Point::new(0, 0))
            .unwrap();
        session
            .edit_recipe(node, |_, node, _| {
                node.set_beacon(Some(BeaconQualityPair::new(beacon, quality)));
                node.set_beacon_count(1.0);
            })
            .unwrap();
        for _ in 0..7 {
            session.add_module(node, ModuleTarget::Beacon, module).unwrap();
        }
        session.set_rate_type(node, RateType::Manual);
        session.set_desired_set_value(node, 0.01);
        id = Some(node);
    });
    let id = id.unwrap();
    let mut canvas = canvas();
    let speed = Color32::from_rgb(0, 0, 139);

    let drawn = draw(&mut canvas, &mut document, &settings, None);
    // More than six modules are dots, not icons.
    assert_eq!(drawn.rings.iter().filter(|&&c| c == speed).count(), 7);
    for text in ["x<0.1", "x 1 Σ0", "Speed:\nProd:\nPower:"] {
        assert!(drawn.has(text), "{text}: {:?}", drawn.texts);
    }

    // Medium detail drops the percentages and the total.
    settings.level_of_detail = 1;
    let drawn = draw(&mut canvas, &mut document, &settings, None);
    assert!(drawn.has("x<0.1") && drawn.has("x 1"), "{:?}", drawn.texts);
    assert!(!drawn.has("Speed:\nProd:\nPower:"));

    // Low detail has the recipe's name alone.
    settings.level_of_detail = 0;
    let drawn = draw(&mut canvas, &mut document, &settings, None);
    let name = document.session().node_view(id, false).unwrap().text;
    assert!(drawn.has(&name), "{:?}", drawn.texts);
    assert!(!drawn.has("x<0.1") && !drawn.has("x 1"));
    assert!(!drawn.rings.contains(&speed));

    // The simple view has no texts at all, not even the tab rates.
    settings.level_of_detail = 2;
    settings.node_count_for_simple_view = 0;
    let drawn = draw(&mut canvas, &mut document, &settings, None);
    assert!(drawn.texts.is_empty(), "{:?}", drawn.texts);

    // Neither has the icon view.
    settings.icons_only_view = true;
    let drawn = draw(&mut canvas, &mut document, &settings, None);
    assert!(drawn.texts.is_empty(), "{:?}", drawn.texts);
}

#[test]
fn hovering_lists_modules_names_and_issues() {
    let settings = Settings {
        level_of_detail: 2,
        ..Settings::default()
    };
    let mut document = Document::new(space_age(), &settings, false);
    let mut ids = None;
    document.edit(|session| {
        let data = session.data();
        let quality = data.default_quality();
        let recipe = data.recipes().get("iron-gear-wheel").copied().unwrap();
        let beacon = BeaconQualityPair::new(data.beacons().get("beacon").copied().unwrap(), quality);
        let module = ModuleQualityPair::new(data.modules().get("speed-module").copied().unwrap(), quality);
        let node = session
            .create_recipe_node(RecipeQualityPair::new(recipe, quality), Point::new(0, 0))
            .unwrap();
        session
            .edit_recipe(node, |_, node, _| node.set_beacon(Some(beacon)))
            .unwrap();
        // More than any assembler or beacon holds.
        for _ in 0..9 {
            session.add_module(node, ModuleTarget::Beacon, module).unwrap();
        }
        ids = Some((node, beacon, module));
    });
    let (id, beacon, module) = ids.unwrap();
    let data = document.session().data();
    let (beacon, module) = (beacon.friendly_name(data), module.friendly_name(data));
    let view = document.session().node_view(id, false).unwrap();
    let issues = match view.state {
        NodeState::Error => view.errors,
        NodeState::Warning => view.warnings,
        state => panic!("no issue to list: {state:?}"),
    };
    let mut canvas = canvas();
    let mut hover = |x, y| draw(&mut canvas, &mut document, &settings, Some(Point::new(x, y)));

    // The beacon is 73x28 around (-30, 31); its modules are on the left.
    let drawn = hover(-50, 30);
    let list = format!("Beacon Modules:\n   9 :{module}");
    assert!(drawn.has(&list), "{:?}", drawn.texts);
    assert!(hover(-5, 30).has(&beacon));
    // The notice is on the top left corner of the 144x144 node.
    let drawn = hover(-72, -72);
    // A solvable issue ('>') is followed by the click hint.
    let issues_text = issues.join("\n");
    assert!(
        drawn.texts.iter().any(|t| t.starts_with(&issues_text)),
        "{:?}",
        drawn.texts
    );
}

#[test]
fn hovering_shows_the_hints_and_the_recipe_card() {
    let settings = Settings::default();
    let mut document = Document::new(space_age(), &settings, false);
    document.edit(|session| {
        let data = session.data();
        let quality = data.default_quality();
        let recipe = data.recipes().get("iron-gear-wheel").copied().unwrap();
        session
            .create_recipe_node(RecipeQualityPair::new(recipe, quality), Point::new(0, 0))
            .unwrap();
    });
    let mut canvas = canvas();
    // To the right of the assembler.
    let drawn = draw(&mut canvas, &mut document, &settings, Some(Point::new(60, 0)));
    assert!(drawn.has("Ingredients:") && drawn.has("Products:"), "{:?}", drawn.texts);
    let hint = "Left click on this node to edit its assembler, modules, beacon, etc.\nRight click for options.";
    assert!(drawn.has(hint), "{:?}", drawn.texts);

    // Where the tabs are depends on the level of detail.
    let detail = Options::new(&settings).detail;
    let view = layout::node_views(document.session(), false, detail).remove(0);
    let tab = NodeLayout::new(&view).inputs[0].center;
    let drawn = draw(&mut canvas, &mut document, &settings, Some(tab));
    assert!(
        drawn.has("Drag to create a new connection.\nRight click for options."),
        "{:?}",
        drawn.texts
    );
    assert!(!drawn.has(hint));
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

    let drawn = draw(&mut canvas(), &mut document, &settings, None);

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

/// One frame of the canvas with a key press of Z; `focus` puts a text field in focus first.
fn press_z(canvas: &mut Canvas, document: &mut Document, modifiers: egui::Modifiers, focus: bool) {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(SCREEN),
        events: vec![Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    let settings = Settings::default();
    let mut text = String::new();
    let mut output = ctx.run_ui(input, |ui| {
        if focus {
            ui.text_edit_singleline(&mut text).request_focus();
        }
        canvas.show(ui, document, &settings, true)
    });
    output.textures_delta.clear();
}

#[test]
fn ctrl_z_undoes_and_ctrl_shift_z_redoes_on_the_canvas() {
    use egui::Modifiers;
    use foreskin_graph::quality::ItemQualityPair;
    let settings = Settings::default();
    let mut document = Document::new(space_age(), &settings, false);
    let mut canvas = canvas();
    // Nothing to undo or redo: no-op.
    press_z(&mut canvas, &mut document, Modifiers::COMMAND, false);
    press_z(&mut canvas, &mut document, Modifiers::COMMAND | Modifiers::SHIFT, false);
    document.edit(|session| {
        let item = session.data().items().get("iron-plate").copied().unwrap();
        let quality = session.data().default_quality();
        session.create_supplier_node(ItemQualityPair::new(item, quality), Point::new(0, 0))
    });
    document.track_history(true, false);
    let count = |d: &Document| d.session().graph().nodes().count();
    assert_eq!(count(&document), 1);

    // Plain Z, Ctrl+Alt+Z and Z in a text field do nothing.
    press_z(&mut canvas, &mut document, Modifiers::NONE, false);
    press_z(&mut canvas, &mut document, Modifiers::COMMAND | Modifiers::ALT, false);
    press_z(&mut canvas, &mut document, Modifiers::COMMAND, true);
    assert_eq!(count(&document), 1);

    press_z(&mut canvas, &mut document, Modifiers::COMMAND, false);
    assert_eq!(count(&document), 0);
    // Shift without Ctrl is no redo; with it, it is.
    press_z(&mut canvas, &mut document, Modifiers::SHIFT, false);
    assert_eq!(count(&document), 0);
    press_z(&mut canvas, &mut document, Modifiers::COMMAND | Modifiers::SHIFT, true);
    assert_eq!(count(&document), 0);
    press_z(&mut canvas, &mut document, Modifiers::COMMAND | Modifiers::SHIFT, false);
    assert_eq!(count(&document), 1);
}

#[test]
fn only_clicks_keys_and_text_can_edit() {
    let edits = |events: Vec<Event>| {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(SCREEN),
            events,
            ..Default::default()
        };
        let mut seen = false;
        let mut output = ctx.run_ui(input, |_| seen = crate::graph_history::edits_possible(&ctx));
        output.textures_delta.clear();
        seen
    };
    assert!(!edits(vec![]));
    assert!(!edits(vec![Event::PointerMoved(Pos2::new(5.0, 5.0))]));
    assert!(edits(vec![Event::PointerButton {
        pos: Pos2::new(5.0, 5.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }]));
    assert!(edits(vec![Event::Text("a".into())]));
    assert!(edits(vec![Event::Paste("a".into())]));
    assert!(edits(vec![Event::Key {
        key: egui::Key::Delete,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]));
}

#[test]
fn undo_and_redo_reach_the_document_through_the_canvas() {
    use foreskin_graph::quality::ItemQualityPair;
    let settings = Settings::default();
    let mut document = Document::new(space_age(), &settings, false);
    let mut canvas = canvas();
    let add = |document: &mut Document, x: i32| {
        document.edit(|session| {
            let item = session.data().items().get("iron-plate").copied().unwrap();
            let quality = session.data().default_quality();
            session.create_supplier_node(ItemQualityPair::new(item, quality), Point::new(x, 0))
        })
    };
    let a = add(&mut document, 0);
    document.track_history(true, false);
    let b = add(&mut document, 100);
    document.track_history(true, false);

    // The delete of the context menu is one step.
    canvas.controller.selected.insert(a);
    canvas.delete(&mut document, DeleteQuestion::Nodes);
    document.track_history(true, false);
    assert!(document.session().graph().node(a).is_none());

    canvas.controller.selected.insert(b);
    assert!(canvas.step_history(&mut document, false));
    assert!(document.session().graph().node(a).is_some());
    assert!(canvas.controller.selected.contains(&b));
    // `b` goes with the step before; it leaves the selection.
    assert!(canvas.step_history(&mut document, false));
    assert!(document.session().graph().node(b).is_none());
    assert!(canvas.controller.selected.is_empty());
    assert!(canvas.step_history(&mut document, false));
    assert_eq!(document.session().graph().nodes().count(), 0);
    assert!(!document.dirty());
    assert!(!canvas.step_history(&mut document, false));

    for _ in 0..3 {
        assert!(canvas.step_history(&mut document, true));
    }
    assert!(!canvas.step_history(&mut document, true));
    assert_eq!(document.session().graph().nodes().count(), 1);
    assert!(document.session().graph().node(b).is_some());
}
