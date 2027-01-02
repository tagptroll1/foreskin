//! The main window (`MainForm`): the top bar, the graph canvas, the file flows and the modal
//! windows.

mod export;
mod map_view;
mod modals;
mod panels;
mod preset_choice;
mod selection_summary;
mod top_bar;
mod update;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use eframe::egui;
use foreskin_data::load::export_format::{OUTDATED_MESSAGE, OUTDATED_TITLE, is_outdated};
use foreskin_data::model::DataCache;
use foreskin_graph::graph::RateUnit;
use foreskin_graph::save::{ViewerDocument, read_viewer};
use foreskin_graph::session::Grid;

use crate::annotations::PropertiesWindow;
use crate::canvas::Canvas;
use crate::chooser::Choosers;
use crate::document::{self, Answer, Decision, Document, SavePrompt};
use crate::editors::Editors;
use crate::export::ExportWindow;
use crate::loading::{DEFAULT_PRESET, PresetLoad, choose_preset};
use crate::messages::{self, Message};
use crate::paths::AppPaths;
use crate::presets::PresetEnv;
use crate::presets::select::{Comparison, SelectWindow};
use crate::settings::store::{SettingsStore, grid_unit};
use crate::settings::{Outcome, SettingsOptions, SettingsWindow};
use crate::summary::{SelectionWindow, SummaryWindow};

const REPOSITORY: &str = "https://github.com/tagptroll1/foreskin";

/// What the top bar and the keyboard ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    New,
    Save,
    SaveAs,
    Load,
    Import,
    Help,
    Quit,
    Rate(RateUnit),
    Paused(bool),
    MinorGridlines(i32),
    MajorGridlines(i32),
    ShowGridlines(bool),
    IconView(bool),
    AlignSelected,
    Autoconnect,
    AddItem,
    AddRecipe,
    Settings,
    Summary,
    ExportImage,
    ToggleMap,
    CheckUpdates,
    /// The arrow next to the version label.
    ShowUpdate,
    /// Start the installed update; the app closes.
    Restart,
    /// Run the downloaded setup; the app closes.
    RunInstaller,
}

impl Action {
    /// Whether the graph is thrown away, so unsaved changes have to be asked about.
    pub fn discards_graph(self) -> bool {
        matches!(self, Self::New | Self::Load) || self.closes_app()
    }

    /// Whether the app goes away, and the template editor's session with it.
    fn closes_app(self) -> bool {
        matches!(self, Self::Quit | Self::Restart | Self::RunInstaller)
    }
}

/// The next question before `action`, if any. The template comes first; `New` and `Load` leave
/// its session alone.
fn next_prompt(
    action: Action,
    template_unsaved: bool,
    template_answered: bool,
    document: Option<SavePrompt>,
) -> Option<SavePrompt> {
    if action.closes_app() && template_unsaved && !template_answered {
        return Some(SavePrompt::Template);
    }
    document.filter(|_| action.discards_graph())
}

/// What to do with the preset once it is loaded.
#[derive(Debug, Clone)]
enum Pending {
    New,
    Open(PathBuf, Box<ViewerDocument>),
    /// The open graph on the data of another preset.
    Reload(Box<ViewerDocument>),
}

pub struct MainWindow {
    paths: AppPaths,
    settings: SettingsStore,
    /// `None` until the first preset has loaded, or if none can be.
    document: Option<Document>,
    /// Replaced with every new document.
    canvas: Canvas,
    map: map_view::MapPane,
    choosers: Choosers,
    editors: Editors,
    properties: PropertiesWindow,
    settings_window: Option<SettingsWindow>,
    summary: Option<SummaryWindow>,
    selection_summary: Option<SelectionWindow>,
    export: Option<ExportWindow>,
    load: Option<(PresetLoad, Pending)>,
    /// A graph file being compared with the presets.
    comparison: Option<(Comparison, Pending)>,
    /// No preset matches the graph file: the user chooses.
    selection: Option<(SelectWindow, Pending)>,
    messages: VecDeque<Message>,
    updates: update::Updates,
    confirm: Option<(SavePrompt, Action)>,
    paused: bool,
    title: String,
    started: bool,
    closing: bool,
    /// The default preset is missing: quit once the message is read.
    fatal: bool,
}

impl MainWindow {
    pub fn new(ctx: &egui::Context, paths: AppPaths, settings: SettingsStore) -> Self {
        ctx.set_theme(egui::Theme::Dark);
        let canvas = Canvas::new(paths.graphics());
        let mut updates = update::Updates::default();
        updates.detect_install();
        if settings.get().check_for_updates {
            updates.start(ctx, false);
        }
        Self {
            updates,
            canvas,
            map: map_view::MapPane::default(),
            choosers: Choosers::default(),
            editors: Editors::default(),
            properties: PropertiesWindow::default(),
            settings_window: None,
            summary: None,
            selection_summary: None,
            export: None,
            paths,
            settings,
            document: None,
            load: None,
            comparison: None,
            selection: None,
            messages: VecDeque::new(),
            confirm: None,
            paused: false,
            title: String::new(),
            started: false,
            closing: false,
            fatal: false,
        }
    }

    fn blocked(&self) -> bool {
        self.load.is_some()
            || self.comparison.is_some()
            || self.selection.is_some()
            || self.confirm.is_some()
            || !self.messages.is_empty()
            || self.settings_window.is_some()
            || self.summary.is_some()
            || self.selection_summary.is_some()
            || self.export.is_some()
            || self.updates.window_is_open()
            || self.properties.is_open()
            || self.map.view.is_loading()
            || self.map.question.is_some()
    }

    fn request(&mut self, ctx: &egui::Context, action: Action) {
        match self.prompt_for(action, false) {
            Some(prompt) => self.confirm = Some((prompt, action)),
            None => self.perform(ctx, action),
        }
    }

    fn prompt_for(&self, action: Action, template_answered: bool) -> Option<SavePrompt> {
        let document = self.document.as_ref().and_then(Document::save_prompt);
        next_prompt(
            action,
            self.map.view.has_unsaved_template(),
            template_answered,
            document,
        )
    }

    fn answer(&mut self, ctx: &egui::Context, answer: Answer) {
        let Some((prompt, action)) = self.confirm.take() else {
            return;
        };
        match document::decide(answer) {
            // The template was given up; the graph may still have to be asked about.
            Decision::Proceed if prompt == SavePrompt::Template => match self.prompt_for(action, true) {
                Some(next) => self.confirm = Some((next, action)),
                None => self.perform(ctx, action),
            },
            Decision::Proceed => self.perform(ctx, action),
            Decision::SaveThenProceed => {
                if self.save_current() {
                    self.perform(ctx, action);
                }
            }
            Decision::Abort => {}
        }
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action) {
        self.map.follow(action);
        match action {
            Action::ToggleMap => {}
            Action::CheckUpdates => self.updates.start(ctx, true),
            Action::ShowUpdate => self.updates.open_window(),
            Action::New => self.start_load(ctx, Pending::New),
            Action::Save => {
                if self.document.is_some() && !self.save_current() {
                    self.save_as();
                }
            }
            Action::SaveAs => self.save_as(),
            Action::Load => self.load_graph(ctx),
            Action::Import => self.import_graph(),
            Action::Help => ctx.open_url(egui::OpenUrl::new_tab(REPOSITORY)),
            Action::Quit => {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::Restart | Action::RunInstaller => {
                if self.updates.start_new_version(action == Action::Restart) {
                    self.closing = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    self.messages.push_back(Message::new(messages::START_FAILED));
                }
            }
            Action::Rate(unit) => {
                let index = RateUnit::ALL.iter().position(|&u| u == unit).unwrap_or(0);
                self.settings.update(|s| s.default_rate_unit = index as i32);
                if let Some(document) = &mut self.document {
                    document.edit(|session| session.update(|graph, _| graph.rate_unit = unit));
                    document.rebase_history();
                }
            }
            Action::Paused(paused) => {
                self.paused = paused;
                if let Some(document) = &mut self.document {
                    document.edit(|session| session.set_paused(paused));
                    document.rebase_history();
                }
            }
            Action::MinorGridlines(index) => self.settings.update(|s| s.minor_gridlines = index),
            Action::MajorGridlines(index) => self.settings.update(|s| s.major_gridlines = index),
            Action::ShowGridlines(show) => self.settings.update(|s| s.alt_gridlines = show),
            Action::IconView(on) => self.settings.update(|s| s.icons_only_view = on),
            Action::Autoconnect => {
                if let Some(document) = &mut self.document {
                    self.canvas.autoconnect(document);
                }
            }
            Action::AlignSelected => {
                if let Some(document) = &mut self.document {
                    self.canvas.align_selected(document, self.settings.get());
                }
            }
            Action::AddItem => self.add_node(ctx, true),
            Action::AddRecipe => self.add_node(ctx, false),
            Action::Settings => self.open_settings(),
            Action::Summary => self.open_summary(),
            Action::ExportImage => self.open_export(),
        }
    }

    /// `GraphSummaryButton_Click`.
    fn open_summary(&mut self) {
        if let Some(document) = &self.document {
            let session = document.session();
            self.summary = Some(SummaryWindow::open(session.graph(), session.data()));
        }
    }

    /// Draws the open summary window.
    fn show_summary(&mut self, ctx: &egui::Context) {
        let (Some(window), Some(document)) = (&mut self.summary, &self.document) else {
            return;
        };
        let textures = self.canvas.textures_mut();
        if window.show(ctx, document.session().data(), textures) {
            self.summary = None;
        }
    }

    /// `SettingsButton_Click`: the form with the values the app has now.
    fn open_settings(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let (settings, session) = (self.settings.get(), document.session());
        let presets = self.paths.presets();
        let env = PresetEnv::new(&self.paths, &settings.last_save_file_location);
        let window = SettingsWindow::open(settings, session.graph(), session.data(), presets, env);
        self.settings_window = Some(window);
    }

    /// Draws the open settings window and applies it once confirmed.
    fn show_settings(&mut self, ctx: &egui::Context) {
        let (Some(window), Some(document)) = (&mut self.settings_window, &self.document) else {
            return;
        };
        let textures = self.canvas.textures_mut();
        let outcome = window.show(ctx, document.session().data(), textures);
        if let Some(directory) = window.take_save_directory() {
            self.settings.update(|s| s.last_save_file_location = directory);
        }
        let Some(outcome) = outcome else {
            return;
        };
        self.settings_window = None;
        if let Outcome::Confirm(options) = outcome {
            self.confirm_settings(ctx, &options);
        }
    }

    /// `ApplySettingsDialogChanges`; a changed preset reloads the graph on its data.
    fn confirm_settings(&mut self, ctx: &egui::Context, options: &SettingsOptions) {
        let Some(document) = &mut self.document else {
            return;
        };
        let session = document.session_mut();
        let mut reload = false;
        self.settings.update(|s| reload = options.apply(s, session));
        document.refresh_dirty();
        document.rebase_history();
        if reload {
            let saved = Box::new(document.viewer_document());
            self.start_load(ctx, Pending::Reload(saved));
        }
        ctx.request_repaint();
    }

    /// Saves to the current file; `false` if there is none or writing failed.
    fn save_current(&mut self) -> bool {
        let path = self.document.as_ref().and_then(Document::path).map(Path::to_path_buf);
        path.is_some_and(|path| self.save_to(path))
    }

    fn save_to(&mut self, path: PathBuf) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        match document.save(path.clone()) {
            Ok(()) => {
                self.remember_location(&path);
                true
            }
            Err(error) => {
                log::error!("{error:#}");
                self.messages.push_back(Message::new(messages::SAVE_FAILED));
                false
            }
        }
    }

    fn save_as(&mut self) {
        if self.document.is_none() {
            return;
        }
        let chosen = self.dialog().set_file_name("Flowchart.fjson").save_file();
        if let Some(path) = chosen {
            self.save_to(document::with_extension(path));
        }
    }

    /// A file dialog in the folder last used.
    fn dialog(&self) -> rfd::FileDialog {
        let last = Path::new(&self.settings.get().last_save_file_location);
        let folder = match last.parent().filter(|dir| dir.is_dir()) {
            Some(dir) => dir.to_path_buf(),
            None => {
                let dir = self.paths.user.saves.clone();
                if let Err(error) = std::fs::create_dir_all(&dir) {
                    log::warn!("Cannot create '{}': {error}", dir.display());
                }
                dir
            }
        };
        rfd::FileDialog::new()
            .add_filter(document::FILTER_NAME, &[document::EXTENSION])
            .set_directory(folder)
    }

    fn remember_location(&mut self, path: &Path) {
        let location = path.to_string_lossy().into_owned();
        self.settings.update(|s| s.last_save_file_location = location);
    }

    fn load_graph(&mut self, ctx: &egui::Context) {
        let Some(path) = self.dialog().pick_file() else {
            return;
        };
        let saved = std::fs::read_to_string(&path)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(read_viewer(&json)?));
        match saved {
            Ok(saved) => self.start_comparison(ctx, Pending::Open(path, Box::new(saved))),
            Err(error) => {
                log::error!("Error loading file '{}': {error:#}", path.display());
                self.messages.push_back(Message::new(messages::LOAD_FAILED));
            }
        }
    }

    fn import_graph(&mut self) {
        if self.document.is_none() {
            return;
        }
        let Some(path) = self.dialog().pick_file() else {
            return;
        };
        let settings = self.settings.get();
        let grid = Grid {
            unit: grid_unit(settings.minor_gridlines),
            show: settings.alt_gridlines,
        };
        if let Some(document) = &mut self.document
            && let Err(error) = document.import(&path, grid)
        {
            log::error!("{error:#}");
            self.messages.push_back(Message::new(messages::IMPORT_FAILED));
        }
    }

    fn start_load(&mut self, ctx: &egui::Context, pending: Pending) {
        let presets = self.paths.presets();
        match choose_preset(&presets, &self.settings.get().current_preset_name) {
            Ok(choice) => {
                if let Some(notice) = choice.notice {
                    self.messages.push_back(Message::new(notice));
                }
                let name = choice.preset.name.clone();
                self.settings.update(|s| s.current_preset_name = name);
                let saved = match &pending {
                    Pending::New => None,
                    Pending::Open(_, saved) | Pending::Reload(saved) => Some((**saved).clone()),
                };
                let ctx = ctx.clone();
                let filter = self.settings.get().use_recipe_bw_filters;
                let load = PresetLoad::start(choice.preset, filter, saved, move || ctx.request_repaint());
                self.load = Some((load, pending));
            }
            Err(text) => {
                log::error!("{text}");
                self.fatal = true;
                self.messages.push_back(Message::new(text));
            }
        }
    }

    fn poll_load(&mut self, ctx: &egui::Context) {
        let Some((load, _)) = &mut self.load else {
            return;
        };
        let Some(result) = load.poll() else {
            return;
        };
        let Some((load, pending)) = self.load.take() else {
            return;
        };
        match result {
            Ok(data) => {
                let opened = matches!(pending, Pending::Open(..));
                self.loaded(data, pending);
                if opened {
                    self.show_plan_map(ctx);
                }
            }
            Err(error) => {
                let name = load.preset_name();
                log::error!("Failed to load preset '{name}': {error}");
                if name == DEFAULT_PRESET {
                    let text = messages::default_preset_corrupt(name);
                    self.messages.push_back(Message::new(text));
                } else {
                    self.messages.push_back(Message::new(messages::preset_corrupt(name)));
                    self.settings.update(|s| s.current_preset_name = DEFAULT_PRESET.into());
                    self.start_load(ctx, pending);
                }
            }
        }
    }

    fn loaded(&mut self, data: DataCache, pending: Pending) {
        let outdated = is_outdated(Some(&data));
        let icon_error = data.icon_cache_error.clone();
        // Textures and selection belong to the old document and its preset.
        self.canvas = Canvas::new(self.paths.graphics());
        self.choosers.close();
        self.editors.discard();
        self.properties.discard();
        self.map.change_document();
        match pending {
            Pending::New => self.document = Some(Document::new(data, self.settings.get(), self.paused)),
            Pending::Open(path, saved) => self.open_document(data, path, &saved),
            Pending::Reload(saved) => self.reload_document(data, &saved),
        }
        if outdated {
            self.messages
                .push_back(Message::titled(OUTDATED_TITLE, OUTDATED_MESSAGE));
        }
        if let Some(error) = icon_error {
            self.messages.push_back(Message::new(error));
        }
    }

    fn reload_document(&mut self, data: DataCache, saved: &ViewerDocument) {
        let Some(old) = &self.document else {
            return;
        };
        match Document::reload(data, self.settings.get(), self.paused, old, saved) {
            Ok(document) => self.document = Some(document),
            Err(error) => {
                log::error!("Error reloading the graph: {error:#}");
                self.messages.push_back(Message::new(messages::LOAD_FAILED));
            }
        }
    }

    fn open_document(&mut self, data: DataCache, path: PathBuf, saved: &ViewerDocument) {
        let settings = self.settings.get();
        match Document::open(data, settings, self.paused, path.clone(), saved) {
            Ok(document) => {
                self.settings.update(|s| s.take_from_graph(document.session().graph()));
                self.document = Some(document);
                self.remember_location(&path);
            }
            Err(error) => {
                log::error!("Error loading file '{}': {error:#}", path.display());
                self.messages.push_back(Message::new(messages::LOAD_FAILED));
            }
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.blocked() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.request(ctx, Action::Save);
        }
        // Space belongs to a focused control if there is one.
        let focused = ctx.memory(|m| m.focused().is_some());
        let covered = self.choosers.is_open() || self.editors.is_open();
        if !focused && !covered && !self.map.shown && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            let show = !self.settings.get().alt_gridlines;
            self.request(ctx, Action::ShowGridlines(show));
        }
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.closing || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if let Some(prompt) = self.prompt_for(Action::Quit, false) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = Some((prompt, Action::Quit));
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match &self.document {
            Some(document) => document.title(),
            None => document::title(None, false),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }
}

impl eframe::App for MainWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.started {
            self.started = true;
            self.start_load(&ctx, Pending::New);
        }
        self.poll_comparison(&ctx);
        self.poll_load(&ctx);
        self.poll_map();
        self.messages.extend(self.updates.poll());
        self.poll_install(&ctx);
        self.handle_close(&ctx);
        self.keyboard(&ctx);

        let arrow = self.updates.arrow_text();
        let action = top_bar::show(ui, self.settings.get(), self.paused, self.map.shown, arrow.as_deref());
        self.show_central(ui);
        if let Some(action) = action {
            self.request(&ctx, action);
        }

        // Windows of the graph stay hidden with it.
        if self.map.shown {
            self.show_plan_chooser(&ctx);
        } else {
            self.close_plan_chooser();
            self.show_choosers(&ctx);
            self.show_editors(&ctx);
        }
        let was_properties = self.properties.is_open();
        self.show_properties(&ctx);
        self.show_settings(&ctx);
        self.show_summary(&ctx);
        self.show_selection_summary(&ctx);
        self.show_export(&ctx);
        self.show_preset_choice(&ctx);
        self.show_modals(&ctx);
        self.show_update_window(&ctx);
        self.map.view.show_progress(&ctx);
        if let Some(document) = &mut self.document {
            // Held: a drag, typing in a field, panning with the keys, or the properties window
            // (Cancel takes its changes back, so it is one step at OK and none at Cancel).
            let hold = crate::graph_history::held(&ctx) || self.properties.is_open();
            let input = crate::graph_history::edits_possible(&ctx) || was_properties;
            document.track_history(input, hold);
        }
        self.update_title(&ctx);
    }
}

#[cfg(test)]
mod tests;
