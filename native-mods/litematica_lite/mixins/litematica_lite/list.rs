// The mod's row in Options > Mods.
fn litematica_lite_listed(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    use crate::game::litematica_lite as m;
    mods.push(crate::game::native_hooks::NativeMod {
        id: m::ID.into(),
        title: format!("{} {}", m::NAME, m::VERSION),
        description: m::DESCRIPTION.into(),
        keys: vec![
            ["menu".into(), format!("{} menu", m::NAME), m::MENU_KEY.into()],
            ["pick".into(), format!("{} pick block", m::NAME), m::PICK_KEY.into()],
        ],
    });
}
