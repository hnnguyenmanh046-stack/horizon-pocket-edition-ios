fn punchy_menu_mouse(game: &crate::game::Game<'_>, screen: &crate::game::native_hooks::NativeScreenView<'_>, button: i32, canceled: &mut bool) -> std::ops::ControlFlow<()> {
    crate::game::punchy_menu::press(game, screen, button, canceled);
    std::ops::ControlFlow::Continue(())
}
