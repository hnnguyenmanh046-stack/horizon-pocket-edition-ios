// The camera's pose this frame (the catalog's camera_pose hook): while the
// player stands still the picture orbits them, easing in; the moment they
// move it eases back to the game's own placement. The first-person view
// (the camera at the eye) is left to the game.
fn movescam_pose(
    game: &crate::game::Game<'_>,
    position: &mut [f64; 3],
    yaw: &mut f32,
    pitch: &mut f32,
) {
    use crate::game::moves_cam as m;
    m::update(game);
    if !m::on(game) || !m::orbit_on(game) {
        return;
    }
    m::TRACK.with(|t| {
        let t = t.borrow();
        if t.blend <= 0.001 {
            return;
        }
        let Some(eye) = m::eye(game) else {
            return;
        };
        // The offset the game placed the camera at, rotated around the eye
        // by the orbit's effective angle.
        let off = [
            position[0] - eye[0],
            position[1] - eye[1],
            position[2] - eye[2],
        ];
        let r = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
        if !r.is_finite() || r < 0.3 {
            return; // first person, or nothing to orbit around
        }
        let rot = (t.theta * t.blend) as f64;
        let (s, c) = rot.sin_cos();
        let np = [
            eye[0] + off[0] * c - off[2] * s,
            eye[1] + off[1],
            eye[2] + off[0] * s + off[2] * c,
        ];
        // Look at the eye: the picture keeps the player centred.
        let dir = [eye[0] - np[0], eye[1] - np[1], eye[2] - np[2]];
        let flat = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
        if !np.iter().all(|v| v.is_finite()) || !flat.is_finite() || flat < 1e-4 {
            return;
        }
        // Minecraft's yaw: the direction's x is -sin(yaw), z is cos(yaw);
        // pitch counts down as positive. Not finite keeps vanilla's.
        let new_yaw = (-dir[0] / flat).atan2(dir[2] / flat).to_degrees();
        let new_pitch = (-(dir[1] / r)).asin().to_degrees().clamp(-89.9, 89.9);
        if !new_yaw.is_finite() || !new_pitch.is_finite() {
            return;
        }
        *position = np;
        *yaw = new_yaw as f32;
        *pitch = new_pitch as f32;
    });
}
