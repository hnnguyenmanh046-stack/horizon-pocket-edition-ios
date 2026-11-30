// Vein Miner's on/off switch: where it is kept and how it reads. The game keeps a mod's settings
// as text by name (`native_setting`), so the switch survives closing the game. Unset means on.

pub const ID: &str = "veinminer";
pub const NAME: &str = "Vein Miner";
pub const VERSION: &str = "0.4.0";
pub const DESCRIPTION: &str = "Breaking an ore or a log breaks the whole vein. A switch turns it off.";

/// The key binding's name, label and default (rebindable in Options > Mods).
pub const KEY: &str = "toggle";
pub const KEY_LABEL: &str = "Toggle Vein Miner";
pub const DEFAULT_KEY: &str = "key.keyboard.v";

const SETTING: &str = "enabled";

/// Whether the switch is on, from what the game has stored under the mod's name.
pub fn is_on(read: impl Fn(&str) -> Option<String>) -> bool {
    read(SETTING).as_deref() != Some("false")
}

/// What to store for the switch: the setting's name and its value.
pub fn stored(on: bool) -> (&'static str, &'static str) {
    (SETTING, if on { "true" } else { "false" })
}

/// The settings page's button.
pub fn label(on: bool) -> String {
    format!("{NAME}: {}", if on { "ON" } else { "OFF" })
}

/// The chat line after a key press switched it.
pub fn said(on: bool) -> String {
    format!("{NAME} {}", if on { "on" } else { "off" })
}

/// A touch button's key reaches a mod twice per press: the second within 150 ms is the same press.
pub fn repeated() -> bool {
    thread_local! {
        static LAST: std::cell::Cell<Option<std::time::Instant>> =
            const { std::cell::Cell::new(None) };
    }
    let now = std::time::Instant::now();
    let twice = LAST.get().is_some_and(|t| now.duration_since(t) < std::time::Duration::from_millis(150));
    if !twice {
        LAST.set(Some(now));
    }
    twice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_on_until_it_is_turned_off() {
        assert!(is_on(|_| None));
        assert!(is_on(|_| Some("true".into())));
        assert!(!is_on(|_| Some("false".into())));
    }

    #[test]
    fn what_is_stored_reads_back() {
        for on in [true, false] {
            let (name, value) = stored(on);
            assert_eq!(is_on(|key| (key == name).then(|| value.to_owned())), on);
        }
    }

    #[test]
    fn the_button_says_the_state() {
        assert_eq!(label(true), "Vein Miner: ON");
        assert_eq!(label(false), "Vein Miner: OFF");
    }
}
