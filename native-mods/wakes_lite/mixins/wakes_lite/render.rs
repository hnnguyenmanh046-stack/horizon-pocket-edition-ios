// Leaves and draws the wake behind you while you are on water.
fn wakes_lite_render(
    game: &crate::game::Game<'_>,
    stage: mod_api::RenderLevelStage,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::wakes_lite as m;
    if !matches!(stage, mod_api::RenderLevelStage::AfterLevel) {
        return;
    }
    let t = m::now();
    let mut wake = m::wake();
    if !game.native_on(m::ID) {
        wake.clear();
        return;
    }
    let Some(camera) = game.camera() else {
        wake.clear();
        return;
    };
    let [x, y, z] = camera.position;
    // The water surface at the swimmer's feet: the block they stand in or the one below.
    let (bx, bz) = (x.floor() as i32, z.floor() as i32);
    let mut surface = None;
    for by in [y.floor() as i32, y.floor() as i32 - 1] {
        let here = game.res.facts().get(game.world.block(bx, by, bz));
        if &*here.name != "minecraft:water" {
            continue;
        }
        let above = game.res.facts().get(game.world.block(bx, by + 1, bz));
        if &*above.name == "minecraft:water" {
            continue;
        }
        surface = Some(f64::from(by) + f64::from(f32::from(here.fluid_level) / 9.0));
        break;
    }
    wake.update(x, z, t, surface);
    let quads: Vec<mod_api::WorldQuad> = wake
        .shapes(t)
        .into_iter()
        .map(|(corners, alpha)| {
            mod_api::WorldQuad::new(corners, m::white(alpha), mod_api::WorldDepth::Tested)
        })
        .collect();
    let _ = draw.quads(&quads);
}
