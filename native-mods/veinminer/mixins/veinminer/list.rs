// Vein Miner's row in Options > Mods, with its key binding.
fn veinminer_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::veinminer_switch as sw;
    mods.push(crate::game::native_hooks::NativeMod {
        id: sw::ID.into(),
        title: format!("{} {}", sw::NAME, sw::VERSION),
        description: sw::DESCRIPTION.into(),
        keys: vec![[sw::KEY.into(), sw::KEY_LABEL.into(), sw::DEFAULT_KEY.into()]],
    });
}
