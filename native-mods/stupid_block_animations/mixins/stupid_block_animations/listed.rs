// Stupid Block Animations' row in Options > Mods: the player turns it off there.
fn stupid_block_animations_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::native_stupid_block_animations as m;
    mods.push(crate::game::native_hooks::NativeMod {
        id: m::ID.into(),
        title: format!("{} {}", m::NAME, m::VERSION),
        description: m::DESCRIPTION.into(),
        keys: Vec::new(),
    });
}
