fn smarttools_left_click_block(
    game: &mut crate::game::Game<'_>,
    player: &str,
    _name: &str,
    _pos: [i32; 3],
    _cancel: &mut bool,
) -> bool {
    use crate::game::smarttools as m;

    if !game.native_on(m::ID) {
        return false;
    }

    m::with_state(player, |state| {
        if state.in_combat {
            return;
        }

        let inv = game.native_inventory(player, "Player");
        let Some(slots) = inv else { return };

        let current = state.selected_slot.clamp(0, 8) as usize;

        if let Some(best) = m::find_best_tool(&slots) {
            if best != current {
                state.previous_slot = current as i32;
                state.swapped_slot = best as i32;
                state.is_swapped = true;
                state.is_mining = true;
                state.mining_tick = m::MINING_TICKS;
                state.selected_slot = best as i32;
                m::equip_slot(game, player, best as i32);
            }
        }
    });

    false
}
