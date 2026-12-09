// ReAnimated: screens animate in. Clean-room port of RBXLU's ReAnimated
// (MIT) onto Horizon's own screen hooks: the render-pre hook notes where the
// screen's drawing starts in the frame's 2D batch, the render-post hook moves,
// scales and fades exactly that range of vertices, per frame, by the preset's
// curve. The HUD drawn before the screen (the hotbar) stays still, so the
// panel arrives like a card over it.
use super::Game;
use horizon_client::hud::HudBatch;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "reanimated";
const NAME: &str = "ReAnimated";
const VERSION: &str = "1.0.0";

// ---- settings -----------------------------------------------------------------------

/// Presets: 0 fade, 1 slide, 2 zoom, 3 the combo (slide in while zooming and
/// fading, ReAnimated's own feel).
static PRESET: AtomicU32 = AtomicU32::new(3);
/// Speed: 0 half, 1 normal, 2 double. Ticks the whole animation takes.
static SPEED: AtomicU32 = AtomicU32::new(1);
/// The whole mod can be turned off.
static ON: AtomicBool = AtomicBool::new(true);

static SETTINGS_KEPT: Mutex<Option<()>> = Mutex::new(None);

fn flag(game: &Game<'_>, key: &str, default: bool) -> bool {
    game.native_setting(ID, key).map_or(default, |v| v.trim() != "false")
}

fn number(game: &Game<'_>, key: &str, default: u32, max: u32) -> u32 {
    game.native_setting(ID, key)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|v| *v <= max)
        .unwrap_or(default)
}

/// The player's choices, read once per open (the page writes through).
pub(super) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    PRESET.store(number(game, "preset", 3, 3), Ordering::Relaxed);
    SPEED.store(number(game, "speed", 1, 2), Ordering::Relaxed);
    ON.store(flag(game, "on", true), Ordering::Relaxed);
    *kept = Some(());
}

fn store(game: &mut Game<'_>) {
    let b = |v: bool| if v { "true" } else { "false" };
    game.native_set_setting(ID, "preset", &PRESET.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "speed", &SPEED.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "on", b(ON.load(Ordering::Relaxed)));
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

// ---- the animation state ------------------------------------------------------------

/// The screen open now, as its id; none before the first screen drew.
static LAST: Mutex<Option<String>> = Mutex::new(None);
/// The open animation running: the screen's id and the tick it is on.
static ANIM: Mutex<Option<(String, u32)>> = Mutex::new(None);
/// Set by the opening hook: the next render is that screen's first frame
/// (it also catches a screen opening again after the same id was last).
static PENDING: AtomicBool = AtomicBool::new(false);
/// Where the screen's own drawing starts in this frame's batch, as the pre
/// hook recorded, with the id it belongs to.
static START: Mutex<Option<(String, usize)>> = Mutex::new(None);

fn ticks_of(speed: u32) -> u32 {
    match speed {
        0 => 28,
        2 => 7,
        _ => 14,
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Times the alpha of a colour (`0xAARRGGBB`, as `native_fill` reads it) by k.
fn scaled_alpha(c: u32, k: f32) -> u32 {
    let a = ((c >> 24) & 0xFF) as f32 * k;
    ((a.clamp(0.0, 255.0) as u32) << 24) | (c & 0x00FF_FFFF)
}

// ---- the hooks' work ----------------------------------------------------------------

/// setScreen: the screen `new` opens next. Its first frame then starts the
/// animation, whatever was on before (the same id included).
pub(super) fn opening(new_id: &str) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *ANIM.lock().unwrap_or_else(|e| e.into_inner()) = Some((new_id.to_owned(), 0));
    PENDING.store(true, Ordering::Relaxed);
}

/// The screen's render, before it draws: count the animation's tick, note
/// where the screen's drawing starts, and remember the screen open now.
pub(super) fn pre(game: &Game<'_>, batch_len: usize, screen_id: &str) {
    load_settings(game);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let mut anim = ANIM.lock().unwrap_or_else(|e| e.into_inner());
    match &mut *anim {
        // The animation's screen is drawing: advance it one tick.
        Some((id, tick)) if id == screen_id => {
            *tick += 1;
        }
        // A different screen than the animation's (or the last one): start
        // over for what opens now.
        _ => {
            *anim = Some((screen_id.to_owned(), 0));
        }
    }
    PENDING.store(false, Ordering::Relaxed);
    *last = Some(screen_id.to_owned());
    *START.lock().unwrap_or_else(|e| e.into_inner()) = Some((screen_id.to_owned(), batch_len));
}

/// After everything the screen drew: transform the vertices it pushed, from
/// the pre hook's mark, by the preset's curve at this tick.
pub(super) fn post(game: &Game<'_>, batch: &mut HudBatch, screen_id: &str) {
    let _ = game;
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    let (id, tick) = {
        let anim = ANIM.lock().unwrap_or_else(|e| e.into_inner());
        match &*anim {
            Some((id, tick)) if id == screen_id => (id.clone(), *tick),
            _ => return,
        }
    };
    let start = {
        let start = START.lock().unwrap_or_else(|e| e.into_inner());
        match &*start {
            Some((owner, at)) if *owner == id && *at <= batch.vertices.len() => *at,
            _ => return,
        }
    };
    let total = ticks_of(SPEED.load(Ordering::Relaxed));
    let t = (tick as f32 / total as f32).min(1.0);
    if t >= 1.0 {
        return;
    }
    let e = ease_out_cubic(t);
    let preset = PRESET.load(Ordering::Relaxed);
    let cx = batch.width * 0.5;
    let cy = batch.height * 0.5;
    let (slide, scale, fade) = match preset {
        0 => (0.0, 1.0, e),
        1 => ((1.0 - e) * 0.16 * batch.height, 1.0, (0.35 + 0.65 * e).clamp(0.0, 1.0)),
        2 => (0.0, 0.88 + 0.12 * e, e),
        _ => ((1.0 - e) * 0.08 * batch.height, 0.93 + 0.07 * e, e),
    };
    for v in &mut batch.vertices[start..] {
        if slide != 0.0 {
            v.pos[1] += slide;
        }
        if scale != 1.0 {
            v.pos[0] = cx + (v.pos[0] - cx) * scale;
            v.pos[1] = cy + (v.pos[1] - cy) * scale;
        }
        if fade < 1.0 {
            v.color = scaled_alpha(v.color, fade);
        }
    }
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Màn hình mở bằng hiệu ứng: trượt lên, phóng to hoặc mờ dần theo đường \
         cong mượt. Chọn kiểu hiệu ứng và tốc độ ở trang cài đặt."
    } else {
        "Screens open with a transition: they slide up, zoom in or fade in, \
         along an easing curve. Pick the preset and the speed on its page."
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
    let preset = match PRESET.load(Ordering::Relaxed) {
        0 => if vi { "Mờ dần" } else { "Fade" },
        1 => if vi { "Trượt lên" } else { "Slide" },
        2 => if vi { "Phóng to" } else { "Zoom" },
        _ => if vi { "Kết hợp" } else { "Combo" },
    };
    let speed = match SPEED.load(Ordering::Relaxed) {
        0 => if vi { "Chậm (0.5x)" } else { "Slow (0.5x)" },
        2 => if vi { "Nhanh (2x)" } else { "Fast (2x)" },
        _ => if vi { "Thường (1x)" } else { "Normal (1x)" },
    };
    let on = ON.load(Ordering::Relaxed);
    if vi {
        labels.push(format!("Hiệu ứng: {preset}"));
        labels.push(format!("Tốc độ: {speed}"));
        labels.push(format!("Bật: {}", if on { "BẬT" } else { "TẮT" }));
    } else {
        labels.push(format!("Preset: {preset}"));
        labels.push(format!("Speed: {speed}"));
        labels.push(format!("On: {}", if on { "ON" } else { "OFF" }));
    }
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => PRESET.store((PRESET.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        1 => SPEED.store((SPEED.load(Ordering::Relaxed) + 1) % 3, Ordering::Relaxed),
        2 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
