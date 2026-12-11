// Wavify: ambient waves on the water. An original mod written for Horizon's
// tick hook, taking only the idea of ambient shore waves (the spirit of the
// MIT-licensed Wavify): a sampler walks a few water-surface cells a frame
// around the player, and the water answers with drifting foam, while along
// the shore it foams and throws small splashes. The drift's direction walks
// slowly round, so the waves seem to travel. Vanilla particles only, the
// density and the whole effect on the mod's page. No code, assets or feature
// list from the original.
use super::Game;
use horizon_client::particles::{ParticleOptions, ParticleType as T};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "wavify";
const NAME: &str = "Wavify";
const VERSION: &str = "1.1.0";

// ---- settings -----------------------------------------------------------------------

static DENSITY: AtomicU32 = AtomicU32::new(2);
static ON: AtomicBool = AtomicBool::new(true);

static SETTINGS_KEPT: Mutex<Option<()>> = Mutex::new(None);

fn number(game: &Game<'_>, key: &str, default: u32, max: u32) -> u32 {
    game.native_setting(ID, key)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|v| *v <= max)
        .unwrap_or(default)
}

/// The player's choices, read once per session (the page writes through).
pub(super) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    DENSITY.store(number(game, "density", 2, 3), Ordering::Relaxed);
    ON.store(game.native_setting(ID, "on").map_or(true, |v| v.trim() != "false"), Ordering::Relaxed);
}

fn store(game: &mut Game<'_>) {
    game.native_set_setting(ID, "density", &DENSITY.load(Ordering::Relaxed).to_string());
    let on = if ON.load(Ordering::Relaxed) { "true" } else { "false" };
    game.native_set_setting(ID, "on", on);
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// ---- the sampler --------------------------------------------------------------------

static TICKS: AtomicU32 = AtomicU32::new(0);
static SEED: Mutex<u32> = Mutex::new(0x57A1E_11);

fn rng() -> u32 {
    let mut s = SEED.lock().unwrap_or_else(|e| e.into_inner());
    *s = s.wrapping_mul(1_934_605_431).wrapping_add(7_727_589);
    *s
}

fn spawn(game: &mut Game<'_>, ty: T, p: [f64; 3], v: [f64; 3]) {
    game.particles.create(&ParticleOptions::simple(ty), p, v);
}

/// Every game tick: a few water-surface cells a frame in a box around the
/// player. Open water drifts foam with the wave's slow walk; the shore, an
/// edge of dry solid blocks, foams harder and laps small splashes.
pub(super) fn tick(game: &mut Game<'_>) {
    if !game.native_on(ID) {
        return;
    }
    load_settings(game);
    let density = DENSITY.load(Ordering::Relaxed);
    if density == 0 {
        return;
    }
    let n = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
    let (px, py, pz) = match game.player.as_ref() {
        Some(p) => (p.position.x, p.position.y, p.position.z),
        None => return,
    };
    // The wave's drift: a direction that walks slowly round the compass.
    let a = f64::from(n) * 0.021;
    let (drift_x, drift_z) = (a.cos() * 0.035, a.sin() * 0.035);
    let rate = match density {
        1 => 6,
        3 => 26,
        _ => 14,
    };
    for _ in 0..8 {
        let r = rng();
        let x = px as i32 + (r % 25) as i32 - 12;
        let y = py as i32 + ((r >> 5) % 17) as i32 - 8;
        let z = pz as i32 + ((r >> 10) % 25) as i32 - 12;
        let here = game.world.block(x, y, z);
        if game.res.facts().get(here).fluid != crate::blocks::Fluid::Water {
            continue;
        }
        // The surface: water with nothing fluid above it.
        let above = game.world.block(x, y + 1, z);
        if game.res.facts().get(above).fluid != crate::blocks::Fluid::None {
            continue;
        }
        let cx = f64::from(x) + 0.5 + (rng() % 7) as f64 / 30.0 - 0.1;
        let cy = f64::from(y) + 0.9;
        let cz = f64::from(z) + 0.5 + (rng() % 7) as f64 / 30.0 - 0.1;
        // The shore: any of the four sides a dry, solid block. The waves lap
        // it, so the edge foams harder and throws its own little splashes.
        let mut shore = false;
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let side = game.world.block(x + dx, y, z + dz);
            let f = game.res.facts().get(side);
            if f.fluid == crate::blocks::Fluid::None && f.full_collision {
                shore = true;
                break;
            }
        }
        if shore {
            if rng() % 100 < rate * 4 {
                spawn(game, T::Splash, [cx, cy + 0.05, cz], [0.0, 0.045, 0.0]);
            }
            if rng() % 100 < rate * 2 {
                spawn(game, T::Cloud, [cx, cy - 0.02, cz], [drift_x * 0.6, 0.003, drift_z * 0.6]);
            }
        } else if rng() % 100 < rate {
            let wobble = (rng() % 7) as f64 / 300.0 - 0.01;
            spawn(game, T::Cloud, [cx, cy - 0.02, cz], [drift_x + wobble, 0.003, drift_z + wobble]);
            if rng() % 100 < 30 {
                spawn(game, T::Splash, [cx, cy, cz], [drift_x * 0.4, 0.02, drift_z * 0.4]);
            }
        }
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Sóng ambient trên mặt nước: bọt sóng trôi chậm theo một hướng quanh khu vực, bờ cát phủ bọt và bắn nước nhỏ li ti. Chỉ dùng particle vanilla, chỉnh độ dày sóng ở trang cài đặt. Lấy cảm hứng từ ý tưởng của Wavify (MIT); viết lại từ đầu, không lấy code/tài nguyên từ mod gốc."
    } else {
        "Ambient waves on the water: foam drifts slowly over seas and rivers and the shoreline foams and laps small splashes. Vanilla particles only, the wave density and the whole effect on its page. Inspired by the idea of Wavify (MIT); an original implementation, written from scratch."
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
    let vi = vietnamese();
    let density = match DENSITY.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "OFF" },
        1 => if vi { "Nhẹ" } else { "Light" },
        3 => if vi { "Đậm" } else { "Dense" },
        _ => if vi { "Vừa" } else { "Normal" },
    };
    let on = ON.load(Ordering::Relaxed);
    let state = if on {
        if vi { "BẬT" } else { "ON" }
    } else {
        if vi { "TẮT" } else { "OFF" }
    };
    if vi {
        labels.push(format!("Độ dày sóng: {density}"));
        labels.push(format!("Bật: {state}"));
    } else {
        labels.push(format!("Wave density: {density}"));
        labels.push(format!("On: {state}"));
    }
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => DENSITY.store((DENSITY.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        1 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
