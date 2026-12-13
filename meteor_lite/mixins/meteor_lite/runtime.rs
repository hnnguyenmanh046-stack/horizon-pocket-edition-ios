// Meteor Lite: a small set of Meteor Client's modules for your own worlds, each
// switched on or off from Options > Mods or with `/meteor <module>`.
// Fly, Speed, No fall and Noclip change only the local player's body; they are
// meant for single-player and LAN worlds you own. A server that checks movement
// will pull you back.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const ID: &str = "meteor_lite";
pub const NAME: &str = "Meteor Lite";
pub const VERSION: &str = "0.4.0";
pub const DESCRIPTION: &str =
    "Movement, 20+ ESP kinds, tracers, waypoints, auto keys and HUD readouts. /meteor lists them, /meteor <module> switches one.";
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
    ChestEsp,
    SpawnerEsp,
    Tracers,
    Search,
    AutoWalk,
    AutoSprint,
    AutoMine,
    Glide,
    LavaEsp,
    Waypoint,
    DeathPoint,
    Direction,
    LookingAt,
    PortalEsp,
    TechEsp,
    TrapEsp,
    SculkEsp,
    SpecialEsp,
    GeodeEsp,
    BedEsp,
    DebrisEsp,
    WebEsp,
    RailEsp,
    ObsidianEsp,
    DungeonEsp,
    FortressEsp,
    TreasureEsp,
    Jetpack,
    Hover,
    LowGravity,
    PitchHud,
    NetherCoords,
    ChunkHud,
    BlockUnder,
    SpeedHud,
    Odometer,
    Session,
    LowY,
    AutoJump,
    AutoSneak,
    AutoAttack,
}

impl Module {
    pub const ALL: [Module; 51] = [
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
        Module::ChestEsp,
        Module::SpawnerEsp,
        Module::Tracers,
        Module::Search,
        Module::AutoWalk,
        Module::AutoSprint,
        Module::AutoMine,
        Module::Glide,
        Module::LavaEsp,
        Module::Waypoint,
        Module::DeathPoint,
        Module::Direction,
        Module::LookingAt,
        Module::PortalEsp,
        Module::TechEsp,
        Module::TrapEsp,
        Module::SculkEsp,
        Module::SpecialEsp,
        Module::GeodeEsp,
        Module::BedEsp,
        Module::DebrisEsp,
        Module::WebEsp,
        Module::RailEsp,
        Module::ObsidianEsp,
        Module::DungeonEsp,
        Module::FortressEsp,
        Module::TreasureEsp,
        Module::Jetpack,
        Module::Hover,
        Module::LowGravity,
        Module::PitchHud,
        Module::NetherCoords,
        Module::ChunkHud,
        Module::BlockUnder,
        Module::SpeedHud,
        Module::Odometer,
        Module::Session,
        Module::LowY,
        Module::AutoJump,
        Module::AutoSneak,
        Module::AutoAttack,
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
            Module::ChestEsp => "chest-esp",
            Module::SpawnerEsp => "spawner-esp",
            Module::Tracers => "tracers",
            Module::Search => "search",
            Module::AutoWalk => "auto-walk",
            Module::AutoSprint => "auto-sprint",
            Module::AutoMine => "auto-mine",
            Module::Glide => "glide",
            Module::LavaEsp => "lava-esp",
            Module::Waypoint => "waypoint",
            Module::DeathPoint => "death-point",
            Module::Direction => "direction",
            Module::LookingAt => "looking-at",
            Module::PortalEsp => "portal-esp",
            Module::TechEsp => "tech-esp",
            Module::TrapEsp => "trap-esp",
            Module::SculkEsp => "sculk-esp",
            Module::SpecialEsp => "special-esp",
            Module::GeodeEsp => "geode-esp",
            Module::BedEsp => "bed-esp",
            Module::DebrisEsp => "debris-esp",
            Module::WebEsp => "web-esp",
            Module::RailEsp => "rail-esp",
            Module::ObsidianEsp => "obsidian-esp",
            Module::DungeonEsp => "dungeon-esp",
            Module::FortressEsp => "fortress-esp",
            Module::TreasureEsp => "treasure-esp",
            Module::Jetpack => "jetpack",
            Module::Hover => "hover",
            Module::LowGravity => "low-gravity",
            Module::PitchHud => "pitch",
            Module::NetherCoords => "nether-coords",
            Module::ChunkHud => "chunk",
            Module::BlockUnder => "block-under",
            Module::SpeedHud => "speed-hud",
            Module::Odometer => "odometer",
            Module::Session => "session",
            Module::LowY => "low-y",
            Module::AutoJump => "auto-jump",
            Module::AutoSneak => "auto-sneak",
            Module::AutoAttack => "auto-attack",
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
            Module::ChestEsp => "Chest ESP",
            Module::SpawnerEsp => "Spawner ESP",
            Module::Tracers => "Tracers",
            Module::Search => "Search",
            Module::AutoWalk => "Auto walk",
            Module::AutoSprint => "Auto sprint",
            Module::AutoMine => "Auto mine",
            Module::Glide => "Glide",
            Module::LavaEsp => "Lava ESP",
            Module::Waypoint => "Waypoint",
            Module::DeathPoint => "Death point",
            Module::Direction => "Direction",
            Module::LookingAt => "Looking at",
            Module::PortalEsp => "Portal ESP",
            Module::TechEsp => "Redstone ESP",
            Module::TrapEsp => "Trap ESP",
            Module::SculkEsp => "Sculk ESP",
            Module::SpecialEsp => "Special ESP",
            Module::GeodeEsp => "Geode ESP",
            Module::BedEsp => "Bed ESP",
            Module::DebrisEsp => "Debris ESP",
            Module::WebEsp => "Cobweb ESP",
            Module::RailEsp => "Rail ESP",
            Module::ObsidianEsp => "Obsidian ESP",
            Module::DungeonEsp => "Dungeon ESP",
            Module::FortressEsp => "Fortress ESP",
            Module::TreasureEsp => "Gold ESP",
            Module::Jetpack => "Jetpack",
            Module::Hover => "Hover",
            Module::LowGravity => "Low gravity",
            Module::PitchHud => "Pitch",
            Module::NetherCoords => "Nether coords",
            Module::ChunkHud => "Chunk",
            Module::BlockUnder => "Block under",
            Module::SpeedHud => "Speed readout",
            Module::Odometer => "Distance walked",
            Module::Session => "Session time",
            Module::LowY => "Low Y warning",
            Module::AutoJump => "Auto jump",
            Module::AutoSneak => "Auto sneak",
            Module::AutoAttack => "Auto attack",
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

/// The numeric settings: `/meteor fly-speed 5`, `/meteor speed 2`, `/meteor esp-radius 30`,
/// as (setting, lowest, highest).
pub fn number_key(word: &str) -> Option<(&'static str, f32, f32)> {
    match word.trim().to_ascii_lowercase().as_str() {
        "fly-speed" | "flyspeed" => Some(("fly-speed", 1.0, 20.0)),
        "speed" => Some(("speed", 1.0, 20.0)),
        "esp-radius" | "radius" => Some(("esp-radius", 4.0, 40.0)),
        _ => None,
    }
}

pub fn parse_number(word: &str, lo: f32, hi: f32) -> Option<f32> {
    let n: f32 = word.trim().parse().ok()?;
    n.is_finite().then(|| n.clamp(lo, hi))
}

fn number(get: &impl Fn(&str) -> Option<String>, key: &str, default: f32) -> f32 {
    let (lo, hi) = number_key(key).map_or((1.0, 20.0), |(_, lo, hi)| (lo, hi));
    get(key)
        .and_then(|v| parse_number(&v, lo, hi))
        .unwrap_or(default)
}

/// What the Search module looks for: a block name or a part of one.
pub const SEARCH_KEY: &str = "search-block";

// ---- the body modules -------------------------------------------------------
// Their state lives in `crate::motion::meteor_lite_body` (body.rs), which the
// motion tick can reach; the game's tick copies the settings there.

/// Called every tick from the game.
pub fn sync(mod_on: bool, down: bool, up: bool, get: impl Fn(&str) -> Option<String>) {
    let on = |m: Module| mod_on && is_on(m, &get);
    crate::motion::meteor_lite_body::set(
        on(Module::Fly),
        on(Module::Speed),
        on(Module::NoFall),
        on(Module::Noclip),
        number(&get, "fly-speed", 3.0),
        number(&get, "speed", 1.6),
        down,
        on(Module::Glide),
    );
    crate::motion::meteor_lite_body::set_more(
        up,
        on(Module::Jetpack),
        on(Module::Hover),
        on(Module::LowGravity),
    );
}


// ---- readouts ------------------------------------------------------------------------

struct Track {
    last: Option<[f64; 3]>,
    speed: f64,
    walked: f64,
    since: Instant,
}

static TRACK: Mutex<Option<Track>> = Mutex::new(None);

/// Called once a tick with where the player is.
pub fn track_step(at: [f64; 3]) {
    let mut g = TRACK.lock().unwrap_or_else(|e| e.into_inner());
    let t = g.get_or_insert(Track { last: None, speed: 0.0, walked: 0.0, since: Instant::now() });
    if let Some(l) = t.last {
        let d = ((at[0] - l[0]).powi(2) + (at[2] - l[2]).powi(2)).sqrt();
        if d < 20.0 {
            t.speed = d * 20.0;
            t.walked += d;
        } else {
            t.speed = 0.0;
        }
    }
    t.last = Some(at);
}

/// (blocks per second, blocks walked, seconds in this session)
pub fn track_read() -> (f64, f64, u64) {
    let g = TRACK.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().map_or((0.0, 0.0, 0), |t| (t.speed, t.walked, t.since.elapsed().as_secs()))
}

pub fn clock(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// The same place in the other dimension (the Nether is 8 times smaller).
pub fn other_dimension(dimension: &str, x: f64, z: f64) -> Option<(&'static str, f64, f64)> {
    match dimension {
        "minecraft:overworld" => Some(("Nether", (x / 8.0).floor(), (z / 8.0).floor())),
        "minecraft:the_nether" => Some(("Overworld", (x * 8.0).floor(), (z * 8.0).floor())),
        _ => None,
    }
}

pub fn chunk_of(x: f64, z: f64) -> ([i32; 2], [i32; 2]) {
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    ([bx.div_euclid(16), bz.div_euclid(16)], [bx.rem_euclid(16), bz.rem_euclid(16)])
}

/// The block name under the feet.
pub fn block_under(game: &crate::game::Game<'_>) -> Option<String> {
    let p = game.native_player()?;
    let state = game.world.block(p.x.floor() as i32, (p.y - 0.1).floor() as i32, p.z.floor() as i32);
    let name = game.res.facts().get(state).name.to_string();
    Some(name.strip_prefix("minecraft:").unwrap_or(&name).to_owned())
}

// ---- waypoints, facing, auto keys -----------------------------------------------

pub const WAYPOINT_KEY: &str = "waypoint-at";
pub const DEATH_KEY: &str = "death-at";

pub fn fmt_point(p: [f64; 3]) -> String {
    format!("{:.1} {:.1} {:.1}", p[0], p[1], p[2])
}

pub fn parse_point(s: &str) -> Option<[f64; 3]> {
    let mut it = s.split_whitespace().map(|w| w.parse::<f64>().ok().filter(|n| n.is_finite()));
    let p = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(p)
}

/// The points to draw: the waypoint (aqua) and the last death (red), centred on their block.
pub fn marks(get: &impl Fn(&str) -> Option<String>) -> Vec<([f64; 3], u32)> {
    let mut out = Vec::new();
    for (module, key, color) in [
        (Module::Waypoint, WAYPOINT_KEY, 0xFF33_FFFF_u32),
        (Module::DeathPoint, DEATH_KEY, 0xFFFF_3030),
    ] {
        if !is_on(module, get) {
            continue;
        }
        if let Some(p) = get(key).and_then(|v| parse_point(&v)) {
            out.push(([p[0].floor() + 0.5, p[1].floor() + 0.5, p[2].floor() + 0.5], color));
        }
    }
    out
}

/// Which way a yaw (degrees, 0 = south) faces.
pub fn facing(yaw: f64) -> &'static str {
    let y = yaw.rem_euclid(360.0);
    match (((y + 45.0) / 90.0).floor() as i32).rem_euclid(4) {
        0 => "South (+Z)",
        1 => "West (-X)",
        2 => "North (-Z)",
        _ => "East (+X)",
    }
}

/// The straight-line distance to a point.
pub fn distance(from: [f64; 3], to: [f64; 3]) -> f64 {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

static HELD: Mutex<Vec<winit::keyboard::KeyCode>> = Mutex::new(Vec::new());
static CLICKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DEAD_SAVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Auto walk, Auto sprint and Auto mine hold their keys as the mod; switching one off lets go.
/// Death point remembers where the last death happened.
pub fn per_tick(game: &mut crate::game::Game<'_>) {
    use horizon_client::held::Source;
    use winit::keyboard::KeyCode as K;
    let get = |k: &str| game.native_setting(ID, k);
    let on = game.native_on(ID) && game.screen == crate::game::Screen::Playing;
    let walk = on && is_on(Module::AutoWalk, &get);
    let sprint = on && is_on(Module::AutoSprint, &get);
    let mine = on && is_on(Module::AutoMine, &get);
    let walking = walk || game.keys.held_by(&K::KeyW, Source::Keyboard);
    let jump = on && is_on(Module::AutoJump, &get);
    let sneak = on && is_on(Module::AutoSneak, &get);
    let attack = on && is_on(Module::AutoAttack, &get);
    let want = [
        (K::KeyW, walk),
        (K::ControlLeft, sprint && walking),
        (K::Space, jump && walking),
        (K::ShiftLeft, sneak),
    ];
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    for (key, down) in want {
        let has = held.contains(&key);
        if down && !has {
            game.keys.press(key, Source::Mod);
            held.push(key);
        } else if !down && has {
            game.keys.release(&key, Source::Mod);
            held.retain(|k| *k != key);
        }
    }
    drop(held);
    if mine {
        game.remote_continue_attack(true);
    }
    if attack {
        let n = CLICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n % 5 == 0 {
            game.remote_start_attack();
        }
    }
    if let Some(p) = game.native_player() {
        track_step([p.x, p.y, p.z]);
    }
    // Death point.
    if game.native_on(ID) && game.screen == crate::game::Screen::Dead {
        if !DEAD_SAVED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            if let Some(p) = game.native_player() {
                game.native_set_setting(ID, DEATH_KEY, &fmt_point([p.x, p.y, p.z]));
            }
        }
    } else {
        DEAD_SAVED.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The name of the block under the crosshair.
pub fn looking_at(game: &crate::game::Game<'_>) -> Option<String> {
    let hit = game.pick()?;
    let [x, y, z] = hit.pos;
    let state = game.world.block(x, y, z);
    let name = game.res.facts().get(state).name.to_string();
    Some(name.strip_prefix("minecraft:").unwrap_or(&name).to_owned())
}

// ---- ESP and tracers ---------------------------------------------------------

const MAX_BLOCKS: usize = 400;
const REFRESH: Duration = Duration::from_millis(600);

struct Seen {
    at: Instant,
    center: [i32; 3],
    sig: String,
    found: Vec<([i32; 3], u32)>,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// What the ESP modules look for.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Wanted {
    pub ores: bool,
    pub chests: bool,
    pub spawners: bool,
    pub lava: bool,
    pub groups: Vec<Module>,
    pub search: Option<String>,
}

impl Wanted {
    pub fn any(&self) -> bool {
        self.ores || self.chests || self.spawners || self.lava || !self.groups.is_empty() || self.search.is_some()
    }
    fn key(&self, radius: i32) -> String {
        format!(
            "{}{}{}{}|{}|{}|{}",
            u8::from(self.ores),
            u8::from(self.chests),
            u8::from(self.spawners),
            u8::from(self.lava),
            self.search.as_deref().unwrap_or(""),
            radius,
            self.groups.iter().map(|m| m.key()).collect::<Vec<_>>().join(",")
        )
    }
    /// The outline colour of a block, if one of the modules wants it.
    pub fn color(&self, name: &str) -> Option<u32> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if self.ores {
            if let Some(c) = ore_color(name) {
                return Some(c);
            }
        }
        if self.chests {
            if name == "ender_chest" {
                return Some(0xFFAA_55FF);
            }
            if name == "chest" || name == "trapped_chest" || name == "barrel" {
                return Some(0xFFFF_AA33);
            }
            if name.ends_with("shulker_box") {
                return Some(0xFFFF_66DD);
            }
        }
        if self.spawners {
            match name {
                "spawner" | "trial_spawner" => return Some(0xFFFF_3030),
                "vault" => return Some(0xFFFF_DD33),
                "end_portal_frame" | "end_portal" => return Some(0xFF33_FF88),
                _ => {}
            }
        }
        for module in &self.groups {
            if let Some(c) = group_color(*module, name) {
                return Some(c);
            }
        }
        if self.lava && name == "lava" {
            return Some(0xFFFF_5500);
        }
        if let Some(word) = &self.search {
            if !word.is_empty() && name.contains(word.as_str()) {
                return Some(0xFFFF_FF66);
            }
        }
        None
    }
}

pub fn wanted(get: impl Fn(&str) -> Option<String>) -> Wanted {
    Wanted {
        ores: is_on(Module::OreEsp, &get),
        chests: is_on(Module::ChestEsp, &get),
        spawners: is_on(Module::SpawnerEsp, &get),
        lava: is_on(Module::LavaEsp, &get),
        groups: GROUPS.into_iter().filter(|m| is_on(*m, &get)).collect(),
        search: is_on(Module::Search, &get)
            .then(|| get(SEARCH_KEY).map(|w| w.trim().to_ascii_lowercase()))
            .flatten()
            .filter(|w| !w.is_empty()),
    }
}

pub const GROUPS: [Module; 14] = [
    Module::PortalEsp, Module::TechEsp, Module::TrapEsp, Module::SculkEsp, Module::SpecialEsp,
    Module::GeodeEsp, Module::BedEsp, Module::DebrisEsp, Module::WebEsp, Module::RailEsp,
    Module::ObsidianEsp, Module::DungeonEsp, Module::FortressEsp, Module::TreasureEsp,
];

/// The outline colour a block of the named ESP group gets (`name` has no namespace).
pub fn group_color(module: Module, name: &str) -> Option<u32> {
    let hit = match module {
        Module::PortalEsp => {
            matches!(name, "nether_portal" | "end_portal_frame" | "end_portal" | "end_gateway")
        }
        Module::TechEsp => matches!(
            name,
            "hopper" | "dispenser" | "dropper" | "observer" | "piston" | "sticky_piston"
                | "comparator" | "repeater" | "redstone_lamp" | "daylight_detector"
        ),
        Module::TrapEsp => {
            matches!(name, "tnt" | "tripwire" | "tripwire_hook")
                || name.ends_with("_pressure_plate")
        }
        Module::SculkEsp => name.starts_with("sculk_") || name.starts_with("calibrated_sculk"),
        Module::SpecialEsp => matches!(
            name,
            "beacon" | "conduit" | "dragon_egg" | "enchanting_table" | "brewing_stand" | "anvil"
                | "chipped_anvil" | "damaged_anvil" | "lectern" | "jukebox" | "bell"
        ),
        Module::GeodeEsp => {
            name == "budding_amethyst" || name == "amethyst_cluster" || name.ends_with("_amethyst_bud")
        }
        Module::BedEsp => name.ends_with("_bed"),
        Module::DebrisEsp => name == "ancient_debris",
        Module::WebEsp => name == "cobweb",
        Module::RailEsp => matches!(name, "rail" | "powered_rail" | "detector_rail" | "activator_rail"),
        Module::ObsidianEsp => name == "obsidian" || name == "crying_obsidian",
        Module::DungeonEsp => name == "mossy_cobblestone",
        Module::FortressEsp => matches!(name, "nether_bricks" | "nether_brick_fence"),
        Module::TreasureEsp => {
            matches!(name, "gold_block" | "raw_gold_block" | "gilded_blackstone")
        }
        _ => false,
    };
    hit.then(|| match module {
        Module::PortalEsp => 0xFFAA_55FF,
        Module::TechEsp => 0xFFFF_7777,
        Module::TrapEsp => 0xFFFF_9900,
        Module::SculkEsp => 0xFF22_CCCC,
        Module::SpecialEsp => 0xFFFF_FF99,
        Module::GeodeEsp => 0xFFCC_66FF,
        Module::BedEsp => 0xFFFF_6699,
        Module::DebrisEsp => 0xFF8B_5A2B,
        Module::WebEsp => 0xFFFF_FFFF,
        Module::RailEsp => 0xFFAA_AAAA,
        Module::ObsidianEsp => 0xFF77_33CC,
        Module::DungeonEsp => 0xFF66_CC66,
        Module::FortressEsp => 0xFFCC_3333,
        _ => 0xFFFF_DD33,
    })
}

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
    if !game.native_on(ID) {
        return;
    }
    let get = |k: &str| game.native_setting(ID, k);
    let want = wanted(&get);
    let points = marks(&get);
    if !want.any() && points.is_empty() {
        return;
    }
    let radius = number(&get, "esp-radius", 24.0) as i32;
    let sig = want.key(radius);
    let tracers = is_on(Module::Tracers, &get);
    let camera = draw.camera();
    let scan = want.any();
    let at = [camera[0].floor() as i32, camera[1].floor() as i32, camera[2].floor() as i32];
    let mut slot = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let stale = scan && match slot.as_ref() {
        None => true,
        Some(s) => {
            s.sig != sig
                || s.at.elapsed() > REFRESH
                || (s.center[0] - at[0]).abs() > 3
                || (s.center[1] - at[1]).abs() > 3
                || (s.center[2] - at[2]).abs() > 3
        }
    };
    if stale {
        let facts = game.res.facts();
        let up = radius.min(24);
        let mut found = Vec::new();
        for x in at[0] - radius..=at[0] + radius {
            for z in at[2] - radius..=at[2] + radius {
                for y in (at[1] - up).max(-64)..=at[1] + up {
                    let state = game.world.block(x, y, z);
                    if facts.is_air(state) {
                        continue;
                    }
                    if let Some(c) = want.color(&facts.get(state).name) {
                        found.push(([x, y, z], c));
                    }
                }
            }
        }
        found.sort_by_key(|(p, _)| {
            let d = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        });
        found.truncate(MAX_BLOCKS);
        *slot = Some(Seen { at: Instant::now(), center: at, sig, found });
    }
    let empty = Vec::new();
    let found = if scan { slot.as_ref().map_or(&empty, |s| &s.found) } else { &empty };
    let usage = draw.usage();
    let room = usage.line_capacity.saturating_sub(usage.lines) as usize;
    let mut lines: Vec<WorldLine> = Vec::new();
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6),
        (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7),
    ];
    for (n, (p, color)) in found.iter().enumerate() {
        if lines.len() + 13 > room {
            break;
        }
        let (x0, y0, z0) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let (x1, y1, z1) = (x0 + 1.0, y0 + 1.0, z0 + 1.0);
        let c = [
            [x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1],
            [x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1],
        ];
        for (a, b) in EDGES {
            lines.push(WorldLine::new(c[a], c[b], *color, 2.0, WorldDepth::ThroughWalls));
        }
        // A tracer to the nearest forty.
        if tracers && n < 40 {
            let from = [camera[0], camera[1] - 0.25, camera[2]];
            let to = [x0 + 0.5, y0 + 0.5, z0 + 0.5];
            lines.push(WorldLine::new(from, to, *color, 1.5, WorldDepth::ThroughWalls));
        }
    }
    // Waypoints and the death point: a line to it and a pillar above it.
    for (at, color) in &points {
        if lines.len() + 3 > room {
            break;
        }
        let from = [camera[0], camera[1] - 0.25, camera[2]];
        lines.push(WorldLine::new(from, *at, *color, 1.5, WorldDepth::ThroughWalls));
        lines.push(WorldLine::new(*at, [at[0], at[1] + 40.0, at[2]], *color, 3.0, WorldDepth::ThroughWalls));
        lines.push(WorldLine::new([at[0], at[1] - 40.0, at[2]], *at, *color, 3.0, WorldDepth::ThroughWalls));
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
        assert_eq!(parse_number("50", 1.0, 20.0), Some(20.0));
        assert_eq!(parse_number("0.2", 1.0, 20.0), Some(1.0));
        assert_eq!(parse_number("x", 1.0, 20.0), None);
        assert_eq!(number_key("speed"), Some(("speed", 1.0, 20.0)));
        assert_eq!(number_key("esp-radius"), Some(("esp-radius", 4.0, 40.0)));
    }

    #[test]
    fn facing_points_and_marks() {
        assert_eq!(facing(0.0), "South (+Z)");
        assert_eq!(facing(90.0), "West (-X)");
        assert_eq!(facing(-90.0), "East (+X)");
        assert_eq!(facing(180.0), "North (-Z)");
        assert_eq!(facing(-10.0), "South (+Z)");
        assert_eq!(parse_point("1 2.5 -3"), Some([1.0, 2.5, -3.0]));
        assert_eq!(parse_point("1 2"), None);
        assert_eq!(parse_point("1 2 3 4"), None);
        assert_eq!(parse_point(&fmt_point([4.0, 5.0, 6.0])), Some([4.0, 5.0, 6.0]));
        assert!((distance([0.0; 3], [3.0, 4.0, 0.0]) - 5.0).abs() < 1e-9);
        let get = |k: &str| match k {
            "waypoint" => Some("true".to_string()),
            WAYPOINT_KEY => Some("10 64 20".to_string()),
            _ => None,
        };
        let m = marks(&get);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].0, [10.5, 64.5, 20.5]);
        assert!(marks(&|_: &str| None).is_empty());
    }

    #[test]
    fn readouts_and_groups() {
        assert_eq!(other_dimension("minecraft:overworld", 80.0, -17.0), Some(("Nether", 10.0, -3.0)));
        assert_eq!(other_dimension("minecraft:the_nether", 10.0, 1.0), Some(("Overworld", 80.0, 8.0)));
        assert_eq!(other_dimension("minecraft:the_end", 0.0, 0.0), None);
        assert_eq!(chunk_of(-1.0, 17.0), ([-1, 1], [15, 1]));
        assert_eq!(clock(3725), "01:02:05");
        assert!(group_color(Module::BedEsp, "red_bed").is_some());
        assert!(group_color(Module::BedEsp, "bedrock").is_none());
        assert!(group_color(Module::TrapEsp, "stone_pressure_plate").is_some());
        assert!(group_color(Module::GeodeEsp, "small_amethyst_bud").is_some());
        assert!(group_color(Module::SculkEsp, "sculk_shrieker").is_some());
        assert!(group_color(Module::Fly, "tnt").is_none());
        let get = |k: &str| (k == "portal-esp" || k == "rail-esp").then(|| "true".to_string());
        let w = wanted(get);
        assert_eq!(w.groups.len(), 2);
        assert!(w.color("minecraft:nether_portal").is_some() && w.color("minecraft:rail").is_some());
        assert!(w.color("minecraft:stone").is_none());
        track_step([0.0, 0.0, 0.0]);
        track_step([0.5, 0.0, 0.0]);
        assert!((track_read().0 - 10.0).abs() < 1e-9);
        let mut seen = std::collections::HashSet::new();
        for m in Module::ALL {
            assert!(seen.insert(m.key()), "duplicate key {}", m.key());
            assert_eq!(Module::parse(m.key()), Some(m));
        }
    }

    #[test]
    fn lava_esp_is_its_own_module() {
        let get = |k: &str| (k == "lava-esp").then(|| "true".to_string());
        let w = wanted(get);
        assert!(w.any() && w.color("minecraft:lava").is_some() && w.color("minecraft:water").is_none());
    }

    #[test]
    fn the_esp_modules_pick_their_blocks() {
        let get = |k: &str| match k {
            "chest-esp" => Some("true".to_string()),
            "search" => Some("true".to_string()),
            "search-block" => Some(" Glass ".to_string()),
            _ => None,
        };
        let w = wanted(get);
        assert!(w.any() && !w.ores);
        assert!(w.color("minecraft:chest").is_some());
        assert!(w.color("minecraft:ender_chest") != w.color("minecraft:chest"));
        assert!(w.color("minecraft:red_stained_glass").is_some());
        assert!(w.color("minecraft:diamond_ore").is_none());
        assert!(!wanted(|_| None).any() || wanted(|_| None).ores);
    }

    #[test]
    fn ores_get_colours() {
        assert!(ore_color("minecraft:deepslate_diamond_ore").is_some());
        assert!(ore_color("minecraft:ancient_debris").is_some());
        assert!(ore_color("minecraft:stone").is_none());
    }
}
