//! Dynamic FPS mod - reduces FPS when unfocused/minimized.
//! Compiled directly into horizon-client.

pub mod runtime;
pub mod adapter;
pub mod events;
pub mod limit;
pub mod render;

pub use runtime::{Config, Phase, Input, Decision, RenderGate, config};

mod runtime;
mod adapter;
mod events;
mod limit;
mod render;