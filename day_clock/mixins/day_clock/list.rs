// The mod's row in Options > Mods.
fn day_clock_list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::day_clock_glue::list(mods);
}
