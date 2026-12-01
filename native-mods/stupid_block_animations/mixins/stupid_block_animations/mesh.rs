// Mesher.mesh_reusing: a section is about to be meshed; the fill_run hook (pad.rs) needs to know which.
fn stupid_block_animations_mesh(region: &[[Option<&Chunk>; 3]; 3], sy: i32) {
    let origin = region[1][1].map(|c| [c.x * 16, c.min_y() + sy * 16, c.z * 16]);
    crate::native_stupid_block_animations_shared::begin(origin);
}
