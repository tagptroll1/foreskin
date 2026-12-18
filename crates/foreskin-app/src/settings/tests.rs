//! Logic of the settings form: what it edits, how confirming applies it, and the preset switch.

use foreskin_data::enabled::{EnabledObject, EnabledSet, ObjectList, listed_objects};
use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_data::model::DataCache;
use foreskin_graph::nodes::{NodeDirection, Point};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::selectors::{AssemblerStyle, ModuleStyle};

use super::carrier::{BeltTier, InserterKind};
use super::options::SettingsOptions;
use super::presets_tab::{difficulty, mod_lines};
use super::science::grid_columns;
use super::store::Settings;
use crate::document::Document;

const VANILLA: &str = "Factorio 2.0 Vanilla";
const SPACE_AGE: &str = "Factorio 2.0 Space Age";

fn preset(name: &str) -> DataCache {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    load_preset(&Preset::new(name, dir), options, |_, _| {}).unwrap()
}

fn document() -> Document {
    Document::new(preset(VANILLA), &Settings::default(), false)
}

fn options(settings: &Settings, document: &Document) -> SettingsOptions {
    let session = document.session();
    SettingsOptions::current(settings, session.graph(), session.data())
}

/// Every graph option set to something other than what a new setup has.
fn changed(mut o: SettingsOptions) -> SettingsOptions {
    o.quality_steps = 7;
    o.level_of_detail = 2;
    o.node_count_for_simple_view = 450;
    o.icons_size = 40;
    o.arrows_on_links = !o.arrows_on_links;
    o.simple_passthrough_nodes = !o.simple_passthrough_nodes;
    o.dynamic_link_width = !o.dynamic_link_width;
    o.abbreviate_sci_packs = !o.abbreviate_sci_packs;
    o.show_recipe_tool_tip = !o.show_recipe_tool_tip;
    o.round_assembler_count = !o.round_assembler_count;
    o.locked_recipe_editor_position = !o.locked_recipe_editor_position;
    o.flag_ou_supplied_nodes = !o.flag_ou_supplied_nodes;
    o.flag_dark_mode = !o.flag_dark_mode;
    o.show_error_arrows = !o.show_error_arrows;
    o.show_warning_arrows = !o.show_warning_arrows;
    o.show_disconnected_arrows = !o.show_disconnected_arrows;
    o.show_ou_supplied_arrows = !o.show_ou_supplied_arrows;
    o.assembler_style = AssemblerStyle::Best;
    o.module_style = ModuleStyle::Productivity;
    o.node_direction = NodeDirection::Down;
    o.smart_node_direction = !o.smart_node_direction;
    o.enable_extra_productivity_for_non_miners = !o.enable_extra_productivity_for_non_miners;
    o.show_unavailable = !o.show_unavailable;
    o.low_priority_power = 3.4;
    o.pull_output_nodes = !o.pull_output_nodes;
    o.pull_output_nodes_power = 2.5;
    o.inserter_hand_size = 3;
    o.bulk_inserter_hand_size = 12;
    o.show_belt_count = !o.show_belt_count;
    o.belt_tier = BeltTier::Red;
    o.show_inserter_count = !o.show_inserter_count;
    o.inserter_kind = InserterKind::Fast;
    o.check_for_updates = !o.check_for_updates;
    o
}

#[test]
fn the_form_starts_with_what_the_app_has() {
    let mut settings = Settings::default();
    let mut document = document();
    let session = document.session_mut();
    session.update(|graph, _| {
        graph.low_priority_power = 3.0;
        graph.pull_output_nodes = true;
        graph.max_quality_steps = 9;
    });
    settings.level_of_detail = 2;
    settings.show_ou_supplied_arrows = true;

    let o = options(&settings, &document);
    assert_eq!(o.selected_preset, settings.current_preset_name);
    assert_eq!((o.quality_steps, o.level_of_detail), (9, 2));
    assert_eq!(o.low_priority_power, 3.0);
    assert!(o.pull_output_nodes && o.show_ou_supplied_arrows);
    assert!(!o.needs_reload(&settings));
}

#[test]
fn every_graph_option_is_applied() {
    let mut settings = Settings::default();
    let mut document = document();
    let before = options(&settings, &document);
    let wanted = changed(before.clone());
    let reload = wanted.apply(&mut settings, document.session_mut());
    assert!(!reload);

    // Everything the form shows is read back from the app's state.
    let mut after = options(&settings, &document);
    after.enabled = wanted.enabled.clone();
    assert_eq!(after, wanted);

    assert_eq!(settings.level_of_detail, 2);
    assert_eq!(settings.node_count_for_simple_view, 450);
    assert_eq!(settings.icons_size, 40);
    assert_eq!(settings.default_assembler_option, AssemblerStyle::Best.option());
    assert_eq!(settings.default_module_option, ModuleStyle::Productivity.option());
    assert_eq!(settings.default_node_direction, 1);
    assert_eq!((settings.inserter_hand_size, settings.bulk_inserter_hand_size), (3, 12));
    assert!(settings.show_belt_count && settings.show_inserter_count);
    assert!(!settings.check_for_updates);
    assert_eq!(
        (settings.belt_tier, settings.inserter_kind),
        (BeltTier::Red, InserterKind::Fast)
    );
    let graph = document.session().graph();
    assert_eq!(graph.max_quality_steps, 7);
    assert_eq!((graph.low_priority_power, graph.pull_output_nodes_power), (3.4, 2.5));
}

#[test]
fn unchanged_form_changes_nothing() {
    let mut settings = Settings::default();
    let mut document = document();
    let o = options(&settings, &document);
    assert!(!o.apply(&mut settings, document.session_mut()));
    assert_eq!(settings, Settings::default());
    let mut after = options(&settings, &document);
    after.enabled = o.enabled.clone();
    assert_eq!(after, o);
}

#[test]
fn barreling_is_the_opposite_of_the_recipe_filter() {
    let mut settings = Settings::default();
    assert!(settings.use_recipe_bw_filters);
    let mut document = document();
    let mut o = options(&settings, &document);
    assert!(!o.needs_reload(&settings));
    o.use_recipe_bw_filters = false;
    assert!(o.needs_reload(&settings));
    assert!(o.apply(&mut settings, document.session_mut()));
    assert!(!settings.use_recipe_bw_filters);
}

#[test]
fn enabled_objects_are_written_without_a_reload() {
    let settings = Settings::default();
    let mut document = document();
    let mut o = options(&settings, &document);
    let data = document.session().data();
    let recipe = *data.recipes().values().find(|&&id| data[id].base.enabled).unwrap();
    let object = EnabledObject::Recipe(recipe);
    o.enabled.remove(object);
    // The default quality and the rocket assembler are handled by `EnabledSet::apply`.
    o.enabled.remove(EnabledObject::Quality(data.default_quality()));

    let mut settings = settings;
    assert!(!o.apply(&mut settings, document.session_mut()));
    let data = document.session().data();
    assert!(!object.base(data).enabled);
    assert!(EnabledObject::Quality(data.default_quality()).base(data).enabled);
}

#[test]
fn a_new_preset_reloads_and_skips_the_enabled_objects() {
    let mut settings = Settings::default();
    assert_eq!(settings.current_preset_name, SPACE_AGE);
    let mut document = document();
    let mut o = options(&settings, &document);
    o.selected_preset = VANILLA.to_string();
    o.enabled = EnabledSet::default();
    assert!(o.needs_reload(&settings));

    assert!(o.apply(&mut settings, document.session_mut()));
    assert_eq!(settings.current_preset_name, VANILLA);
    // The enabled set was not written: the reload resets it.
    let data = document.session().data();
    assert!(EnabledSet::from_cache(data).len() > 1);
}

#[test]
fn a_required_reload_keeps_the_preset() {
    let mut settings = Settings::default();
    let mut document = document();
    let mut o = options(&settings, &document);
    assert!(!o.needs_reload(&settings));
    o.require_reload = true;
    assert!(o.apply(&mut settings, document.session_mut()));
    assert_eq!(settings.current_preset_name, Settings::default().current_preset_name);
}

#[test]
fn reloading_the_graph_for_another_preset_keeps_nodes_options_and_file_state() {
    let mut settings = Settings {
        current_preset_name: VANILLA.to_string(),
        ..Settings::default()
    };
    let mut document = document();
    document.edit(|session| {
        let data = session.data();
        let item = data.items().get("iron-plate").copied().unwrap();
        let quality = data.default_quality();
        session.create_supplier_node(ItemQualityPair::new(item, quality), Point::new(5, 7));
    });
    let mut o = options(&settings, &document);
    o.selected_preset = SPACE_AGE.to_string();
    o.pull_output_nodes = true;
    o.low_priority_power = 3.0;
    assert!(o.apply(&mut settings, document.session_mut()));

    let saved = document.viewer_document();
    let result = Document::reload(preset(SPACE_AGE), &settings, false, &document, &saved);
    let reloaded = result.unwrap();
    assert_eq!(reloaded.session().data().preset_name.as_deref(), Some(SPACE_AGE));
    assert_eq!(reloaded.session().graph().nodes().count(), 1);
    // The new preset keeps its own enabled objects, not those of the old one.
    let fresh = preset(SPACE_AGE);
    assert_eq!(
        EnabledSet::from_cache(reloaded.session().data()),
        EnabledSet::from_cache(&fresh)
    );
    assert!(reloaded.session().graph().pull_output_nodes);
    assert_eq!(reloaded.session().graph().low_priority_power, 3.0);
    // Never saved, so the node still has to be saved.
    assert!(reloaded.save_prompt().is_some());
    assert_eq!(reloaded.path(), document.path());
}

#[test]
fn clamping_keeps_the_numbers_in_the_inputs_ranges() {
    let settings = Settings::default();
    let mut o = options(&settings, &document());
    o.quality_steps = 0;
    o.node_count_for_simple_view = 5000;
    o.icons_size = 1;
    o.low_priority_power = 0.0;
    o.pull_output_nodes_power = 9.0;
    o.inserter_hand_size = 0;
    o.bulk_inserter_hand_size = 999;
    o.clamp();
    assert_eq!((o.inserter_hand_size, o.bulk_inserter_hand_size), (1, 255));
    assert_eq!(o.quality_steps, 1);
    assert_eq!(o.node_count_for_simple_view, 2000);
    assert_eq!(o.icons_size, 8);
    assert_eq!(o.low_priority_power, 1.0);
    assert_eq!(o.pull_output_nodes_power, 5.0);
}

#[test]
fn enabled_list_contents_follow_filter_and_availability() {
    let data = preset(VANILLA);
    let all = listed_objects(&data, ObjectList::Recipes, true, "");
    let some = listed_objects(&data, ObjectList::Recipes, false, "");
    assert!(some.len() <= all.len());
    let filtered = listed_objects(&data, ObjectList::Recipes, true, "IRON PLATE");
    assert!(!filtered.is_empty() && filtered.len() < all.len());
    for object in &filtered {
        let name = object.base(&data).friendly_name().to_lowercase();
        assert!(name.contains("iron plate"));
    }
}

#[test]
fn preset_details() {
    assert_eq!((difficulty(false), difficulty(true)), ("Normal", "Expensive"));
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let info = foreskin_data::load::read_preset_info(&Preset::new(VANILLA, dir));
    let lines = mod_lines(&info);
    assert!(lines.iter().any(|l| l.starts_with("base_")));
    assert!(lines.windows(2).all(|w| w[0] <= w[1]));
}

#[test]
fn science_pack_grid_has_at_most_fourteen_columns() {
    assert_eq!(grid_columns(0), 1);
    assert_eq!(grid_columns(6), 6);
    assert_eq!(grid_columns(14), 14);
    // 15 packs make two rows of eight.
    assert_eq!(grid_columns(15), 8);
    assert_eq!(grid_columns(28), 14);
}
