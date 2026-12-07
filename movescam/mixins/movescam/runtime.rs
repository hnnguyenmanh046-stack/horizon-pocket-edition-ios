// Moves Cam's identity and its settings' logic: the third-person camera's
// distance, the world's field of view and the idle orbit, from Options > Mods.
// 1.1.0 adds the cinematic layer: the camera orbits the player while they
// stand still, the distance and the FOV follow the speed smoothly.
pub const ID: &str = "movescam";

const DISTANCES: [f32; 6] = [4.0, 6.0, 8.0, 12.0, 16.0, 24.0];
const FOVS: [f32; 7] = [50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0];

// The orbit's pace, radians per second of stillness (about 7 degrees: a
// full circle takes ~51 s), and how far the camera eases in.
pub const ORBIT_RATE: f32 = 7.0_f32.to_radians();
// Above this speed (blocks per second) the player counts as moving.
pub const MOVE_SPEED: f32 = 0.6;

use std::time::Instant;

/// What the pose hook measured and what the smoothings hold, all on the
/// render thread (the camera hooks run there, one frame at a time).
pub struct Track {
    /// The last frame's (time, eye position).
    pub last: Option<(Instant, [f64; 3])>,
    /// The player's horizontal speed, smoothed, blocks per second.
    pub speed: f32,
    /// The accumulated orbit angle, radians.
    pub theta: f32,
    /// How much of the orbit shows, 0..1: it eases in while still and
    /// eases out over movement.
    pub blend: f32,
    /// The smoothed distance and FOV: their last (time, value).
    pub distance: Option<(Instant, f32)>,
    pub fov: Option<(Instant, f32)>,
}

thread_local! {
    pub static TRACK: std::cell::RefCell<Track> = const {
        std::cell::RefCell::new(Track {
            last: None,
            speed: 0.0,
            theta: 0.0,
            blend: 0.0,
            distance: None,
            fov: None,
        })
    };
}

pub fn on(game: &crate::game::Game<'_>) -> bool {
    game.native_setting(ID, "enabled")
        .map_or(true, |v| v.trim() != "off")
}

// The idle orbit, on unless the player turned it off.
pub fn orbit_on(game: &crate::game::Game<'_>) -> bool {
    game.native_setting(ID, "orbit")
        .map_or(true, |v| v.trim() != "off")
}

// The distance the player set, "off" meaning the game's own.
pub fn distance_setting(game: &crate::game::Game<'_>) -> Option<f32> {
    if !on(game) {
        return None;
    }
    game.native_setting(ID, "distance")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && (0.0..=1024.0).contains(v))
}

// The field of view the player set, "off" meaning the game's own.
pub fn fov_setting(game: &crate::game::Game<'_>) -> Option<f32> {
    if !on(game) {
        return None;
    }
    game.native_setting(ID, "fov")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && (1.0..=179.0).contains(v))
}

// The player's eye point, the orbit's anchor: the same the game's own
// `eye_position` gives.
pub fn eye(game: &crate::game::Game<'_>) -> Option<[f64; 3]> {
    let p = game.player.as_ref()?;
    Some([
        p.position.x,
        p.position.y + f64::from(p.dimensions.eye_height),
        p.position.z,
    ])
}

// One camera frame: measure the player's speed, ease the orbit's blend and
// turn its angle. Called from the camera_pose helper, before it applies.
pub fn update(game: &crate::game::Game<'_>) {
    let Some(eye) = eye(game) else {
        TRACK.with(|t| {
            let mut t = t.borrow_mut();
            t.last = None;
            t.speed = 0.0;
            t.blend = 0.0;
        });
        return;
    };
    TRACK.with(|t| {
        let mut t = t.borrow_mut();
        let now = Instant::now();
        let dt = t
            .last
            .map_or(0.05, |(l, _)| (now - l).as_secs_f32().clamp(0.004, 0.25));
        let raw = t.last.map_or(0.0, |(_, e)| {
            let d = [eye[0] - e[0], eye[1] - e[1], eye[2] - e[2]];
            ((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / f64::from(dt)) as f32
        });
        t.speed += (raw.min(30.0) - t.speed) * 0.35;
        let moving = t.speed > MOVE_SPEED;
        t.blend = if moving {
            (t.blend - dt * 3.0).max(0.0)
        } else {
            (t.blend + dt * 0.7).min(1.0)
        };
        if !moving {
            t.theta += ORBIT_RATE * dt;
            if t.theta > std::f32::consts::TAU {
                t.theta -= std::f32::consts::TAU;
            }
        }
        t.last = Some((now, eye));
    });
}

// The player's speed against a brisk sprint, 0..1: the distance's pull-back
// and the FOV's kick ride it.
pub fn speed_norm() -> f32 {
    TRACK.with(|t| t.borrow().speed / 8.0).clamp(0.0, 1.0)
}

// The distance eased toward its target (about a quarter second behind).
pub fn smooth_distance(target: f32) -> f32 {
    TRACK.with(|t| {
        let mut t = t.borrow_mut();
        let now = Instant::now();
        let (k, cur) = match t.distance {
            Some((l, v)) => (1.0 - (-dt_since(l, now) * 9.0).exp(), v),
            None => (1.0, target),
        };
        let out = cur + (target - cur) * k;
        t.distance = Some((now, out));
        out
    })
}

// The FOV eased toward its target, a touch slower than the distance.
pub fn smooth_fov(target: f32) -> f32 {
    TRACK.with(|t| {
        let mut t = t.borrow_mut();
        let now = Instant::now();
        let (k, cur) = match t.fov {
            Some((l, v)) => (1.0 - (-dt_since(l, now) * 7.0).exp(), v),
            None => (1.0, target),
        };
        let out = cur + (target - cur) * k;
        t.fov = Some((now, out));
        out
    })
}

fn dt_since(l: Instant, now: Instant) -> f32 {
    (now - l).as_secs_f32().clamp(0.004, 0.25)
}

// The settings page's buttons, each naming its value.
pub fn page(game: &crate::game::Game<'_>) -> Vec<String> {
    let name = |v: Option<f32>, unit: &str| {
        v.map_or("Off (the game's own)".into(), |v| format!("{v}{unit}"))
    };
    let distance = game
        .native_setting(ID, "distance")
        .and_then(|v| v.trim().parse::<f32>().ok());
    let fov = game
        .native_setting(ID, "fov")
        .and_then(|v| v.trim().parse::<f32>().ok());
    vec![
        format!("Moves Cam: {}", if on(game) { "On" } else { "Off" }),
        format!("Camera distance: {}", name(distance, " blocks")),
        format!("Field of view: {}", name(fov, "°")),
        format!("Idle orbit: {}", if orbit_on(game) { "On" } else { "Off" }),
    ]
}

// A click moves the button's setting to its next value.
pub fn click(game: &mut crate::game::Game<'_>, button: usize) {
    match button {
        0 => {
            game.native_set_setting(ID, "enabled", if on(game) { "off" } else { "on" });
        }
        1 | 2 => {
            let (key, list): (&str, &[f32]) = if button == 1 {
                ("distance", &DISTANCES)
            } else {
                ("fov", &FOVS)
            };
            let current = game
                .native_setting(ID, key)
                .and_then(|v| v.trim().parse::<f32>().ok());
            // Off -> the first value -> the next -> back to Off.
            let next = match current {
                None => Some(list[0]),
                Some(v) => list
                    .iter()
                    .position(|c| (*c - v).abs() < 0.01)
                    .and_then(|i| list.get(i + 1).copied()),
            };
            game.native_set_setting(
                ID,
                key,
                &next.map_or("off".into(), |v| format!("{v:.1}")),
            );
        }
        3 => {
            game.native_set_setting(ID, "orbit", if orbit_on(game) { "off" } else { "on" });
        }
        _ => {}
    }
}
