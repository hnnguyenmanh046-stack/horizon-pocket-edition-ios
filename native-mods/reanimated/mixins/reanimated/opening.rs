// Hook helper: native_screen_opening
fn reanimated_opening(new: &crate::game::native_hooks::NativeScreenView<'_>) {
    crate::game::official_reanimated::opening(new.id);
}
