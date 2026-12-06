// The mod's settings page: on/off, the arm's length and thickness, the
// held item's size.
fn holdmy_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    if mod_id != crate::game::holdmy_hands::ID {
        return;
    }
    buttons.extend(crate::game::holdmy_hands::page(game));
}
