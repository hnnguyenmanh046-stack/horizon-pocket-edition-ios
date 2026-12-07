// The world field of view: the player's level with a kick from speed
// (a sprint widens the view) and eased toward it. None keeps the game's.
fn movescam_fov(game: &crate::game::Game<'_>, degrees: &mut f32) {
    use crate::game::moves_cam as m;
    if let Some(v) = m::fov_setting(game) {
        let target = v + 14.0 * m::speed_norm();
        *degrees = m::smooth_fov(target);
    }
}
