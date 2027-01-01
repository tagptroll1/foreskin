//! The template editor: shown in the map area in place of the map. `session` is the template
//! being edited (plain logic), `library_panel` the list and fields on the left and `canvas` the
//! tile grid in the middle. The build panel on the right, the planner and the painting are the
//! map's, run on a scratch plan with one surface.

mod canvas;
mod library_panel;
mod overlay;
pub(crate) mod session;
mod stats_panel;

use eframe::egui;
use foreskin_data::model::DataCache;
use foreskin_map::plan::{PlanError, PlanId, Site};
use foreskin_map::view::NameKind;
use foreskin_template::{Entry, Library, Template};

use self::canvas::{Canvas, CanvasContext};
use self::library_panel::PanelAction;
use self::overlay::Toggles;
use self::session::{Change, SURFACE, Session};
use self::stats_panel::StatsCache;
use crate::map::entities::SpriteTextures;
use crate::map::hover::display_name;
use crate::map::job::LoadedMap;
use crate::map::plan::{self, Edit, PANEL_WIDTH, Planner, RecipeRequest};

/// What a frame of the editor is drawn with.
pub struct Context<'a> {
    pub map: &'a LoadedMap,
    pub sprites: &'a mut SpriteTextures,
    pub data: Option<&'a DataCache>,
    /// Whether the keyboard is the editor's.
    pub keys: bool,
    pub library: &'a Library,
}

/// What happened while the editor was drawn.
#[derive(Default)]
pub struct Output {
    pub recipe: Option<RecipeRequest>,
    /// A failure to tell the user.
    pub error: Option<String>,
}

pub struct TemplateEditor {
    open: bool,
    session: Session,
    planner: Planner,
    canvas: Canvas,
    entries: Vec<Entry>,
    /// The library is listed again before the next frame.
    stale: bool,
    confirm_delete: bool,
    /// The numbers and shapes of the segment, as of the last change.
    stats: StatsCache,
    /// Which overlays are on; kept for the session.
    toggles: Toggles,
}

impl Default for TemplateEditor {
    fn default() -> Self {
        Self {
            open: false,
            session: Session::new(),
            planner: Planner::without_blocks(),
            canvas: Canvas::default(),
            entries: Vec::new(),
            stale: true,
            confirm_delete: false,
            stats: StatsCache::default(),
            toggles: Toggles::default(),
        }
    }
}

impl TemplateEditor {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// A closed editor keeps a dirty session whose changes were already discarded.
    pub fn has_unsaved(&self) -> bool {
        self.open && self.session.is_dirty()
    }

    #[cfg(test)]
    pub fn open_with_changes(&mut self) {
        self.open = true;
        self.session.name = "Smelting".into();
    }

    /// The Templates button: opens the editor, or asks to close it.
    pub fn toggle(&mut self) {
        if self.open {
            if let Some(change) = self.session.request(Change::Close) {
                self.apply(change);
            }
        } else {
            self.open = true;
            self.stale = true;
        }
    }

    /// Sets the recipe of a machine on the canvas.
    pub fn set_recipe(&mut self, id: PlanId, recipe: String) -> Result<(), PlanError> {
        self.session.plan.set_recipe(SURFACE, id, Some(recipe))
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Open { stem, template } => {
                self.session.load(&stem, template);
                self.planner.reset();
            }
            Change::New => {
                self.session.reset();
                self.planner.reset();
            }
            Change::Close => self.open = false,
        }
    }

    fn request(&mut self, change: Change) {
        if let Some(change) = self.session.request(change) {
            self.apply(change);
        }
    }

    fn refresh(&mut self, library: &Library, output: &mut Output) {
        self.stale = false;
        match library.list() {
            Ok(entries) => self.entries = entries,
            Err(error) => output.error = Some(format!("The templates could not be listed: {error}")),
        }
    }

    fn act(&mut self, action: PanelAction, context: &Context<'_>, output: &mut Output) {
        match action {
            PanelAction::Open(entry) => self.request(Change::Open {
                stem: entry.stem,
                template: entry.template,
            }),
            PanelAction::New => self.request(Change::New),
            PanelAction::Save => {
                if let Err(error) = self.session.save(context.library, &context.map.snapshot) {
                    output.error = Some(format!("The template was not saved: {error}"));
                }
                self.stale = true;
            }
            PanelAction::Delete => self.confirm_delete = self.session.stem().is_some(),
        }
    }

    fn delete(&mut self, library: &Library, output: &mut Output) {
        let Some(stem) = self.session.stem().map(str::to_string) else {
            return;
        };
        match library.delete(&stem) {
            Ok(()) => {
                self.session.reset();
                self.planner.reset();
            }
            Err(error) => output.error = Some(format!("The template was not deleted: {error}")),
        }
        self.stale = true;
    }

    /// The questions: discard changes, delete.
    fn ask(&mut self, ctx: &egui::Context, library: &Library, output: &mut Output) {
        if let Some(text) = self.session.question() {
            if let Some(discard) = yes_no(ctx, "template-discard", &text)
                && let Some(change) = self.session.answer(discard)
            {
                self.apply(change);
            }
        } else if self.confirm_delete {
            let text = format!("Delete template {}?", self.session.name);
            if let Some(delete) = yes_no(ctx, "template-delete", &text) {
                self.confirm_delete = false;
                if delete {
                    self.delete(library, output);
                }
            }
        }
    }

    /// Draws the panels and the canvas in the rest of `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui, context: Context<'_>) -> Output {
        let mut output = Output::default();
        if self.stale {
            self.refresh(context.library, &mut output);
        }
        let panel = egui::Panel::left("template-library")
            .resizable(false)
            .exact_size(PANEL_WIDTH);
        self.stats.update(self.session.entities(), self.session.repeat, || {
            self.session.canvas_template(&context.map.snapshot)
        });
        let machine = self.machine_label(context.map, context.data);
        let repeats = self.session.repeat.is_some();
        let lines = self
            .stats
            .result
            .as_ref()
            .map(|result| stats_panel::lines(result, repeats, machine.as_deref()))
            .unwrap_or_default();
        let listed = panel.show(ui, |ui| {
            let shown = (&mut self.toggles, lines.as_slice());
            library_panel::show(ui, &self.entries, &mut self.session, shown)
        });
        if let Some(action) = listed.inner {
            self.act(action, &context, &mut output);
        }

        let Context {
            map,
            sprites,
            data,
            keys,
            library,
        } = context;
        let site = Site {
            surface: SURFACE,
            map: Some(&map.snapshot),
        };
        let panel = egui::Panel::right("template-build")
            .resizable(false)
            .exact_size(PANEL_WIDTH);
        let built = panel.show(ui, |ui| {
            let mut edit = Edit {
                plan: &mut self.session.plan,
                site,
                save: None,
            };
            plan::show_panel(&mut self.planner, ui, &mut edit, &map.snapshot, data, library)
        });
        output.recipe = built.inner.recipe;

        let canvas = CanvasContext {
            map,
            sprites,
            data,
            keys: keys && !self.modal_open(),
            overlay: &self.stats.overlay,
            toggles: self.toggles,
            repeat: self.session.repeat,
        };
        if self.canvas.show(ui, &mut self.planner, &mut self.session.plan, canvas) {
            ui.ctx().request_repaint();
        }
        self.ask(ui.ctx(), library, &mut output);
        output
    }

    /// The display name of the machine all crafters share.
    fn machine_label(&self, map: &LoadedMap, data: Option<&DataCache>) -> Option<String> {
        let template = Template {
            entities: self.session.entities().to_vec(),
            prototypes: session::prototype_facts(&map.snapshot, self.session.entities()),
            ..Template::default()
        };
        let name = template.machine()?;
        let shown = data.and_then(|data| display_name(data, NameKind::Entity, name));
        Some(shown.unwrap_or_else(|| name.to_string()))
    }

    fn modal_open(&self) -> bool {
        self.confirm_delete || self.session.question().is_some()
    }
}

/// A modal with a question; `Some(true)` for Yes, `Some(false)` for No or closing it.
fn yes_no(ctx: &egui::Context, id: &'static str, text: &str) -> Option<bool> {
    let response = egui::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.set_max_width(420.0);
        ui.label(text);
        ui.horizontal(|ui| {
            let yes = ui.button("Yes").clicked().then_some(true);
            let no = ui.button("No").clicked().then_some(false);
            yes.or(no)
        })
        .inner
    });
    let dismissed = response.should_close().then_some(false);
    response.inner.or(dismissed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_only_while_open_with_changes() {
        let mut editor = TemplateEditor::default();
        assert!(!editor.has_unsaved());
        editor.toggle();
        assert!(!editor.has_unsaved());
        editor.session.name = "Smelting".into();
        assert!(editor.has_unsaved());

        // Close, then "Yes" to discarding: the session stays dirty.
        editor.toggle();
        let change = editor.session.answer(true).expect("closing asks first");
        editor.apply(change);
        assert!(editor.session.is_dirty());
        assert!(!editor.has_unsaved());
    }
}
