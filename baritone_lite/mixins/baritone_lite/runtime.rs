// Baritone Lite: walks to a place (`/baritone goto x y z`) or mines the nearest
// block of a kind (`/baritone mine diamond_ore`) by pressing the same keys you
// would. For your own worlds. It plans over plain terrain (walk, jump up one
// block, drop up to three, swim); it does not place or break blocks to get
// somewhere, except the block it is mining.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Mutex;

pub const ID: &str = "baritone_lite";
pub const NAME: &str = "Baritone Lite";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str =
    "Auto-walk and auto-mine. /baritone goto <x y z>, /baritone mine <block>, /baritone stop.";

// ---- planning (no game types) -------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    Open,
    Solid,
    Water,
    Danger,
}

pub trait Grid {
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell;
}

pub type P = [i32; 3];

fn passable(c: Cell) -> bool {
    matches!(c, Cell::Open | Cell::Water)
}

pub fn standable(g: &impl Grid, p: P) -> bool {
    let feet = g.cell(p[0], p[1], p[2]);
    let head = g.cell(p[0], p[1] + 1, p[2]);
    let below = g.cell(p[0], p[1] - 1, p[2]);
    passable(feet) && passable(head) && (below == Cell::Solid || feet == Cell::Water)
}

#[derive(Clone, Copy, Debug)]
pub enum Goal {
    At(P),
    Column(i32, i32),
}

impl Goal {
    pub fn reached(self, p: P) -> bool {
        match self {
            Goal::At(g) => p[0] == g[0] && p[2] == g[2] && (p[1] - g[1]).abs() <= 1,
            Goal::Column(x, z) => p[0] == x && p[2] == z,
        }
    }
    fn h(self, p: P) -> f32 {
        let (gx, gy, gz) = match self {
            Goal::At(g) => (g[0], g[1], g[2]),
            Goal::Column(x, z) => (x, p[1], z),
        };
        let dx = (p[0] - gx).abs() as f32;
        let dz = (p[2] - gz).abs() as f32;
        let dy = (p[1] - gy).abs() as f32;
        let (a, b) = if dx > dz { (dx, dz) } else { (dz, dx) };
        a + 0.414 * b + dy * 1.5
    }
}

fn moves(g: &impl Grid, p: P, out: &mut Vec<(P, f32)>) {
    out.clear();
    let [x, y, z] = p;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let (nx, nz) = (x + dx, z + dz);
        let same = [nx, y, nz];
        if standable(g, same) {
            let wet = if g.cell(nx, y, nz) == Cell::Water { 2.0 } else { 1.0 };
            out.push((same, wet));
            continue;
        }
        // One up: headroom over the start, then the step.
        let up = [nx, y + 1, nz];
        if passable(g.cell(x, y + 2, z)) && standable(g, up) && g.cell(nx, y, nz) == Cell::Solid {
            out.push((up, 2.0));
            continue;
        }
        // Down one to three.
        if passable(g.cell(nx, y, nz)) && passable(g.cell(nx, y + 1, nz)) {
            for k in 1..=3 {
                if !passable(g.cell(nx, y - k, nz)) {
                    break;
                }
                let d = [nx, y - k, nz];
                if standable(g, d) {
                    out.push((d, 1.0 + 0.6 * k as f32));
                    break;
                }
            }
        }
    }
    for (dx, dz) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        let side = |a: i32, b: i32| passable(g.cell(a, y, b)) && passable(g.cell(a, y + 1, b));
        if side(x + dx, z) && side(x, z + dz) {
            let d = [x + dx, y, z + dz];
            if standable(g, d) {
                out.push((d, 1.414));
            }
        }
    }
}

pub struct Plan {
    pub path: Vec<P>,
    /// False when the search ran out of nodes: the path ends at the closest
    /// point it found.
    pub complete: bool,
}

pub fn find(g: &impl Grid, start: P, goal: Goal, limit: usize) -> Option<Plan> {
    let key = |c: f32| (c * 100.0) as u32;
    let mut best: HashMap<P, (f32, P)> = HashMap::new();
    let mut open = BinaryHeap::new();
    best.insert(start, (0.0, start));
    open.push(Reverse((key(goal.h(start)), start)));
    let mut closest = (goal.h(start), start);
    let mut scratch = Vec::new();
    let mut expanded = 0usize;
    while let Some(Reverse((_, p))) = open.pop() {
        if goal.reached(p) {
            return Some(Plan { path: unwind(&best, p), complete: true });
        }
        expanded += 1;
        if expanded > limit {
            break;
        }
        let g_here = best[&p].0;
        moves(g, p, &mut scratch);
        for &(n, cost) in &scratch {
            let g_new = g_here + cost;
            if best.get(&n).is_none_or(|(old, _)| g_new < *old) {
                best.insert(n, (g_new, p));
                let h = goal.h(n);
                if h < closest.0 {
                    closest = (h, n);
                }
                open.push(Reverse((key(g_new + h), n)));
            }
        }
    }
    if closest.1 == start {
        return None;
    }
    Some(Plan { path: unwind(&best, closest.1), complete: false })
}

fn unwind(best: &HashMap<P, (f32, P)>, end: P) -> Vec<P> {
    let mut path = vec![end];
    let mut at = end;
    while let Some(&(_, parent)) = best.get(&at) {
        if parent == at {
            break;
        }
        path.push(parent);
        at = parent;
    }
    path.reverse();
    path
}

// ---- aiming -----------------------------------------------------------------

fn wrap(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

/// Yaw that faces (dx, dz): 0 is south (+z), 90 west (-x).
pub fn yaw_to(dx: f64, dz: f64) -> f32 {
    (-dx).atan2(dz).to_degrees() as f32
}

pub fn pitch_to(dy: f64, flat: f64) -> f32 {
    (-dy).atan2(flat.max(1e-6)).to_degrees() as f32
}

/// `cur` turned toward `target` by at most `max` degrees.
pub fn turn(cur: f32, target: f32, max: f32) -> f32 {
    cur + wrap(target - cur).clamp(-max, max)
}

pub fn parse_coord(word: &str, here: f64) -> Option<i32> {
    if let Some(rest) = word.strip_prefix('~') {
        let off: f64 = if rest.is_empty() { 0.0 } else { rest.parse().ok()? };
        return Some((here + off).floor() as i32);
    }
    word.parse::<f64>().ok().map(|v| v.floor() as i32)
}

/// Whether the block `name` is what `want` asks for: `diamond_ore`,
/// `minecraft:diamond_ore`, and the deepslate kind of an ore.
pub fn matches_block(name: &str, want: &str) -> bool {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    let want = want.strip_prefix("minecraft:").unwrap_or(want);
    name == want || (want.ends_with("_ore") && name.strip_prefix("deepslate_") == Some(want))
}

// ---- the pilot ----------------------------------------------------------------

#[derive(Clone)]
enum Task {
    Idle,
    Goto(Goal),
    Mine { name: String, left: u32 },
}

struct Mining {
    ore: P,
    stand: P,
    ticks: u32,
    started: bool,
}

struct Pilot {
    task: Task,
    path: Vec<P>,
    at: usize,
    complete: bool,
    last: [f64; 2],
    still: u32,
    fails: u8,
    mining: Option<Mining>,
    skip: Vec<P>,
    pressed: Vec<winit::keyboard::KeyCode>,
}

static PILOT: Mutex<Option<Pilot>> = Mutex::new(None);

fn pilot() -> std::sync::MutexGuard<'static, Option<Pilot>> {
    let mut g = PILOT.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(Pilot {
            task: Task::Idle,
            path: Vec::new(),
            at: 0,
            complete: true,
            last: [0.0; 2],
            still: 0,
            fails: 0,
            mining: None,
            skip: Vec::new(),
            pressed: Vec::new(),
        });
    }
    g
}

impl Pilot {
    fn reset_path(&mut self) {
        self.path.clear();
        self.at = 0;
        self.still = 0;
    }
    fn idle(&mut self) {
        self.task = Task::Idle;
        self.mining = None;
        self.skip.clear();
        self.fails = 0;
        self.reset_path();
    }
}

// ---- the world as a grid --------------------------------------------------------

struct Terrain<'a, 'g>(&'a crate::game::Game<'g>);

fn classify(name: &str, full: bool) -> Cell {
    let n = name.strip_prefix("minecraft:").unwrap_or(name);
    if n == "water" || n == "bubble_column" || n == "kelp" || n == "seagrass" || n == "tall_seagrass" {
        return Cell::Water;
    }
    if n.contains("lava")
        || n.contains("fire")
        || n.contains("cactus")
        || n == "magma_block"
        || n == "sweet_berry_bush"
        || n == "powder_snow"
        || n == "cobweb"
        || n == "wither_rose"
        || n == "pointed_dripstone"
        || n == "campfire"
        || n == "soul_campfire"
    {
        return Cell::Danger;
    }
    if full || n.ends_with("_fence") || n.ends_with("_wall") || n.ends_with("_fence_gate") {
        return Cell::Solid;
    }
    Cell::Open
}

impl Grid for Terrain<'_, '_> {
    fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
        let game = self.0;
        let state = game.world.block(x, y, z);
        let facts = game.res.facts();
        if facts.is_air(state) {
            return Cell::Open;
        }
        let f = facts.get(state);
        classify(&f.name, f.full_collision)
    }
}

fn say(game: &mut crate::game::Game<'_>, text: &str) {
    game.native_chat(&format!("[Baritone] {text}"));
}

struct Me {
    x: f64,
    y: f64,
    z: f64,
}

fn me_of(game: &crate::game::Game<'_>) -> Option<Me> {
    let p = game.native_player()?;
    Some(Me { x: p.x, y: p.y, z: p.z })
}

fn feet(me: &Me) -> P {
    [me.x.floor() as i32, (me.y + 0.01).floor() as i32, me.z.floor() as i32]
}

const MOVE_KEYS: [winit::keyboard::KeyCode; 4] = [
    winit::keyboard::KeyCode::KeyW,
    winit::keyboard::KeyCode::KeyA,
    winit::keyboard::KeyCode::KeyS,
    winit::keyboard::KeyCode::KeyD,
];

fn press(game: &mut crate::game::Game<'_>, p: &mut Pilot, key: winit::keyboard::KeyCode) {
    game.keys.press(key, horizon_client::held::Source::Mod);
    p.pressed.push(key);
}

/// Called after the player's tick: let go of what the pilot pressed.
pub fn release(game: &mut crate::game::Game<'_>) {
    let mut g = pilot();
    let Some(p) = g.as_mut() else { return };
    for key in p.pressed.drain(..) {
        game.keys.release(&key, horizon_client::held::Source::Mod);
    }
}

// ---- commands -------------------------------------------------------------------

pub fn command(game: &mut crate::game::Game<'_>, args: &[&str]) {
    let Some(me) = me_of(game) else {
        return;
    };
    match args {
        ["stop"] | ["cancel"] => {
            let mut g = pilot();
            if let Some(p) = g.as_mut() {
                if p.mining.is_some() {
                    game.remote_continue_attack(false);
                }
                p.idle();
            }
            drop(g);
            say(game, "stopped");
        }
        ["status"] => {
            let text = match pilot().as_ref().map(|p| p.task.clone()) {
                Some(Task::Goto(_)) => "walking".to_string(),
                Some(Task::Mine { name, left }) => format!("mining {name}, {left} to go"),
                _ => "idle".to_string(),
            };
            say(game, &text);
        }
        ["goto", rest @ ..] => {
            let here = [me.x, me.y, me.z];
            let goal = match rest {
                [x, z] => match (parse_coord(x, here[0]), parse_coord(z, here[2])) {
                    (Some(x), Some(z)) => Some(Goal::Column(x, z)),
                    _ => None,
                },
                [x, y, z] => match (
                    parse_coord(x, here[0]),
                    parse_coord(y, here[1]),
                    parse_coord(z, here[2]),
                ) {
                    (Some(x), Some(y), Some(z)) => Some(Goal::At([x, y, z])),
                    _ => None,
                },
                _ => None,
            };
            let Some(goal) = goal else {
                say(game, "usage: /baritone goto <x> <y> <z> or <x> <z> (~ for here)");
                return;
            };
            let mut g = pilot();
            if let Some(p) = g.as_mut() {
                p.idle();
                p.task = Task::Goto(goal);
            }
            drop(g);
            say(game, "going");
        }
        ["mine", name, rest @ ..] => {
            let left = rest.first().and_then(|n| n.parse().ok()).unwrap_or(32u32).clamp(1, 1000);
            let mut g = pilot();
            if let Some(p) = g.as_mut() {
                p.idle();
                p.task = Task::Mine { name: (*name).to_string(), left };
            }
            drop(g);
            say(game, &format!("mining {name}"));
        }
        _ => say(
            game,
            "/baritone goto <x y z | x z> | mine <block> [count] | stop | status",
        ),
    }
}

// ---- the tick -------------------------------------------------------------------

const NODE_LIMIT: usize = 25_000;
const SEARCH: i32 = 24;
const REACH: f64 = 4.3;

pub fn drive(game: &mut crate::game::Game<'_>) {
    if !game.native_on(ID) || game.screen != crate::game::Screen::Playing {
        return;
    }
    let mut g = pilot();
    let Some(p) = g.as_mut() else { return };
    if matches!(p.task, Task::Idle) {
        return;
    }
    let Some(me) = me_of(game) else { return };
    if MOVE_KEYS
        .iter()
        .any(|k| game.keys.held_by(k, horizon_client::held::Source::Keyboard))
    {
        if p.mining.is_some() {
            game.remote_continue_attack(false);
        }
        p.idle();
        say(game, "stopped, you moved");
        return;
    }
    let here = feet(&me);

    // Choose or finish a mining target.
    if let Task::Mine { name, left } = p.task.clone() {
        if left == 0 {
            p.idle();
            say(game, "done");
            return;
        }
        if p.mining.is_none() {
            match pick_ore(game, p, &name, here) {
                Some(m) => {
                    p.mining = Some(m);
                    p.reset_path();
                }
                None => {
                    p.idle();
                    say(game, &format!("no reachable {name} within {SEARCH} blocks"));
                    return;
                }
            }
        }
        if let Some(m) = p.mining.as_mut() {
            let stand = m.stand;
            let near = here[0] == stand[0] && here[2] == stand[2] && (me.y - f64::from(stand[1])).abs() < 1.3;
            if near {
                if dig(game, m, &me) {
                    let ore = m.ore;
                    p.mining = None;
                    p.skip.push(ore);
                    if let Task::Mine { left, .. } = &mut p.task {
                        *left -= 1;
                    }
                } else if p.mining.as_ref().is_some_and(|m| m.ticks > 500) {
                    let ore = p.mining.take().map(|m| m.ore);
                    game.remote_continue_attack(false);
                    p.skip.extend(ore);
                }
                return;
            }
        }
    }

    // Where to walk.
    let goal = match (&p.task, &p.mining) {
        (_, Some(m)) => Goal::At(m.stand),
        (Task::Goto(goal), _) => *goal,
        _ => return,
    };
    if goal.reached(here) && p.at >= p.path.len() && p.complete {
        if matches!(p.task, Task::Goto(_)) {
            p.idle();
            say(game, "arrived");
        }
        return;
    }
    if p.at >= p.path.len() {
        let plan = find(&Terrain(game), here, goal, NODE_LIMIT);
        match plan {
            Some(plan) if plan.path.len() > 1 || goal.reached(here) => {
                p.path = plan.path;
                p.at = p.path.len().min(1);
                p.complete = plan.complete;
                p.still = 0;
            }
            _ => {
                p.fails += 1;
                if p.fails >= 3 {
                    p.idle();
                    say(game, "no path");
                }
                return;
            }
        }
    }
    walk(game, p, &me);
}

fn walk(game: &mut crate::game::Game<'_>, p: &mut Pilot, me: &Me) {
    use winit::keyboard::KeyCode as K;
    while p.at < p.path.len() {
        let n = p.path[p.at];
        let d = ((me.x - f64::from(n[0]) - 0.5).powi(2) + (me.z - f64::from(n[2]) - 0.5).powi(2)).sqrt();
        if d < 0.35 && (me.y - f64::from(n[1])).abs() < 1.0 {
            p.at += 1;
        } else {
            break;
        }
    }
    if p.at >= p.path.len() {
        p.reset_path();
        return;
    }
    let n = p.path[p.at];
    let (cx, cz) = (f64::from(n[0]) + 0.5, f64::from(n[2]) + 0.5);
    let want = yaw_to(cx - me.x, cz - me.z);
    game.yaw = turn(game.yaw, want, 55.0);
    game.pitch = turn(game.pitch, 0.0, 20.0);
    let facing = wrap(want - game.yaw).abs() < 35.0;
    // Stuck: barely moved for a while.
    let moved = ((me.x - p.last[0]).powi(2) + (me.z - p.last[1]).powi(2)).sqrt();
    p.last = [me.x, me.z];
    if facing && moved < 0.01 {
        p.still += 1;
    } else {
        p.still = 0;
    }
    if p.still > 40 {
        p.reset_path();
        p.fails += 1;
        if p.fails >= 6 {
            if p.mining.is_some() {
                game.remote_continue_attack(false);
            }
            p.idle();
            say(game, "stuck");
        }
        return;
    }
    if facing {
        press(game, p, K::KeyW);
        let straight = p
            .path
            .get(p.at + 1)
            .is_some_and(|m| m[1] == n[1] && (m[0] - n[0]).abs() + (m[2] - n[2]).abs() <= 1);
        if straight && p.at + 1 < p.path.len() {
            press(game, p, K::ControlLeft);
        }
        let up = n[1] > (me.y + 0.01).floor() as i32;
        if up || p.still > 10 {
            press(game, p, K::Space);
        }
    }
}

/// Finds the nearest ore with a reachable standing place.
fn pick_ore(game: &crate::game::Game<'_>, p: &mut Pilot, name: &str, here: P) -> Option<Mining> {
    let facts = game.res.facts();
    let mut found: Vec<(i32, P)> = Vec::new();
    for x in here[0] - SEARCH..=here[0] + SEARCH {
        for z in here[2] - SEARCH..=here[2] + SEARCH {
            for y in (here[1] - SEARCH).max(-64)..=here[1] + SEARCH {
                let state = game.world.block(x, y, z);
                if facts.is_air(state) || p.skip.contains(&[x, y, z]) {
                    continue;
                }
                if matches_block(&facts.get(state).name, name) {
                    let d = [x - here[0], y - here[1], z - here[2]];
                    found.push((d[0] * d[0] + d[1] * d[1] + d[2] * d[2], [x, y, z]));
                }
            }
        }
    }
    found.sort();
    let terrain = Terrain(game);
    for (_, ore) in found.into_iter().take(8) {
        let [x, y, z] = ore;
        let stands = [
            [x + 1, y, z], [x - 1, y, z], [x, y, z + 1], [x, y, z - 1],
            [x + 1, y - 1, z], [x - 1, y - 1, z], [x, y - 1, z + 1], [x, y - 1, z - 1],
            [x, y + 1, z],
        ];
        for stand in stands {
            if !standable(&terrain, stand) {
                continue;
            }
            if let Some(plan) = find(&terrain, here, Goal::At(stand), NODE_LIMIT) {
                if plan.complete {
                    return Some(Mining { ore, stand, ticks: 0, started: false });
                }
            }
        }
    }
    None
}

/// Looks at the ore and digs. True once the block is gone.
fn dig(
    game: &mut crate::game::Game<'_>,
    m: &mut Mining,
    me: &Me,
) -> bool {
    let c = [f64::from(m.ore[0]) + 0.5, f64::from(m.ore[1]) + 0.5, f64::from(m.ore[2]) + 0.5];
    let eye = [me.x, me.y + 1.62, me.z];
    let d = [c[0] - eye[0], c[1] - eye[1], c[2] - eye[2]];
    let flat = (d[0] * d[0] + d[2] * d[2]).sqrt();
    if (flat * flat + d[1] * d[1]).sqrt() > REACH {
        m.ticks += 5;
    }
    game.yaw = yaw_to(d[0], d[2]);
    game.pitch = pitch_to(d[1], flat);
    let state = game.world.block(m.ore[0], m.ore[1], m.ore[2]);
    if game.res.facts().is_air(state) {
        game.remote_continue_attack(false);
        return true;
    }
    m.ticks += 1;
    if !m.started {
        m.started = true;
        game.remote_start_attack();
    }
    game.remote_continue_attack(true);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// y < 0 solid, a wall at x == 3 for |z| < 5 up to y 3, a one-block step at x == 6.
    struct Flat;
    impl Grid for Flat {
        fn cell(&self, x: i32, y: i32, z: i32) -> Cell {
            if x == 1 && z == 0 && y == -1 {
                return Cell::Danger;
            }
            if y < 0 || (x >= 6 && y == 0) {
                return Cell::Solid;
            }
            if x == 3 && z.abs() < 5 && (0..3).contains(&y) {
                return Cell::Solid;
            }
            Cell::Open
        }
    }

    #[test]
    fn walks_around_a_wall() {
        let plan = find(&Flat, [0, 0, 0], Goal::At([4, 0, 0]), 20_000).unwrap();
        assert!(plan.complete);
        assert_eq!(*plan.path.last().unwrap(), [4, 0, 0]);
        assert!(plan.path.iter().all(|p| !(p[0] == 3 && p[2].abs() < 5 && p[1] < 3)));
    }

    #[test]
    fn steps_up_a_block() {
        let plan = find(&Flat, [5, 0, 0], Goal::At([7, 1, 0]), 20_000).unwrap();
        assert!(plan.complete);
        assert!(plan.path.contains(&[6, 1, 0]));
    }

    #[test]
    fn never_stands_on_danger() {
        let plan = find(&Flat, [0, 0, 0], Goal::At([2, 0, 0]), 20_000).unwrap();
        assert!(!plan.path.contains(&[1, 0, 0]));
    }

    #[test]
    fn a_far_goal_gives_a_partial_path() {
        let plan = find(&Flat, [0, 0, 0], Goal::Column(-500, 0), 300).unwrap();
        assert!(!plan.complete);
        assert!(plan.path.len() > 2);
    }

    #[test]
    fn aiming_matches_the_game_convention() {
        assert!((yaw_to(0.0, 1.0)).abs() < 1e-4); // south
        assert!((yaw_to(-1.0, 0.0) - 90.0).abs() < 1e-3); // west
        assert!(pitch_to(-1.0, 1.0) > 40.0 || pitch_to(-1.0, 1.0) < -40.0);
        assert!((turn(170.0, -170.0, 30.0) - 190.0).abs() < 1e-3);
        assert_eq!(turn(0.0, 10.0, 30.0), 10.0);
    }

    #[test]
    fn coordinates_and_block_names() {
        assert_eq!(parse_coord("~", 10.7), Some(10));
        assert_eq!(parse_coord("~-3", 10.7), Some(7));
        assert_eq!(parse_coord("12", 0.0), Some(12));
        assert_eq!(parse_coord("x", 0.0), None);
        assert!(matches_block("minecraft:deepslate_iron_ore", "iron_ore"));
        assert!(matches_block("minecraft:oak_log", "minecraft:oak_log"));
        assert!(!matches_block("minecraft:stone", "iron_ore"));
    }

    #[test]
    fn blocks_are_classified() {
        assert_eq!(classify("minecraft:lava", false), Cell::Danger);
        assert_eq!(classify("minecraft:stone", true), Cell::Solid);
        assert_eq!(classify("minecraft:oak_fence", false), Cell::Solid);
        assert_eq!(classify("minecraft:short_grass", false), Cell::Open);
        assert_eq!(classify("minecraft:water", false), Cell::Water);
    }
}
