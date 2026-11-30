// Once a tick, in every Game; only the window's draws, so only its animations are kept.
fn stupid_block_animations_tick(game: &mut crate::game::Game<'_>) {
    crate::game::native_stupid_block_animations::tick(game);
}
