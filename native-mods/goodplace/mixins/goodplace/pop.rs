// A block was placed: remember a pop for it (its animation is chosen there).
fn goodplace_place(
    game: &mut crate::game::Game<'_>,
    pos: [i32; 3],
    state: horizon_world::registry::BlockStateId,
) {
    crate::game::native_goodplace::place(game, pos, state);
}
