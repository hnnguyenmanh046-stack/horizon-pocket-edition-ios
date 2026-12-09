// Hook helper: native_screen_render_background
fn reglass_background(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    crate::game::official_reglass::background(game, batch, screen.rect);
}
