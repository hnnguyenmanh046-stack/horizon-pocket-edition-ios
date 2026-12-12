// The mod's row in Options > Mods.
fn veinminer_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::veinminer::listed(mods);
}
