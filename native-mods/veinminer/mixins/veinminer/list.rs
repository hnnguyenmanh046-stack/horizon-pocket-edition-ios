// The mod's row in Options > Mods.
fn veinminer_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: "veinminer".into(),
        title: "Vein Miner 0.4.0".into(),
        description: "Breaking one ore or log mines the connected ones. Toggle it and the sneak gate in Options > Mods > Vein Miner; /veinminer status|toggle in chat also works.".into(),
        keys: Vec::new(),
    });
}
