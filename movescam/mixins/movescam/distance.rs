// The third-person camera distance the player set; None keeps the game's.
fn movescam_distance(game: &crate::game::Game<'_>, distance: &mut f32) {
    if let Some(v) = crate::game::moves_cam::distance_setting(game) {
        *distance = v;
    }
}
