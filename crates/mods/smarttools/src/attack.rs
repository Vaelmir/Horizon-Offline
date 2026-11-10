fn smarttools_attack_entity(
    game: &mut crate::game::Game<'_>,
    attacker: &str,
    _target: u32,
) -> bool {
    use crate::game::smarttools as m;

    if !game.native_on(m::ID) {
        return false;
    }

    m::with_state(attacker, |state| {
        state.in_combat = true;
        state.combat_cooldown = m::COMBAT_TIMEOUT_TICKS;

        let inv = game.native_inventory(attacker, "Player");
        let Some(slots) = inv else { return };

        let current = state.selected_slot.clamp(0, 8) as usize;

        if let Some(stack) = slots.get(current).and_then(|s| s.as_ref()) {
            if m::is_sword(&stack.id)
                && m::is_safe_to_use_damage(m::stack_damage(stack), m::stack_max_damage(stack))
            {
                return;
            }
        }

        if let Some(sword_slot) = m::find_best_sword(&slots) {
            if sword_slot != current {
                state.previous_slot = current as i32;
                state.swapped_slot = sword_slot as i32;
                state.is_swapped = true;
                state.selected_slot = sword_slot as i32;
                m::equip_slot(game, attacker, sword_slot as i32);
            }
        }
    });

    false
}
