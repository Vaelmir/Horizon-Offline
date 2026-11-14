//! Dynamic FPS mod - reduces FPS when unfocused/minimized.
//! Compiled directly into horizon-client.

use crate::game::Game;

pub const ID: &str = "dynamic_fps";
pub const NAME: &str = "Dynamic FPS";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Reduces FPS when the window is unfocused or minimized.";

impl Game<'_> {
    pub fn dynamic_fps_limit(&self, original: i32) -> i32 {
        original // simplified - no FPS limiting
    }

    pub fn dynamic_fps_skip_render(&self) -> bool {
        false
    }
}
