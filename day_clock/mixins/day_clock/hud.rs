// Hook helper: native_hud
fn day_clock_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    corners: &mut horizon_client::extras_hud::Corners,
) {
    crate::game::day_clock_glue::hud(game, batch, corners);
}
