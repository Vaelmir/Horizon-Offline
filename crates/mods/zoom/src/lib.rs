//! Zoom mod - zoom in with a keybind.
//! Compiled directly into horizon-client.

pub mod runtime;
pub mod zoom;
pub mod settings;
pub mod click;
pub mod list;
pub mod key;
pub mod wheel;

pub use runtime::{ID, NAME, VERSION, DESCRIPTION};

mod runtime;
mod zoom;
mod settings;
mod click;
mod list;
mod key;
mod wheel;