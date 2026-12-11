//! The map view: the charted world of a save, to pan, zoom and point at.

mod camera;
mod entities;
mod hover;
mod input;
mod job;
mod tiles;
mod toolbar;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, Sense};
use foreskin_data::import::savefile::{SaveReadContext, default_save_location};
use foreskin_data::model::DataCache;
use foreskin_map::snapshot::SurfaceId;
use foreskin_map::view::{SurfaceEntry, start_position, surface_bounds, surface_order};

use self::camera::{Camera, DETAIL_SCALE, min_scale};
use self::entities::{EntityLayer, Frame};
use self::job::{LoadEnv, LoadJob, LoadedMap};
use self::tiles::TileLayer;
use self::toolbar::ToolbarAction;
use crate::paths::AppPaths;
use crate::presets::PresetEnv;

const NOTHING_CHARTED: &str = "Nothing is charted on any surface of this save, so there is no map to show.";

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

    fn show(&mut self, ui: &mut egui::Ui, data: Option<&DataCache>, area: egui::Rect, response: egui::Response) {
        let Some(surface) = self.map.snapshot.surface(self.surface) else {
            return;
        };
        let camera = self
            .cameras
            .entry(self.surface)
            .or_insert_with(|| Camera::new(start_position(surface)));
        input::apply(ui, &response, area, camera, min_scale(area, surface_bounds(surface)));
        let camera = *camera;

        let painter = ui.painter_at(area);
        self.tiles.paint(&painter, &self.map.snapshot, surface, camera, area);
        if camera.scale >= DETAIL_SCALE {
            let frame = Frame {
                painter: &painter,
                camera,
                area,
                data,
            };
            self.entities.paint(frame, &self.map, self.surface);
        }
        if let Some(cursor) = response.hover_pos() {
            let point = camera.to_world(area, cursor);
            let lines = hover::lines(&self.map.snapshot, self.surface, point, data);
            hover::show(response, lines);
        }
    }
}

#[derive(Default)]
pub struct MapView {
    open: Option<Box<OpenMap>>,
    job: Option<LoadJob>,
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

    /// Draws the toolbar and the map. `data` names and pictures what the preset knows.
    pub fn show(&mut self, ui: &mut egui::Ui, data: Option<&DataCache>) -> Option<MapAction> {
        let loaded = self
            .open
            .as_deref()
            .map(|open| (&open.map.snapshot, open.surfaces.as_slice(), open.surface));
        let action = match toolbar::show(ui, loaded) {
            Some(ToolbarAction::Load) => Some(MapAction::Pick),
            Some(ToolbarAction::Refresh) => Some(MapAction::Refresh),
            Some(ToolbarAction::Surface(surface)) => {
                if let Some(open) = &mut self.open {
                    open.select(surface);
                }
                None
            }
            None => None,
        };
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        // Uncharted is black.
        ui.painter_at(area).rect_filled(area, 0.0, Color32::BLACK);
        if let Some(open) = &mut self.open {
            open.show(ui, data, area, response);
        }
        action
    }

    /// Carries out a toolbar action; `last_save` is the save loaded last.
    pub fn perform(&mut self, ctx: &egui::Context, action: MapAction, paths: &AppPaths, last_save: &str) {
        let env = PresetEnv::new(paths, "");
        let (save, refresh) = match action {
            MapAction::Pick => (pick_save(&env, last_save), false),
            MapAction::Refresh => (self.open.as_ref().map(|open| open.map.save.clone()), true),
        };
        let Some(save) = save else {
            return;
        };
        let data_dir = paths.user.presets.parent().unwrap_or(Path::new(".")).to_path_buf();
        let env = LoadEnv {
            context: SaveReadContext {
                system: env.system,
                assets_dir: env.assets,
                work_dir: env.work_dir,
            },
            data_dir,
        };
        let ctx = ctx.clone();
        self.job = Some(LoadJob::start(&save, refresh, env, move || ctx.request_repaint()));
    }

    /// Takes in a finished load.
    pub fn poll(&mut self) -> Option<MapEvent> {
        let result = self.job.as_mut()?.poll()?;
        self.job = None;
        match result {
            Ok(Some(map)) => {
                let save = map.save.clone();
                match OpenMap::new(map, self.open.as_deref()) {
                    Some(open) => {
                        self.open = Some(Box::new(open));
                        Some(MapEvent::Loaded(save))
                    }
                    None => Some(MapEvent::Failed(NOTHING_CHARTED.into())),
                }
            }
            Ok(None) => None,
            Err(message) => Some(MapEvent::Failed(message)),
        }
    }

    /// The window shown while a map loads.
    pub fn show_progress(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else {
            return;
        };
        let cancelled = egui::Modal::new(egui::Id::unique("map-load"))
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label("Loading map...");
                ui.add(egui::ProgressBar::new(0.0).animate(true));
                ui.button("Cancel").clicked()
            })
            .inner;
        if cancelled {
            job.cancel();
            self.job = None;
        }
    }
}

#[cfg(test)]
mod tests {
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

    /// Both zoom ranges draw without a window.
    #[test]
    fn draws_a_loaded_map() {
        let open = OpenMap::new(loaded(), None).unwrap();
        let surface = open.surface;
        let mut view = MapView {
            open: Some(Box::new(open)),
            job: None,
        };
        let ctx = egui::Context::default();
        for scale in [1.0, 32.0] {
            let open = view.open.as_mut().unwrap();
            let center = start_position(open.map.snapshot.surface(surface).unwrap());
            open.cameras.insert(surface, Camera { center, scale });
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                assert_eq!(view.show(ui, None), None);
            });
            // There is no painter to hand the font textures to.
            output.textures_delta.clear();
        }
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
