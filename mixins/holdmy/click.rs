// A click on the settings page: the button's setting moves to its next value.
fn holdmy_click(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    button: usize,
) {
    if mod_id != crate::game::holdmy_hands::ID {
        return;
    }
    crate::game::holdmy_hands::click(game, button);
}
