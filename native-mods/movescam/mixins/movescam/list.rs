// The mod's row in Options > Mods.
fn movescam_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: crate::game::moves_cam::ID.into(),
        title: "Moves Cam 1.0.0".into(),
        description: "The third-person camera at the distance you choose, and the field of view you like. Inspired by Punchy! Moves; the orbit view and the angle offsets come in a later version. Options > Mods > Moves Cam.".into(),
        keys: Vec::new(),
    });
}
