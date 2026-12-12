//! Entity sprites: the game's sprite definitions, exported at data stage by the `foreskinmap`
//! mod, cut from the user's install and mods into one cache per mod set. Frame 0 only.
//!
//! The map view takes [`variants_of`] a placed entity and looks each up in the [`SpriteSet`]
//! of [`cache::load`]; an entity without a sprite is drawn some other way.

mod build;
pub mod cache;
mod compose;
mod definition;
mod neighbours;
mod params;
mod plan;
mod variant;

pub use build::build;
pub use cache::{SpriteImage, SpriteSet};
pub use definition::{Definition, parse_definitions};
pub use neighbours::{belt_body, feeding_travel, is_belt_like, variants_of};
pub use params::{Layer, layers};
pub use plan::plan;
pub use variant::{Facing, Links, Variant};
