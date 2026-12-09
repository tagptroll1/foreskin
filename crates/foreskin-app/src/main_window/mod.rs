//! The main window (`MainForm`): the top bar, the graph canvas, the file flows and the modal
//! windows.

mod modals;
mod preset_choice;
mod top_bar;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use eframe::egui;
use foreskin_data::load::export_format::{OUTDATED_MESSAGE, OUTDATED_TITLE, is_outdated};
use foreskin_data::model::DataCache;
use foreskin_graph::graph::RateUnit;
use foreskin_graph::save::{ViewerDocument, read_viewer};
use foreskin_graph::session::Grid;

use crate::canvas::Canvas;
use crate::canvas::interact::ChooserRequest;
use crate::chooser::Choosers;
use crate::document::{self, Answer, Decision, Document, SavePrompt};
use crate::editors::Editors;
use crate::loading::{DEFAULT_PRESET, PresetLoad, choose_preset};
use crate::messages::{self, Message};
use crate::paths::AppPaths;
use crate::presets::PresetEnv;
use crate::presets::select::{Comparison, SelectWindow};
use crate::settings::store::{SettingsStore, grid_unit};
use crate::settings::{Outcome, SettingsOptions, SettingsWindow};
use crate::summary::SummaryWindow;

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
}

impl Action {
    /// Whether the graph is thrown away, so unsaved changes have to be asked about.
    pub fn discards_graph(self) -> bool {
        matches!(self, Self::New | Self::Load | Self::Quit)
    }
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
    choosers: Choosers,
    editors: Editors,
    settings_window: Option<SettingsWindow>,
    summary: Option<SummaryWindow>,
    load: Option<(PresetLoad, Pending)>,
    /// A graph file being compared with the presets.
    comparison: Option<(Comparison, Pending)>,
    /// No preset matches the graph file: the user chooses.
    selection: Option<(SelectWindow, Pending)>,
    messages: VecDeque<Message>,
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
        Self {
            canvas,
            choosers: Choosers::default(),
            editors: Editors::default(),
            settings_window: None,
            summary: None,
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
    }

    fn request(&mut self, ctx: &egui::Context, action: Action) {
        let prompt = self.document.as_ref().and_then(Document::save_prompt);
        match prompt {
            Some(prompt) if action.discards_graph() => self.confirm = Some((prompt, action)),
            _ => self.perform(ctx, action),
        }
    }

    fn answer(&mut self, ctx: &egui::Context, answer: Answer) {
        let Some((_, action)) = self.confirm.take() else {
            return;
        };
        match document::decide(answer) {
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
        match action {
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
            Action::Rate(unit) => {
                let index = RateUnit::ALL.iter().position(|&u| u == unit).unwrap_or(0);
                self.settings.update(|s| s.default_rate_unit = index as i32);
                if let Some(document) = &mut self.document {
                    document.edit(|session| session.update(|graph, _| graph.rate_unit = unit));
                }
            }
            Action::Paused(paused) => {
                self.paused = paused;
                if let Some(document) = &mut self.document {
                    document.edit(|session| session.set_paused(paused));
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
        if reload {
            let saved = Box::new(document.viewer_document());
            self.start_load(ctx, Pending::Reload(saved));
        }
        ctx.request_repaint();
    }

    /// The "Add Item" (`item`) and "Add Recipe" buttons.
    fn add_node(&mut self, ctx: &egui::Context, item: bool) {
        let request = self.document.as_ref().and_then(|d| self.canvas.add_request(d, item));
        if let Some(request) = request {
            self.canvas.release_link();
            self.open_chooser(ctx, request);
        }
    }

    fn open_chooser(&mut self, ctx: &egui::Context, request: ChooserRequest) {
        let Some(document) = &mut self.document else {
            return;
        };
        let settings = self.settings.get();
        let metrics = Canvas::metrics(settings);
        let ctrl = ctx.input(|i| i.modifiers.command);
        self.choosers
            .open(document.session_mut(), request, settings, metrics, ctrl);
        // Ctrl adds a passthrough node at once.
        document.refresh_dirty();
        ctx.request_repaint();
    }

    /// Opens what the canvas asked for and draws the open chooser.
    fn show_choosers(&mut self, ctx: &egui::Context) {
        if let Some(request) = self.canvas.take_chooser_request() {
            self.open_chooser(ctx, request);
        }
        if let (Some(document), Some(viewer)) = (&mut self.document, self.canvas.area()) {
            let metrics = Canvas::metrics(self.settings.get());
            let textures = self.canvas.textures_mut();
            self.choosers
                .show(ctx, viewer, document, &mut self.settings, textures, metrics);
        }
        if !self.choosers.is_open() {
            self.canvas.release_link();
        }
    }

    /// Opens the editor of a clicked node and draws the open one.
    fn show_editors(&mut self, ctx: &egui::Context) {
        let request = self.canvas.take_edit_request();
        let (Some(document), Some(viewer)) = (&mut self.document, self.canvas.area()) else {
            return;
        };
        if let Some(node) = request {
            self.editors.open(document.session_mut(), node);
            // Opening an editor may already write what its inputs show.
            document.refresh_dirty();
            ctx.request_repaint();
        }
        let metrics = Canvas::metrics(self.settings.get());
        let textures = self.canvas.textures_mut();
        self.editors
            .show(ctx, viewer, document, &self.settings, textures, metrics);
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
            Ok(data) => self.loaded(data, pending),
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
        if !focused && !covered && ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            let show = !self.settings.get().alt_gridlines;
            self.request(ctx, Action::ShowGridlines(show));
        }
    }

    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.closing || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if let Some(prompt) = self.document.as_ref().and_then(Document::save_prompt) {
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
        self.handle_close(&ctx);
        self.keyboard(&ctx);

        let action = top_bar::show(ui, self.settings.get(), self.paused);
        // The graph takes no input under an open chooser or editor (`SubwindowOpen`).
        let enabled = !self.blocked() && !self.choosers.is_open() && !self.editors.is_open();
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            if let Some(document) = &mut self.document {
                self.canvas.show(ui, document, self.settings.get(), enabled);
            }
        });
        if let Some(action) = action {
            self.request(&ctx, action);
        }

        self.show_choosers(&ctx);
        self.show_editors(&ctx);
        self.show_settings(&ctx);
        self.show_summary(&ctx);
        self.show_preset_choice(&ctx);
        self.show_modals(&ctx);
        self.update_title(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_load_and_quit_discard_the_graph() {
        for action in [Action::New, Action::Load, Action::Quit] {
            assert!(action.discards_graph());
        }
        for action in [Action::Save, Action::SaveAs, Action::Import, Action::Help] {
            assert!(!action.discards_graph());
        }
    }
}
