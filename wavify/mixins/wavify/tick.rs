// Hook helper: Game::tick_particles
fn wavify_tick(game: &mut crate::game::Game<'_>) {
    crate::game::official_wavify::tick(game);
}
