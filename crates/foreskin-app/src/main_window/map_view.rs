//! The map beside the graph: which of the two fills the window, what a map load reports, and
//! what the plan on the map asks of the rest of the app.

use std::path::{Path, PathBuf};

use eframe::egui;
use foreskin_data::model::{DataObject, RecipeId};
use foreskin_graph::nodes::{NodeId, Point};
use foreskin_map::plan::{BlockId, SaveRef};
use foreskin_template::Library;

use super::{Action, MainWindow};
use crate::canvas::Canvas;
use crate::map::{MapEvent, MapOutput, MapView, RecipeRequest, SaveChange, graph_link, save_change};
use crate::messages::Message;

/// The plan was made on another save than the one just loaded.
pub(super) struct SaveQuestion {
    /// The name of the save the plan was made on.
    made_on: String,
    loaded: PathBuf,
}

impl SaveQuestion {
    pub(super) fn text(&self) -> String {
        let loaded = SaveRef::of(&self.loaded).name;
        format!("This plan was made on {}. Keep the plan on {loaded}?", self.made_on)
    }
}

/// The map view and whether it is shown instead of the graph.
#[derive(Default)]
pub(super) struct MapPane {
    pub(super) view: MapView,
    pub(super) shown: bool,
    /// Where the map was drawn last.
    area: Option<egui::Rect>,
    /// The planned machine the open recipe chooser is for.
    recipe: Option<RecipeRequest>,
    /// Whether `recipe` is for a machine of the template editor, not of the plan.
    recipe_for_template: bool,
    pub(super) question: Option<SaveQuestion>,
}

/// Whether an action works on the graph, so that the graph has to be shown for it.
fn works_on_graph(action: Action) -> bool {
    matches!(
        action,
        Action::New
            | Action::Load
            | Action::Import
            | Action::AddItem
            | Action::AddRecipe
            | Action::Autoconnect
            | Action::AlignSelected
    )
}

impl MapPane {
    /// Switches the view for [`Action::ToggleMap`] and for actions on the graph.
    pub(super) fn follow(&mut self, action: Action) {
        if action == Action::ToggleMap {
            self.shown = !self.shown;
        } else if works_on_graph(action) {
            self.shown = false;
        }
    }

    /// Forgets what belongs to the document that is replaced.
    pub(super) fn change_document(&mut self) {
        self.recipe = None;
        self.question = None;
        self.view.reset_plan_tools();
    }
}

impl MainWindow {
    /// The graph or the map, whichever is chosen. The hidden one keeps its state.
    pub(super) fn show_central(&mut self, ui: &mut egui::Ui) {
        // The graph takes no input under an open chooser or editor (`SubwindowOpen`).
        let enabled = !self.blocked() && !self.choosers.is_open() && !self.editors.is_open();
        let keys = !self.blocked() && !self.choosers.is_open();
        let mut shown = MapOutput::default();
        let library = Library::new(&self.paths.user.templates);
        if self.map.shown {
            self.sync_blocks();
        }
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            if self.map.shown {
                self.map.area = Some(ui.max_rect());
                if let Some(document) = &mut self.document {
                    self.canvas.end_pan(document);
                }
                let (data, plan) = match &mut self.document {
                    Some(document) => {
                        let (data, plan) = document.data_and_plan();
                        (Some(data), Some(plan))
                    }
                    None => (None, None),
                };
                shown = self.map.view.show(ui, data, plan, keys, &library);
            } else if let Some(document) = &mut self.document {
                self.canvas.show(ui, document, self.settings.get(), enabled);
            }
        });
        if shown.plan_changed
            && let Some(document) = &mut self.document
        {
            document.refresh_dirty();
        }
        if let Some(request) = shown.recipe {
            self.open_plan_chooser(request, false);
        }
        if let Some(request) = shown.template_recipe {
            self.open_plan_chooser(request, true);
        }
        if let Some(error) = shown.error {
            log::error!("{error}");
            self.messages.push_back(Message::new(error));
        }
        if let Some((surface, block)) = shown.create_node {
            self.create_graph_node(&surface, block);
        }
        if let Some(node) = self.canvas.take_place_request() {
            self.place_on_map(node);
        }
        // Out of the panel: choosing a save blocks.
        if let Some(action) = shown.action {
            let last_save = &self.settings.get().last_map_save;
            self.map.view.perform(ui.ctx(), action, &self.paths, last_save);
        }
    }

    /// Cuts the blocks whose graph node was deleted and tells the map what the graph says of
    /// the others.
    fn sync_blocks(&mut self) {
        let Some(document) = &mut self.document else {
            return;
        };
        let gone = graph_link::deleted_nodes(document.plan(), document.session());
        if !gone.is_empty() {
            let plan = document.plan_mut();
            for node in gone {
                plan.unlink_node(node);
            }
            document.refresh_dirty();
        }
        let mut info = graph_link::graph_info(document.session(), document.plan());
        let settings = self.settings.get();
        info.hands = foreskin_map::inserter::HandSizes {
            normal: settings.inserter_hand_size,
            bulk: settings.bulk_inserter_hand_size,
        };
        self.map.view.set_graph_info(info);
    }

    /// "Create graph node" on a block: a recipe node with the block's machine and as many
    /// buildings as the block has members, tied to the block.
    fn create_graph_node(&mut self, surface: &str, id: BlockId) {
        let Some(document) = &mut self.document else {
            return;
        };
        let Some(block) = document.plan().block(surface, id).cloned() else {
            return;
        };
        let made = document.edit(|session| graph_link::create_node(session, &block, Point::new(0, 0)));
        match made {
            Ok(node) => {
                if let Err(error) = document.plan_mut().set_graph_node(surface, id, Some(node)) {
                    log::error!("The block was not tied to its node: {error}");
                }
                document.refresh_dirty();
            }
            Err(text) => self.messages.push_back(Message::new(text)),
        }
    }

    /// "Place on map" on a recipe node: shows the map with the node's machines in hand.
    pub(super) fn place_on_map(&mut self, node: NodeId) {
        let Some(document) = &self.document else {
            return;
        };
        let number = u32::try_from(node.0).ok();
        let placement = number.and_then(|number| graph_link::placement_of(document.session(), number));
        let Some(placement) = placement else {
            return;
        };
        self.map.shown = true;
        self.map.view.arm_block(placement);
    }

    /// The recipe chooser with what the planned machine can craft.
    fn open_plan_chooser(&mut self, request: RecipeRequest, for_template: bool) {
        let Some(document) = &self.document else {
            return;
        };
        let data = document.session().data();
        let Some(&machine) = data.assemblers().get(&request.machine) else {
            return;
        };
        let Some(assembler) = data[machine].assembler() else {
            return;
        };
        let recipes: Vec<RecipeId> = assembler.recipes.iter().collect();
        self.choosers
            .open_machine_recipes(data, request.anchor, recipes, self.settings.get());
        self.map.recipe = Some(request);
        self.map.recipe_for_template = for_template;
    }

    /// Draws the chooser opened for a planned machine and gives it the recipe picked.
    pub(super) fn show_plan_chooser(&mut self, ctx: &egui::Context) {
        let (Some(request), Some(document), Some(area)) = (&self.map.recipe, &mut self.document, self.map.area) else {
            return;
        };
        let metrics = Canvas::metrics(self.settings.get());
        let textures = self.canvas.textures_mut();
        self.choosers
            .show(ctx, area, document, &mut self.settings, textures, metrics);
        if let Some(recipe) = self.choosers.take_picked() {
            let name = document.session().data()[recipe].name().to_string();
            if self.map.recipe_for_template {
                self.map.view.set_template_recipe(request.id, name);
            } else {
                let plan = document.plan_mut();
                if let Err(error) = self.map.view.set_plan_recipe(plan, &request.surface, request.id, name) {
                    log::error!("The recipe was not set: {error}");
                }
                document.refresh_dirty();
            }
            ctx.request_repaint();
        }
        if !self.choosers.is_open() {
            self.map.recipe = None;
        }
    }

    /// Closes a chooser of the map once the graph is shown.
    pub(super) fn close_plan_chooser(&mut self) {
        if self.map.recipe.take().is_some() {
            self.choosers.close();
        }
    }

    /// After a graph is opened: shows the map its plan was made on, as far as it is cached.
    pub(super) fn show_plan_map(&mut self, ctx: &egui::Context) {
        let Some(document) = &mut self.document else {
            return;
        };
        if let Some(warning) = document.take_plan_warning() {
            self.messages.push_back(Message::new(warning));
        }
        let plan = document.plan();
        if let Some(save) = plan.save_ref.as_ref().filter(|_| !plan.is_empty()) {
            self.map.view.show_save_of_plan(ctx, &save.path, &self.paths);
        }
    }

    /// Ties the plan to a loaded save, asking first if it was made on another.
    fn plan_on_save(&mut self, save: &Path) {
        let Some(document) = &mut self.document else {
            return;
        };
        match save_change(document.plan(), save) {
            SaveChange::None => {}
            SaveChange::Bind => {
                document.plan_mut().save_ref = Some(SaveRef::of(save));
                document.refresh_dirty();
            }
            SaveChange::Ask(made_on) => {
                self.map.question = Some(SaveQuestion {
                    made_on,
                    loaded: save.to_path_buf(),
                });
            }
        }
    }

    /// Yes keeps the plan on the new save, No clears it.
    pub(super) fn answer_save_question(&mut self, keep: bool) {
        let Some(question) = self.map.question.take() else {
            return;
        };
        let Some(document) = &mut self.document else {
            return;
        };
        let plan = document.plan_mut();
        if !keep {
            plan.clear();
        }
        plan.save_ref = Some(SaveRef::of(&question.loaded));
        document.refresh_dirty();
        self.map.view.reset_plan_tools();
    }

    pub(super) fn poll_map(&mut self) {
        match self.map.view.poll() {
            Some(MapEvent::Loaded(save)) => {
                self.plan_on_save(&save);
                let save = save.to_string_lossy().into_owned();
                self.settings.update(|s| s.last_map_save = save);
            }
            Some(MapEvent::Failed(text)) => {
                log::error!("Failed to load the map: {text}");
                self.messages.push_back(Message::new(text));
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toggle_and_graph_actions_choose_the_view() {
        let mut pane = MapPane::default();
        assert!(!pane.shown);
        pane.follow(Action::ToggleMap);
        assert!(pane.shown);
        pane.follow(Action::Save);
        assert!(pane.shown);
        pane.follow(Action::AddItem);
        assert!(!pane.shown);
        pane.follow(Action::ToggleMap);
        pane.follow(Action::ToggleMap);
        assert!(!pane.shown);
    }

    #[test]
    fn the_question_names_both_saves() {
        let question = SaveQuestion {
            made_on: "base.zip".into(),
            loaded: PathBuf::from("/saves/other.zip"),
        };
        let text = "This plan was made on base.zip. Keep the plan on other.zip?";
        assert_eq!(question.text(), text);
    }
}
