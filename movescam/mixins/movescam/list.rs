// The mod's row in Options > Mods.
fn movescam_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    mods.push(crate::game::native_hooks::NativeMod {
        id: crate::game::moves_cam::ID.into(),
        title: "Moves Cam 1.1.0".into(),
        description: "The camera breathes: the distance and the FOV follow your speed smoothly, and a slow cinematic orbit while you stand still. Options > Mods > Moves Cam.".into(),
        keys: Vec::new(),
    });
}
