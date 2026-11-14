//! Native mods compiled directly into horizon-client.
//! Each submodule corresponds to one offline-native mod:
//!   appleskin, mods_3d, dynamic_fps, smarttools, voicechat,
//!   minimap, zoom, fps_overlay, armor_status
//!
//! These are wired into the game loop at the appropriate hook points.
//! Currently stub implementations - full mod source can be added here.
#![allow(dead_code, unused_variables)]

pub mod appleskin;
pub mod armor_status;
pub mod dynamic_fps;
pub mod fps_overlay;
pub mod minimap;
pub mod mods_3d;
pub mod smarttools;
pub mod voicechat;
pub mod zoom;

/// Initialize all native mods (called from game startup).
pub fn init() {
    // Each mod self-initializes on first use.
}

/// Call this each frame to update mod state (e.g. voice chat audio processing).
pub fn tick(_game: &mut crate::game::Game) {
    // No-op placeholder
}

/// Call this each render tick to draw mod HUD elements.
pub fn render_hud(
    _game: &mut crate::game::Game,
    _batch: &mut crate::hud::HudBatch,
    _corners: &mut crate::extras_hud::Corners,
) {
    // No-op placeholder
}

/// Call this when the title screen draws its buttons.
pub fn title_buttons(
    _title: &crate::title::Title,
    _w: f32,
    _h: f32,
) -> core::ops::ControlFlow<Vec<u8>> {
    use core::ops::ControlFlow;
    ControlFlow::Continue(())
}

/// Call this when the title screen draws its content.
pub fn title_draw(
    _title: &crate::title::Title,
    _atlas: &crate::hud::HudAtlas,
    _items: Option<&crate::item_render::ItemRenderer>,
    _batch: &mut crate::hud::HudBatch,
    _cursor: (f32, f32),
    _hide_splash: bool,
    _hide_server_address: bool,
) -> core::ops::ControlFlow<()> {
    use core::ops::ControlFlow;
    ControlFlow::Break(())
}

/// Returns true if any mod claims the given username as its own.
pub fn is_mod_username(_username: &str) -> bool {
    false
}
