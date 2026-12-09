// The mod's row in Options > Mods.
fn reanimated_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_reanimated::list(mods);
}
