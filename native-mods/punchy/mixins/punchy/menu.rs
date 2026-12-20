//! Simplified touch-friendly Punchy-style menu. It exposes only implemented
//! settings; Mix Packs, animated character previews and search are not present.
use std::cell::Cell;
use crate::game::Game;
use crate::game::punchy;
use horizon_client::hud::HudBatch;
use crate::game::native_hooks::NativeScreenView;

thread_local! {
    static PAGE: Cell<u8> = const { Cell::new(1) };
    static CLOSE: Cell<bool> = const { Cell::new(false) };
}
const WHITE: u32 = 0xFFFF_FFFF;
const GOLD: u32 = 0xFFFF_C844;

pub(super) fn open(game: &mut Game<'_>) {
    if game.native_mod_screen_open(punchy::ID) {
        PAGE.with(|p| p.set(1));
        CLOSE.with(|c| c.set(false));
    }
}
pub(super) fn tick(game: &mut Game<'_>) {
    if CLOSE.with(|c| c.replace(false)) && game.native_mod_screen() == Some(punchy::ID) {
        game.native_mod_screen_close(punchy::ID);
    }
}
fn owns(game: &Game<'_>, screen: &NativeScreenView<'_>) -> bool {
    screen.id == "mod" && game.native_mod_screen() == Some(punchy::ID)
}
fn inside(r: [f32;4], p: [f32;2]) -> bool {
    p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
}
fn panel(size: [f32; 2]) -> [f32;4] {
    let w = (size[0] - 12.0).max(1.0).min(480.0);
    let h = (size[1] - 12.0).max(1.0).min(260.0);
    [(size[0] - w) * 0.5, (size[1] - h) * 0.5, w, h]
}
fn sidebar(p: [f32;4]) -> f32 { (p[2] * 0.30).clamp(70.0, 125.0) }
fn category(p: [f32;4], i: usize) -> [f32;4] {
    [p[0]+5.0, p[1]+52.0+i as f32*21.0, sidebar(p)-10.0, 19.0]
}
fn row(p: [f32;4], i: usize) -> [f32;4] {
    let x = p[0] + sidebar(p) + 6.0;
    [x, p[1]+40.0+i as f32*20.0, (p[0]+p[2]-6.0-x).max(0.0), 18.0]
}
fn close_rect(p: [f32;4]) -> [f32;4] { [p[0]+p[2]-23.0, p[1]+2.0, 21.0, 18.0] }

pub(super) fn render(game: &Game<'_>, batch: &mut HudBatch, screen: &NativeScreenView<'_>) {
    if !owns(game, screen) { return; }
    let size = [batch.width, batch.height];
    let p = panel(size);
    let page = PAGE.with(|v| v.get());
    punchy::set_settings_page(page);
    let mut labels = Vec::new();
    punchy::settings(game, &mut labels);
    game.native_fill(batch, [0.0,0.0,size[0],size[1]], 0x9900_0000);
    game.native_fill(batch, p, 0xF02A_2A2A);
    game.native_fill(batch, [p[0],p[1],p[2],22.0], 0xFFE0_E0E0);
    game.native_text(batch, "PUNCHY", [p[0]+8.0,p[1]+6.0], 0xFF16_1616, false);
    game.native_text(batch, "X", [p[0]+p[2]-17.0,p[1]+6.0], 0xFF16_1616, false);
    game.native_fill(batch, [p[0]+2.0,p[1]+24.0,sidebar(p)-3.0,p[3]-26.0], 0xFF22_2222);
    game.native_text(batch, "SETTINGS", [p[0]+8.0,p[1]+31.0], GOLD, true);
    for (i, label) in ["General", "Arms", "Items"].iter().enumerate() {
        let r = category(p, i);
        if page as usize == i+1 { game.native_fill(batch, r, 0xFF57_4D30); }
        game.native_text(batch, label, [r[0]+5.0,r[1]+5.0], WHITE, true);
    }
    let heading = match page { 1 => "GENERAL", 2 => "ARMS AND POSITION", _ => "ITEMS AND WORLD" };
    game.native_text(batch, heading, [p[0]+sidebar(p)+9.0,p[1]+29.0], GOLD, true);
    for (i, label) in labels.iter().skip(1).enumerate() {
        let r = row(p, i);
        if r[1]+r[3] > p[1]+p[3]-3.0 { break; }
        game.native_fill(batch, r, if inside(r, screen.mouse) { 0xFF50_5050 } else { 0xFF3B_3B3B });
        game.native_text(batch, label, [r[0]+5.0,r[1]+5.0], WHITE, true);
    }
}

pub(super) fn press(game: &Game<'_>, screen: &NativeScreenView<'_>, button: i32, canceled: &mut bool) {
    if !owns(game, screen) { return; }
    *canceled = true;
    if button != 0 { return; }
    let p = panel([screen.rect[2],screen.rect[3]]);
    if inside(close_rect(p), screen.mouse) { CLOSE.with(|c| c.set(true)); return; }
    for i in 0..3 {
        if inside(category(p,i), screen.mouse) {
            PAGE.with(|v| v.set(i as u8+1));
            return;
        }
    }
    let page = PAGE.with(|v| v.get());
    punchy::set_settings_page(page);
    let mut labels = Vec::new();
    punchy::settings(game, &mut labels);
    for i in 0..labels.len().saturating_sub(1) {
        let r = row(p,i);
        if r[1]+r[3] <= p[1]+p[3]-3.0 && inside(r,screen.mouse) {
            punchy::click(game,i+1);
            break;
        }
    }
}
