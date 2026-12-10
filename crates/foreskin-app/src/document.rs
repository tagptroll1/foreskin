//! The open graph and its file: save baseline, dirty state, window title and the unsaved
//! changes prompt (the file handling of `MainForm`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use foreskin_data::model::DataCache;
use foreskin_graph::annotations::{AnnotationLayer, DPI};
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::Point;
use foreskin_graph::save::{ViewState, ViewerDocument, build_viewer, read_graph_payload, write_viewer};
use foreskin_graph::session::{Grid, Session};

use crate::settings::store::Settings;

pub const EXTENSION: &str = "fjson";
pub const FILTER_NAME: &str = "Foreskin graph (*.fjson)";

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
    dirty: bool,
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
        Self {
            session: Session::new(graph, Arc::new(data)),
            path: None,
            baseline: None,
            view: ViewState::default(),
            annotations: AnnotationLayer::default(),
            dirty: false,
        }
    }

    /// The graph of the file at `path`, already read into `saved`, on freshly loaded data.
    pub fn open(
        data: DataCache,
        settings: &Settings,
        paused: bool,
        path: PathBuf,
        saved: &ViewerDocument,
    ) -> anyhow::Result<Self> {
        let mut document = Self::restored(data, settings, paused, saved, true)?;
        document.path = Some(path);
        document.baseline = Some(document.to_json());
        Ok(document)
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
        let mut document = Self::restored(data, settings, paused, saved, false)?;
        document.path = old.path.clone();
        document.baseline = old.baseline.clone();
        document.refresh_dirty();
        Ok(document)
    }

    fn restored(
        data: DataCache,
        settings: &Settings,
        paused: bool,
        saved: &ViewerDocument,
        set_enables: bool,
    ) -> anyhow::Result<Self> {
        let mut document = Self::new(data, settings, paused);
        document.session.open_with(saved, set_enables)?;
        if let Some(ui) = &saved.ui {
            document.view.view_offset = ui.view_offset;
            document.view.view_scale = ui.view_scale;
        }
        document.annotations = AnnotationLayer::load(&saved.annotations, saved.annotation_dpi);
        Ok(document)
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

    fn modified(&self) -> bool {
        match &self.baseline {
            Some(baseline) => *baseline != self.to_json(),
            None => self.has_nodes(),
        }
    }

    pub fn refresh_dirty(&mut self) {
        self.dirty = self.modified();
    }

    /// `TestGraphSavedStatus`: `None` if the graph can be thrown away without asking.
    pub fn save_prompt(&self) -> Option<SavePrompt> {
        match &self.path {
            None => self.has_nodes().then_some(SavePrompt::Discard),
            Some(path) if !path.is_file() => Some(SavePrompt::Discard),
            Some(_) => self.modified().then_some(SavePrompt::Modified),
        }
    }

    pub fn save(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let json = self.to_json();
        fs::write(&path, &json).with_context(|| format!("Error saving file '{}'", path.display()))?;
        self.path = Some(path);
        self.baseline = Some(json);
        self.dirty = false;
        Ok(())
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
    use foreskin_graph::quality::ItemQualityPair;
    use foreskin_graph::save::{Annotation, ShapeAnnotation, TextAnnotation, read_viewer};

    use super::*;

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
