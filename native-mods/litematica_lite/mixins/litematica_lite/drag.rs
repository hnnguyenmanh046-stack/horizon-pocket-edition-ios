// The mouse moved with a button held over the open screen: the menu's slider follows it.
fn litematica_lite_drag(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::litematica_lite_menu::mouse_dragged(game, screen, canceled);
    std::ops::ControlFlow::Continue(())
}
