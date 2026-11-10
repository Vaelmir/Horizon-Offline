//! AppleSkin mod - compiled directly into horizon-client as a workspace crate.
//! Defines free functions that horizon-client calls from game.rs.
//! Source adapted from horizon-native-mods/appleskin.

use horizon_client::game::Game;
use horizon_client::hud::HudBatch;

pub const ID: &str = "appleskin";
pub const NAME: &str = "AppleSkin";
pub const VERSION: &str = "0.1.3";
pub const DESCRIPTION: &str = "Saturation, exhaustion and held food over the food bar.";

pub const MAX_FOOD: i32 = 20;
pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_EXHAUSTION: f32 = 4.0;
pub const REGEN_EXHAUSTION: f32 = 6.0;

pub const FOOD_RIGHT: f32 = 91.0;
pub const FOOD_ROW_BOTTOM: f32 = 39.0;
pub const ICON: f32 = 9.0;
pub const ICON_STEP: f32 = 8.0;
pub const ICON_HALF_COLS: usize = 4;

pub const STRIP_WIDTH: usize = 81;
pub const STRIP_HEIGHT: usize = 9;
pub const STRIP_COLOR: u32 = 0x8F28_2828;

pub const PREVIEW_DIM: f32 = 0.7;
pub const CEILING_ALPHA: f32 = 0.35;
pub const FADE_MS: f32 = 300.0;
pub const PULSE_MS: u128 = 1000;
pub const PULSE_DEPTH: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animation;

impl Animation {
    pub fn for_code(_code: &str) -> Self { Animation }
    pub fn code(self) -> &'static str { "fade" }
    pub fn next(self) -> Self { Animation }
    pub fn name(self) -> &'static str { "fade" }
}

pub fn eaten(food: i32, saturation: f32, nutrition: u32, added: f32) -> Eaten {
    let food = (food + nutrition as i32).clamp(0, MAX_FOOD);
    Eaten { food, saturation: (saturation + added).clamp(0.0, food as f32) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eaten { pub food: i32, pub saturation: f32 }

pub fn exhaustion_shown(visible: bool, exhaustion: f32) -> Option<f32> {
    (visible && exhaustion.is_finite()).then(|| exhaustion.clamp(0.0, MAX_EXHAUSTION))
}

pub fn strip_width(exhaustion: f32) -> usize {
    (exhaustion.clamp(0.0, MAX_EXHAUSTION) / MAX_EXHAUSTION * STRIP_WIDTH as f32) as usize
}

pub fn saturation_frame(share: f32) -> usize {
    if share >= 1.0 { 3 } else if share > 0.5 { 2 } else if share > 0.25 { 1 } else { 0 }
}

pub fn saturation_gain_start(saturation: f32) -> usize {
    (saturation.clamp(0.0, MAX_FOOD as f32) / 2.0).floor() as usize
}

pub fn saturation_icons(saturation: f32) -> impl Iterator<Item = (usize, usize)> {
    let s = saturation.clamp(0.0, MAX_FOOD as f32) / 2.0;
    (0..s.ceil() as usize).map(move |i| (i, saturation_frame(s - i as f32)))
}

pub fn food_icons(from: i32, to: i32) -> impl Iterator<Item = (usize, bool)> {
    (from / 2..(to + 1) / 2).map(move |i| (i as usize, i * 2 + 1 == to))
}

pub fn heart_icons(from: f32, to: f32) -> impl Iterator<Item = (usize, bool)> {
    let start = (from.ceil() / 2.0).floor() as i32;
    let end = (to.ceil() / 2.0).ceil() as i32;
    let whole = to.ceil() as i32;
    (start..end).map(move |i| (i as usize, i * 2 + 1 == whole))
}

pub fn approach(alpha: f32, target: f32, dt_ms: f32) -> f32 {
    let step = dt_ms / FADE_MS;
    if alpha < target { (alpha + step).min(target) } else { (alpha - step).max(target) }
}

pub fn brightness(_animation: Animation, _present: bool, alpha: f32, _now_ms: u128) -> f32 {
    alpha
}

pub fn fade(argb: u32, alpha: f32) -> u32 {
    let a = ((argb >> 24) as f32 * alpha) as u32;
    (a << 24) | (argb & 0x00FF_FFFF)
}

pub fn dim(argb: u32, factor: f32) -> u32 {
    let scale = |c: u32| ((c as f32) * factor) as u32;
    let r = scale((argb >> 16) & 0xFF);
    let g = scale((argb >> 8) & 0xFF);
    let b = scale(argb & 0xFF);
    (argb & 0xFF00_0000) | (r << 16) | (g << 8) | b
}

pub fn regeneration_heal(duration: i32, amplifier: i32) -> f32 {
    (duration / (50 >> (amplifier & 31)).max(1)) as f32
}

pub fn estimated_heal(mut food: i32, mut saturation: f32, mut exhaustion: f32, natural: bool) -> f32 {
    if !natural || !exhaustion.is_finite() || !saturation.is_finite() { return 0.0; }
    let mut health = 0.0;
    while food >= 18 {
        while exhaustion > MAX_EXHAUSTION {
            exhaustion -= MAX_EXHAUSTION;
            if saturation > 0.0 { saturation = (saturation - 1.0).max(0.0); }
            else { food -= 1; }
        }
        if food >= 20 && saturation > f32::MIN_POSITIVE {
            let limited = saturation.min(REGEN_EXHAUSTION);
            let until = MAX_EXHAUSTION.next_up() - exhaustion;
            let iterations = ((until / limited).ceil() as i32).max(1) as f32;
            health += limited / REGEN_EXHAUSTION * iterations;
            exhaustion += limited * iterations;
        } else if food >= 18 { health += 1.0; exhaustion += REGEN_EXHAUSTION; }
    }
    health
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options { pub saturation: bool, pub exhaustion: bool, pub preview: bool, pub animation: Animation }

pub const KEYS: [&str; 4] = ["numbers", "bars", "preview", "animation"];

impl Default for Options {
    fn default() -> Self {
        Self { saturation: true, exhaustion: true, preview: true, animation: Animation }
    }
}

impl Options {
    pub fn from_settings(get: impl Fn(&str) -> Option<String>) -> Self {
        let on = |key: &str| !matches!(get(key).as_deref(), Some("off"));
        Self {
            saturation: on(KEYS[0]),
            exhaustion: on(KEYS[1]),
            preview: on(KEYS[2]),
            animation: Animation::for_code(get(KEYS[3]).as_deref().unwrap_or("")),
        }
    }
    pub fn get(&self, index: usize) -> bool { match index { 0 => self.saturation, 1 => self.exhaustion, _ => self.preview } }
}

pub fn flag_text(on: bool) -> &'static str { if on { "on" } else { "off" } }
pub fn labels(options: Options) -> Vec<String> {
    let names = ["Saturation icons", "Exhaustion strip", "Held food preview"];
    let mut out: Vec<String> = names.iter().enumerate()
        .map(|(i, name)| format!("{name}: {}", flag_text(options.get(i))))
        .collect();
    out.push(format!("Animation: {}", options.animation.name()));
    out
}

pub const SATURATION: [&[&str]; 4] = [
    &[".........",".........",".........",".........","......a..","......a..",".....b.aa","......b.a","......bb."],
    &["...c.....","....d....",".....a...","......a..","......a..","......a..","....bb.aa","......b.a","......bb."],
    &["..cc.....","....d....",".....a...","......a..","......a..","..b...a..","...bbb.aa","......b.a","......bb."],
    &["..cc.....",".d..d....","a....a...","a.....a..",".b....a..","..b...a..","...bbb.aa","......b.a","......bb."],
];
pub const HEART: &[&str] = &["..ee.ee..",".effeffe.","efcggggfe","eggggggge","ehggggghe",".ehggghe.","..ehghe..","...eie...","....e...."];
pub const FOOD: &[&str] = &["..ee.....",".efhe....","efcfde...","ehfdbde..",".ejbbbe..","..ejbbe..","...eeecee","......ece","......ee."];
pub const PALETTE: [u32; 10] = [0xFFC2A100,0xFF9F8609,0xFFE9D262,0xFFDDC241,0xFF0A0A0A,0xFFE01700,0xFFFB1900,0xFFAB1200,0xFF9B1100,0xFF282828];
pub fn color(ch: u8) -> u32 { PALETTE[usize::from(ch - b'a')] }

// ---- Game integration functions (called by horizon-client/src/game.rs) ----

pub fn appleskin_bar(game: &Game, batch: &mut HudBatch) {
    if game.ui.hide_gui || !game.native_on(ID) || !game.native_playing() || game.creative
        || matches!(game.mode, horizon_client::command::args::GameMode::Spectator)
    {
        return;
    }
    let Some(h) = game.native_hunger() else { return; };
    let opts = game.appleskin_options();
    let (right, _, top) = anchors(batch);
    let shown_exhaustion = exhaustion_shown(h.exhaustion_visible, h.exhaustion);

    if opts.exhaustion {
        if let Some(e) = shown_exhaustion {
            let width = strip_width(e);
            let first = STRIP_WIDTH - width;
            for col in first..STRIP_WIDTH {
                let x = right - width as f32 + (col - first) as f32;
                for y in 0..STRIP_HEIGHT {
                    if (col + y) % 2 == 1 {
                        game.native_fill(batch, [x, top + y as f32, 1.0, 1.0], STRIP_COLOR);
                    }
                }
            }
        }
    }

    if opts.saturation {
        for (i, frame) in saturation_icons(h.saturation) {
            let x = right - ICON - ICON_STEP * i as f32;
            appleskin_sprite(game, batch, x, top, SATURATION[frame], false, (1.0, 1.0));
        }
    }

    let current = match h.held {
        Some((nutrition, added)) if opts.preview => {
            let eaten = eaten(h.food, h.saturation, nutrition, added);
            let allowed = h.food < 18 && h.health > 0.0 && h.health < MAX_HEALTH && !h.peaceful && !h.regeneration_blocked;
            let heal = if allowed {
                estimated_heal(eaten.food, eaten.saturation, shown_exhaustion.unwrap_or(0.0), h.natural_regeneration)
                    + h.held_regeneration.map_or(0.0, |(d, a)| regeneration_heal(d, a))
            } else { 0.0 };
            Some(Shown { food: h.food, saturation: h.saturation, eaten, health: h.health, heal })
        }
        _ => None,
    };

    let now = wall_millis();
    let (alpha, shown) = advance(current, now);
    let level = brightness(opts.animation, current.is_some(), alpha, now);
    if let Some(s) = shown.filter(|_| level > 0.0) {
        appleskin_preview(game, batch, s, level);
    }
}

pub fn appleskin_settings(game: &Game) -> Vec<String> {
    labels(game.appleskin_options())
}

pub fn appleskin_settings_click(game: &mut Game, button: usize) {
    let options = game.appleskin_options();
    if button == 3 {
        game.native_set_setting(ID, KEYS[3], options.animation.next().code());
        return;
    }
    let Some(key) = KEYS.get(button) else { return; };
    let on = options.get(button);
    game.native_set_setting(ID, key, flag_text(!on));
}

pub fn appleskin_hud(game: &Game, layer: &str, batch: &mut HudBatch) {
    if layer == "minecraft:player_health" {
        appleskin_bar(game, batch);
    }
}

fn anchors(batch: &HudBatch) -> (f32, f32, f32) {
    let w = batch.width as f32;
    (w / 2.0 + FOOD_RIGHT, w / 2.0 - FOOD_RIGHT, batch.height as f32 - FOOD_ROW_BOTTOM)
}

fn wall_millis() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn advance(current: Option<Shown>, now: u128) -> (f32, Option<Shown>) {
    static mut FADE_ALPHA: f32 = 0.0;
    static mut FADE_LAST: u128 = 0;
    static mut FADE_SHOWN: Option<Shown> = None;
    let fade = unsafe { &mut (FADE_ALPHA, FADE_LAST, FADE_SHOWN) };
    let dt = if fade.1 == 0 { 0.0 } else { now.saturating_sub(fade.1).min(100) as f32 };
    fade.1 = now;
    fade.0 = approach(fade.0, if current.is_some() { 1.0 } else { 0.0 }, dt);
    if let Some(s) = current { fade.2 = Some(s); } else if fade.0 <= 0.0 { fade.2 = None; }
    (fade.0, fade.2)
}

#[derive(Clone, Copy, Debug)]
struct Shown { food: i32, saturation: f32, eaten: Eaten, health: f32, heal: f32 }

fn appleskin_sprite(game: &Game, batch: &mut HudBatch, x: f32, y: f32, grid: &[&str], half: bool, look: (f32, f32)) {
    let (dim, alpha) = look;
    let cols = if half { ICON_HALF_COLS } else { ICON as usize };
    for (row, line) in grid.iter().enumerate() {
        let bytes = line.as_bytes();
        let mut col = 0;
        while col < cols {
            let ch = bytes[col];
            let start = col;
            while col < cols && bytes[col] == ch { col += 1; }
            if ch != b'.' {
                let argb = fade(dim(color(ch), dim), alpha);
                let rect = [x + start as f32, y + row as f32, (col - start) as f32, 1.0];
                game.native_fill(batch, rect, argb);
            }
        }
    }
}

fn appleskin_preview(game: &Game, batch: &mut HudBatch, s: Shown, level: f32) {
    let (right, _, top) = anchors(batch);
    let look = (PREVIEW_DIM, level);
    let food: Vec<(usize, bool)> = food_icons(s.food, s.eaten.food);
    for &(i, half) in &food {
        let x = right - ICON - ICON_STEP * i as f32;
        appleskin_sprite(game, batch, x, top, FOOD, half, look);
    }
    let from = saturation_gain_start(s.saturation);
    for (i, frame) in saturation_icons(s.eaten.saturation) {
        if i < from || food.iter().any(|&(j, _)| j == i) { continue; }
        let x = right - ICON - ICON_STEP * i as f32;
        appleskin_sprite(game, batch, x, top, SATURATION[frame], false, look);
    }
    if s.health > 0.0 && s.health < MAX_HEALTH {
        let faint = (PREVIEW_DIM, level * CEILING_ALPHA);
        for (i, half) in heart_icons(s.health, MAX_HEALTH) {
            let x = left_for_model() + ICON_STEP * i as f32;
            appleskin_sprite(game, batch, x, top, HEART, half, faint);
        }
    }
    if s.heal > 0.0 {
        let modified = (s.health + s.heal).min(MAX_HEALTH);
        for (i, half) in heart_icons(s.health, modified) {
            let x = left_for_model() + ICON_STEP * i as f32;
            appleskin_sprite(game, batch, x, top, HEART, half, look);
        }
    }
}

fn left_for_model() -> f32 { 0.0 }