// The mod's settings page: the master switch, the distance and the FOV.
fn movescam_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    if mod_id != crate::game::moves_cam::ID {
        return;
    }
    buttons.extend(crate::game::moves_cam::page(game));
}
