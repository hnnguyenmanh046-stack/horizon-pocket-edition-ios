// The mod's settings page in Options > Mods.
fn litematica_lite_page(_game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::litematica_lite as m;
    if mod_id != m::ID {
        return;
    }
    buttons.extend(m::labels());
}
