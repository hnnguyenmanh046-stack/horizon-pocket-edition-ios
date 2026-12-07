// Good Place's row in Options > Mods: the player turns it off there.
fn goodplace_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::native_goodplace::listed_mod(mods);
}
