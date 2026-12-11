// Looks for shores near you now and then, and draws a wave rolling in at each.
fn tidal_lite_render(
    game: &crate::game::Game<'_>,
    stage: mod_api::RenderLevelStage,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::tidal_lite as m;
    if !matches!(stage, mod_api::RenderLevelStage::AfterLevel) || !game.native_on(m::ID) {
        return;
    }
    let Some(camera) = game.camera() else {
        return;
    };
    let here = [
        camera.position[0].floor() as i32,
        camera.position[1].floor() as i32,
        camera.position[2].floor() as i32,
    ];
    let t = m::now();
    let mut st = m::state();
    if m::stale(&st, here, t) {
        let cell = |x: i32, y: i32, z: i32| {
            let state = game.world.block(x, y, z);
            let facts = game.res.facts();
            if facts.is_air(state) {
                return m::Cell::Air;
            }
            let f = facts.get(state);
            match &*f.name {
                "minecraft:water"
                | "minecraft:seagrass"
                | "minecraft:tall_seagrass"
                | "minecraft:kelp"
                | "minecraft:kelp_plant"
                | "minecraft:bubble_column" => m::Cell::Water,
                _ if f.full_collision => m::Cell::Land,
                _ => m::Cell::Air,
            }
        };
        st.shores = m::scan(here, m::RADIUS, cell);
        st.scanned_at = t;
        st.scanned_from = here;
        st.valid = true;
    }
    let eye = [camera.position[0], camera.position[2]];
    let mut near: Vec<(f64, f64, m::Shore)> = Vec::new();
    for s in &st.shores {
        let (d, alpha) = m::wave(s, t);
        if alpha < 0.02 {
            continue;
        }
        let dist2 = (f64::from(s.x) + 0.5 - eye[0]).powi(2) + (f64::from(s.z) + 0.5 - eye[1]).powi(2);
        near.push((dist2, d, *s));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let room = (draw.usage().quad_capacity as usize).saturating_sub(draw.usage().quads as usize);
    let quads: Vec<mod_api::WorldQuad> = near
        .into_iter()
        .take(m::MAX_STRIPS.min(room))
        .map(|(_, d, s)| {
            let (_, alpha) = m::wave(&s, t);
            mod_api::WorldQuad::new(m::strip(&s, d), m::white(alpha), mod_api::WorldDepth::Tested)
        })
        .collect();
    let _ = draw.quads(&quads);
}
