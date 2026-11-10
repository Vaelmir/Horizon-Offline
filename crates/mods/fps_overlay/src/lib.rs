//! FPS Overlay mod - shows FPS in the corner.
//! Compiled directly into horizon-client.

pub mod runtime;
pub mod hud;
pub mod settings;
pub mod click;
pub mod list;

pub use runtime::{ID, NAME, VERSION, DESCRIPTION};

mod runtime;
mod hud;
mod settings;
mod click;
mod list;