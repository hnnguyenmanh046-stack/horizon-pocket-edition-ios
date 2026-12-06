// A click on the settings page moves the button's setting to its next value.
fn movescam_click(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    button: usize,
) {
    if mod_id != crate::game::moves_cam::ID {
        return;
    }
    crate::game::moves_cam::click(game, button);
}
