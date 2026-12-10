// Hook helper: native_screen_render_post
fn reanimated_post(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    crate::game::official_reanimated::post(game, batch, screen.id);
}
