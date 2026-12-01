// Padded.fill: the block cells of a section and the border around it are in; the blocks being
// animated are made air, so they are not meshed and their neighbours' faces towards them are.
fn stupid_block_animations_pad(
    pad: &mut Padded,
    region: &[[Option<&Chunk>; 3]; 3],
    sy: i32,
    value: (),
) {
    // A RETURN hook hands back the value the function returns: here nothing, `()`.
    let () = value;
    use crate::native_stupid_block_animations_shared as s;
    if !s::any_hidden() {
        return;
    }
    let Some(center) = region[1][1] else {
        return;
    };
    let origin = [center.x * 16, center.min_y() + sy * 16, center.z * 16];
    for p in s::hidden_list() {
        let (x, y, z) = (p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]);
        let span = -B..16 + B;
        if span.contains(&x) && span.contains(&y) && span.contains(&z) {
            pad.blocks[pi(x, y, z)] = 0;
        }
    }
}
