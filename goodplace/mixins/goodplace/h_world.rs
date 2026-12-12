// The pops: a coloured copy of each recent placement, sliding into place, drawn
// as the world's solid depth-tested quads.
fn goodplace_world(
    game: &crate::game::Game<'_>,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    crate::game::native_goodplace::draw(game, draw);
}
