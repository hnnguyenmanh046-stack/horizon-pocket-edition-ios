// fill_run: one run of block cells of a padded section is in. The blocks being animated are made air,
// so they are not meshed and their neighbours' faces towards them are. (Not Padded.fill itself: it
// holds borrows of its own fields, which a hook cannot share.)
fn stupid_block_animations_pad(
    blocks: &mut [u32],
    x0: i32,
    edge: (Option<&Chunk>, i32, i32),
    value: (),
) {
    // A RETURN hook hands back the value the function returns: here nothing, `()`.
    let () = value;
    use crate::native_stupid_block_animations_shared as s;
    if !s::any_hidden() {
        return;
    }
    let (center, wy, z) = edge;
    let Some(center) = center else {
        return;
    };
    s::air_in_run(blocks, center.x * 16 + x0, wy, center.z * 16 + z);
}
