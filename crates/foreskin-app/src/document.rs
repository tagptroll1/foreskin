//! The open graph and its file: save baseline, dirty state, window title and the unsaved
//! changes prompt (the file handling of `MainForm`). The map plan of the graph is kept in a
//! `.fmap` file beside it.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use foreskin_data::model::DataCache;
use foreskin_graph::annotations::{AnnotationLayer, DPI};
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::{NodeId, Point};
use foreskin_graph::save::{ViewState, ViewerDocument, build_viewer, read_graph_payload, write_viewer};
use foreskin_graph::session::{Grid, Session};
use foreskin_map::plan::{Plan, file as plan_file};

use crate::graph_history::GraphHistory;
use crate::settings::store::Settings;

pub const EXTENSION: &str = "fjson";
pub const FILTER_NAME: &str = "Foreskin graph (*.fjson)";
const PLAN_EXTENSION: &str = "fmap";

/// The plan file of a graph file: `foo.fjson` has `foo.fmap`.
pub fn plan_path(graph: &Path) -> PathBuf {
    graph.with_extension(PLAN_EXTENSION)
}

/// "Foreskin - <file name>[*]".
pub fn title(path: Option<&Path>, dirty: bool) -> String {
    let name = path
        .and_then(Path::file_name)
        .map_or_else(|| "Untitled".into(), |name| name.to_string_lossy());
    let mark = if dirty { "*" } else { "" };
    format!("Foreskin - {name}{mark}")
}

/// Adds the extension a save dialog may leave off.
pub fn with_extension(path: PathBuf) -> PathBuf {
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION)) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(EXTENSION);
    name.into()
}

/// What has to be asked before the graph is thrown away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavePrompt {
    /// There is no file to save to: OK or Cancel.
    Discard,
    /// The graph differs from its file: Yes, No or Cancel.
    Modified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Yes,
    No,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Proceed,
    SaveThenProceed,
    Abort,
}

pub fn decide(answer: Answer) -> Decision {
    match answer {
        Answer::Ok | Answer::No => Decision::Proceed,
        Answer::Yes => Decision::SaveThenProceed,
        Answer::Cancel => Decision::Abort,
    }
}

pub struct Document {
    session: Session,
    path: Option<PathBuf>,
    /// The graph as last loaded or saved; a round trip need not match the file's text.
    baseline: Option<String>,
    /// Its `annotations` stay empty: they are in the layer below.
    view: ViewState,
    annotations: AnnotationLayer,
    plan: Plan,
    /// The plan as last loaded or saved.
    plan_baseline: Plan,
    /// A plan file that could not be read; it is not thrown away.
    unreadable_plan: Option<PathBuf>,
    /// To tell the user once, after opening.
    plan_warning: Option<String>,
    dirty: bool,
    history: GraphHistory,
}

impl Document {
    /// An empty, unsaved graph (`MainForm.NewGraph`).
    pub fn new(data: DataCache, settings: &Settings, paused: bool) -> Self {
        let mut graph = Graph::new();
        settings.apply_to_graph(&mut graph);
        graph.pause_updates = paused;
        graph.default_assembler_quality = Some(data.default_quality());
        // `ProductionGraphViewer.LoadPreset`.
        graph.max_quality_steps = 5;
        let mut document = Self {
            session: Session::new(graph, Arc::new(data)),
            path: None,
            baseline: None,
            view: ViewState::default(),
            annotations: AnnotationLayer::default(),
            plan: Plan::default(),
            plan_baseline: Plan::default(),
            unreadable_plan: None,
            plan_warning: None,
            dirty: false,
            history: GraphHistory::default(),
        };
        document.reset_history();
        document
    }

    /// The graph of the file at `path`, already read into `saved`, on freshly loaded data.
    pub fn open(
        data: DataCache,
        settings: &Settings,
        paused: bool,
        path: PathBuf,
        saved: &ViewerDocument,
    ) -> anyhow::Result<Self> {
        let (mut document, ids) = Self::restored(data, settings, paused, saved, true)?;
        document.read_plan(&plan_path(&path));
        document.follow_nodes(&ids);
        document.path = Some(path);
        document.baseline = Some(document.to_json());
        Ok(document)
    }

    /// Takes in the plan file of the graph, if there is one.
    fn read_plan(&mut self, path: &Path) {
        let read = match fs::read_to_string(path) {
            Ok(json) => plan_file::from_json(&json).map_err(anyhow::Error::from),
            Err(error) if error.kind() == ErrorKind::NotFound => return,
            Err(error) => Err(error.into()),
        };
        match read {
            Ok(plan) => {
                self.plan_baseline = plan.clone();
                self.plan = plan;
            }
            Err(error) => {
                let text = format!("Could not read the plan '{}': {error:#}", path.display());
                log::error!("{text}");
                self.plan_warning = Some(text);
                self.unreadable_plan = Some(path.to_path_buf());
            }
        }
    }

    /// Loading numbered the nodes again, `ids` by their old numbers: the ties of the plan,
    /// and of the saved plan so that this is no change, go along.
    fn follow_nodes(&mut self, ids: &HashMap<i32, NodeId>) {
        let new_id = |old: u32| {
            let node = ids.get(&i32::try_from(old).ok()?)?;
            u32::try_from(node.0).ok()
        };
        self.plan.renumber_nodes(new_id);
        self.plan_baseline.renumber_nodes(new_id);
    }

    /// Writes the plan file. One that could not be read is left alone while nothing is
    /// planned, and renamed to `.fmap.bak` before a new plan takes its place.
    fn write_plan(&mut self, path: &Path) -> anyhow::Result<()> {
        let context = || format!("Error saving file '{}'", path.display());
        if self.unreadable_plan.as_deref() == Some(path) {
            if self.plan.is_empty() {
                return Ok(());
            }
            let backup = path.with_extension("fmap.bak");
            fs::rename(path, backup).with_context(context)?;
            self.unreadable_plan = None;
        }
        let json = plan_file::to_json(&self.plan).with_context(context)?;
        fs::write(path, json).with_context(context)?;
        self.plan_baseline = self.plan.clone();
        Ok(())
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Both at once, for the map: what names its plan and the plan.
    pub fn data_and_plan(&mut self) -> (&DataCache, &mut Plan) {
        (self.session.data(), &mut self.plan)
    }

    /// For changes made piece by piece; call [`Document::refresh_dirty`] after them.
    pub fn plan_mut(&mut self) -> &mut Plan {
        &mut self.plan
    }

    pub fn take_plan_warning(&mut self) -> Option<String> {
        self.plan_warning.take()
    }

    /// The graph of `old` on freshly loaded data (`ReloadGraphForCurrentPreset`). The file and
    /// the saved state stay those of `old`, so changes made since it was saved stay unsaved.
    pub fn reload(
        data: DataCache,
        settings: &Settings,
        paused: bool,
        old: &Document,
        saved: &ViewerDocument,
    ) -> anyhow::Result<Self> {
        let (mut document, ids) = Self::restored(data, settings, paused, saved, false)?;
        document.path = old.path.clone();
        document.baseline = old.baseline.clone();
        document.plan = old.plan.clone();
        document.plan_baseline = old.plan_baseline.clone();
        document.follow_nodes(&ids);
        document.unreadable_plan = old.unreadable_plan.clone();
        document.refresh_dirty();
        Ok(document)
    }

    fn restored(
        data: DataCache,
        settings: &Settings,
        paused: bool,
        saved: &ViewerDocument,
        set_enables: bool,
    ) -> anyhow::Result<(Self, HashMap<i32, NodeId>)> {
        let mut document = Self::new(data, settings, paused);
        let ids = document.session.open_with(saved, set_enables)?;
        if let Some(ui) = &saved.ui {
            document.view.view_offset = ui.view_offset;
            document.view.view_scale = ui.view_scale;
        }
        document.annotations = AnnotationLayer::load(&saved.annotations, saved.annotation_dpi);
        document.reset_history();
        Ok((document, ids))
    }

    /// The graph as saved to a file, to carry it over to another preset.
    pub fn viewer_document(&self) -> ViewerDocument {
        let mut view = self.view.clone();
        view.annotations = self.annotations.to_vec();
        view.annotation_dpi = DPI;
        build_viewer(self.session.graph(), self.session.data(), view)
    }

    pub fn annotations(&self) -> &AnnotationLayer {
        &self.annotations
    }

    /// Like [`Document::session_mut`].
    pub fn annotations_mut(&mut self) -> &mut AnnotationLayer {
        &mut self.annotations
    }

    /// Both at once, for what changes nodes and annotations together.
    pub fn parts_mut(&mut self) -> (&mut Session, &mut AnnotationLayer) {
        (&mut self.session, &mut self.annotations)
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// For changes made piece by piece; call [`Document::refresh_dirty`] after them.
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The view offset and scale, as saved in the graph file.
    pub fn view(&self) -> (Point, f32) {
        (self.view.view_offset, self.view.view_scale)
    }

    pub fn set_view(&mut self, offset: Point, scale: f32) {
        self.view.view_offset = offset;
        self.view.view_scale = scale;
    }

    /// The graph as it is now is where undo stops.
    fn reset_history(&mut self) {
        self.history.reset(&self.session, &self.annotations);
    }

    /// End of a frame of the graph: takes the edits of its input as an undo step.
    pub fn track_history(&mut self, input: bool, hold: bool) {
        self.history.track(&self.session, &self.annotations, input, hold);
    }

    /// What changed now (settings, rate unit) is no undo step.
    pub fn rebase_history(&mut self) {
        self.history.rebase(&self.session, &self.annotations);
    }

    /// Ctrl+Z; whether anything was undone.
    pub fn undo(&mut self) -> bool {
        let done = self.history.undo(&mut self.session, &mut self.annotations);
        self.refresh_dirty();
        done
    }

    /// Ctrl+Shift+Z; whether anything was redone.
    pub fn redo(&mut self) -> bool {
        let done = self.history.redo(&mut self.session, &mut self.annotations);
        self.refresh_dirty();
        done
    }

    /// Changes the graph and updates the dirty state.
    pub fn edit<R>(&mut self, change: impl FnOnce(&mut Session) -> R) -> R {
        let result = change(&mut self.session);
        self.refresh_dirty();
        result
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn title(&self) -> String {
        title(self.path(), self.dirty)
    }

    fn to_json(&self) -> String {
        write_viewer(&self.viewer_document(), true)
    }

    fn has_nodes(&self) -> bool {
        self.session.graph().nodes().next().is_some()
    }

    /// Whether the plan differs from its file; the save of an empty plan does not count.
    fn plan_modified(&self) -> bool {
        let (now, saved) = (&self.plan, &self.plan_baseline);
        (!now.is_empty() || !saved.is_empty()) && now != saved
    }

    fn modified(&self) -> bool {
        let graph = match &self.baseline {
            Some(baseline) => *baseline != self.to_json(),
            None => self.has_nodes(),
        };
        graph || self.plan_modified()
    }

    pub fn refresh_dirty(&mut self) {
        self.dirty = self.modified();
    }

    /// `TestGraphSavedStatus`: `None` if the graph can be thrown away without asking.
    pub fn save_prompt(&self) -> Option<SavePrompt> {
        match &self.path {
            None => {
                let unsaved = self.has_nodes() || !self.plan.is_empty();
                unsaved.then_some(SavePrompt::Discard)
            }
            Some(path) if !path.is_file() => Some(SavePrompt::Discard),
            Some(_) => self.modified().then_some(SavePrompt::Modified),
        }
    }

    pub fn save(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let json = self.to_json();
        fs::write(&path, &json).with_context(|| format!("Error saving file '{}'", path.display()))?;
        let plan = self.write_plan(&plan_path(&path));
        self.path = Some(path);
        self.baseline = Some(json);
        // A plan that was not written stays unsaved.
        self.refresh_dirty();
        plan
    }

    /// "Import Graph": adds the nodes of a graph file at the middle of the view.
    pub fn import(&mut self, path: &Path, grid: Grid) -> anyhow::Result<()> {
        let context = || format!("Error importing from file '{}'", path.display());
        let json = fs::read_to_string(path).with_context(context)?;
        let graph = read_graph_payload(&json).with_context(context)?;
        let origin = Point::new(
            self.view.view_offset.x.wrapping_neg(),
            self.view.view_offset.y.wrapping_neg(),
        );
        let result = self.edit(|session| session.import(&graph, origin, grid, true));
        result.with_context(context)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::load::{LoadOptions, Preset, load_preset};
    use foreskin_graph::quality::{ItemQualityPair, RecipeQualityPair};
    use foreskin_graph::save::{Annotation, ShapeAnnotation, TextAnnotation, read_viewer};
    use foreskin_map::geometry::TilePosition;
    use foreskin_map::plan::{GridSpec, NewEntity, PlanDirection, Site};

    use super::*;
    use crate::map::graph_link::{placement_of, recipe_io};

    fn vanilla() -> DataCache {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        let preset = Preset::new("Factorio 2.0 Vanilla", dir);
        load_preset(&preset, options, |_, _| {}).unwrap()
    }

    fn add_supplier(document: &mut Document) {
        document.edit(|session| {
            let item = session.data().items().get("iron-plate").copied().unwrap();
            let quality = session.data().default_quality();
            session.create_supplier_node(ItemQualityPair::new(item, quality), Point::new(0, 0));
        });
    }

    #[test]
    fn titles() {
        assert_eq!(title(None, false), "Foreskin - Untitled");
        assert_eq!(title(None, true), "Foreskin - Untitled*");
        assert_eq!(title(Some(Path::new("/a/b.fjson")), false), "Foreskin - b.fjson");
        assert_eq!(title(Some(Path::new("/a/b.fjson")), true), "Foreskin - b.fjson*");
    }

    #[test]
    fn extension_is_added_once() {
        assert_eq!(with_extension("a".into()), PathBuf::from("a.fjson"));
        assert_eq!(with_extension("a.v2".into()), PathBuf::from("a.v2.fjson"));
        assert_eq!(with_extension("a.FJSON".into()), PathBuf::from("a.FJSON"));
    }

    #[test]
    fn prompt_answers() {
        assert_eq!(decide(Answer::Ok), Decision::Proceed);
        assert_eq!(decide(Answer::No), Decision::Proceed);
        assert_eq!(decide(Answer::Yes), Decision::SaveThenProceed);
        assert_eq!(decide(Answer::Cancel), Decision::Abort);
    }

    #[test]
    fn save_load_import_and_dirty_state() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("graph.fjson");
        let settings = Settings::default();

        let mut document = Document::new(vanilla(), &settings, false);
        assert_eq!(document.save_prompt(), None);
        assert!(!document.dirty());

        add_supplier(&mut document);
        assert_eq!(document.save_prompt(), Some(SavePrompt::Discard));
        assert_eq!(document.title(), "Foreskin - Untitled*");

        document.save(path.clone()).unwrap();
        assert_eq!(document.save_prompt(), None);
        assert_eq!(document.title(), "Foreskin - graph.fjson");

        add_supplier(&mut document);
        assert_eq!(document.save_prompt(), Some(SavePrompt::Modified));
        assert_eq!(document.title(), "Foreskin - graph.fjson*");

        let saved = read_viewer(&fs::read_to_string(&path).unwrap()).unwrap();
        let data = vanilla();
        let mut loaded = Document::open(data, &settings, false, path.clone(), &saved).unwrap();
        assert_eq!(loaded.session().graph().nodes().count(), 1);
        assert_eq!(loaded.save_prompt(), None);
        assert!(!loaded.dirty());

        loaded.import(&path, Grid::default()).unwrap();
        assert_eq!(loaded.session().graph().nodes().count(), 2);
        assert_eq!(loaded.save_prompt(), Some(SavePrompt::Modified));
        assert!(loaded.dirty());

        fs::remove_file(&path).unwrap();
        assert_eq!(loaded.save_prompt(), Some(SavePrompt::Discard));
    }

    #[test]
    fn annotations_round_trip_through_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.fjson");
        let settings = Settings::default();
        let mut document = Document::new(vanilla(), &settings, false);
        add_supplier(&mut document);
        document.save(path.clone()).unwrap();

        let text = Annotation::Text(TextAnnotation {
            text: "Smelting \"A\"".to_string(),
            font_size: 12.5,
            font_style: 3,
            x: -40,
            y: 20,
            width: 120,
            height: 40,
            ..TextAnnotation::default()
        });
        let shape = Annotation::Shape(ShapeAnnotation {
            shape_type: "Ellipse".to_string(),
            x: 100,
            y: 200,
            width: 90,
            height: 60,
            ..ShapeAnnotation::default()
        });
        document.annotations_mut().push(shape.clone());
        document.annotations_mut().push(text.clone());
        document.refresh_dirty();
        assert!(document.dirty());
        document.save(path.clone()).unwrap();

        let saved = read_viewer(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.annotations, [shape.clone(), text.clone()]);
        assert_eq!(saved.annotation_dpi, 96);
        let loaded = Document::open(vanilla(), &settings, false, path, &saved).unwrap();
        assert_eq!(loaded.annotations().to_vec(), [shape, text]);
        assert!(!loaded.dirty());
        // A preset change carries them over.
        let old = loaded.viewer_document();
        let carried = Document::reload(vanilla(), &settings, false, &loaded, &old).unwrap();
        assert_eq!(carried.annotations().to_vec(), loaded.annotations().to_vec());
        assert!(!carried.dirty());
    }

    #[test]
    fn view_is_saved_in_the_graph_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("view.fjson");
        let settings = Settings::default();
        let mut document = Document::new(vanilla(), &settings, false);
        add_supplier(&mut document);
        document.set_view(Point::new(120, -48), 0.5);
        document.save(path.clone()).unwrap();

        let saved = read_viewer(&fs::read_to_string(&path).unwrap()).unwrap();
        let mut loaded = Document::open(vanilla(), &settings, false, path, &saved).unwrap();
        assert_eq!(loaded.view(), (Point::new(120, -48), 0.5));
        assert!(!loaded.dirty());
        loaded.set_view(Point::new(0, 0), 0.5);
        loaded.refresh_dirty();
        assert!(loaded.dirty());
    }

    fn plan_a_belt(document: &mut Document, x: i32) {
        let site = Site {
            surface: "nauvis",
            map: None,
        };
        let entry = NewEntity {
            name: "transport-belt".into(),
            size: (1, 1),
            position: TilePosition::new(x, 0),
            direction: PlanDirection::East,
            recipe: None,
            settings: None,
        };
        document.plan_mut().place(site, entry).unwrap();
        document.refresh_dirty();
    }

    #[test]
    fn plan_path_is_beside_the_graph() {
        assert_eq!(plan_path(Path::new("/a/foo.fjson")), PathBuf::from("/a/foo.fmap"));
        assert_eq!(plan_path(Path::new("/a/b.v2.fjson")), PathBuf::from("/a/b.v2.fmap"));
    }

    #[test]
    fn the_plan_is_saved_beside_the_graph() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("base.fjson");
        let settings = Settings::default();
        let mut document = Document::new(vanilla(), &settings, false);

        // A plan alone is something to lose, in memory until the first save.
        plan_a_belt(&mut document, 0);
        assert!(document.dirty());
        assert_eq!(document.save_prompt(), Some(SavePrompt::Discard));
        document.save(path.clone()).unwrap();
        assert!(!document.dirty());

        let written = fs::read_to_string(dir.path().join("base.fmap")).unwrap();
        assert!(written.contains("\"version\": 1"));
        // The graph file knows nothing of it.
        let graph = fs::read_to_string(&path).unwrap();
        assert_eq!(graph, Document::new(vanilla(), &settings, false).to_json());

        let saved = read_viewer(&graph).unwrap();
        let mut loaded = Document::open(vanilla(), &settings, false, path.clone(), &saved).unwrap();
        assert_eq!(loaded.plan(), document.plan());
        assert!(!loaded.dirty());
        assert_eq!(loaded.save_prompt(), None);

        plan_a_belt(&mut loaded, 1);
        assert_eq!(loaded.save_prompt(), Some(SavePrompt::Modified));
        // A preset change keeps it.
        let old = loaded.viewer_document();
        let carried = Document::reload(vanilla(), &settings, false, &loaded, &old).unwrap();
        assert_eq!(carried.plan(), loaded.plan());
        assert!(carried.dirty());

        loaded.plan_mut().clear();
        loaded.refresh_dirty();
        assert!(loaded.dirty());
        loaded.save(path).unwrap();
        assert!(!loaded.dirty());
    }

    /// A supplier and two recipe nodes with a block tied to each, then the supplier deleted:
    /// the saved ids of the recipe nodes are not those a load gives them.
    fn tied_blocks_after_a_deletion() -> Document {
        let mut document = Document::new(vanilla(), &Settings::default(), false);
        add_supplier(&mut document);
        let supplier = document.session().graph().nodes().next().unwrap().id();
        for (x, recipe) in [(0, "iron-plate"), (10, "copper-plate")] {
            let node = document.edit(|session| {
                let found = session.data().recipes().get(recipe).copied().unwrap();
                let quality = session.data().default_quality();
                let pair = RecipeQualityPair::new(found, quality);
                session.create_recipe_node(pair, Point::new(x, 100)).unwrap()
            });
            let (data, plan) = document.data_and_plan();
            let site = Site {
                surface: "nauvis",
                map: None,
            };
            let machine = NewEntity {
                name: "stone-furnace".into(),
                size: (2, 2),
                position: TilePosition::new(x, 0),
                direction: PlanDirection::North,
                recipe: Some(recipe.into()),
                settings: None,
            };
            let spec = GridSpec { columns: 1, gap: false };
            let io = recipe_io(data, recipe).unwrap();
            let block = plan.place_block(site, &machine, 1, spec, "Stone furnace", &io).unwrap();
            let node = u32::try_from(node.0).unwrap();
            plan.set_graph_node("nauvis", block, Some(node)).unwrap();
        }
        document.edit(|session| session.delete_node(supplier));
        document
    }

    fn assert_tied_by_recipe(document: &Document) {
        let blocks = document.plan().blocks("nauvis");
        assert_eq!(blocks.len(), 2);
        for block in blocks {
            let node = block.graph_node.and_then(|node| placement_of(document.session(), node));
            assert_eq!(node.map(|node| node.recipe), block.recipe);
        }
    }

    #[test]
    fn ties_follow_their_nodes_when_reopened() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tied.fjson");
        let mut document = tied_blocks_after_a_deletion();
        document.save(path.clone()).unwrap();

        let saved = read_viewer(&fs::read_to_string(&path).unwrap()).unwrap();
        let loaded = Document::open(vanilla(), &Settings::default(), false, path, &saved).unwrap();
        assert_tied_by_recipe(&loaded);
        assert!(!loaded.dirty());
        assert_eq!(loaded.save_prompt(), None);
    }

    #[test]
    fn ties_follow_their_nodes_on_reload() {
        let document = tied_blocks_after_a_deletion();
        let old = document.viewer_document();
        let carried = Document::reload(vanilla(), &Settings::default(), false, &document, &old).unwrap();
        assert_tied_by_recipe(&carried);
    }

    #[test]
    fn an_unreadable_plan_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("base.fjson");
        let plan = dir.path().join("base.fmap");
        let settings = Settings::default();
        Document::new(vanilla(), &settings, false).save(path.clone()).unwrap();
        fs::write(&plan, "{\"version\": 99}").unwrap();

        let saved = read_viewer(&fs::read_to_string(&path).unwrap()).unwrap();
        let mut document = Document::open(vanilla(), &settings, false, path.clone(), &saved).unwrap();
        assert!(document.take_plan_warning().is_some());
        document.save(path.clone()).unwrap();
        assert_eq!(fs::read_to_string(&plan).unwrap(), "{\"version\": 99}");

        plan_a_belt(&mut document, 0);
        document.save(path).unwrap();
        let backup = dir.path().join("base.fmap.bak");
        assert_eq!(fs::read_to_string(backup).unwrap(), "{\"version\": 99}");
        assert!(fs::read_to_string(&plan).unwrap().contains("transport-belt"));
    }

    #[test]
    fn failures_leave_the_document_alone() {
        let dir = tempfile::tempdir().unwrap();
        let mut document = Document::new(vanilla(), &Settings::default(), false);
        assert!(document.save(dir.path().join("missing/graph.fjson")).is_err());
        assert_eq!(document.path(), None);

        let bad = dir.path().join("bad.fjson");
        fs::write(&bad, "not json").unwrap();
        assert!(document.import(&bad, Grid::default()).is_err());
        assert!(!document.dirty());
    }
}
