// Moves Cam's identity and its settings' logic: the third-person camera's
// distance and the world's field of view, from Options > Mods.
pub const ID: &str = "movescam";

const DISTANCES: [f32; 6] = [4.0, 6.0, 8.0, 12.0, 16.0, 24.0];
const FOVS: [f32; 7] = [50.0, 60.0, 70.0, 80.0, 90.0, 100.0, 110.0];

pub fn on(game: &crate::game::Game<'_>) -> bool {
    game.native_setting(ID, "enabled")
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
        _ => {}
    }
}
