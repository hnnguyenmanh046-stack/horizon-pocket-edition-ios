// The pops: one ghost cube over each recent placement, dropping onto the
// block, drawn as the world's solid depth-tested quads. A pop whose block
// has changed again is dropped at once.
fn goodplace_world(
    game: &crate::game::Game<'_>,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::native_goodplace as m;
    use horizon_client::world_geometry::{WorldDepth, WorldQuad};
    if !game.native_on(m::ID) {
        return;
    }
    let now = game.world.game_time;
    let mut quads: Vec<WorldQuad> = Vec::new();
    m::POPS.with(|pops| {
        pops.borrow_mut().retain(|pop| now - pop.start <= m::TICKS as i64);
        for pop in pops.borrow().iter() {
            if game.world.block(pop.pos[0], pop.pos[1], pop.pos[2]) != pop.state {
                continue;
            }
            let age = (now - pop.start).clamp(0, m::TICKS as i64) as u64;
            let s = m::scale(age);
            let (x, y, z) = (
                f64::from(pop.pos[0]),
                f64::from(pop.pos[1]),
                f64::from(pop.pos[2]),
            );
            let lo = (1.0 - s) / 2.0;
            let (x0, y0, z0) = (x + lo, y + lo, z + lo);
            let (x1, y1, z1) = (x0 + s, y0 + s, z0 + s);
            // Four corners per face, wound so each face points outward.
            let face = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3], color: u32| {
                quads.push(WorldQuad::new([a, b, c, d], color, WorldDepth::Tested));
            };
            face([x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1], m::TOP);
            face([x0, y0, z1], [x1, y0, z1], [x1, y0, z0], [x0, y0, z0], m::BOTTOM);
            face([x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0], m::SIDE_A);
            face([x1, y0, z1], [x0, y0, z1], [x0, y1, z1], [x1, y1, z1], m::SIDE_A);
            face([x0, y0, z1], [x0, y0, z0], [x0, y1, z0], [x0, y1, z1], m::SIDE_B);
            face([x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0], m::SIDE_B);
        }
    });
    if !quads.is_empty() {
        let _ = draw.quads(&quads);
    }
}
