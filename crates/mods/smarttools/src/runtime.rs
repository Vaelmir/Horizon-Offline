use std::cell::RefCell;
use std::collections::HashMap;

pub const ID: &str = "smarttools";
pub const VERSION: &str = "1.0.0";

pub const DURABILITY_SAFETY_BUFFER: i32 = 5;
pub const COMBAT_TIMEOUT_TICKS: i32 = 50;
pub const MINING_TICKS: i32 = 20;

pub struct PlayerState {
    pub previous_slot: i32,
    pub swapped_slot: i32,
    pub selected_slot: i32,
    pub is_swapped: bool,
    pub in_combat: bool,
    pub combat_cooldown: i32,
    pub prev_hurt_time: i32,
    pub is_mining: bool,
    pub mining_tick: i32,
}

impl PlayerState {
    pub fn new() -> Self {
        PlayerState {
            previous_slot: -1,
            swapped_slot: -1,
            selected_slot: 0,
            is_swapped: false,
            in_combat: false,
            combat_cooldown: 0,
            prev_hurt_time: 0,
            is_mining: false,
            mining_tick: 0,
        }
    }

    pub fn reset(&mut self) {
        self.previous_slot = -1;
        self.swapped_slot = -1;
        self.selected_slot = 0;
        self.is_swapped = false;
        self.in_combat = false;
        self.combat_cooldown = 0;
        self.prev_hurt_time = 0;
        self.is_mining = false;
        self.mining_tick = 0;
    }
}

thread_local! {
    static PLAYER_STATES: RefCell<HashMap<String, PlayerState>> =
        RefCell::new(HashMap::new());
}

pub fn with_state<F, R>(uuid: &str, f: F) -> R
where
    F: FnOnce(&mut PlayerState) -> R,
{
    PLAYER_STATES.with(|states| {
        let mut states = states.borrow_mut();
        let state = states.entry(uuid.to_string()).or_insert_with(PlayerState::new);
        f(state)
    })
}

pub fn reset_state(uuid: &str) {
    PLAYER_STATES.with(|states| {
        let mut states = states.borrow_mut();
        if let Some(state) = states.get_mut(uuid) {
            state.reset();
        }
    })
}

pub fn is_sword(item_id: &str) -> bool {
    item_id.ends_with("_sword")
}

pub fn sword_tier_score(item_id: &str) -> i32 {
    let material = item_id.trim_end_matches("_sword");
    match material {
        "minecraft:netherite" => 2031,
        "minecraft:diamond" => 1561,
        "minecraft:iron" => 251,
        "minecraft:stone" => 132,
        "minecraft:golden" => 33,
        "minecraft:wooden" => 60,
        _ => 0,
    }
}

pub fn parse_i32(snbt: &str, key: &str) -> i32 {
    let pattern = format!("{key}:");
    if let Some(start) = snbt.find(&pattern) {
        let after = &snbt[start + key.len() + 1..];
        let end = after
            .find(',')
            .unwrap_or_else(|| after.find('}').unwrap_or(after.len()));
        after[..end].trim().parse::<i32>().unwrap_or(0)
    } else {
        0
    }
}

pub fn is_safe_to_use_damage(damage: i32, max_damage: i32) -> bool {
    if max_damage == 0 {
        return true;
    }
    (max_damage - damage) > DURABILITY_SAFETY_BUFFER
}

pub fn tool_speed_score(item_id: &str) -> f32 {
    if let Some(m) = item_id.strip_suffix("pickaxe") {
        return match m {
            "minecraft:netherite_" => 9.0,
            "minecraft:diamond_" => 7.0,
            "minecraft:iron_" => 5.0,
            "minecraft:stone_" => 3.0,
            "minecraft:golden_" => 2.0,
            "minecraft:wooden_" => 1.0,
            _ => 0.0,
        };
    }
    if let Some(m) = item_id.strip_suffix("axe") {
        return match m {
            "minecraft:netherite_" => 7.0,
            "minecraft:diamond_" => 6.0,
            "minecraft:iron_" => 4.0,
            "minecraft:stone_" => 2.0,
            "minecraft:golden_" => 1.5,
            "minecraft:wooden_" => 1.0,
            _ => 0.0,
        };
    }
    if let Some(m) = item_id.strip_suffix("shovel") {
        return match m {
            "minecraft:netherite_" => 6.0,
            "minecraft:diamond_" => 5.0,
            "minecraft:iron_" => 4.0,
            "minecraft:stone_" => 2.0,
            "minecraft:golden_" => 1.5,
            "minecraft:wooden_" => 1.0,
            _ => 0.0,
        };
    }
    match item_id {
        "minecraft:pickaxe" => 4.0,
        "minecraft:axe" => 3.0,
        "minecraft:shovel" => 2.0,
        "minecraft:hoe" => 1.0,
        _ => 0.0,
    }
}

pub fn stack_damage(stack: &crate::game::ItemStack) -> i32 {
    parse_i32(&stack.components.to_string(), "minecraft:damage")
}

pub fn stack_max_damage(stack: &crate::game::ItemStack) -> i32 {
    parse_i32(&stack.components.to_string(), "minecraft:max_damage")
}

pub fn find_best_sword(slots: &[Option<crate::game::ItemStack>]) -> Option<usize> {
    let mut best_slot: Option<usize> = None;
    let mut highest_tier: i32 = -1;

    for (i, slot) in slots.iter().enumerate().take(9) {
        let Some(stack) = slot else { continue };
        if !is_sword(&stack.id) {
            continue;
        }
        let damage = stack_damage(stack);
        let max_damage = stack_max_damage(stack);
        if !is_safe_to_use_damage(damage, max_damage) {
            continue;
        }
        let tier = sword_tier_score(&stack.id);
        if tier > highest_tier {
            highest_tier = tier;
            best_slot = Some(i);
        }
    }

    best_slot
}

pub fn find_best_tool(slots: &[Option<crate::game::ItemStack>]) -> Option<usize> {
    let mut best_slot: Option<usize> = None;
    let mut highest_speed: f32 = 0.0;

    for (i, slot) in slots.iter().enumerate().take(9) {
        let Some(stack) = slot else { continue };
        let damage = stack_damage(stack);
        let max_damage = stack_max_damage(stack);
        if !is_safe_to_use_damage(damage, max_damage) {
            continue;
        }
        let speed = tool_speed_score(&stack.id);
        if speed > highest_speed {
            highest_speed = speed;
            best_slot = Some(i);
        }
    }

    best_slot
}

pub fn equip_slot(
    game: &mut crate::game::Game<'_>,
    uuid: &str,
    slot: i32,
) {
    let inv = game.native_inventory(uuid, "Player");
    let Some(mut slots) = inv else { return };
    if slot < 0 || slot as usize >= slots.len() {
        return;
    }
    while slots.len() < 41 {
        slots.push(None);
    }
    slots.truncate(41);
    let _ = game.native_set_inventory(uuid, "Player", slots, slot);
}
