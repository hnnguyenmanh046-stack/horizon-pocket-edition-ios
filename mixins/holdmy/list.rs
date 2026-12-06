// The mod's row in Options > Mods.
fn holdmy_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: crate::game::holdmy_hands::ID.into(),
        title: "Hold My Hands 1.0.2".into(),
        description: "Your first-person hands and held items, at the sizes you set. This build carries the settings; the resized hands return in the next one.".into(),
        keys: Vec::new(),
    });
}
