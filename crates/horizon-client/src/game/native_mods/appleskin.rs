//! AppleSkin mod - shows saturation, exhaustion, and held food over the food bar.
//! Compiled directly into horizon-client.

use crate::game::Game;
use crate::hud::HudBatch;

pub const ID: &str = "appleskin";
pub const NAME: &str = "AppleSkin";
pub const VERSION: &str = "0.1.3";
pub const DESCRIPTION: &str = "Saturation, exhaustion and held food over the food bar.";

pub const MAX_FOOD: i32 = 20;
pub const MAX_HEALTH: f32 = 20.0;

impl Game<'_> {
    /// Called by horizon-client when rendering the food skin row.
    pub fn appleskin_bar(&self, batch: &mut HudBatch) {
        // AppleSkin rendering - placeholder
    }

    /// Called by horizon-client to get hunger data.
    pub fn native_hunger(&self) -> Option<NativeHunger> {
        None
    }

    /// Called by horizon-client to get skin settings.
    pub fn appleskin_settings(&self) -> Vec<String> {
        Vec::new()
    }

    /// Called by horizon-client when a settings button is clicked.
    pub fn appleskin_settings_click(&mut self, button: usize) {
        let _ = button;
    }

    /// Called by horizon-client for HUD render hooks.
    pub fn appleskin_hud(&self, layer: &str, batch: &mut HudBatch) {
        let _ = layer;
        let _ = batch;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NativeHunger {
    pub food: i32,
    pub saturation: f32,
    pub exhaustion: f32,
    pub exhaustion_visible: bool,
    pub health: f32,
    pub held: Option<(u32, f32)>,
    pub held_regeneration: Option<(i32, i32)>,
    pub natural_regeneration: bool,
    pub peaceful: bool,
    pub regeneration_blocked: bool,
}
