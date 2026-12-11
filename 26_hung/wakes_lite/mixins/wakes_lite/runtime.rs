// Wakes Lite: foam trails behind a swimmer or a boat on the water. Flat, translucent white
// quads on the water surface; no textures. Inspired by Wakes (Goby56); no code is copied.

use std::sync::Mutex;
use std::time::Instant;

pub const ID: &str = "wakes_lite";
pub const NAME: &str = "Wakes Lite";
pub const VERSION: &str = "0.1.0";
pub const DESCRIPTION: &str = "Foam wakes behind you when you swim or sail. Flat white shapes, no textures.";

/// Most foam pieces alive at once.
pub const MAX_NODES: usize = 600;
/// Seconds a piece lives.
pub const LIFE: f64 = 2.6;
/// Slowest speed, in blocks a second, that leaves a wake.
pub const MIN_SPEED: f64 = 0.7;
/// Blocks travelled between two pairs of pieces.
pub const STEP: f64 = 0.3;
/// Sideways drift of a piece, blocks a second.
pub const DRIFT: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Unit direction of travel when it was left.
    pub fwd: [f64; 2],
    /// Unit direction it drifts: out to one side.
    pub side: [f64; 2],
    pub born: f64,
}

pub struct Wake {
    nodes: Vec<Node>,
    last: Option<(f64, f64, f64)>,
    carry: f64,
}

fn unit(v: [f64; 2]) -> [f64; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l < 1e-9 {
        [1.0, 0.0]
    } else {
        [v[0] / l, v[1] / l]
    }
}

impl Wake {
    pub const fn new() -> Wake {
        Wake { nodes: Vec::new(), last: None, carry: 0.0 }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.last = None;
        self.carry = 0.0;
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// The swimmer is at (`x`, `z`) at time `t` seconds; `surface` is the water surface under
    /// them (None when they are not on water).
    pub fn update(&mut self, x: f64, z: f64, t: f64, surface: Option<f64>) {
        self.nodes.retain(|n| t - n.born < LIFE);
        let previous = self.last;
        let Some(y) = surface else {
            self.last = None;
            self.carry = 0.0;
            return;
        };
        self.last = Some((x, z, t));
        let Some((px, pz, pt)) = previous else {
            return;
        };
        let (dx, dz, dt) = (x - px, z - pz, t - pt);
        let dist = (dx * dx + dz * dz).sqrt();
        if dt <= 1e-4 || dist > 8.0 || dist / dt < MIN_SPEED {
            return;
        }
        let fwd = unit([dx, dz]);
        self.carry += dist;
        while self.carry >= STEP {
            self.carry -= STEP;
            for sign in [1.0, -1.0] {
                if self.nodes.len() >= MAX_NODES {
                    self.nodes.remove(0);
                }
                self.nodes.push(Node {
                    x,
                    y: y + 0.02,
                    z,
                    fwd,
                    side: [-fwd[1] * sign, fwd[0] * sign],
                    born: t,
                });
            }
        }
    }

    /// The foam alive at `t`, as the four corners of a flat quad and its opacity 0 to 1.
    pub fn shapes(&self, t: f64) -> Vec<([[f64; 3]; 4], f32)> {
        self.nodes.iter().filter_map(|n| crest(n, t)).collect()
    }
}

/// One piece at time `t`: a short crest leaning back from the boat's path, drifting out and
/// fading.
pub fn crest(n: &Node, t: f64) -> Option<([[f64; 3]; 4], f32)> {
    let age = t - n.born;
    if !(0.0..LIFE).contains(&age) {
        return None;
    }
    let k = age / LIFE;
    let centre = [n.x + n.side[0] * DRIFT * age, n.z + n.side[1] * DRIFT * age];
    let axis = unit([-n.fwd[0] * 0.55 + n.side[0] * 0.85, -n.fwd[1] * 0.55 + n.side[1] * 0.85]);
    let across = [-axis[1], axis[0]];
    let half_len = 0.3 + 0.35 * k;
    let half_wid = 0.07 + 0.05 * k;
    let corner = |a: f64, b: f64| {
        [
            centre[0] + axis[0] * half_len * a + across[0] * half_wid * b,
            n.y,
            centre[1] + axis[1] * half_len * a + across[1] * half_wid * b,
        ]
    };
    let alpha = ((1.0 - k).powf(1.5) * 0.6) as f32;
    Some(([corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0), corner(-1.0, 1.0)], alpha))
}

pub static WAKE: Mutex<Wake> = Mutex::new(Wake::new());
pub static START: Mutex<Option<Instant>> = Mutex::new(None);

pub fn wake() -> std::sync::MutexGuard<'static, Wake> {
    WAKE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Seconds since the first call.
pub fn now() -> f64 {
    let mut start = START.lock().unwrap_or_else(|e| e.into_inner());
    start.get_or_insert_with(Instant::now).elapsed().as_secs_f64()
}

/// 0xAARRGGBB white at `alpha` 0 to 1.
pub fn white(alpha: f32) -> u32 {
    (((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24) | 0x00FF_FFFF
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moving_swimmer_leaves_pairs() {
        let mut w = Wake::new();
        w.update(0.0, 0.0, 0.0, Some(63.0));
        for i in 1..=20 {
            let t = i as f64 * 0.05;
            w.update(i as f64 * 0.1, 0.0, t, Some(63.0)); // 2 blocks a second
        }
        assert!(w.len() >= 10 && w.len() % 2 == 0, "{}", w.len());
    }

    #[test]
    fn standing_still_or_on_land_leaves_nothing() {
        let mut w = Wake::new();
        for i in 0..40 {
            w.update(0.0, 0.0, i as f64 * 0.05, Some(63.0));
        }
        assert_eq!(w.len(), 0);
        for i in 0..40 {
            w.update(i as f64, 0.0, i as f64 * 0.05, None);
        }
        assert_eq!(w.len(), 0);
    }

    #[test]
    fn a_teleport_leaves_nothing_and_pieces_expire() {
        let mut w = Wake::new();
        w.update(0.0, 0.0, 0.0, Some(63.0));
        w.update(500.0, 0.0, 0.05, Some(63.0));
        assert_eq!(w.len(), 0);
        w.update(500.0, 0.0, 0.1, Some(63.0));
        w.update(501.0, 0.0, 0.2, Some(63.0));
        assert!(w.len() > 0);
        w.update(501.0, 0.0, 100.0, None);
        assert_eq!(w.len(), 0);
    }

    #[test]
    fn the_cap_holds() {
        let mut w = Wake::new();
        w.update(0.0, 0.0, 0.0, Some(63.0));
        for i in 1..2000 {
            w.update(i as f64 * 0.2, 0.0, i as f64 * 0.001, Some(63.0));
        }
        assert!(w.len() <= MAX_NODES);
    }

    #[test]
    fn crests_fade_and_stay_on_the_surface() {
        let n = Node { x: 0.0, y: 63.02, z: 0.0, fwd: [1.0, 0.0], side: [0.0, 1.0], born: 0.0 };
        let (q0, a0) = crest(&n, 0.0).unwrap();
        let (q1, a1) = crest(&n, LIFE * 0.9).unwrap();
        assert!(a0 > a1 && a1 > 0.0);
        assert!(crest(&n, LIFE + 0.1).is_none());
        for c in q0.iter().chain(q1.iter()) {
            assert!((c[1] - 63.02).abs() < 1e-9 && c[0].is_finite() && c[2].is_finite());
        }
        // It drifted out sideways (+z) as it aged.
        assert!(q1[0][2] > q0[0][2] + 0.5);
        assert_eq!(white(1.0), 0xFFFF_FFFF);
        assert_eq!(white(0.0), 0x00FF_FFFF);
    }
}
