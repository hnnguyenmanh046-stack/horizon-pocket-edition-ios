// The open screen has drawn itself: the main menu, when it is the mod's own screen that is open.
fn litematica_lite_screen(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
) {
    crate::game::litematica_lite_menu::screen(game, batch, screen);
}
