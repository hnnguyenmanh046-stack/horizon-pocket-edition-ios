// Hook helper: native_screen_render_pre
fn reanimated_pre(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    crate::game::official_reanimated::pre(game, batch.vertices.len(), screen.id);
}
