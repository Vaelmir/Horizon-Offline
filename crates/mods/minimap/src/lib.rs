//! Minimap mod - shows a minimap in the HUD.
//! Compiled directly into horizon-client.

pub mod runtime;
pub mod minimap;
pub mod settings;
pub mod click;
pub mod list;

pub use runtime::{ID, NAME, VERSION, DESCRIPTION};

mod runtime;
mod minimap;
mod settings;
mod click;
mod list;