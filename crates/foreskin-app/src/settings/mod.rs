//! User settings and the settings window (`Properties/Settings`, `SettingsForm`).

pub mod carrier;
mod enabled_tab;
mod graph_tab;
mod map_tab;
pub mod options;
mod presets_tab;
mod science;
pub mod store;
mod window;

#[cfg(test)]
mod tests;

pub use options::SettingsOptions;
pub use window::{Outcome, SettingsWindow};
