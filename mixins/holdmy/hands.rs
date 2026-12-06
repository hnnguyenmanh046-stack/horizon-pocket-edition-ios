// Hold My Hands' identity and its settings' logic. The resized-hand
// renderer returns in a later version; the settings already work here.
pub const ID: &str = "holdmy";

pub struct Settings {
    pub enabled: bool,
    pub arm_length: f32,
    pub arm_size: f32,
    pub item_size: f32,
}

fn num(game: &crate::game::Game<'_>, key: &str, default: f32) -> f32 {
    game.native_setting(ID, key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(default)
}

pub fn settings(game: &crate::game::Game<'_>) -> Settings {
    let enabled = game
        .native_setting(ID, "enabled")
        .map_or(true, |v| v.trim() != "off");
    Settings {
        enabled,
        arm_length: num(game, "arm_length", 1.0).clamp(0.6, 1.6),
        arm_size: num(game, "arm_size", 1.0).clamp(0.6, 1.6),
        item_size: num(game, "item_size", 1.0).clamp(0.5, 2.0),
    }
}

// The settings page's buttons, each naming its value.
pub fn page(game: &crate::game::Game<'_>) -> Vec<String> {
    let s = settings(game);
    let pct = |v: f32| format!("{}%", (v * 100.0).round() as i32);
    vec![
        format!("Hold My Hands: {}", if s.enabled { "On" } else { "Off" }),
        format!("Arm length: {}", pct(s.arm_length)),
        format!("Arm thickness: {}", pct(s.arm_size)),
        format!("Held item size: {}", pct(s.item_size)),
    ]
}

// A click moves the button's setting to its next value.
pub fn click(game: &mut crate::game::Game<'_>, button: usize) {
    match button {
        0 => {
            let on = game
                .native_setting(ID, "enabled")
                .map_or(true, |v| v.trim() != "off");
            game.native_set_setting(ID, "enabled", if on { "off" } else { "on" });
        }
        1..=3 => {
            let (key, min, max) = match button {
                1 => ("arm_length", 0.6, 1.6),
                2 => ("arm_size", 0.6, 1.6),
                _ => ("item_size", 0.5, 2.0),
            };
            let cur = num(game, key, 1.0);
            let next = if cur >= max - 0.01 { min } else { cur + 0.1 };
            game.native_set_setting(ID, key, &format!("{next:.2}"));
        }
        _ => {}
    }
}
