//! The Foreskin app. Everything but the egui code in `main_window`, the drawing and event
//! plumbing of `canvas`, `chooser/view`, the views of `editors` and the texture upload in
//! `icons` is plain logic with tests.

pub mod annotations;
mod atomic_file;
pub mod canvas;
pub mod chooser;
pub mod document;
pub mod editors;
pub mod export;
pub mod graph_history;
pub mod history;
pub mod icons;
mod key_pan;
pub mod loading;
pub mod logging;
pub mod main_window;
pub mod map;
pub mod messages;
pub mod paths;
pub mod presets;
pub mod settings;
pub mod summary;
pub mod template;
