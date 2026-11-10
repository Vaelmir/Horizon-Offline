//! Armor Status mod - shows armor durability over the armor bar.
//! Compiled directly into horizon-client.

pub mod runtime;
pub mod hud;
pub mod settings;
pub mod click;
pub mod list;
pub mod glue;

pub use runtime::{ID, NAME, VERSION, DESCRIPTION};

mod runtime;
mod hud;
mod settings;
mod click;
mod list;
mod glue;