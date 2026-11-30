// A press on the settings page's button turns the switch over.
fn veinminer_settings_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::veinminer_switch as sw;
    if mod_id != sw::ID || button != 0 {
        return;
    }
    let on = {
        let game = &*game;
        sw::is_on(|key| game.native_setting(sw::ID, key))
    };
    let (name, value) = sw::stored(!on);
    game.native_set_setting(sw::ID, name, value);
}
