//! The Foreskin app. Everything but the egui code in `main_window`, the drawing and event
//! plumbing of `canvas`, `chooser/view` and the texture upload in `icons` is plain logic with
//! tests.

pub mod canvas;
pub mod chooser;
pub mod document;
pub mod icons;
pub mod loading;
pub mod logging;
pub mod main_window;
pub mod messages;
pub mod paths;
pub mod settings;
