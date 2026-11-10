fn smarttools_block_damage_abort(
    game: &mut crate::game::Game<'_>,
    player: &str,
    _name: &str,
    _pos: [i32; 3],
) -> bool {
    use crate::game::smarttools as m;

    if !game.native_on(m::ID) {
        return false;
    }

    m::with_state(player, |state| {
        if state.is_mining && state.is_swapped && state.previous_slot != -1 {
            m::equip_slot(game, player, state.previous_slot);
            state.selected_slot = state.previous_slot.clamp(0, 8);
        }
        state.is_mining = false;
        state.mining_tick = 0;
        state.swapped_slot = -1;
        state.previous_slot = -1;
        state.is_swapped = false;
        state.selected_slot = 0;
    });

    false
}
