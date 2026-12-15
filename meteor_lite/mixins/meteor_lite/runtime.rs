// Meteor Lite: a small set of Meteor Client's modules for your own worlds, each
// switched on or off from Options > Mods or with `/meteor <module>`.
// Fly, Speed, No fall and Noclip change only the local player's body; they are
// meant for single-player and LAN worlds you own. A server that checks movement
// will pull you back.

use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const ID: &str = "meteor_lite";
pub const NAME: &str = "Meteor Lite";
pub const VERSION: &str = "0.7.0";
pub const DESCRIPTION: &str =
    "Movement, 20+ ESP kinds, tracers, waypoints, auto keys and HUD readouts. /meteor opens settings, /meteor <module> switches one.";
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
    AutoTool,
    Vitals,
    Frames,
    HandHud,
    PlayerLines,
    AutoAttack,
    KillAura,
    FlyingBoat,
    Jesus,
    HighJump,
    AirJump,
    FastClimb,
    AntiVoid,
}

impl Module {
    pub const ALL: [Module; 63] = [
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
        Module::AutoTool,
        Module::Vitals,
        Module::Frames,
        Module::HandHud,
        Module::PlayerLines,
        Module::AutoAttack,
        Module::KillAura,
        Module::FlyingBoat,
        Module::Jesus,
        Module::HighJump,
        Module::AirJump,
        Module::FastClimb,
        Module::AntiVoid,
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
            Module::AutoTool => "auto-tool",
            Module::Vitals => "vitals",
            Module::Frames => "frame-stats",
            Module::HandHud => "held-item",
            Module::PlayerLines => "player-tracers",
            Module::AutoAttack => "auto-attack",
            Module::KillAura => "kill-aura",
            Module::FlyingBoat => "flying-boat",
            Module::Jesus => "jesus",
            Module::HighJump => "high-jump",
            Module::AirJump => "air-jump",
            Module::FastClimb => "fast-climb",
            Module::AntiVoid => "anti-void",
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
            Module::AutoTool => "Auto tool",
            Module::Vitals => "Health and food",
            Module::Frames => "FPS lows",
            Module::HandHud => "Held item",
            Module::PlayerLines => "Player tracers",
            Module::AutoAttack => "Auto attack",
            Module::KillAura => "KillAura",
            Module::FlyingBoat => "Flying boat",
            Module::Jesus => "Jesus",
            Module::HighJump => "High jump",
            Module::AirJump => "Air jump",
            Module::FastClimb => "Fast climb",
            Module::AntiVoid => "Anti void",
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
    if on {
        "true"
    } else {
        "false"
    }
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
    get(key).and_then(|v| parse_number(&v, lo, hi)).unwrap_or(default)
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
    crate::motion::meteor_lite_body::set_extra(
        on(Module::Jesus),
        on(Module::FlyingBoat),
        on(Module::HighJump),
        on(Module::AirJump),
        on(Module::FastClimb),
        on(Module::AntiVoid),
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
    let t = g.get_or_insert(Track {
        last: None,
        speed: 0.0,
        walked: 0.0,
        since: Instant::now(),
    });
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
    g.as_ref().map_or((0.0, 0.0, 0), |t| {
        (t.speed, t.walked, t.since.elapsed().as_secs())
    })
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
    (
        [bx.div_euclid(16), bz.div_euclid(16)],
        [bx.rem_euclid(16), bz.rem_euclid(16)],
    )
}

/// The block name under the feet.
pub fn block_under(game: &crate::game::Game<'_>) -> Option<String> {
    let p = game.native_player()?;
    let state = game
        .world
        .block(p.x.floor() as i32, (p.y - 0.1).floor() as i32, p.z.floor() as i32);
    let name = game.res.facts().get(state).name.to_string();
    Some(name.strip_prefix("minecraft:").unwrap_or(&name).to_owned())
}

// ---- waypoints, facing, auto keys -----------------------------------------------

pub const WAYPOINT_KEY: &str = "waypoint-at";
pub const DEATH_KEY: &str = "death-at";

pub fn fmt_point(p: [f64; 3]) -> String {
    format!("{} {} {}", p[0], p[1], p[2])
}

pub fn parse_point(s: &str) -> Option<[f64; 3]> {
    let mut it = s
        .split_whitespace()
        .map(|w| w.parse::<f64>().ok().filter(|n| n.is_finite()));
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
            out.push((
                [p[0].floor() + 0.5, p[1].floor() + 0.5, p[2].floor() + 0.5],
                color,
            ));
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
static KILLAURA_TICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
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
    let killaura = on && is_on(Module::KillAura, &get);
    let want = [
        (K::KeyW, walk),
        (K::ControlLeft, sprint && walking),
        (K::Space, jump && walking),
        (K::ShiftLeft, sneak),
    ];
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    for (key, down) in want {
        let has = held.contains(&key);
        if down && (!has || !game.keys.held_by(&key, Source::Mod)) {
            game.keys.press(key, Source::Mod);
            if !has {
                held.push(key);
            }
        } else if !down && has {
            game.keys.release(&key, Source::Mod);
            held.retain(|k| *k != key);
        }
    }
    drop(held);
    if on && is_on(Module::AutoTool, |k| game.native_setting(ID, k)) && (mine || game.mining.is_some()) {
        if let Some(hit) = game.pick() {
            best_tool(game, hit.pos);
        }
    }
    if mine {
        game.remote_continue_attack(true);
    }
    if attack {
        let n = CLICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if n % 5 == 0 {
            game.remote_start_attack();
        }
    }
    if killaura {
        killaura_tick(game);
    }
    if let Some(p) = game.native_player() {
        track_step([p.x, p.y, p.z]);
    }
    // Death point.
    if game.native_on(ID) && game.screen == crate::game::Screen::Dead {
        if !DEAD_SAVED.swap(true, std::sync::atomic::Ordering::Relaxed) {
            if let Some(p) = game.native_player() {
                save_point(game, DEATH_KEY, [p.x, p.y, p.z]);
            }
        }
    } else {
        DEAD_SAVED.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

/// KillAura: face the nearest player within reach and attack on a cooldown.
fn killaura_tick(game: &mut crate::game::Game<'_>) {
    const REACH: f64 = 3.5;
    let Some(me) = game.native_player() else {
        return;
    };
    let mut best: Option<([f64; 3], f64)> = None;
    for (id, _) in game.remote_player_names() {
        let Some([x, y, z]) = game.entity(id).and_then(|e| game.entity_position(e)) else {
            continue;
        };
        let d = distance([me.x, me.y, me.z], [x, y, z]);
        if d <= REACH && best.map_or(true, |(_, bd)| d < bd) {
            best = Some(([x, y, z], d));
        }
    }
    let Some((target, _)) = best else {
        return;
    };
    // Aim: yaw 0 faces south (+Z), pitch positive looks down.
    let dx = target[0] - me.x;
    let dy = target[1] + 1.0 - (me.y + 1.62);
    let dz = target[2] - me.z;
    let horizontal = (dx * dx + dz * dz).sqrt();
    game.yaw = (-dx).atan2(dz).to_degrees() as f32;
    game.pitch = (-dy).atan2(horizontal).to_degrees().clamp(-90.0, 90.0) as f32;
    // Half a second between swings.
    let n = KILLAURA_TICK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n % 10 == 0 {
        game.remote_start_attack();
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
        self.ores
            || self.chests
            || self.spawners
            || self.lava
            || !self.groups.is_empty()
            || self.search.is_some()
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
];

/// The outline colour a block of the named ESP group gets (`name` has no namespace).
pub fn group_color(module: Module, name: &str) -> Option<u32> {
    let hit = match module {
        Module::PortalEsp => {
            matches!(
                name,
                "nether_portal" | "end_portal_frame" | "end_portal" | "end_gateway"
            )
        }
        Module::TechEsp => matches!(
            name,
            "hopper"
                | "dispenser"
                | "dropper"
                | "observer"
                | "piston"
                | "sticky_piston"
                | "comparator"
                | "repeater"
                | "redstone_lamp"
                | "daylight_detector"
        ),
        Module::TrapEsp => {
            matches!(name, "tnt" | "tripwire" | "tripwire_hook") || name.ends_with("_pressure_plate")
        }
        Module::SculkEsp => name.starts_with("sculk_") || name.starts_with("calibrated_sculk"),
        Module::SpecialEsp => matches!(
            name,
            "beacon"
                | "conduit"
                | "dragon_egg"
                | "enchanting_table"
                | "brewing_stand"
                | "anvil"
                | "chipped_anvil"
                | "damaged_anvil"
                | "lectern"
                | "jukebox"
                | "bell"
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
        match name
            .trim_start_matches("deepslate_")
            .trim_start_matches("nether_")
        {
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

pub fn esp(game: &crate::game::Game<'_>, draw: &mut horizon_client::world_geometry::WorldGeometry) {
    use mod_api::{WorldDepth, WorldLine};
    if !game.native_on(ID) {
        return;
    }
    let get = |k: &str| draw_setting(game, k);
    let want = wanted(&get);
    let points = marks(&|key| match key {
        WAYPOINT_KEY | DEATH_KEY => point(game, key),
        _ => get(key),
    });
    if is_on(Module::PlayerLines, &get) {
        let cam = draw.camera();
        let used = draw.usage();
        let limit = used.line_capacity.saturating_sub(used.lines).min(32) as usize;
        let lines: Vec<_> = game
            .remote_player_names()
            .into_iter()
            .filter_map(|(id, _)| {
                let [x, y, z] = game.entity_position(game.entity(id)?)?;
                Some(WorldLine::new(
                    [cam[0], cam[1] - 0.25, cam[2]],
                    [x, y + 1.0, z],
                    0xFF67_E8F9,
                    1.5,
                    WorldDepth::ThroughWalls,
                ))
            })
            .take(limit)
            .collect();
        let _ = draw.lines(&lines);
    }
    if !want.any() && points.is_empty() {
        return;
    }
    let radius = number(&get, "esp-radius", 24.0) as i32;
    let sig = want.key(radius);
    let tracers = is_on(Module::Tracers, &get);
    let camera = draw.camera();
    let scan = want.any();
    let at = [
        camera[0].floor() as i32,
        camera[1].floor() as i32,
        camera[2].floor() as i32,
    ];
    let mut slot = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let stale = scan
        && match slot.as_ref() {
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
        *slot = Some(Seen {
            at: Instant::now(),
            center: at,
            sig,
            found,
        });
    }
    let empty = Vec::new();
    let found = if scan {
        slot.as_ref().map_or(&empty, |s| &s.found)
    } else {
        &empty
    };
    let usage = draw.usage();
    let room = usage.line_capacity.saturating_sub(usage.lines) as usize;
    let mut lines: Vec<WorldLine> = Vec::new();
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (n, (p, color)) in found.iter().enumerate() {
        if lines.len() + 13 > room {
            break;
        }
        let (x0, y0, z0) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let (x1, y1, z1) = (x0 + 1.0, y0 + 1.0, z0 + 1.0);
        let c = [
            [x0, y0, z0],
            [x1, y0, z0],
            [x1, y0, z1],
            [x0, y0, z1],
            [x0, y1, z0],
            [x1, y1, z0],
            [x1, y1, z1],
            [x0, y1, z1],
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
        lines.push(WorldLine::new(
            *at,
            [at[0], at[1] + 40.0, at[2]],
            *color,
            3.0,
            WorldDepth::ThroughWalls,
        ));
        lines.push(WorldLine::new(
            [at[0], at[1] - 40.0, at[2]],
            *at,
            *color,
            3.0,
            WorldDepth::ThroughWalls,
        ));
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
        assert_eq!(
            other_dimension("minecraft:overworld", 80.0, -17.0),
            Some(("Nether", 10.0, -3.0))
        );
        assert_eq!(
            other_dimension("minecraft:the_nether", 10.0, 1.0),
            Some(("Overworld", 80.0, 8.0))
        );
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

pub const MENU_KEY: &str = "key.keyboard.right.shift";

pub fn open_menu(game: &mut crate::game::Game<'_>) {
    if let Some(i) = game.settings.mods.installed.iter().position(|row| row.id == ID) {
        game.native_settings_refresh(i);
        game.open_options_at(false, horizon_client::options_ui::Page::NativeMod(i));
    } else {
        game.native_chat("Mod page not available. Check the native build.");
    }
}

// Compare the actual block and item rules, not item names. Keep the selected slot on ties.
fn best_tool(game: &mut crate::game::Game<'_>, [x, y, z]: [i32; 3]) {
    let facts = game.res.facts().get(game.world.block(x, y, z));
    if facts.hardness <= 0.0 {
        return;
    }
    let score = |slot| {
        let stack = game.stack_in(slot);
        let harvest = !facts.requires_tool || game.items().correct_for_drops(stack, &facts.name);
        (harvest, game.items().mining_speed(stack, &facts.name))
    };
    let mut best = game.selected;
    for i in 0..9 {
        if game.stack_in(i).is_some() && score(i) > score(best) {
            best = i;
        }
    }
    if best != game.selected {
        let _ = game.select_hotbar_slot(best as u8);
    }
}

const TABS: [&str; 6] = ["All", "Movement", "ESP", "HUD", "Player", "Enabled"];
fn tab(game: &crate::game::Game<'_>) -> usize {
    game.native_setting(ID, "menu-tab")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0)
        % TABS.len()
}
fn group(m: Module) -> usize {
    use Module::*;
    match m {
        Fly | Speed | NoFall | Noclip | AutoWalk | AutoSprint | Jetpack | Hover | LowGravity | Glide
        | AutoJump | AutoSneak | FlyingBoat | Jesus | HighJump | AirJump | FastClimb | AntiVoid => 1,
        AutoRespawn | AutoMine | AutoAttack | AutoTool | KillAura => 4,
        Tracers | PlayerLines | Search | Waypoint | DeathPoint => 2,
        _ if m.key().ends_with("-esp") => 2,
        _ => 3,
    }
}
fn visible(game: &crate::game::Game<'_>) -> Vec<Module> {
    let index = tab(game);
    Module::ALL
        .into_iter()
        .filter(|&m| match index {
            0 => true,
            5 => is_on(m, |k| game.native_setting(ID, k)),
            _ => group(m) == index,
        })
        .collect()
}
const NUMBERS: [(&str, f32, &[f32]); 3] = [
    ("fly-speed", 3.0, &[1., 2., 3., 5., 8., 12., 20.]),
    ("speed", 1.6, &[1., 1.3, 1.6, 2., 3., 5., 10., 20.]),
    ("esp-radius", 24., &[4., 8., 12., 16., 24., 32., 40.]),
];
pub fn menu(game: &crate::game::Game<'_>, buttons: &mut Vec<String>) {
    menu_rows(game,buttons,visible(game));
}
pub fn panel(game:&crate::game::Game<'_>,buttons:&mut Vec<String>){
    menu_rows(game,buttons,Module::ALL.to_vec());
}
fn menu_rows(game:&crate::game::Game<'_>,buttons:&mut Vec<String>,modules:Vec<Module>){
    buttons.push(format!("Category >: {}", TABS[tab(game)]));
    for (key, default, _) in NUMBERS {
        buttons.push(format!(
            "{key} >: {}",
            number(&|k| game.native_setting(ID, k), key, default)
        ));
    }
    buttons.push(format!(
        "Fullbright (game): {}",
        if game.settings.extras.fullbright {
            "ON"
        } else {
            "OFF"
        }
    ));
    buttons.extend(modules.into_iter().map(|m| {
        format!(
            "{}: {}",
            m.label(),
            if is_on(m, |k| game.native_setting(ID, k)) {
                "ON"
            } else {
                "OFF"
            }
        )
    }));
    for action in [
        "Set waypoint",
        "Clear waypoint",
        "Save switches",
        "Load switches",
        "All off",
    ] {
        buttons.push(action.into());
    }
}
pub fn click(game: &mut crate::game::Game<'_>, button: usize) {
    let modules=visible(game);
    dispatch(game,button,&modules);
}
pub fn panel_click(game:&mut crate::game::Game<'_>,button:usize){dispatch(game,button,&Module::ALL);}
fn dispatch(game:&mut crate::game::Game<'_>,button:usize,modules:&[Module]){
    match button {
        0 => game.native_set_setting(ID, "menu-tab", &((tab(game) + 1) % TABS.len()).to_string()),
        1..=3 => {
            let (key, default, values) = NUMBERS[button - 1];
            let current = number(&|k| game.native_setting(ID, k), key, default);
            let next = values.iter().copied().find(|v| *v > current).unwrap_or(values[0]);
            game.native_set_setting(ID, key, &next.to_string());
        }
        4 => {
            game.settings.extras.fullbright = !game.settings.extras.fullbright;
            game.hold_fullbright();
        }
        _ => {
            if let Some(&m) = modules.get(button - 5) {
                game.native_set_setting(ID, m.key(), stored(!is_on(m, |k| game.native_setting(ID, k))));
                return;
            }
            match button - 5 - modules.len() {
                0 => {
                    if let Some(p) = game.native_player() {
                        save_point(game, WAYPOINT_KEY, [p.x, p.y, p.z]);
                        game.native_set_setting(ID, "waypoint", "true");
                    }
                }
                1 => clear_waypoint(game),
                2 => {
                    let keys: Vec<_> = Module::ALL
                        .into_iter()
                        .filter(|&m| is_on(m, |k| game.native_setting(ID, k)))
                        .map(Module::key)
                        .collect();
                    game.native_set_setting(ID, "profile", &format!("v1 {}", keys.join(" ")));
                }
                action @ (3 | 4) => {
                    let profile = game.native_setting(ID, "profile").unwrap_or_default();
                    if action == 3 && !profile.starts_with("v1") {
                        return;
                    }
                    for m in Module::ALL {
                        let enabled = action == 3 && profile.split_whitespace().any(|k| k == m.key());
                        game.native_set_setting(ID, m.key(), stored(enabled));
                    }
                }
                _ => {}
            }
        }
    }
}

// Stable per world and dimension, without putting a server address in the path.
fn scope(game: &crate::game::Game<'_>) -> Option<String> {
    let (kind, world) = game.native_world_key()?;
    let dim = game.native_player()?.dimension;
    let hash = format!("{kind}:{world}:{dim}")
        .bytes()
        .fold(0xcbf29ce484222325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    Some(format!("{hash:016x}"))
}

pub fn save_point(game: &crate::game::Game<'_>, key: &str, at: [f64; 3]) {
    if let Some(id) = scope(game) {
        game.native_set_setting(ID, &format!("{key}-{id}"), &fmt_point(at));
    }
}
pub fn point(game: &crate::game::Game<'_>, key: &str) -> Option<String> {
    let id = scope(game)?;
    game.native_setting(ID, &format!("{key}-{id}"))
}
pub fn clear_waypoint(game: &crate::game::Game<'_>) {
    if let Some(id) = scope(game) {
        game.native_set_setting(ID, &format!("{WAYPOINT_KEY}-{id}"), "");
    }
}

// Legacy settings live in individual files. Avoid opening every file on each draw.
thread_local! {
    static DRAW_SETTINGS: std::cell::RefCell<(Instant,std::collections::HashMap<String,Option<String>>)> =
        std::cell::RefCell::new((Instant::now(),std::collections::HashMap::new()));
}
pub fn draw_setting(game: &crate::game::Game<'_>, key: &str) -> Option<String> {
    DRAW_SETTINGS.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.0.elapsed() >= Duration::from_millis(200) {
            slot.1.clear();
            slot.0 = Instant::now();
        }
        slot.1
            .entry(key.to_owned())
            .or_insert_with(|| game.native_setting(ID, key))
            .clone()
    })
}
