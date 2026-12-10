// The mod's row in Options > Mods.
fn reglass_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::official_reglass::list(mods);
}
