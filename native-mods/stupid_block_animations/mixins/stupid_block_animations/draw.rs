// The blocks that wobble, drawn turned about their pivot, as a block display is.
fn stupid_block_animations_draw(
    game: &mut crate::game::Game<'_>,
    camera: glam::DVec3,
    partial: f64,
    out: &mut Vec<horizon_client::mesher::Vertex>,
) {
    crate::game::native_stupid_block_animations::draw(game, camera, partial, out);
}
