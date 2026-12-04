// The material list, at the screen's right edge: what the schematic still
// wants, the most missing first (Litematica's material list, the HUD's part).
fn litematica_lite_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    corners: &mut horizon_client::extras_hud::Corners,
) {
    use crate::game::litematica_lite as m;
    use horizon_client::extras::Corner;
    if !game.native_on(m::ID) {
        return;
    }
    if !m::hud_shown() || !game.native_corner_shown(Corner::TopRight) {
        return;
    }
    let Some((missing, rows)) = m::rows_view() else {
        return;
    };
    if missing == 0 {
        return;
    }
    let mut lines = vec![format!("Litematica: {} missing", missing)];
    lines.extend(rows);
    let w = lines.iter().map(|l| game.native_text_width(l)).fold(0.0, f32::max) + 4.0;
    let h = 10.0 * lines.len() as f32 + 2.0;
    let (x, y) = corners.place(Corner::TopRight, w, h);
    game.native_fill(batch, [x, y, w, h], m::HUD_BG);
    for (i, line) in lines.iter().enumerate() {
        game.native_text(batch, line, [x + 2.0, y + 2.0 + 10.0 * i as f32], m::HUD_INK, true);
    }
}
