// Hook helper: native_screen_render_foreground
fn reglass_foreground(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    crate::game::official_reglass::foreground(game, batch, screen.rect);
}
