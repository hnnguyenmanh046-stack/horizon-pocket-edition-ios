// The mod's row in Options > Mods.
fn wavify_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_wavify::list(mods);
}
