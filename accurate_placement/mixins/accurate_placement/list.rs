// Accurate Block Placement's row in Options > Mods: the player turns it off there.
fn accurate_placement_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::accurate_placement as m;
    mods.push(crate::game::native_hooks::NativeMod {
        id: m::ID.into(),
        title: format!("Accurate Block Placement {}", m::VERSION),
        description: m::DESCRIPTION.into(),
        keys: Vec::new(),
    });
}
