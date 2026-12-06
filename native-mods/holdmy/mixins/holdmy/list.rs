// The mod's row in Options > Mods.
fn holdmy_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: crate::game::holdmy_hands::ID.into(),
        title: "Hold My Hands 1.0.0".into(),
        description: "Your first-person hands and held items, at the sizes you set. Options > Mods > Hold My Hands to change them. Punchy and this mod are best not enabled at once.".into(),
        keys: Vec::new(),
    });
}
