fn smarttools_player_tick(
    game: &mut crate::game::Game<'_>,
    player: &str,
    _name: &str,
) {
    use crate::game::smarttools as m;

    if !game.native_on(m::ID) {
        return;
    }

    m::with_state(player, |state| {
        if state.in_combat {
            if state.combat_cooldown > 0 {
                state.combat_cooldown -= 1;
            } else {
                if state.is_swapped && state.previous_slot != -1 {
                    m::equip_slot(game, player, state.previous_slot);
                    state.selected_slot = state.previous_slot.clamp(0, 8);
                }
                state.reset();
            }
            return;
        }

        if state.is_mining {
            if state.mining_tick > 0 {
                state.mining_tick -= 1;
            } else {
                if state.is_swapped && state.previous_slot != -1 {
                    m::equip_slot(game, player, state.previous_slot);
                    state.selected_slot = state.previous_slot.clamp(0, 8);
                }
                state.is_mining = false;
                state.mining_tick = 0;
                state.swapped_slot = -1;
                state.previous_slot = -1;
                state.is_swapped = false;
                state.selected_slot = 0;
            }
            return;
        }

        if state.is_swapped && state.previous_slot != -1 {
            m::equip_slot(game, player, state.previous_slot);
            state.selected_slot = state.previous_slot.clamp(0, 8);
            state.reset();
        }
    });
}
