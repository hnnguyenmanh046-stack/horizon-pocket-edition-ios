// Mesher.mesh_reusing: Horizon meshes the section as always, then the quads of the blocks that are
// being animated (drawn turned by `draw.rs` instead) are taken out of it.
fn stupid_block_animations_mesh(
    region: &[[Option<&Chunk>; 3]; 3],
    sy: i32,
    mut value: SectionMesh,
) -> SectionMesh {
    use crate::native_stupid_block_animations_shared as s;
    if s::any_hidden() {
        if let Some(center) = region[1][1] {
            s::strip(
                &mut value,
                [center.x * 16, center.min_y() + sy * 16, center.z * 16],
            );
        }
    }
    value
}
