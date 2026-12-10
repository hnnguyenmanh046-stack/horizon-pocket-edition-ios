// Hook helper: native_screen_transparent_background
fn reglass_transparent_background(
    game: &crate::game::Game<'_>,
    screen: &str,
    batch: &mut horizon_client::hud::HudBatch,
    canceled: &mut bool,
) {
    crate::game::official_reglass::transparent_background(game, canceled);
    let _ = (screen, batch);
}
