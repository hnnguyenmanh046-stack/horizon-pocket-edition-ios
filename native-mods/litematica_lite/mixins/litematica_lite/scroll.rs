// The wheel turned over the open screen: the menu scrolls the window under the pointer.
fn litematica_lite_scroll(
    game: &crate::game::Game<'_>,
    screen: &crate::game::native_hooks::NativeScreenView<'_>,
    scroll: [f64; 2],
    canceled: &mut bool,
) -> std::ops::ControlFlow<()> {
    crate::game::litematica_lite_menu::mouse_scrolled(game, screen, scroll, canceled);
    std::ops::ControlFlow::Continue(())
}
