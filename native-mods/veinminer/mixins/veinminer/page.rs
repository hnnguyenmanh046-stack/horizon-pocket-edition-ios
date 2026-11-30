// The mod's settings page: one button, the switch.
fn veinminer_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::veinminer_switch as sw;
    if mod_id != sw::ID {
        return;
    }
    let game = &*game;
    buttons.push(sw::label(sw::is_on(|key| game.native_setting(sw::ID, key))));
}
