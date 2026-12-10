// ReGlass: liquid-glass styling for every screen. A Horizon port of
// ReGlass by RedxAx / ReStudio (MIT): the background hook lays the glass
// over the screen's panel — a translucent tint of the chosen colour, a
// bright top-and-side edge, a dark bottom edge — and the foreground hook
// lays two gloss bands over the top, above what the screen drew. The page
// sets the strength, the border, the gloss and the colour.
use super::Game;
use horizon_client::hud::HudBatch;
use std::sync::{Mutex, atomic::{AtomicBool, AtomicU32, Ordering}};

pub(super) const ID: &str = "reglass";
const NAME: &str = "ReGlass";
const VERSION: &str = "1.1.0";

// ---- settings -----------------------------------------------------------------------

static ON: AtomicBool = AtomicBool::new(true);
/// Glass strength: 0 none, 1 light, 2 normal, 3 heavy — the tint's alpha.
static STRENGTH: AtomicU32 = AtomicU32::new(2);
/// The bright edge: 0 none, 1 soft, 2 bright.
static BORDER: AtomicU32 = AtomicU32::new(1);
/// The top gloss bands.
static GLOSS: AtomicBool = AtomicBool::new(true);
/// The glass colour: 0 cool white-blue, 1 pure white, 2 amber, 3 rose.
static HUE: AtomicU32 = AtomicU32::new(0);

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

/// The player's choices, read once per session (the page writes through).
pub(super) fn load_settings(game: &Game<'_>) {
    let mut kept = SETTINGS_KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if kept.is_some() {
        return;
    }
    STRENGTH.store(number(game, "strength", 2, 3), Ordering::Relaxed);
    BORDER.store(number(game, "border", 1, 2), Ordering::Relaxed);
    GLOSS.store(flag(game, "gloss", true), Ordering::Relaxed);
    HUE.store(number(game, "hue", 0, 3), Ordering::Relaxed);
    ON.store(flag(game, "on", true), Ordering::Relaxed);
}

fn store(game: &mut Game<'_>) {
    let b = |v: bool| if v { "true" } else { "false" };
    game.native_set_setting(ID, "strength", &STRENGTH.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "border", &BORDER.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "gloss", b(GLOSS.load(Ordering::Relaxed)));
    game.native_set_setting(ID, "hue", &HUE.load(Ordering::Relaxed).to_string());
    game.native_set_setting(ID, "on", b(ON.load(Ordering::Relaxed)));
}

fn vietnamese() -> bool {
    horizon_client::lang::code().to_ascii_lowercase().starts_with("vi")
}

/// The glass tint's colour, by the hue setting.
fn tint_rgb(hue: u32) -> u32 {
    match hue {
        1 => 0xFF_FF_FF,
        2 => 0xFF_F4_E0,
        3 => 0xFF_F0_F6,
        _ => 0xF4_F9_FF,
    }
}

fn fill(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], argb: u32) {
    game.native_fill(batch, rect, argb);
}

/// The screen's render, between the panel and its contents: lay the glass.
pub(super) fn background(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4]) {
    if !ON.load(Ordering::Relaxed) {
        return;
    }
    load_settings(game);
    let [x, y, w, h] = rect;
    if w < 2.0 || h < 2.0 {
        return;
    }
    let tint_a = match STRENGTH.load(Ordering::Relaxed) {
        0 => return,
        1 => 0x3C_u32,
        3 => 0x8C,
        _ => 0x5C,
    };
    // The glass itself, over the panel.
    fill(game, batch, [x, y, w, h], (tint_a << 24) | tint_rgb(HUE.load(Ordering::Relaxed)));
    // A bright edge along the top and the sides, a dark one at the bottom,
    // so the panel reads as a raised sheet of glass.
    let edge_a = match BORDER.load(Ordering::Relaxed) {
        0 => 0,
        2 => 0xB0,
        _ => 0x78,
    };
    if edge_a != 0 {
        fill(game, batch, [x, y, w, 1.0], (edge_a << 24) | 0xFF_FF_FF);
        fill(game, batch, [x, y, 1.0, h], (edge_a << 24) | 0xFF_FF_FF);
        fill(game, batch, [x + w - 1.0, y, 1.0, h], (edge_a << 24) | 0xFF_FF_FF);
    }
    fill(game, batch, [x, y + h - 1.0, w, 1.0], 0x5C_00_00_00);
}

/// After the contents: two gloss bands over the top, above what was drawn.
pub(super) fn foreground(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4]) {
    if !ON.load(Ordering::Relaxed) || !GLOSS.load(Ordering::Relaxed) {
        return;
    }
    load_settings(game);
    let [x, y, w, h] = rect;
    if w < 2.0 || h < 4.0 {
        return;
    }
    let band = (h * 0.14).min(18.0).max(4.0);
    fill(game, batch, [x + 1.0, y + 1.0, w - 2.0, band], 0x2A_FF_FF_FF);
    fill(game, batch, [x + 1.0, y + 1.0 + band, w - 2.0, band * 0.6], 0x14_FF_FF_FF);
}

// ---- the mod's row and page ---------------------------------------------------------

pub(super) fn list(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    let description = if vietnamese() {
        "Kiểu thuỷ tinh lỏng cho mọi màn hình: panel bán trong suốt với màu \
         tuỳ chọn, viền sáng và dải loáng trên đầu — đúng tinh thần ReGlass \
         của ReStudio (MIT). Chỉnh độ đậm, viền, bóng loáng và màu kính ở \
         trang cài đặt."
    } else {
        "Liquid-glass styling for every screen: a translucent panel in your \
         chosen colour, with a bright edge and gloss bands on top — the \
         spirit of ReGlass by ReStudio (MIT). Tune the strength, border, \
         gloss and colour on its page."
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
    let strength = match STRENGTH.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "OFF" },
        1 => if vi { "Nhẹ" } else { "Light" },
        3 => if vi { "Đậm" } else { "Heavy" },
        _ => if vi { "Vừa" } else { "Normal" },
    };
    let border = match BORDER.load(Ordering::Relaxed) {
        0 => if vi { "TẮT" } else { "OFF" },
        2 => if vi { "Sáng" } else { "Bright" },
        _ => if vi { "Vừa" } else { "Soft" },
    };
    let hue = match HUE.load(Ordering::Relaxed) {
        1 => if vi { "Trắng" } else { "White" },
        2 => if vi { "Hổ phách" } else { "Amber" },
        3 => if vi { "Hồng" } else { "Rose" },
        _ => if vi { "Xanh lạnh" } else { "Cool" },
    };
    let (gloss, on) = (GLOSS.load(Ordering::Relaxed), ON.load(Ordering::Relaxed));
    if vi {
        labels.push(format!("Mức kính: {strength}"));
        labels.push(format!("Viền: {border}"));
        labels.push(format!("Bóng loáng: {}", if gloss { "BẬT" } else { "TẮT" }));
        labels.push(format!("Màu kính: {hue}"));
        labels.push(format!("Bật: {}", if on { "BẬT" } else { "TẮT" }));
    } else {
        labels.push(format!("Glass strength: {strength}"));
        labels.push(format!("Border: {border}"));
        labels.push(format!("Gloss: {}", if gloss { "ON" } else { "OFF" }));
        labels.push(format!("Colour: {hue}"));
        labels.push(format!("On: {}", if on { "ON" } else { "OFF" }));
    }
}

pub(super) fn page_click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    load_settings(game);
    match button {
        0 => STRENGTH.store((STRENGTH.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        1 => BORDER.store((BORDER.load(Ordering::Relaxed) + 1) % 3, Ordering::Relaxed),
        2 => GLOSS.store(!GLOSS.load(Ordering::Relaxed), Ordering::Relaxed),
        3 => HUE.store((HUE.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed),
        4 => ON.store(!ON.load(Ordering::Relaxed), Ordering::Relaxed),
        _ => return,
    }
    store(game);
}
