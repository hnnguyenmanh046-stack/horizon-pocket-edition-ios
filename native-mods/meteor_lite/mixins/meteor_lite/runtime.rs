// Meteor Lite: a small set of Meteor Client's modules for your own worlds, each
// switched on or off from Options > Mods or with `/meteor <module>`.
// Fly, Speed, No fall and Noclip change only the local player's body; they are
// meant for single-player and LAN worlds you own. A server that checks movement
// will pull you back.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const ID: &str = "meteor_lite";
pub const NAME: &str = "Meteor Lite";
pub const VERSION: &str = "0.2.0";
pub const DESCRIPTION: &str =
    "Fly, speed, no fall, noclip, ore ESP and HUD modules. /meteor lists them, /meteor <module> switches one.";
pub const INK: u32 = 0xFFFF_FFFF;
pub const BACKGROUND: u32 = 0x9000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    ActiveModules,
    Fps,
    Cps,
    Coords,
    AutoRespawn,
    Fly,
    Speed,
    NoFall,
    Noclip,
    OreEsp,
}

impl Module {
    pub const ALL: [Module; 10] = [
        Module::ActiveModules,
        Module::Fps,
        Module::Cps,
        Module::Coords,
        Module::AutoRespawn,
        Module::Fly,
        Module::Speed,
        Module::NoFall,
        Module::Noclip,
        Module::OreEsp,
    ];
    pub const fn key(self) -> &'static str {
        match self {
            Module::ActiveModules => "active-modules",
            Module::Fps => "fps",
            Module::Cps => "cps",
            Module::Coords => "coords",
            Module::AutoRespawn => "auto-respawn",
            Module::Fly => "fly",
            Module::Speed => "speed-boost",
            Module::NoFall => "no-fall",
            Module::Noclip => "noclip",
            Module::OreEsp => "ore-esp",
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Module::ActiveModules => "Active modules",
            Module::Fps => "FPS",
            Module::Cps => "CPS",
            Module::Coords => "Coordinates",
            Module::AutoRespawn => "Auto respawn",
            Module::Fly => "Fly",
            Module::Speed => "Speed",
            Module::NoFall => "No fall",
            Module::Noclip => "Noclip",
            Module::OreEsp => "Ore ESP",
        }
    }
    const fn default_on(self) -> bool {
        matches!(self, Module::ActiveModules | Module::Fps)
    }
    pub fn parse(name: &str) -> Option<Module> {
        let name = name.trim().to_ascii_lowercase().replace('_', "-");
        if name == "speed" {
            return Some(Module::Speed);
        }
        Module::ALL.into_iter().find(|m| m.key() == name)
    }
}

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

pub fn labels(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    Module::ALL
        .into_iter()
        .map(|m| format!("{}: {}", m.label(), if is_on(m, &get) { "ON" } else { "OFF" }))
        .collect()
}

/// The two numeric settings: `/meteor fly-speed 5`, `/meteor speed 2`.
pub fn number_key(word: &str) -> Option<&'static str> {
    match word.trim().to_ascii_lowercase().as_str() {
        "fly-speed" | "flyspeed" => Some("fly-speed"),
        "speed" => Some("speed"),
        _ => None,
    }
}

pub fn parse_number(word: &str) -> Option<f32> {
    let n: f32 = word.trim().parse().ok()?;
    n.is_finite().then(|| n.clamp(1.0, 20.0))
}

fn number(get: &impl Fn(&str) -> Option<String>, key: &str, default: f32) -> f32 {
    get(key)
        .and_then(|v| parse_number(&v))
        .unwrap_or(default)
}

// ---- the body modules -------------------------------------------------------

static FLY: AtomicBool = AtomicBool::new(false);
static SPEED: AtomicBool = AtomicBool::new(false);
static NOFALL: AtomicBool = AtomicBool::new(false);
static NOCLIP: AtomicBool = AtomicBool::new(false);
static FLY_OWNED: AtomicBool = AtomicBool::new(false);
static NOCLIP_OWNED: AtomicBool = AtomicBool::new(false);
static FLY_MULT: AtomicU32 = AtomicU32::new(0);
static SPEED_MULT: AtomicU32 = AtomicU32::new(0);

/// Called every tick from the game: copies the settings where the movement
/// hook (which has no `Game`) can read them.
pub fn sync(mod_on: bool, get: impl Fn(&str) -> Option<String>) {
    let on = |m: Module| mod_on && is_on(m, &get);
    FLY.store(on(Module::Fly), Relaxed);
    SPEED.store(on(Module::Speed), Relaxed);
    NOFALL.store(on(Module::NoFall), Relaxed);
    NOCLIP.store(on(Module::Noclip), Relaxed);
    FLY_MULT.store(number(&get, "fly-speed", 3.0).to_bits(), Relaxed);
    SPEED_MULT.store(number(&get, "speed", 1.6).to_bits(), Relaxed);
}

/// The fields of the player's body the modules change.
pub struct Body<'a> {
    pub flying: &'a mut bool,
    pub flying_speed: &'a mut f32,
    pub spectator: &'a mut bool,
    pub fall_distance: &'a mut f64,
    pub vx: &'a mut f64,
    pub vz: &'a mut f64,
    pub on_ground: bool,
    pub moving: bool,
}

/// Vanilla's flying speed.
const BASE_FLY: f32 = 0.05;
/// The fastest ground speed Speed will push to, per tick, at multiplier 1.
const GROUND_CAP: f64 = 0.28;

pub fn body(b: Body<'_>) {
    let fly = FLY.load(Relaxed);
    if fly {
        *b.flying = true;
        *b.flying_speed = BASE_FLY * f32::from_bits(FLY_MULT.load(Relaxed));
        FLY_OWNED.store(true, Relaxed);
    } else if FLY_OWNED.swap(false, Relaxed) {
        *b.flying = false;
        *b.flying_speed = BASE_FLY;
    }
    let noclip = NOCLIP.load(Relaxed);
    if noclip {
        *b.spectator = true;
        NOCLIP_OWNED.store(true, Relaxed);
    } else if NOCLIP_OWNED.swap(false, Relaxed) {
        *b.spectator = false;
    }
    if NOFALL.load(Relaxed) {
        *b.fall_distance = 0.0;
    }
    if SPEED.load(Relaxed) && !fly && b.moving && b.on_ground {
        let mult = f64::from(f32::from_bits(SPEED_MULT.load(Relaxed)));
        let cap = GROUND_CAP * mult;
        let now = (*b.vx * *b.vx + *b.vz * *b.vz).sqrt();
        if now < cap {
            let k = 1.0 + 0.12 * (mult - 1.0).max(0.1);
            *b.vx *= k;
            *b.vz *= k;
        }
    }
}

// ---- Ore ESP --------------------------------------------------------------

const RADIUS: i32 = 24;
const MAX_ORES: usize = 400;
const REFRESH: Duration = Duration::from_millis(600);

struct Seen {
    at: Instant,
    center: [i32; 3],
    ores: Vec<([i32; 3], u32)>,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// The outline colour of an ore block, by name.
pub fn ore_color(name: &str) -> Option<u32> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let c = if name == "ancient_debris" {
        0xFF8B_5A2B
    } else if name.ends_with("_ore") {
        match name.trim_start_matches("deepslate_").trim_start_matches("nether_") {
            "diamond_ore" => 0xFF33_FFFF,
            "emerald_ore" => 0xFF33_FF55,
            "gold_ore" => 0xFFFF_DD33,
            "iron_ore" => 0xFFE0_B090,
            "coal_ore" => 0xFF80_8080,
            "redstone_ore" => 0xFFFF_3030,
            "lapis_ore" => 0xFF3355_FF,
            "copper_ore" => 0xFFFF_8844,
            "quartz_ore" => 0xFFFF_FFFF,
            _ => 0xFFFF_66FF,
        }
    } else {
        return None;
    };
    Some(c)
}

pub fn esp(
    game: &crate::game::Game<'_>,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use mod_api::{WorldDepth, WorldLine};
    if !game.native_on(ID) || !is_on(Module::OreEsp, |k| game.native_setting(ID, k)) {
        return;
    }
    let camera = draw.camera();
    let at = [camera[0].floor() as i32, camera[1].floor() as i32, camera[2].floor() as i32];
    let mut slot = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let stale = match slot.as_ref() {
        None => true,
        Some(s) => {
            s.at.elapsed() > REFRESH
                || (s.center[0] - at[0]).abs() > 4
                || (s.center[1] - at[1]).abs() > 4
                || (s.center[2] - at[2]).abs() > 4
        }
    };
    if stale {
        let facts = game.res.facts();
        let mut ores = Vec::new();
        for x in at[0] - RADIUS..=at[0] + RADIUS {
            for z in at[2] - RADIUS..=at[2] + RADIUS {
                for y in (at[1] - RADIUS).max(-64)..=at[1] + RADIUS {
                    let state = game.world.block(x, y, z);
                    if let Some(c) = ore_color(&facts.get(state).name) {
                        ores.push(([x, y, z], c));
                    }
                }
            }
        }
        ores.sort_by_key(|(p, _)| {
            let d = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        });
        ores.truncate(MAX_ORES);
        *slot = Some(Seen { at: Instant::now(), center: at, ores });
    }
    let Some(seen) = slot.as_ref() else { return };
    let usage = draw.usage();
    let room = (usage.line_capacity.saturating_sub(usage.lines) / 12) as usize;
    let mut lines: Vec<WorldLine> = Vec::new();
    for (p, color) in seen.ores.iter().take(room) {
        let (x0, y0, z0) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let (x1, y1, z1) = (x0 + 1.0, y0 + 1.0, z0 + 1.0);
        let c = [
            [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1],
            [x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1],
        ];
        const EDGES: [(usize, usize); 12] = [
            (0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6),
            (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7),
        ];
        for (a, b) in EDGES {
            lines.push(WorldLine::new(c[a], c[b], *color, 2.0, WorldDepth::ThroughWalls));
        }
    }
    let _ = draw.lines(&lines);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_value_overrides_the_default() {
        let none = |_: &str| None;
        assert!(is_on(Module::Fps, none));
        assert!(!is_on(Module::Fly, none));
        assert!(!is_on(Module::Fps, |_| Some("false".into())));
        assert!(is_on(Module::Fly, |_| Some("true".into())));
    }

    #[test]
    fn names_parse_with_dashes_or_underscores() {
        assert_eq!(Module::parse("Auto_Respawn"), Some(Module::AutoRespawn));
        assert_eq!(Module::parse("speed"), Some(Module::Speed));
        assert_eq!(Module::parse("nope"), None);
    }

    #[test]
    fn numbers_are_clamped() {
        assert_eq!(parse_number("50"), Some(20.0));
        assert_eq!(parse_number("0.2"), Some(1.0));
        assert_eq!(parse_number("x"), None);
        assert_eq!(number_key("speed"), Some("speed"));
    }

    #[test]
    fn ores_get_colours() {
        assert!(ore_color("minecraft:deepslate_diamond_ore").is_some());
        assert!(ore_color("minecraft:ancient_debris").is_some());
        assert!(ore_color("minecraft:stone").is_none());
    }

    #[test]
    fn fly_sets_and_clears_the_body() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vz) = (0.05f32, false, 5.0f64, 0.0, 0.0);
        sync(true, |k| (k == "fly" || k == "no-fall").then(|| "true".to_string()));
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vz: &mut vz, on_ground: false, moving: false });
        assert!(fl && fd == 0.0 && (fs - 0.15).abs() < 1e-6);
        sync(true, |_| None);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vz: &mut vz, on_ground: false, moving: false });
        assert!(!fl && (fs - 0.05).abs() < 1e-6);
    }
}
