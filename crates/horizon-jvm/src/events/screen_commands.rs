//! Validated commands for the Java headless client's screen-input protocol.
//! Encoding alone does not dispatch JNI or connect an iOS screen. Callers must own
//! the correct live session, player identity and screen lifecycle before dispatch.

#[derive(Debug, Clone, PartialEq)]
pub enum ScreenCommand<'a> {
    Size { width: u32, height: u32 },
    Move { x: f64, y: f64 },
    Press { x: f64, y: f64, button: u8, modifiers: u8, double: bool },
    Release { x: f64, y: f64, button: u8, modifiers: u8 },
    Drag { x: f64, y: f64, dx: f64, dy: f64, button: u8, modifiers: u8 },
    Scroll { x: f64, y: f64, horizontal: f64, vertical: f64 },
    Key { scancode: u16, keycode: u16, modifiers: u8 },
    Character(char),
    Close,
    /// Opens the config factory exposed by a mod's Mod Menu entrypoint.
    /// This does not by itself open the Mod Menu mod's own list screen.
    ModConfig { mod_id: &'a str },
    /// Opens the Java bridge's Mods page (every mod with a settings screen, as buttons).
    ModsPage,
}

fn coordinate(value: f64) -> Result<f64, &'static str> {
    if value.is_finite() && value.abs() <= 32768.0 { Ok(value) } else { Err("screen coordinate out of range") }
}
fn button_and_modifiers(button: u8, modifiers: u8) -> Result<(), &'static str> {
    if button > 7 || modifiers > 63 { Err("invalid mouse button or modifiers") } else { Ok(()) }
}
/// Validate canonical hyphenated UUID syntax; identity still needs host authentication.
pub fn valid_uuid(uuid: &str) -> bool {
    let bytes = uuid.as_bytes();
    bytes.len() == 36 && bytes.iter().enumerate().all(|(i, b)| {
        if matches!(i, 8 | 13 | 18 | 23) { *b == b'-' } else { b.is_ascii_hexdigit() }
    })
}

fn valid_mod_id(id: &str) -> bool {
    // Fabric mod IDs are lowercase ASCII, at least two characters and at most 64.
    let b = id.as_bytes();
    (2..=64).contains(&b.len()) && b[0].is_ascii_lowercase()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

impl ScreenCommand<'_> {
    /// Encode exactly the keys consumed by HorizonClient.input, without unbounded strings.
    pub fn to_json(&self) -> Result<String, &'static str> {
        Ok(match *self {
            Self::Size { width, height } => {
                if width == 0 || height == 0 || width > 16384 || height > 16384 { return Err("invalid screen size"); }
                format!("{{\"kind\":\"size\",\"width\":{width},\"height\":{height}}}")
            }
            Self::Move { x, y } => { coordinate(x)?; coordinate(y)?; format!("{{\"kind\":\"move\",\"x\":{x},\"y\":{y}}}") }
            Self::Press { x, y, button, modifiers, double } => {
                coordinate(x)?; coordinate(y)?; button_and_modifiers(button, modifiers)?;
                format!("{{\"kind\":\"press\",\"x\":{x},\"y\":{y},\"button\":{button},\"mods\":{modifiers},\"double\":{double}}}")
            }
            Self::Release { x, y, button, modifiers } => {
                coordinate(x)?; coordinate(y)?; button_and_modifiers(button, modifiers)?;
                format!("{{\"kind\":\"release\",\"x\":{x},\"y\":{y},\"button\":{button},\"mods\":{modifiers}}}")
            }
            Self::Drag { x, y, dx, dy, button, modifiers } => {
                coordinate(x)?; coordinate(y)?; coordinate(dx)?; coordinate(dy)?; button_and_modifiers(button, modifiers)?;
                format!("{{\"kind\":\"drag\",\"x\":{x},\"y\":{y},\"dx\":{dx},\"dy\":{dy},\"button\":{button},\"mods\":{modifiers}}}")
            }
            Self::Scroll { x, y, horizontal, vertical } => {
                coordinate(x)?; coordinate(y)?; coordinate(horizontal)?; coordinate(vertical)?;
                format!("{{\"kind\":\"scroll\",\"x\":{x},\"y\":{y},\"h\":{horizontal},\"v\":{vertical}}}")
            }
            Self::Key { scancode, keycode, modifiers } => {
                if scancode > 1024 || keycode > 1024 || modifiers > 63 { return Err("invalid key or modifiers"); }
                format!("{{\"kind\":\"key\",\"key\":{scancode},\"keycode\":{keycode},\"mods\":{modifiers}}}")
            }
            Self::Character(c) => format!("{{\"kind\":\"char\",\"char\":{}}}", u32::from(c)),
            Self::Close => "{\"kind\":\"close\"}".into(),
            Self::ModConfig { mod_id } => {
                if !valid_mod_id(mod_id) { return Err("invalid Fabric mod id"); }
                format!("{{\"kind\":\"modconfig\",\"mod\":\"{mod_id}\"}}")
            }
            Self::ModsPage => "{\"kind\":\"mods\"}".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn config_factory_uses_the_expected_command() {
        assert_eq!(ScreenCommand::ModConfig { mod_id: "modmenu" }.to_json().unwrap(), "{\"kind\":\"modconfig\",\"mod\":\"modmenu\"}");
        assert_eq!(ScreenCommand::ModsPage.to_json().unwrap(), "{\"kind\":\"mods\"}");
        for id in ["", "a", "Bad", "a\"b", "ab\\c", "ábc", "_mod"] { assert!(ScreenCommand::ModConfig { mod_id: id }.to_json().is_err()); }
    }
    #[test] fn size_is_bounded() {
        assert!(ScreenCommand::Size { width: 0, height: 10 }.to_json().is_err());
        assert!(ScreenCommand::Size { width: 16385, height: 10 }.to_json().is_err());
        assert_eq!(ScreenCommand::Size { width: 320, height: 240 }.to_json().unwrap(), "{\"kind\":\"size\",\"width\":320,\"height\":240}");
    }
    #[test] fn press_and_release_preserve_java_fields() {
        assert_eq!(ScreenCommand::Press { x: 10.5, y: 20.0, button: 0, modifiers: 1, double: true }.to_json().unwrap(), "{\"kind\":\"press\",\"x\":10.5,\"y\":20,\"button\":0,\"mods\":1,\"double\":true}");
        assert!(ScreenCommand::Release { x: 0.0, y: 0.0, button: 8, modifiers: 0 }.to_json().is_err());
    }
    #[test] fn nonfinite_and_oversized_coordinates_are_rejected() {
        assert!(ScreenCommand::Move { x: f64::NAN, y: 0.0 }.to_json().is_err());
        assert!(ScreenCommand::Scroll { x: 0.0, y: 0.0, horizontal: f64::INFINITY, vertical: 0.0 }.to_json().is_err());
        assert!(ScreenCommand::Drag { x: 0.0, y: 0.0, dx: 32769.0, dy: 0.0, button: 0, modifiers: 0 }.to_json().is_err());
    }
    #[test] fn key_character_and_close_match_protocol() {
        assert_eq!(ScreenCommand::Key { scancode: 41, keycode: 256, modifiers: 0 }.to_json().unwrap(), "{\"kind\":\"key\",\"key\":41,\"keycode\":256,\"mods\":0}");
        assert_eq!(ScreenCommand::Character('é').to_json().unwrap(), "{\"kind\":\"char\",\"char\":233}");
        assert_eq!(ScreenCommand::Close.to_json().unwrap(), "{\"kind\":\"close\"}");
        assert!(ScreenCommand::Key { scancode: 41, keycode: 256, modifiers: 64 }.to_json().is_err());
    }
}
