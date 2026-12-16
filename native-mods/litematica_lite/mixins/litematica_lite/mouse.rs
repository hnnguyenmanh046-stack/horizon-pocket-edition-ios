// A mouse button went down over the open screen: the menu takes it when it is its own.
fn litematica_lite_mouse(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    button: i32,
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::litematica_lite_menu::mouse_pressed(game, screen, button, canceled);
    std::ops::ControlFlow::Continue(())
}
