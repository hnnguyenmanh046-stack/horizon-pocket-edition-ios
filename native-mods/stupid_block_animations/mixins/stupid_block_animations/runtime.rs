// Stupid Block Animations for Horizon: a block wobbles when it is placed and while it is being
// dug. A port of the Fabric mod of the same name by FNN! (CC0-1.0), written for Horizon's own
// renderer: the turned block is drawn like a block display, and the still copy is left out of the
// section mesh (`shared.rs`).
use super::Game;
use horizon_world::registry::BlockStateId;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const ID: &str = "stupid_block_animations";
pub const NAME: &str = "Stupid Block Animations";
pub const VERSION: &str = "0.1.2";
pub const DESCRIPTION: &str = "Blocks wobble when you place them and while you dig them. After Stupid Block Animations by FNN!.";

mod engine {
    use glam::{Mat4, Quat, Vec3};
    use std::f32::consts::PI;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Easing {
        Constant,
        Linear,
        EaseOut,
        EaseInOut,
    }
    impl Easing {
        /// How much of the swing is left at `t` (0 at the start, 1 at the end).
        pub fn apply(self, t: f32) -> f32 {
            match self {
                Easing::Constant => 1.0,
                Easing::Linear => 1.0 - t,
                Easing::EaseOut => {
                    let inv = 1.0 - t;
                    inv * inv
                }
                Easing::EaseInOut => {
                    if t < 0.5 {
                        1.0 - 2.0 * t * t
                    } else {
                        let inv = 1.0 - t;
                        2.0 * inv * inv
                    }
                }
            }
        }
    }

    /// The Fabric mod's defaults.
    #[derive(Clone, Debug)]
    pub struct Config {
        pub place_enabled: bool,
        pub duration: i64,
        pub h_max: f32,
        pub v_max: f32,
        pub h_cycles: f32,
        pub v_cycles: f32,
        pub easing: Easing,
        pub randomize: bool,
        pub break_enabled: bool,
        pub loop_ticks: i64,
        pub start_delay: u32,
        pub keep_alive: i64,
        pub b_h_max: f32,
        pub b_v_max: f32,
        pub b_h_cycles: f32,
        pub b_v_cycles: f32,
        pub b_easing: Easing,
        pub b_randomize: bool,
        pub return_ticks: i64,
    }
    impl Default for Config {
        fn default() -> Self {
            Self {
                place_enabled: true,
                duration: 6,
                h_max: 15.0,
                v_max: 15.0,
                h_cycles: 1.5,
                v_cycles: 1.0,
                easing: Easing::EaseInOut,
                randomize: true,
                break_enabled: true,
                loop_ticks: 6,
                start_delay: 3,
                keep_alive: 2,
                b_h_max: 8.0,
                b_v_max: 4.0,
                b_h_cycles: 1.5,
                b_v_cycles: 1.0,
                b_easing: Easing::Constant,
                b_randomize: true,
                return_ticks: 4,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        Place,
        Break,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Phase {
        /// Turning; the block is left out of the mesh.
        Playing,
        /// Over: the mesh has the block again and the turned copy, at rest, covers the gap.
        Handoff,
        Done,
    }

    #[derive(Clone, Debug)]
    pub struct Anim {
        pub pos: [i32; 3],
        pub state: u32,
        pub face: [i32; 3],
        pub kind: Kind,
        pub start: i64,
        pub h_sign: f32,
        pub v_sign: f32,
        pub refreshed: i64,
        /// Digging stopped: when, and the angles it eases back from.
        pub release: Option<(i64, [f32; 2])>,
        pub handoff: Option<i64>,
    }
    impl Anim {
        pub fn new(
            pos: [i32; 3],
            state: u32,
            face: [i32; 3],
            kind: Kind,
            start: i64,
            signs: (f32, f32),
        ) -> Self {
            Self {
                pos,
                state,
                face,
                kind,
                start,
                h_sign: signs.0,
                v_sign: signs.1,
                refreshed: start,
                release: None,
                handoff: None,
            }
        }
        /// Digging goes on: the swing keeps looping.
        pub fn refresh(&mut self, now: i64) {
            self.refreshed = now;
            self.release = None;
            self.handoff = None;
        }
        pub fn hidden(&self) -> bool {
            self.handoff.is_none()
        }
        fn signed(&self, random: bool, h: f32, v: f32) -> [f32; 2] {
            if random {
                [h * self.h_sign, v * self.v_sign]
            } else {
                [h, v]
            }
        }
        fn place_angles(&self, cfg: &Config, now: i64, partial: f32) -> [f32; 2] {
            let t = ((now - self.start) as f32 + partial) / cfg.duration.max(1) as f32;
            let t = t.clamp(0.0, 1.0);
            if t <= 0.0 {
                return [0.0, 0.0];
            }
            let decay = cfg.easing.apply(t);
            let h = cfg.h_max * (cfg.h_cycles * PI * t).sin() * decay;
            let v = cfg.v_max * (cfg.v_cycles * PI * t).sin() * decay;
            self.signed(cfg.randomize, h, v)
        }
        fn loop_angles(&self, cfg: &Config, now: i64, partial: f32) -> [f32; 2] {
            let age = (now - self.start) as f32 + partial;
            let ticks = cfg.loop_ticks.max(1) as f32;
            let t = (age % ticks) / ticks;
            let amplitude = cfg.b_easing.apply(t);
            let h = cfg.b_h_max * (cfg.b_h_cycles * 2.0 * PI * t).sin() * amplitude;
            let v = cfg.b_v_max * (cfg.b_v_cycles * 2.0 * PI * t).sin() * amplitude;
            self.signed(cfg.b_randomize, h, v)
        }
        /// (horizontal, vertical) degrees at tick `now` and `partial` of the next.
        pub fn angles(&self, cfg: &Config, now: i64, partial: f32) -> [f32; 2] {
            if self.handoff.is_some() {
                return [0.0, 0.0];
            }
            match self.kind {
                Kind::Place => self.place_angles(cfg, now, partial),
                Kind::Break => match self.release {
                    Some((at, from)) => {
                        let t = ((now - at) as f32 + partial) / cfg.return_ticks.max(1) as f32;
                        let k = 1.0 - t.clamp(0.0, 1.0);
                        [from[0] * k, from[1] * k]
                    }
                    None => self.loop_angles(cfg, now, partial),
                },
            }
        }
        /// Once a tick: lets a swing that is not refreshed ease back, then hands over.
        pub fn step(&mut self, cfg: &Config, now: i64) -> Phase {
            const HOLD: i64 = 1;
            if let Some(end) = self.handoff {
                return if now >= end { Phase::Done } else { Phase::Handoff };
            }
            let finished = match self.kind {
                Kind::Place => now - self.start >= cfg.duration.max(1) + HOLD,
                Kind::Break => {
                    if self.release.is_none() && now - self.refreshed > cfg.keep_alive {
                        let from = self.loop_angles(cfg, now, 0.0);
                        self.release = Some((now, from));
                    }
                    matches!(self.release, Some((at, _)) if now - at >= cfg.return_ticks.max(1) + HOLD)
                }
            };
            if finished {
                self.handoff = Some(now + 2);
                Phase::Handoff
            } else {
                Phase::Playing
            }
        }
    }

    /// The two axes a swing turns about, for the face that was clicked: the "horizontal" one is
    /// turned by the vertical angle and the other by the horizontal angle (as the Fabric mod does).
    pub fn axes(face: [i32; 3]) -> ([f32; 3], [f32; 3]) {
        match face {
            [0, 0, 1] => ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            [0, 0, -1] => ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
            [1, 0, 0] => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            [-1, 0, 0] => ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            [0, -1, 0] => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
            _ => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        }
    }

    /// The block's pose: turned about `pivot` (in blocks from the block's corner).
    pub fn pose(face: [i32; 3], pivot: [f32; 3], angles: [f32; 2]) -> Mat4 {
        let (about_h, about_v) = axes(face);
        let p = Vec3::from_array(pivot);
        Mat4::from_translation(p)
            * Mat4::from_quat(Quat::from_axis_angle(
                Vec3::from_array(about_h).normalize(),
                angles[1].to_radians(),
            ))
            * Mat4::from_quat(Quat::from_axis_angle(
                Vec3::from_array(about_v).normalize(),
                angles[0].to_radians(),
            ))
            * Mat4::from_translation(-p)
    }

    /// Which way each swing leans: a hash of where and when, so no random generator is needed.
    pub fn signs(pos: [i32; 3], now: i64, salt: u32) -> (f32, f32) {
        let mut h = (pos[0] as u32).wrapping_mul(0x9E37_79B1)
            ^ (pos[1] as u32).wrapping_mul(0x85EB_CA77)
            ^ (pos[2] as u32).wrapping_mul(0xC2B2_AE3D)
            ^ (now as u32).wrapping_mul(0x27D4_EB2F)
            ^ salt;
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        (
            if h & 1 == 0 { 1.0 } else { -1.0 },
            if h & 2 == 0 { 1.0 } else { -1.0 },
        )
    }
}
use engine::{Anim, Config, Kind, Phase};

#[derive(Default)]
struct Runtime {
    anims: Vec<Anim>,
    /// The blocks the mesher has been told to leave out (sorted).
    hidden: Vec<[i32; 3]>,
}
static RUNTIME: Mutex<Runtime> = Mutex::new(Runtime {
    anims: Vec::new(),
    hidden: Vec::new(),
});
/// Blocks placed, waiting for the window's world to show them: where, which state, when.
static PENDING: Mutex<Vec<([i32; 3], BlockStateId, Instant)>> = Mutex::new(Vec::new());
/// How long a placement waits for its block to arrive.
const PENDING_LIFETIME: Duration = Duration::from_millis(1500);

// The settings page's switches, kept in config/stupid_block_animations.txt.
static ENABLED: AtomicBool = AtomicBool::new(true);
static PLACE: AtomicBool = AtomicBool::new(true);
static BREAK: AtomicBool = AtomicBool::new(true);
static LOADED: AtomicBool = AtomicBool::new(false);
static DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
const FILE: &str = "stupid_block_animations.txt";

fn ensure_loaded() {
    if LOADED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Ok(dir) = Game::native_config_dir() else {
        return;
    };
    let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let on = value.trim() != "0";
        match key.trim() {
            "enabled" => ENABLED.store(on, Ordering::Relaxed),
            "place" => PLACE.store(on, Ordering::Relaxed),
            "break" => BREAK.store(on, Ordering::Relaxed),
            _ => {}
        }
    }
    *DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
}

fn save() {
    let Some(dir) = DIR.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return;
    };
    let b = |flag: &AtomicBool| u8::from(flag.load(Ordering::Relaxed));
    let text = format!(
        "enabled={}\nplace={}\nbreak={}\n",
        b(&ENABLED),
        b(&PLACE),
        b(&BREAK)
    );
    let _ = std::fs::write(dir.join(FILE), text);
}

fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

fn config() -> Config {
    let mut cfg = Config::default();
    cfg.place_enabled = PLACE.load(Ordering::Relaxed);
    cfg.break_enabled = BREAK.load(Ordering::Relaxed);
    cfg
}

/// The settings page: one button per switch, each showing its value.
pub fn setting_labels() -> Vec<String> {
    ensure_loaded();
    let word = |flag: &AtomicBool| if flag.load(Ordering::Relaxed) { "ON" } else { "OFF" };
    vec![
        format!("Block animations: {}", word(&ENABLED)),
        format!("Placing wobble: {}", word(&PLACE)),
        format!("Breaking wobble: {}", word(&BREAK)),
    ]
}

/// A settings button: the switch flips and is saved.
pub fn setting_click(button: usize) {
    ensure_loaded();
    let flag = match button {
        0 => &ENABLED,
        1 => &PLACE,
        2 => &BREAK,
        _ => return,
    };
    flag.fetch_xor(true, Ordering::Relaxed);
    save();
}

fn runtime() -> std::sync::MutexGuard<'static, Runtime> {
    RUNTIME.lock().unwrap_or_else(|e| e.into_inner())
}
fn pending() -> std::sync::MutexGuard<'static, Vec<([i32; 3], BlockStateId, Instant)>> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Blocks that are no model in the section mesh (a block entity draws them) or are no solid
/// piece to turn: left alone.
fn skipped(name: &str) -> bool {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    matches!(
        n,
        "water"
            | "lava"
            | "light"
            | "barrier"
            | "bell"
            | "enchanting_table"
            | "conduit"
            | "beacon"
            | "end_portal"
            | "end_gateway"
            | "decorated_pot"
            | "lectern"
            | "spawner"
            | "trial_spawner"
            | "vault"
            | "campfire"
            | "soul_campfire"
            | "brewing_stand"
    ) || n.contains("chest")
        || n.contains("sign")
        || n.contains("banner")
        || n.ends_with("_bed")
        || n.ends_with("_head")
        || n.ends_with("_skull")
        || n.ends_with("shulker_box")
}

fn same_block(game: &Game<'_>, a: BlockStateId, b: BlockStateId) -> bool {
    if a == b {
        return true;
    }
    let facts = game.res.facts();
    facts.get(a).name == facts.get(b).name
}

/// The other half of a door, which turns with it.
fn partner(game: &Game<'_>, pos: [i32; 3], state: BlockStateId) -> Option<[i32; 3]> {
    if !game.res.facts().get(state).name.ends_with("_door") {
        return None;
    }
    match game.native_block_state_property(state, "half")? {
        "lower" => Some([pos[0], pos[1] + 1, pos[2]]),
        "upper" => Some([pos[0], pos[1] - 1, pos[2]]),
        _ => None,
    }
}

/// The block's centre, or the middle of the whole door for a door's half.
fn pivot(game: &Game<'_>, state: BlockStateId) -> [f32; 3] {
    if game.res.facts().get(state).name.ends_with("_door") {
        match game.native_block_state_property(state, "half") {
            Some("lower") => return [0.5, 1.0, 0.5],
            Some("upper") => return [0.5, 0.0, 0.5],
            _ => {}
        }
    }
    [0.5, 0.5, 0.5]
}

/// The face the player is aiming at: the block's own when digging, the one beside it when placing.
fn aimed_face(game: &Game<'_>, pos: [i32; 3], placing: bool) -> [i32; 3] {
    match game.pick() {
        Some(hit) => {
            let target = if placing {
                [
                    hit.pos[0] + hit.face[0],
                    hit.pos[1] + hit.face[1],
                    hit.pos[2] + hit.face[2],
                ]
            } else {
                hit.pos
            };
            if target == pos { hit.face } else { [0, 1, 0] }
        }
        None => [0, 1, 0],
    }
}

/// The light a turned block is drawn with: the brightest of its own cell and its six neighbours,
/// sky and block light apart (a solid block's own cell is dark).
fn light_around(game: &Game<'_>, p: [i32; 3]) -> u32 {
    let (min_y, max_y) = (game.world.shape.min_y, game.world.shape.max_y());
    let (mut sky, mut block) = (0u8, 0u8);
    for d in [
        [0, 0, 0],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ] {
        let y = p[1] + d[1];
        if y < min_y || y >= max_y {
            continue;
        }
        let packed = game.world.light(p[0] + d[0], y, p[2] + d[2]);
        sky = sky.max(packed >> 4);
        block = block.max(packed & 15);
    }
    horizon_client::block_entity_render::vertex_light((sky << 4) | block)
}

/// Builds the section holding `p` again.
fn dirty(game: &mut Game<'_>, p: [i32; 3]) {
    let (min_y, max_y) = (game.world.shape.min_y, game.world.shape.max_y());
    if p[1] < min_y || p[1] >= max_y {
        return;
    }
    game.world
        .dirty_sections
        .insert((p[0] >> 4, (p[1] - min_y) >> 4, p[2] >> 4));
}

/// A block was placed, in this Game or another's. Any thread.
pub fn placed(pos: [i32; 3], state: BlockStateId) {
    let mut list = pending();
    if list.len() >= 64 {
        list.remove(0);
    }
    list.push((pos, state, Instant::now()));
}

/// Starts the swing of the block at `pos` (and a door's other half), or keeps a dig going.
fn begin(
    game: &Game<'_>,
    rt: &mut Runtime,
    pos: [i32; 3],
    state: BlockStateId,
    face: [i32; 3],
    kind: Kind,
    now: i64,
) {
    if game.world.is_air(state) || skipped(&game.res.facts().get(state).name) {
        return;
    }
    let signs = engine::signs(pos, now, kind as u32);
    let mut targets = vec![(pos, state)];
    if let Some(other) = partner(game, pos, state) {
        let other_state = game.world.block(other[0], other[1], other[2]);
        if same_block(game, other_state, state) {
            targets.push((other, other_state));
        }
    }
    for (p, s) in targets {
        match rt.anims.iter_mut().find(|a| a.pos == p) {
            Some(a) if kind == Kind::Break && a.kind == Kind::Break => {
                a.state = s.0;
                a.refresh(now);
            }
            // A placement that is still turning is not taken over by a dig.
            Some(a) if kind == Kind::Break && a.kind == Kind::Place => {}
            Some(a) => *a = Anim::new(p, s.0, face, kind, now, signs),
            None => rt.anims.push(Anim::new(p, s.0, face, kind, now, signs)),
        }
    }
}

/// Once a tick, in the window's Game.
pub fn tick(game: &mut Game<'_>) {
    if !game.native_window() {
        return;
    }
    ensure_loaded();
    let on = game.native_on(ID) && enabled();
    let cfg = config();
    let now = game.world.game_time;
    let mut guard = runtime();
    let rt = &mut *guard;
    if !on {
        rt.anims.clear();
        pending().clear();
    } else {
        // Placements whose block has arrived in the window's world start their wobble.
        let waiting = std::mem::take(&mut *pending());
        let mut still = Vec::new();
        for (pos, state, at) in waiting {
            let current = game.world.block(pos[0], pos[1], pos[2]);
            if !game.world.is_air(current) && same_block(game, current, state) {
                if cfg.place_enabled {
                    let face = aimed_face(game, pos, true);
                    begin(game, rt, pos, current, face, Kind::Place, now);
                }
            } else if at.elapsed() < PENDING_LIFETIME {
                still.push((pos, state, at));
            }
        }
        if !still.is_empty() {
            pending().extend(still);
        }
        // The block being dug keeps swinging while the digging goes on.
        if cfg.break_enabled
            && let Some((pos, ticks)) = game.mining.as_ref().map(|m| (m.pos, m.ticks))
            && ticks >= cfg.start_delay
        {
            let state = game.world.block(pos[0], pos[1], pos[2]);
            let face = aimed_face(game, pos, false);
            begin(game, rt, pos, state, face, Kind::Break, now);
        }
        // Ends what is over, and what lost its block.
        rt.anims.retain_mut(|a| {
            let current = game.world.block(a.pos[0], a.pos[1], a.pos[2]);
            if game.world.is_air(current) || !same_block(game, current, BlockStateId(a.state)) {
                return false;
            }
            a.state = current.0;
            a.step(&cfg, now) != Phase::Done
        });
    }
    // The mesher leaves out the blocks that are turning, and has them back when they are done.
    let mut want: Vec<[i32; 3]> = rt
        .anims
        .iter()
        .filter(|a| a.hidden())
        .map(|a| a.pos)
        .collect();
    want.sort_unstable();
    if want != rt.hidden {
        let changed: Vec<[i32; 3]> = want
            .iter()
            .filter(|p| !rt.hidden.contains(p))
            .chain(rt.hidden.iter().filter(|p| !want.contains(p)))
            .copied()
            .collect();
        horizon_client_render::native_stupid_block_animations_shared::set_hidden(&want);
        rt.hidden = want;
        for p in changed {
            dirty(game, p);
        }
    }
}

/// Every frame: the turned blocks, as block displays are drawn.
pub fn draw(
    game: &mut Game<'_>,
    camera: glam::DVec3,
    partial: f64,
    out: &mut Vec<horizon_client::mesher::Vertex>,
) {
    if !game.native_window() || !game.native_on(ID) || !enabled() {
        return;
    }
    let anims: Vec<Anim> = {
        let rt = runtime();
        if rt.anims.is_empty() {
            return;
        }
        rt.anims.clone()
    };
    let cfg = config();
    let now = game.world.game_time;
    game.mark_entity(out.len(), "minecraft:block_display");
    for a in &anims {
        let state = BlockStateId(a.state);
        if game.world.block(a.pos[0], a.pos[1], a.pos[2]) != state {
            continue;
        }
        let at = glam::DVec3::new(a.pos[0] as f64, a.pos[1] as f64, a.pos[2] as f64) - camera;
        if at.length_squared() > 64.0 * 64.0 {
            continue;
        }
        let pose = engine::pose(a.face, pivot(game, state), a.angles(&cfg, now, partial as f32));
        let matrix = glam::Mat4::from_translation(at.as_vec3()) * pose;
        if !matrix.is_finite() {
            continue;
        }
        let light = light_around(game, a.pos);
        // A full block's neighbours have no face towards it (they were left out of the mesh as
        // hidden by it), so the gaps its turning opens show nothing behind. A still core, a little
        // smaller than the block, fills them with the block's own look.
        if a.hidden() && game.res.facts().get(state).solid_render {
            let core = glam::Mat4::from_translation(at.as_vec3())
                * glam::Mat4::from_translation(glam::Vec3::splat(0.5))
                * glam::Mat4::from_scale(glam::Vec3::splat(0.9))
                * glam::Mat4::from_translation(glam::Vec3::splat(-0.5));
            game.block_model_vertices(state, 42, core, light, true, out);
        }
        // BlockModelResolver.update: model seed 42, as a block display's.
        game.block_model_vertices(state, 42, matrix, light, true, out);
    }
    game.mark_entity(out.len(), "");
}

#[cfg(test)]
mod engine_tests {
    use super::engine::*;

    #[test]
    fn easing_runs_from_full_to_nothing() {
        for easing in [Easing::Linear, Easing::EaseOut, Easing::EaseInOut] {
            assert_eq!(easing.apply(0.0), 1.0);
            assert!(easing.apply(1.0).abs() < 1e-6);
        }
        assert_eq!(Easing::Constant.apply(0.7), 1.0);
    }
    #[test]
    fn a_placement_starts_still_and_ends_in_a_handoff_at_rest() {
        let cfg = Config::default();
        let mut a = Anim::new([0, 0, 0], 1, [0, 1, 0], Kind::Place, 100, (1.0, 1.0));
        assert_eq!(a.angles(&cfg, 100, 0.0), [0.0, 0.0]);
        assert!(a.angles(&cfg, 102, 0.5)[0].abs() > 0.1);
        assert_eq!(a.step(&cfg, 103), Phase::Playing);
        assert!(a.hidden());
        assert_eq!(a.step(&cfg, 107), Phase::Handoff);
        assert!(!a.hidden());
        assert_eq!(a.angles(&cfg, 107, 0.0), [0.0, 0.0]);
        assert_eq!(a.step(&cfg, 109), Phase::Done);
    }
    #[test]
    fn a_dig_that_is_not_refreshed_eases_back_and_ends() {
        let cfg = Config::default();
        let mut a = Anim::new([0, 0, 0], 1, [0, 1, 0], Kind::Break, 0, (1.0, -1.0));
        for now in 0..=2 {
            assert_eq!(a.step(&cfg, now), Phase::Playing);
        }
        assert_eq!(a.step(&cfg, 3), Phase::Playing);
        assert!(a.release.is_some());
        a.refresh(4);
        assert!(a.release.is_none());
        assert_eq!(a.step(&cfg, 5), Phase::Playing);
        let mut now = 6;
        while a.step(&cfg, now) == Phase::Playing {
            now += 1;
            assert!(now < 40);
        }
        assert_eq!(a.step(&cfg, now + 2), Phase::Done);
    }
    #[test]
    fn signs_are_steady_and_axes_are_unit() {
        assert_eq!(signs([1, 2, 3], 10, 0), signs([1, 2, 3], 10, 0));
        for face in [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]] {
            let (h, v) = axes(face);
            let len = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            assert_eq!((len(h), len(v)), (1.0, 1.0));
        }
    }
}
