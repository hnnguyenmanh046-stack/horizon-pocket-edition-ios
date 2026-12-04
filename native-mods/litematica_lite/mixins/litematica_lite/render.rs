// Draws the schematic's missing (blue) and wrong (red) blocks as boxes.
fn litematica_lite_render(
    game: &crate::game::Game<'_>,
    stage: mod_api::RenderLevelStage,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::litematica_lite as m;
    if !matches!(stage, mod_api::RenderLevelStage::AfterLevel) || !game.native_on(m::ID) {
        return;
    }
    let st = m::state();
    let Some(placed) = st.placed.as_ref().filter(|_| st.shown) else {
        return;
    };
    let layer = st.layer;
    let camera = draw.camera();
    let mut found: Vec<(f64, [i32; 3], u32)> = Vec::new();
    placed.near(st.origin, camera, st.radius, |b, at| {
        // Layer mode: one Y slice of the schematic, as Litematica's layers are read.
        if layer.is_some_and(|y| at[1] != y) {
            return;
        }
        let state = game.world.block(at[0], at[1], at[2]);
        let name = game
            .pack
            .assets
            .registry
            .state(state)
            .map(|s| s.name.to_string());
        let wanted = &placed.schematic.palette[usize::from(b.name)];
        let color = match m::status(name.as_deref(), wanted) {
            m::Status::Correct => return,
            m::Status::Missing => m::MISSING,
            m::Status::Wrong => m::WRONG,
        };
        let d = (0..3)
            .map(|i| (at[i] as f64 + 0.5 - camera[i]).powi(2))
            .sum::<f64>();
        found.push((d, at, color));
    });
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let room = (draw.usage().line_capacity as usize).saturating_sub(draw.usage().lines as usize);
    let boxes = m::MAX_BOXES.min(room / 12);
    let mut lines = Vec::with_capacity(boxes * 12);
    for (_, at, color) in found.into_iter().take(boxes) {
        for (from, to) in m::box_edges(at) {
            lines.push(mod_api::WorldLine::new(
                from,
                to,
                color,
                2.0,
                mod_api::WorldDepth::ThroughWalls,
            ));
        }
    }
    let _ = draw.lines(&lines);
}
