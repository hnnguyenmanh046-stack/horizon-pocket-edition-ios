// Hook helper: Game::tick_particles
fn wakes_tick(game: &mut crate::game::Game<'_>) {
    crate::game::official_wakes::tick(game);
}
