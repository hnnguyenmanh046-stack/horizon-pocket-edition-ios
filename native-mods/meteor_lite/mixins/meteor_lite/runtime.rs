// Meteor Lite: a small set of Meteor Client's screen and convenience modules,
// each switched on or off from Options > Mods or with `/meteor <module>`.
// Nothing here plays for the player or changes what other players can see.
// This file is both the mod's library (its tests) and the module the bundle
// adds to the game.

/// The mod's id: its settings and its row in Options > Mods.
pub const ID: &str = "meteor_lite";
pub const NAME: &str = "Meteor Lite";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str =
    "Meteor-style HUD and convenience modules. /meteor lists them, /meteor <module> switches one.";
pub const INK: u32 = 0xFFFF_FFFF;
pub const BACKGROUND: u32 = 0x9000_0000;

/// One module of the mod.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    /// The enabled modules, listed in the top-right corner.
    ActiveModules,
    /// Frames per second, top-left.
    Fps,
    /// Attack and use clicks in the last second, top-left.
    Cps,
    /// Click the death screen's button for the player once it can be clicked.
    AutoRespawn,
}

impl Module {
    pub const ALL: [Module; 4] = [
        Module::ActiveModules,
        Module::Fps,
        Module::Cps,
        Module::AutoRespawn,
    ];
    /// The name used in settings and in `/meteor <name>`.
    pub const fn key(self) -> &'static str {
        match self {
            Module::ActiveModules => "active-modules",
            Module::Fps => "fps",
            Module::Cps => "cps",
            Module::AutoRespawn => "auto-respawn",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Module::ActiveModules => "Active modules",
            Module::Fps => "FPS",
            Module::Cps => "CPS",
            Module::AutoRespawn => "Auto respawn",
        }
    }
    const fn default_on(self) -> bool {
        matches!(self, Module::ActiveModules | Module::Fps)
    }
    pub fn parse(name: &str) -> Option<Module> {
        let name = name.trim().to_ascii_lowercase().replace('_', "-");
        Module::ALL.into_iter().find(|m| m.key() == name)
    }
}

/// Whether `module` is on, given the stored value of its key.
pub fn is_on(module: Module, get: impl Fn(&str) -> Option<String>) -> bool {
    match get(module.key()).as_deref().map(str::trim) {
        Some("true") => true,
        Some("false") => false,
        _ => module.default_on(),
    }
}

pub fn stored(on: bool) -> &'static str {
    if on { "true" } else { "false" }
}

/// The settings page's buttons, one per module, in `Module::ALL`'s order.
pub fn labels(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    Module::ALL
        .into_iter()
        .map(|m| format!("{}: {}", m.label(), if is_on(m, &get) { "ON" } else { "OFF" }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_value_overrides_the_default() {
        let none = |_: &str| None;
        assert!(is_on(Module::Fps, none));
        assert!(!is_on(Module::AutoRespawn, none));
        assert!(!is_on(Module::Fps, |_| Some("false".into())));
        assert!(is_on(Module::AutoRespawn, |_| Some("true".into())));
    }

    #[test]
    fn names_parse_with_dashes_or_underscores() {
        assert_eq!(Module::parse("Auto_Respawn"), Some(Module::AutoRespawn));
        assert_eq!(Module::parse("nope"), None);
    }
}
