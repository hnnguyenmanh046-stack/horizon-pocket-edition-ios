// The HUD modules: FPS and CPS in the top-left box, the enabled modules in the
// top-right one. A corner F3's debug screen holds stays empty.
fn meteor_lite_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::hud::HudBatch,
    corners: &mut horizon_client::extras_hud::Corners,
) {
    use crate::game::meteor_lite as m;
    use horizon_client::extras::Corner;
    if !game.native_on(m::ID) || game.native_player().is_none() {
        return;
    }
    let on: Vec<(m::Module, bool)> = m::Module::ALL
        .into_iter()
        .map(|module| {
            (
                module,
                m::is_on(module, |key| game.native_setting(m::ID, key)),
            )
        })
        .collect();
    let is = |wanted: m::Module| on.iter().any(|(module, on)| *module == wanted && *on);
    let mut left = Vec::new();
    if is(m::Module::Fps) {
        left.push(format!("FPS: {}", game.native_frame_rate().0));
    }
    if is(m::Module::Coords) {
        if let Some(p) = game.native_player() {
            left.push(format!("XYZ: {:.1} {:.1} {:.1}", p.x, p.y, p.z));
        }
    }
    if is(m::Module::Cps) {
        let (attack, used) = game.native_clicks();
        left.push(format!("CPS: {attack} | {used}"));
    }
    let mut right = Vec::new();
    if is(m::Module::ActiveModules) {
        right.extend(
            on.iter()
                .filter(|(module, on)| *on && *module != m::Module::ActiveModules)
                .map(|(module, _)| module.label().to_owned()),
        );
    }
    let game = &*game;
    let mut draw_box = |corner: Corner, lines: &[String], right_aligned: bool| {
        if lines.is_empty() || !game.native_corner_shown(corner) {
            return;
        }
        let widths: Vec<f32> = lines
            .iter()
            .map(|line| game.native_text_width(batch, line))
            .collect();
        let w = widths.iter().copied().fold(0.0, f32::max) + 4.0;
        let h = 10.0 * lines.len() as f32 + 2.0;
        let (x, y) = corners.place(corner, w, h);
        game.native_fill(batch, [x, y, w, h], m::BACKGROUND);
        for (i, line) in lines.iter().enumerate() {
            let at = if right_aligned {
                x + w - 2.0 - widths[i]
            } else {
                x + 2.0
            };
            game.native_text(batch, line, [at, y + 2.0 + 10.0 * i as f32], m::INK, true);
        }
    };
    draw_box(Corner::TopLeft, &left, false);
    draw_box(Corner::TopRight, &right, true);
}
