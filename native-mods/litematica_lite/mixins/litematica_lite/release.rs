// A mouse button went up over the open screen: a slider drag of the menu ends.
fn litematica_lite_release(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::litematica_lite_menu::mouse_released(game, screen, canceled);
    std::ops::ControlFlow::Continue(())
}
