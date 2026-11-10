//! Voice Chat mod - voice communication overlay.
//! Compiled directly into horizon-client as a workspace crate.

use horizon_client::game::Game;
use horizon_client::hud::HudBatch;
use horizon_client_lib::title::Title;

pub const ID: &str = "voicechat";
pub const NAME: &str = "Voice Chat";
pub const VERSION: &str = "1.0.0";
pub const DESCRIPTION: &str = "Voice chat overlay with player indicators and push-to-talk.";

pub const KEY_PTT: &str = "ptt";
pub const DEFAULT_PTT: &str = "key.mouse.2";
pub const EYE_HEIGHT: f64 = 1.62;

pub fn voicechat_hud(game: &mut Game, batch: &mut HudBatch) {
    if !game.native_on(ID) { return; }
    if let Some((pos, yaw, pitch, fov)) = game.locator_camera {
        let camera = voicechat_engine::labels::Camera { pos, yaw, pitch, fov };
        for label in voicechat_engine::group_labels(&camera, [batch.width, batch.height]) {
            let w = game.native_text_width(&label.text) + 4.0;
            let [x, y] = [label.at[0] - w / 2.0, label.at[1] - 6.0];
            game.native_fill(batch, [x, y, w, 12.0], 0x6000_0000);
            game.native_text(batch, &label.text, [x + 2.0, y + 2.0], label.rgb, true);
        }
    }
    if !game.native_corner_shown(horizon_client::extras::Corner::TopLeft) { return; }
    let ptt = game.native_mod_key(ID, KEY_PTT, DEFAULT_PTT);
    for line in voicechat_engine::hud(&ptt) {
        let w = game.native_text_width(&line.text) + 4.0;
        let (x, y) = corners_place(w, 12.0);
        game.native_fill(batch, [x, y, w, 12.0], 0x9000_0000);
        game.native_text(batch, &line.text, [x + 2.0, y + 2.0], line.rgb, true);
    }
}

fn corners_place(w: f32, h: f32) -> [f32; 2] {
    [0.0, 0.0] // simplified
}

pub fn voicechat_tick(game: &mut Game) {
    let Some(r) = game.remote.as_ref() else { return; };
    if !game.native_on(ID) || !r.joined || r.reconfiguring.is_some() {
        return;
    }
    let address = r.session.address.clone();
    let players: Vec<(u128, [f64; 3])> = r.level_players.iter()
        .filter_map(|(&id, &uuid)| {
            let [x, y, z] = game.remote_entity_position(id)?;
            Some((uuid, [x, y + EYE_HEIGHT, z]))
        }).collect();
    let listener = game.native_player().map(|p| voicechat_engine::mix::Listener {
        eye: [p.x, p.y + EYE_HEIGHT, p.z],
        yaw: p.yaw,
    });
    let world = voicechat_engine::World {
        address: &address,
        listener,
        players,
        redirect: horizon_protocol::server_redirect,
    };
    let done = {
        let game_ref = &*game;
        voicechat_engine::tick(Some(world), &|key| game_ref.native_setting(ID, key))
    };
    for (channel, data) in done.payloads {
        game.send(horizon_protocol::packets::play::Serverbound::CustomPayload(
            horizon_protocol::packets::configuration::CustomPayload { channel, data },
        ));
    }
    for (key, value) in done.store {
        game.native_set_setting(ID, &key, &value);
    }
    for line in done.chat {
        game.native_chat(&line);
    }
}

pub fn voicechat_hud_remote(game: &Game) {
    // placeholder for remote hud
    let _ = game;
}