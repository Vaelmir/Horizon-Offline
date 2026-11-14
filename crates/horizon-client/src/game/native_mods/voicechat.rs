//! Voice Chat mod - in-game voice communication.
//! Compiled directly into horizon-client.

use crate::game::Game;
use crate::hud::HudBatch;

pub const ID: &str = "voicechat";
pub const NAME: &str = "Voice Chat";
pub const VERSION: &str = "1.0.0";
pub const DESCRIPTION: &str = "Voice chat overlay with player indicators and push-to-talk.";

pub const KEY_PTT: &str = "ptt";
pub const DEFAULT_PTT: &str = "key.mouse.2";
pub const EYE_HEIGHT: f64 = 1.62;

pub fn voicechat_tick(game: &mut Game) {
    // placeholder - voice chat tick logic
    let _ = game;
}

pub fn voicechat_hud(
    game: &mut Game,
    batch: &mut HudBatch,
    corners: &mut crate::extras_hud::Corners,
) {
    let _ = game;
    let _ = batch;
    let _ = corners;
}
