//! The map view: the charted world of a save, to pan, zoom and point at, and the plan drawn
//! over it.

pub(crate) mod camera;
pub(crate) mod entities;
pub mod graph_link;
pub(crate) mod hover;
mod icons;
pub(crate) mod input;
pub(crate) mod job;
pub(crate) mod plan;
mod progress;
mod tiles;
mod toolbar;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align2, Color32, FontId, Sense};
use foreskin_data::import::savefile::{SaveReadContext, default_save_location};
use foreskin_data::model::DataCache;
use foreskin_map::plan::{BlockId, Plan, PlanId, Site};
use foreskin_map::snapshot::SurfaceId;
use foreskin_map::view::{SurfaceEntry, start_position, surface_bounds, surface_order};
use foreskin_template::Library;

use self::camera::{Camera, DETAIL_SCALE, min_scale};
use self::entities::{EntityLayer, Frame};
use self::job::{LoadEnv, LoadJob, LoadedMap};
use self::plan::{Edit, PANEL_WIDTH, Planner, View};
use self::tiles::TileLayer;
use self::toolbar::{TemplatesToggle, ToolbarAction};
use crate::paths::AppPaths;
use crate::presets::PresetEnv;
use crate::template::{self, TemplateEditor};

pub use self::plan::{GraphInfo, RecipeRequest, SaveChange, save_change};

/// Drawing slower than this is logged, with the time of each layer.
const SLOW_FRAME: Duration = Duration::from_millis(16);
const NOTHING_CHARTED: &str = "Nothing is charted on any surface of this save, so there is no map to show.";
pub const NOT_LOADED: &str = "Map not loaded. Use Load map... to show the save.";

/// What the toolbar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapAction {
    /// Choose a save and load it.
    Pick,
    /// Read the shown save again.
    Refresh,
}

/// What a finished load means for the rest of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapEvent {
    /// This save is shown now.
    Loaded(PathBuf),
    /// To tell the user.
    Failed(String),
}

/// What happened while the map was drawn.
#[derive(Default)]
pub struct MapOutput {
    pub action: Option<MapAction>,
    pub plan_changed: bool,
    pub recipe: Option<RecipeRequest>,
    /// A block that wants a graph node: its surface and id.
    pub create_node: Option<(String, BlockId)>,
    /// A machine of the template editor whose recipe is to be chosen.
    pub template_recipe: Option<RecipeRequest>,
    /// A failure of the template editor, to tell the user.
    pub error: Option<String>,
}

/// The loaded map and how it is looked at.
struct OpenMap {
    map: Box<LoadedMap>,
    surfaces: Vec<SurfaceEntry>,
    surface: SurfaceId,
    /// Of the surfaces looked at so far.
    cameras: HashMap<SurfaceId, Camera>,
    tiles: TileLayer,
    entities: EntityLayer,
}

/// What a frame of the map area is drawn with.
struct Shown<'a, 'p> {
    ui: &'a mut egui::Ui,
    data: Option<&'a DataCache>,
    area: egui::Rect,
    response: egui::Response,
    planner: &'a mut Planner,
    plan: Option<&'p mut Plan>,
    /// Whether the keyboard is the map's.
    keys: bool,
}

impl OpenMap {
    /// Shows `map`; after a refresh of the same save, as `previous` was looked at.
    fn new(map: Box<LoadedMap>, previous: Option<&OpenMap>) -> Option<Self> {
        let surfaces = surface_order(&map.snapshot);
        let by_name = |name: &str| {
            let found = map.snapshot.surfaces.iter().position(|s| s.name == name);
            found.map(|at| SurfaceId(at as u32))
        };
        let previous = previous.filter(|previous| previous.map.save == map.save);
        let mut cameras = HashMap::new();
        let mut shown = None;
        if let Some(previous) = previous {
            let name = |id: SurfaceId| previous.map.snapshot.surface(id).map(|s| s.name.as_str());
            for (&id, &camera) in &previous.cameras {
                if let Some(now) = name(id).and_then(by_name) {
                    cameras.insert(now, camera);
                }
            }
            shown = name(previous.surface).and_then(by_name);
        }
        let surface = shown.or_else(|| by_name("nauvis")).or(surfaces.first().map(|e| e.id))?;
        Some(Self {
            map,
            surfaces,
            surface,
            cameras,
            tiles: TileLayer::default(),
            entities: EntityLayer::default(),
        })
    }

    fn select(&mut self, surface: SurfaceId) {
        if surface != self.surface {
            self.surface = surface;
            self.tiles = TileLayer::default();
            self.entities.change_surface();
        }
    }

    /// Draws the surface and the plan over it; whether the plan changed.
    fn show(&mut self, shown: Shown<'_, '_>) -> bool {
        let Shown {
            ui,
            data,
            area,
            response,
            planner,
            mut plan,
            keys,
        } = shown;
        let Some(surface) = self.map.snapshot.surface(self.surface) else {
            return false;
        };
        let camera = self
            .cameras
            .entry(self.surface)
            .or_insert_with(|| Camera::new(start_position(surface)));
        let min = min_scale(area, surface_bounds(surface));
        input::apply(ui, &response, area, camera, min, keys);
        let camera = *camera;
        let site = Site {
            surface: &surface.name,
            map: Some(&self.map.snapshot),
        };
        let mut changed = false;
        if let Some(plan) = plan.as_deref_mut() {
            let mut edit = Edit {
                plan,
                site,
                save: Some(&self.map.save),
            };
            let view = View { camera, area };
            changed = plan::handle(planner, ui, &response, view, &mut edit, data, keys);
        }

        let painter = ui.painter_at(area);
        let started = Instant::now();
        self.entities.textures_mut().begin_frame();
        self.tiles.paint(&painter, &self.map.snapshot, surface, camera, area);
        let tiles_done = Instant::now();
        let frame = Frame {
            painter: &painter,
            camera,
            area,
            data,
        };
        if camera.scale >= DETAIL_SCALE {
            self.entities.paint(frame, &self.map, self.surface);
        }
        let entities_done = Instant::now();
        let pointer = response.hover_pos().map(|cursor| camera.to_world(area, cursor));
        if let Some(plan) = plan.as_deref() {
            let sprites = Some(self.entities.textures_mut());
            plan::paint(planner, frame, Some(&self.map), sprites, plan, site, pointer);
            plan::paint_status(planner, &painter, area);
        }
        let finished = Instant::now();
        if finished - started > SLOW_FRAME {
            let ms = |from: Instant, to: Instant| (to - from).as_millis();
            log::debug!(
                "map frame: tiles {} ms, entities {} ms, plan {} ms",
                ms(started, tiles_done),
                ms(tiles_done, entities_done),
                ms(entities_done, finished)
            );
        }
        if let Some(point) = pointer {
            let planned = plan.as_deref();
            let lines = planned
                .and_then(|plan| plan::tooltip(planner, plan, site, point, data))
                .unwrap_or_else(|| hover::lines(&self.map.snapshot, self.surface, point, data, planner.hands()));
            hover::show(response, lines);
        }
        changed
    }
}

/// The empty map a plan is shown on while its save's map is not loaded.
#[derive(Default)]
struct Blank {
    surface: Option<String>,
    cameras: HashMap<String, Camera>,
}

impl Blank {
    /// The surface to show: the chosen one, else the first with something planned.
    fn surface<'a>(&self, plan: &'a Plan) -> Option<&'a str> {
        let picked = self.surface.as_ref();
        let chosen = picked.and_then(|name| plan.surfaces.get_key_value(name));
        let first = || plan.surfaces.iter().next();
        chosen.or_else(first).map(|(name, _)| name.as_str())
    }

    fn show(&mut self, shown: Shown<'_, '_>) -> bool {
        let Shown {
            ui,
            data,
            area,
            response,
            planner,
            plan,
            keys,
        } = shown;
        let Some(plan) = plan.filter(|plan| !plan.is_empty()) else {
            return false;
        };
        let Some(name) = self.surface(plan).map(str::to_string) else {
            return false;
        };
        planner.set_surface(&name);
        let camera = self.cameras.entry(name.clone()).or_insert_with(|| {
            let first = plan.entities(&name).first();
            let center = first.map(|entity| entity.footprint().center());
            Camera::new(center.unwrap_or_default())
        });
        input::apply(ui, &response, area, camera, 0.5, keys);
        let camera = *camera;
        let site = Site {
            surface: &name,
            map: None,
        };
        let mut edit = Edit {
            plan: &mut *plan,
            site,
            save: None,
        };
        let view = View { camera, area };
        let changed = plan::handle(planner, ui, &response, view, &mut edit, data, keys);

        let painter = ui.painter_at(area);
        let frame = Frame {
            painter: &painter,
            camera,
            area,
            data,
        };
        let pointer = response.hover_pos().map(|cursor| camera.to_world(area, cursor));
        plan::paint(planner, frame, None, None, plan, site, pointer);
        plan::paint_status(planner, &painter, area);
        let top = area.center_top() + egui::vec2(0.0, 16.0);
        let font = FontId::proportional(16.0);
        painter.text(top, Align2::CENTER_TOP, NOT_LOADED, font, Color32::WHITE);
        if let Some(point) = pointer {
            let lines = plan::tooltip(planner, plan, site, point, data);
            hover::show(response, lines.unwrap_or_default());
        }
        changed
    }
}

#[derive(Default)]
pub struct MapView {
    open: Option<Box<OpenMap>>,
    job: Option<LoadJob>,
    planner: Planner,
    blank: Blank,
    templates: TemplateEditor,
}

/// The save dialog, starting where the last map's save is, else in the game's saves.
fn pick_save(env: &PresetEnv, last_save: &str) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new().add_filter("factorio saves (*.zip)", &["zip"]);
    let last = Path::new(last_save).parent().filter(|dir| !dir.as_os_str().is_empty());
    if let Some(dir) = default_save_location(&env.system, last) {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_file()
}

impl MapView {
    pub fn is_loading(&self) -> bool {
        self.job.is_some()
    }

    /// Forgets what was selected in another document.
    pub fn reset_plan_tools(&mut self) {
        self.planner.reset();
        self.blank = Blank::default();
    }

    /// What the graph says of the blocks, for this frame's drawing.
    pub fn set_graph_info(&mut self, info: GraphInfo) {
        self.planner.set_info(info);
    }

    /// "Place on map": the tool that puts down the machines of a graph node as a block.
    pub fn arm_block(&mut self, placement: graph_link::NodePlacement) {
        self.planner.arm_block(placement);
    }

    /// Gives the template editor the recipe chosen for a machine of its canvas.
    pub fn set_template_recipe(&mut self, id: PlanId, recipe: String) {
        if let Err(error) = self.templates.set_recipe(id, recipe) {
            log::error!("The recipe was not set: {error}");
        }
    }

    /// Draws the toolbar, the build list and the map, or the template editor in their place.
    /// `data` names and pictures what the preset knows; `plan` is the document's, `keys` whether
    /// the keyboard is the map's and `library` where the templates are kept.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        data: Option<&DataCache>,
        mut plan: Option<&mut Plan>,
        keys: bool,
        library: &Library,
    ) -> MapOutput {
        let loaded = self
            .open
            .as_deref()
            .map(|open| (&open.map.snapshot, open.surfaces.as_slice(), open.surface));
        let blank = match (&self.open, plan.as_deref()) {
            (None, Some(plan)) => self.blank.surface(plan).map(|shown| {
                let names: Vec<&str> = plan.surfaces.keys().map(String::as_str).collect();
                (names, shown)
            }),
            _ => None,
        };
        let mut output = MapOutput::default();
        let templates = TemplatesToggle {
            enabled: loaded.is_some(),
            open: loaded.is_some() && self.templates.is_open(),
        };
        match toolbar::show(ui, loaded, blank, self.planner.show_throughput(), templates) {
            Some(ToolbarAction::Templates) => self.templates.toggle(),
            Some(ToolbarAction::Load) => output.action = Some(MapAction::Pick),
            Some(ToolbarAction::Refresh) => output.action = Some(MapAction::Refresh),
            Some(ToolbarAction::Surface(surface)) => {
                if let Some(open) = &mut self.open {
                    open.select(surface);
                }
            }
            Some(ToolbarAction::PlanSurface(name)) => self.blank.surface = Some(name),
            None => {}
        }
        if self.templates.is_open()
            && let Some(open) = self.open.as_deref_mut()
        {
            let sprites = open.entities.textures_mut();
            sprites.begin_frame();
            let context = template::Context {
                map: &open.map,
                sprites,
                data,
                keys,
                library,
            };
            self.planner.templates_changed();
            let shown = self.templates.show(ui, context);
            output.template_recipe = shown.recipe;
            output.error = shown.error;
            return output;
        }
        if let (Some(open), Some(plan)) = (&self.open, plan.as_deref_mut())
            && let Some(surface) = open.map.snapshot.surface(open.surface)
        {
            self.planner.set_surface(&surface.name);
            let mut edit = Edit {
                plan,
                site: Site {
                    surface: &surface.name,
                    map: Some(&open.map.snapshot),
                },
                save: Some(&open.map.save),
            };
            let planner = &mut self.planner;
            let panel = egui::Panel::left("map-build").resizable(false).exact_size(PANEL_WIDTH);
            let built = panel.show(ui, |ui| {
                plan::show_panel(planner, ui, &mut edit, &open.map.snapshot, data, library)
            });
            output.plan_changed |= built.inner.changed;
            output.recipe = built.inner.recipe;
            output.create_node = built.inner.create_node;
        }
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        // Uncharted is black.
        ui.painter_at(area).rect_filled(area, 0.0, Color32::BLACK);
        let shown = Shown {
            ui,
            data,
            area,
            response,
            planner: &mut self.planner,
            plan,
            keys,
        };
        output.plan_changed |= match &mut self.open {
            Some(open) => open.show(shown),
            None => self.blank.show(shown),
        };
        output
    }

    fn start(&mut self, ctx: &egui::Context, save: &Path, refresh: bool, cached_only: bool, paths: &AppPaths) {
        let env = PresetEnv::new(paths, "");
        let data_dir = paths.user.presets.parent().unwrap_or(Path::new(".")).to_path_buf();
        let env = LoadEnv {
            context: SaveReadContext {
                system: env.system,
                assets_dir: env.assets,
                work_dir: env.work_dir,
            },
            data_dir,
            cached_only,
        };
        let ctx = ctx.clone();
        self.job = Some(LoadJob::start(save, refresh, env, move || ctx.request_repaint()));
    }

    /// Carries out a toolbar action; `last_save` is the save loaded last.
    pub fn perform(&mut self, ctx: &egui::Context, action: MapAction, paths: &AppPaths, last_save: &str) {
        let (save, refresh) = match action {
            MapAction::Pick => (pick_save(&PresetEnv::new(paths, ""), last_save), false),
            MapAction::Refresh => (self.open.as_ref().map(|open| open.map.save.clone()), true),
        };
        if let Some(save) = save {
            self.start(ctx, &save, refresh, false, paths);
        }
    }

    /// Shows the map a plan was made on if it is cached, else no map; Factorio is not run.
    pub fn show_save_of_plan(&mut self, ctx: &egui::Context, save: &Path, paths: &AppPaths) {
        if self.open.as_ref().is_some_and(|open| open.map.save == save) {
            return;
        }
        self.open = None;
        self.start(ctx, save, false, true, paths);
    }

    /// Takes in a finished load.
    pub fn poll(&mut self) -> Option<MapEvent> {
        let result = self.job.as_mut()?.poll()?;
        self.job = None;
        match result {
            Ok(Some(map)) => Some(self.install(map)),
            Ok(None) => None,
            Err(message) => Some(MapEvent::Failed(message)),
        }
    }

    /// Puts a loaded map in place of the shown one, which stays if nothing is charted.
    fn install(&mut self, map: Box<LoadedMap>) -> MapEvent {
        let save = map.save.clone();
        let Some(open) = OpenMap::new(map, self.open.as_deref()) else {
            return MapEvent::Failed(NOTHING_CHARTED.into());
        };
        self.open = Some(Box::new(open));
        self.planner.map_changed();
        MapEvent::Loaded(save)
    }

    /// The window shown while a map loads.
    pub fn show_progress(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.job else {
            return;
        };
        if progress::show(ctx, job) {
            job.cancel();
            self.job = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use foreskin_map::geometry::TilePosition;
    use foreskin_map::plan::{PlanDirection, PlanId, PlanSurface, PlannedEntity};
    use foreskin_map::sprites::SpriteSet;

    use super::*;

    fn loaded() -> Box<LoadedMap> {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../foreskin-map/tests/fixtures/map");
        let snapshot = foreskin_map::reader::parse_export(Path::new(fixture)).unwrap();
        Box::new(LoadedMap {
            save: PathBuf::from("/saves/base.zip"),
            snapshot,
            sprites: SpriteSet::default(),
        })
    }

    fn planned() -> Plan {
        let entity = PlannedEntity {
            id: PlanId(1),
            name: "transport-belt".into(),
            position: TilePosition::new(2, 3),
            direction: PlanDirection::East,
            recipe: None,
            size: (1, 1),
            settings: None,
        };
        let mut plan = Plan::default();
        let surface = PlanSurface {
            entities: vec![entity],
            ..PlanSurface::default()
        };
        plan.surfaces.insert("nauvis".into(), surface);
        plan
    }

    fn draw(view: &mut MapView, ctx: &egui::Context, plan: &mut Plan) {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let shown = view.show(ui, None, Some(&mut *plan), true, &Library::new("/nonexistent"));
            assert_eq!(shown.action, None);
            assert!(!shown.plan_changed);
        });
        // There is no painter to hand the font textures to.
        output.textures_delta.clear();
    }

    /// Both zoom ranges draw without a window.
    #[test]
    fn draws_a_loaded_map_and_its_plan() {
        let open = OpenMap::new(loaded(), None).unwrap();
        let surface = open.surface;
        let mut view = MapView {
            open: Some(Box::new(open)),
            ..MapView::default()
        };
        let ctx = egui::Context::default();
        let mut plan = planned();
        for scale in [1.0, 32.0] {
            let open = view.open.as_mut().unwrap();
            let center = start_position(open.map.snapshot.surface(surface).unwrap());
            open.cameras.insert(surface, Camera { center, scale });
            view.planner.arm("splitter");
            draw(&mut view, &ctx, &mut plan);
            view.planner.arm("splitter");
            draw(&mut view, &ctx, &mut plan);
        }
    }

    #[test]
    fn draws_a_plan_without_its_map() {
        let mut view = MapView::default();
        let ctx = egui::Context::default();
        let mut plan = planned();
        draw(&mut view, &ctx, &mut plan);
        draw(&mut view, &ctx, &mut Plan::default());
    }

    #[test]
    fn only_an_installed_map_drops_what_the_planner_read_off_the_last() {
        let mut view = MapView::default();
        let loaded_event = MapEvent::Loaded(PathBuf::from("/saves/base.zip"));
        assert_eq!(view.install(loaded()), loaded_event);

        // Zoomed in, drawing reads the belts and works out the numbers on them.
        let open = view.open.as_mut().unwrap();
        let center = start_position(open.map.snapshot.surface(open.surface).unwrap());
        open.cameras.insert(open.surface, Camera { center, scale: 32.0 });
        draw(&mut view, &egui::Context::default(), &mut planned());
        assert_eq!(view.planner.cached(), [true; 3]);

        let mut uncharted = loaded();
        uncharted.snapshot.surfaces.clear();
        assert_eq!(view.install(uncharted), MapEvent::Failed(NOTHING_CHARTED.into()));
        assert!(view.open.is_some());
        assert_eq!(view.planner.cached(), [true; 3]);

        // A save that does not exist fails before Factorio would be run.
        let dir = std::env::temp_dir().join("foreskin-map-failed-load");
        let env = LoadEnv {
            context: SaveReadContext {
                system: foreskin_data::import::SystemPaths::linux(Some(dir.join("home"))),
                assets_dir: dir.join("assets"),
                work_dir: dir.join("work"),
            },
            data_dir: dir.join("data"),
            cached_only: false,
        };
        view.job = Some(LoadJob::start(&dir.join("none.zip"), false, env, || {}));
        let deadline = Instant::now() + Duration::from_secs(30);
        let event = loop {
            if let Some(event) = view.poll() {
                break event;
            }
            assert!(Instant::now() < deadline, "the load did not end");
            std::thread::yield_now();
        };
        assert!(matches!(event, MapEvent::Failed(_)), "{event:?}");
        assert!(view.open.is_some());
        assert_eq!(view.planner.cached(), [true; 3]);

        assert_eq!(view.install(loaded()), loaded_event);
        assert_eq!(view.planner.cached(), [false; 3]);
    }

    #[test]
    fn a_refresh_keeps_the_view() {
        let mut first = OpenMap::new(loaded(), None).unwrap();
        let camera = Camera::new(foreskin_map::geometry::Position::new(5.0, 6.0));
        first.cameras.insert(first.surface, camera);
        let again = OpenMap::new(loaded(), Some(&first)).unwrap();
        assert_eq!(again.surface, first.surface);
        assert_eq!(again.cameras.get(&again.surface), Some(&camera));

        let mut other = loaded();
        other.save = PathBuf::from("/saves/other.zip");
        assert!(OpenMap::new(other, Some(&first)).unwrap().cameras.is_empty());
    }
}
