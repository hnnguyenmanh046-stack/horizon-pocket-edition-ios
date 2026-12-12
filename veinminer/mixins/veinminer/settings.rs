// The mod's settings page in Options > Mods: two switches.
fn veinminer_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::veinminer as m;
    if mod_id != m::ID || !game.native_on(m::ID) {
        return;
    }
    buttons.extend(m::labels());
}
