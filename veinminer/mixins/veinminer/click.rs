// A tap on the settings page: flips a switch.
fn veinminer_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::veinminer as m;
    if mod_id != m::ID || !game.native_on(m::ID) {
        return;
    }
    m::press(button);
}
