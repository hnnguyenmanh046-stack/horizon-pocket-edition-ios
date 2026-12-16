fn litematica_lite_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    corners: &mut horizon_client::extras_hud::Corners,
) {
    use crate::game::litematica_lite as m;
    use horizon_client::extras::Corner;
    if !game.native_on(m::ID) || !game.native_corner_shown(Corner::TopLeft) {
        return;
    }
    let st = m::state();
    // The block under the crosshair, then what easy place is doing, then the area to save.
    let mut lines: Vec<String> = Vec::new();
    if st.shown && st.hints && st.placed.is_some() && !st.hint.is_empty() {
        lines.push(st.hint.clone());
    }
    if st.easy_place {
        lines.push(if st.note.is_empty() {
            "Easy place: hold use on a ghost block".to_owned()
        } else {
            format!("Easy place: no {} in the hotbar", st.note)
        });
    }
    if let (Some(a), Some(b)) = (st.corner1, st.corner2) {
        lines.push(format!(
            "Area {} {} {} to {} {} {}",
            a[0], a[1], a[2], b[0], b[1], b[2]
        ));
    }
    if lines.is_empty() {
        return;
    }
    let w = lines
        .iter()
        .map(|line| game.native_text_width(batch, line))
        .fold(0.0, f32::max)
        + 6.;
    let h = 13. * lines.len() as f32;
    let (x, y) = corners.place(Corner::TopLeft, w, h);
    game.native_fill(batch, [x, y, w, h], 0xB014202B);
    for (i, line) in lines.iter().enumerate() {
        game.native_text(batch, line, [x + 3., y + 2. + 13. * i as f32], 0xFFFFFFFF, true);
    }
}
