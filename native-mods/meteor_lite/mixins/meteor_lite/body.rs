// Meteor Lite's body modules: the game's tick writes the settings, the motion
// tick reads them. Pure standard library, so it compiles wherever motion does.
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

static FLY: AtomicBool = AtomicBool::new(false);
static SPEED: AtomicBool = AtomicBool::new(false);
static NOFALL: AtomicBool = AtomicBool::new(false);
static NOCLIP: AtomicBool = AtomicBool::new(false);
static FLY_OWNED: AtomicBool = AtomicBool::new(false);
static NOCLIP_OWNED: AtomicBool = AtomicBool::new(false);
static FLY_MULT: AtomicU32 = AtomicU32::new(0);
static SPEED_MULT: AtomicU32 = AtomicU32::new(0);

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

/// The settings for the next motion ticks.
pub fn set(fly: bool, speed: bool, no_fall: bool, noclip: bool, fly_mult: f32, speed_mult: f32) {
    FLY.store(fly, Relaxed);
    SPEED.store(speed, Relaxed);
    NOFALL.store(no_fall, Relaxed);
    NOCLIP.store(noclip, Relaxed);
    FLY_MULT.store(fly_mult.to_bits(), Relaxed);
    SPEED_MULT.store(speed_mult.to_bits(), Relaxed);
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fly_sets_and_clears_the_body() {
        let mut fl = false;
        let (mut fs, mut sp, mut fd, mut vx, mut vz) = (0.05f32, false, 5.0f64, 0.0, 0.0);
        set(true, false, true, false, 3.0, 1.6);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vz: &mut vz, on_ground: false, moving: false });
        assert!(fl && fd == 0.0 && (fs - 0.15).abs() < 1e-6);
        set(false, false, false, false, 3.0, 1.6);
        body(Body { flying: &mut fl, flying_speed: &mut fs, spectator: &mut sp, fall_distance: &mut fd, vx: &mut vx, vz: &mut vz, on_ground: false, moving: false });
        assert!(!fl && (fs - 0.05).abs() < 1e-6);
    }
}
