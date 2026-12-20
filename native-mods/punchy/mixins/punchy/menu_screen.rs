fn punchy_menu_screen(game: &crate::game::Game<'_>, batch: &mut horizon_client::hud::HudBatch, screen: &crate::game::native_hooks::NativeScreenView<'_>) {
    crate::game::punchy_menu::render(game, batch, screen);
}
