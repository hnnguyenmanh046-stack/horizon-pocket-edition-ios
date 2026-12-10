// Explosive Enhancement: a shockwave at every explosion. An original mod
// written for Horizon's explosion-start hook, taking only the idea of
// richer explosion visuals (the spirit of the MIT-licensed Explosive
// Enhancement): when a blast is about to happen, the hook hands the blast's
// centre and radius, and the mod answers with a ring of sparks shot
// outward, a smoke ring widening behind them, a dust column above, and
// fire's own flecks when the blast burns. Bigger blasts carry bigger rings.
// Vanilla particles only, the ring's size and the whole effect on the mod's
// page. No code, assets or feature list from the original.
use super::Game;
use horizon_client::particles::{ParticleOptions, ParticleType as T};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "explosive_enhancement";
const NAME: &str = "Explosive Enhancement";
const VERSION: &str = "1.0.0";

// ---- settings -----------------------------------------------------------------------

static SIZE: AtomicU32 = AtomicU32::new(2);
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
    SIZE.store(number(game, "size", 2, 3), Ordering::Relaxed);
    ON.store(game.native_setting(ID, "on").map_or(true, |v| v.trim() != "false"), Ordering::Relaxed);
}

fn store(game: &mut Game<'_>) {
    game.native_set_setting(ID, "size", &SIZE.load(Ordering::Relaxed).to_string());
    let on = if ON.load(Ordering::Relaxed) { "true" } else { "false" };
    game.native_set_setting(ID, "on", on);
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// ---- the shockwave ------------------------------------------------------------------

static SEED: Mutex<u32> = Mutex::new(0x80F1_913);

fn rng() -> u32 {
    let mut s = SEED.lock().unwrap_or_else(|e| e.into_inner());
    *s = s.wrapping_mul(1_934_605_431).wrapping_add(7_727_589);
    *s
}

fn spawn(game: &mut Game<'_>, ty: T, p: [f64; 3], v: [f64; 3]) {
    game.particles.create(&ParticleOptions::simple(ty), p, v);
}

/// The explosion is about to happen: the shockwave answers it. The ring's
/// reach is the blast's own radius, the spark speed follows it, and the
/// bigger the blast the more the ring carries. `radius` arrives as f64 from
/// the hook's f32, so the counts stay small even for a bed's blast.
pub(super) fn explosion(game: &mut Game<'_>, center: [f64; 3], radius: f64, fire: bool) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    load_settings(game);
    let size = SIZE.load(Ordering::Relaxed);
    if size == 0 {
        return;
    }
    let grow = match size {
        1 => 0.6,
        3 => 1.5,
        _ => 1.0,
    };
    let r = radius.max(1.5);
    let reach = r * 0.8;
    let sparks = (((r * 4.0 * grow) as usize).clamp(8, 24));
    let smoke = (((r * 2.5 * grow) as usize).clamp(6, 16));
    // The shockwave: sparks shot outward in a ring at the blast's mid-height.
    for i in 0..sparks {
        let a = (i as f64) * std::f64::consts::TAU / sparks as f64;
        let (dx, dz) = (a.cos(), a.sin());
        spawn(
            game,
            T::ElectricSpark,
            [center[0] + dx * reach * 0.45, center[1] + 0.5, center[2] + dz * reach * 0.45],
            [dx * reach * 0.85, 0.09 + (i % 3) as f64 * 0.03, dz * reach * 0.85],
        );
    }
    // The smoke ring, a little behind the sparks, widening as it goes.
    for i in 0..smoke {
        let a = (i as f64) * std::f64::consts::TAU / smoke as f64 + 0.3;
        let (dx, dz) = (a.cos(), a.sin());
        spawn(
            game,
            T::Cloud,
            [center[0] + dx * reach * 0.3, center[1] + 0.3, center[2] + dz * reach * 0.3],
            [dx * reach * 0.4, 0.05, dz * reach * 0.4],
        );
    }
    // The dust column above.
    let column = ((6.0 * grow) as usize).max(3);
    for i in 0..column {
        let t = (i as f64 + 1.0) / (column as f64 + 1.0);
        let jx = (rng() % 5) as f64 / 100.0 - 0.02;
        let jz = (rng() % 5) as f64 / 100.0 - 0.02;
        spawn(
            game,
            T::Cloud,
            [center[0] + jx, center[1] + 0.4 + t * r * 0.8, center[2] + jz],
            [jx, 0.06 + t * 0.04, jz],
        );
    }
    // Fire's flecks when the blast burns.
    if fire {
        let flecks = ((6.0 * grow) as usize).max(3);
        for i in 0..flecks {
            let a = (i as f64) * 1.05;
            spawn(
                game,
                T::Flame,
                [center[0] + a.cos() * reach * 0.35, center[1] + 0.4, center[2] + a.sin() * reach * 0.35],
                [a.cos() * reach * 0.22, 0.05, a.sin() * reach * 0.22],
            );
        }
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Vòng sóng xung kích ở mỗi vụ nổ: tia lửa bắn toả theo vòng tròn, khói lan rộng phía sau, cột bụi bay lên và lửa văng ra khi nổ có lửa, vòng to dần theo tầm nổ. Chỉ dùng particle vanilla, chỉnh độ lớn vòng ở trang cài đặt. Lấy cảm hứng từ ý tưởng của Explosive Enhancement (MIT); viết lại từ đầu, không lấy code/tài nguyên từ mod gốc."
    } else {
        "A shockwave at every explosion: sparks shot outward in a ring, smoke widening behind them, a dust column above, and fire's flecks when the blast burns - the ring grows with the blast's own radius. Vanilla particles only, the ring's size and the whole effect on its page. Inspired by the idea of Explosive Enhancement (MIT); an original implementation, written from scratch."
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
    let size = match SIZE.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "OFF" },
        1 => if vi { "Nhỏ" } else { "Small" },
        3 => if vi { "Lớn" } else { "Large" },
        _ => if vi { "Vừa" } else { "Normal" },
    };
    let on = ON.load(Ordering::Relaxed);
    let state = if on {
        if vi { "BẬT" } else { "ON" }
    } else {
        if vi { "TẮT" } else { "OFF" }
    };
    if vi {
        labels.push(format!("Độ lớn vòng: {size}"));
        labels.push(format!("Bật: {state}"));
    } else {
        labels.push(format!("Ring size: {size}"));
        labels.push(format!("On: {state}"));
    }
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => SIZE.store((SIZE.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        1 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
