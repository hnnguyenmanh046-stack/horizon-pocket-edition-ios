// The key binding turns the switch over in the world, and says what it is now.
fn veinminer_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    use crate::game::veinminer_switch as sw;
    if !pressed || !game.native_on(sw::ID) || !game.native_playing() {
        return;
    }
    if key != game.native_mod_key(sw::ID, sw::KEY, sw::DEFAULT_KEY) || sw::repeated() {
        return;
    }
    let on = {
        let game = &*game;
        sw::is_on(|name| game.native_setting(sw::ID, name))
    };
    let (name, value) = sw::stored(!on);
    game.native_set_setting(sw::ID, name, value);
    game.native_chat(&sw::said(!on));
}
