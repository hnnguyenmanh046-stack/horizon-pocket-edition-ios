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
    if !st.shown || !st.hints || st.placed.is_none() || st.hint.is_empty() {
        return;
    }
    let w = game.native_text_width(batch, &st.hint) + 6.;
    let (x, y) = corners.place(Corner::TopLeft, w, 13.);
    game.native_fill(batch, [x, y, w, 13.], 0xB014202B);
    game.native_text(batch, &st.hint, [x + 3., y + 2.], 0xFFFFFFFF, true);
}
