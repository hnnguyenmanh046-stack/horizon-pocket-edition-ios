// The mod's row in Options > Mods.
fn wakes_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_wakes::list(mods);
}
