// A key went down over the open screen: Escape leaves the menu's text box.
fn litematica_lite_keys(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    key: &str,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::litematica_lite_menu::key_pressed(game, screen, key, canceled);
    std::ops::ControlFlow::Continue(())
}
