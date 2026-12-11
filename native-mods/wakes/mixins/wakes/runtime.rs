// Wakes: splashes and wakes while boats travel on water. An original mod
// written for Horizon's tick hook, taking only the idea of boat wakes (the
// spirit of the GPL-3.0 Wakes): every tick reads the boats' own positions
// and velocities, and a boat under way on water leaves a foam trail behind
// it, throws spray from its bow and keeps bubbles under its hull. Faster
// boats leave a longer, livelier wake. Vanilla particles only, the bow
// spray and the whole effect on the mod's page. No code, assets or feature
// list from the original.
use super::Game;
use horizon_client::particles::{ParticleOptions, ParticleType as T};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "wakes";
const NAME: &str = "Wakes";
const VERSION: &str = "1.1.0";

// ---- settings -----------------------------------------------------------------------

static SPRAY: AtomicBool = AtomicBool::new(true);
static ON: AtomicBool = AtomicBool::new(true);

static SETTINGS_KEPT: Mutex<Option<()>> = Mutex::new(None);

fn flag(game: &Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |v| v.trim() != "false")
}

/// The player's choices, read once per session (the page writes through).
pub(super) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    SPRAY.store(flag(game, "spray", true), Ordering::Relaxed);
    ON.store(flag(game, "on", true), Ordering::Relaxed);
}

fn store(game: &mut Game<'_>) {
    let b = |v: bool| if v { "true" } else { "false" };
    for (key, v) in [("spray", SPRAY.load(Ordering::Relaxed)), ("on", ON.load(Ordering::Relaxed))] {
        game.native_set_setting(ID, key, b(v));
    }
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// ---- the wake -----------------------------------------------------------------------

static TICKS: AtomicU32 = AtomicU32::new(0);
static SEED: Mutex<u32> = Mutex::new(0x3A7E5_05);

fn rng() -> u32 {
    let mut s = SEED.lock().unwrap_or_else(|e| e.into_inner());
    *s = s.wrapping_mul(1_934_605_431).wrapping_add(7_727_589);
    *s
}

fn spawn(game: &mut Game<'_>, ty: T, p: [f64; 3], v: [f64; 3]) {
    game.particles.create(&ParticleOptions::simple(ty), p, v);
}

/// Every game tick: each boat's position and velocity, and a boat under way
/// on water leaves its wake. The spawns are gathered while the boats are
/// borrowed, then spawned once the borrow is done (`spawn` needs the game).
pub(super) fn tick(game: &mut Game<'_>) {
    if !game.native_on(ID) {
        return;
    }
    load_settings(game);
    let n = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let mut adds: Vec<(T, [f64; 3], [f64; 3])> = Vec::new();
    for boat in game.boats.iter() {
        let id = boat.id;
        let speed2 = boat.velocity.x * boat.velocity.x + boat.velocity.z * boat.velocity.z;
        if speed2 < 0.002 {
            continue;
        }
        if !boat.in_liquid() {
            continue;
        }
        let speed = speed2.sqrt();
        let (x, y, z) = (boat.position.x, boat.position.y, boat.position.z);
        let (vx, vz) = (boat.velocity.x, boat.velocity.z);
        let (dx, dz) = (vx / speed.max(1e-4), vz / speed.max(1e-4));
        let (sx, sz) = (-dz, dx);
        let cy = y + 0.08;
        // The wake: foam left behind, easing sideways as it spreads.
        if (n + id) % 2 == 0 {
            let step = 0.9 + (rng() % 5) as f64 * 0.18;
            let side = (rng() % 3) as f64 * 0.012;
            adds.push((
                T::Cloud,
                [x - dx * step + sx * side, cy, z - dz * step + sz * side],
                [-dx * 0.015 + sx * 0.02, 0.006, -dz * 0.015 + sz * 0.02],
            ));
            adds.push((
                T::Splash,
                [x - dx * (step - 0.4) - sx * 0.15, cy + 0.02, z - dz * (step - 0.4) - sz * 0.15],
                [-dx * 0.01 - sx * 0.03, 0.02, -dz * 0.01 - sz * 0.03],
            ));
        }
        // Bubbles under the hull while it moves.
        if (n + id) % 5 == 0 {
            adds.push((
                T::Bubble,
                [x - dx * 0.5, y - 0.25, z - dz * 0.5],
                [0.0, 0.015, 0.0],
            ));
        }
        // The bow spray: the faster it goes, the more it throws.
        if SPRAY.load(Ordering::Relaxed) && speed > 0.08 && (n + id) % 2 == 0 {
            let lift = 0.12 + speed * 0.35;
            for side in [-1.0f64, 1.0] {
                adds.push((
                    T::Splash,
                    [x + dx * 0.85 + sx * side * 0.42, cy + 0.05, z + dz * 0.85 + sz * side * 0.42],
                    [sx * side * 0.07 + dx * 0.02, lift, sz * side * 0.07 + dz * 0.02],
                ));
            }
        }
    }
    let mut made = 0usize;
    for (ty, at, v) in &adds {
        if made >= 10 {
            break;
        }
        spawn(game, *ty, *at, *v);
        made += 1;
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Vệt nước sau thuyền: thuyền chạy trên nước để lại dải bọt phía sau, văng nước ở mũi theo tốc độ và giữ bong bóng dưới lòng thuyền. Chỉ dùng particle vanilla, chỉnh bọt mũi thuyền ở trang cài đặt. Lấy cảm hứng từ ý tưởng của Wakes (GPL-3.0); viết lại từ đầu, không lấy code/tài nguyên từ mod gốc."
    } else {
        "Wakes behind boats: a boat under way on water leaves a foam trail, throws bow spray that grows with its speed and keeps bubbles beneath its hull. Vanilla particles only, the bow spray and the whole effect on its page. Inspired by the idea of Wakes (GPL-3.0); an original implementation, written from scratch."
    };
    mods.push(crate::game::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("{NAME} {VERSION}"),
        description: description.into(),
        keys: Vec::new(),
    });
}

pub(super) fn page(game: &Game<'_>, mod_id: &str, labels: &mut Vec<String>) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    let row = |on: bool, vi_label: &str, en_label: &str| -> String {
        let state = if vietnamese() {
            if on { "BẬT" } else { "TẮT" }
        } else {
            if on { "ON" } else { "OFF" }
        };
        if vietnamese() {
            format!("{vi_label}: {state}")
        } else {
            format!("{en_label}: {state}")
        }
    };
    labels.push(row(SPRAY.load(Ordering::Relaxed), "Bọt mũi thuyền", "Bow spray"));
    labels.push(row(ON.load(Ordering::Relaxed), "Bật", "On"));
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => SPRAY.store(!SPRAY.load(Ordering::Relaxed), Ordering::Relaxed),
        1 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
