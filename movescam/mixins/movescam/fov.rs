// The world field of view the player set; None keeps the game's.
fn movescam_fov(game: &crate::game::Game<'_>, degrees: &mut f32) {
    if let Some(v) = crate::game::moves_cam::fov_setting(game) {
        *degrees = v;
    }
}
