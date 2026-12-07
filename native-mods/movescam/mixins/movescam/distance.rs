// The third-person camera distance: the player's level, pulled back a
// little by speed and eased toward it, so changing levels and moving glide
// instead of jump. None keeps the game's.
fn movescam_distance(game: &crate::game::Game<'_>, distance: &mut f32) {
    use crate::game::moves_cam as m;
    if let Some(v) = m::distance_setting(game) {
        let target = v + 2.0 * m::speed_norm();
        *distance = m::smooth_distance(target);
    }
}
