// The main menu key (M by default) opens the menu while playing and closes it while it is
// open; the pick key (P) selects the block under the crosshair. A key the player left unbound
// falls back to the default.
fn litematica_lite_key(game: &mut crate::game::Game<'_>, key: &str, pressed: bool) {
    use crate::game::litematica_lite as m;
    if !pressed || !game.native_on(m::ID) {
        return;
    }
    let bound = |name: &str, default: &str| {
        let key = game.native_mod_key(m::ID, name, default);
        if key.is_empty() || key == "key.keyboard.unknown" {
            default.to_owned()
        } else {
            key
        }
    };
    let menu_key = bound("menu", m::MENU_KEY);
    let pick_key = bound("pick", m::PICK_KEY);
    if key == menu_key {
        if game.native_mod_screen() == Some(m::ID) {
            game.native_mod_screen_close(m::ID);
        } else if game.native_playing() {
            crate::game::litematica_lite_menu::open(game);
        }
    } else if key == pick_key && game.native_playing() {
        if let Some(line) = m::pick(game) {
            game.native_chat(&line);
        }
    }
}
