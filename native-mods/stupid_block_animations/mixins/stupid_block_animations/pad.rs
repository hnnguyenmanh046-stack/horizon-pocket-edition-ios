// fill_run: one run of block cells of a padded section is in. The blocks being animated are made air,
// so they are not meshed and their neighbours' faces towards them are. (Not Padded.fill itself: it
// holds borrows of its own fields, which a hook cannot share.)
// `value` comes first: the call is made with the function body as its first argument.
fn stupid_block_animations_pad(value: (), blocks: &mut [u32], x0: i32) {
    // A RETURN hook hands back the value the function returns: here nothing, `()`.
    let () = value;
    crate::native_stupid_block_animations_shared::run(blocks, x0);
}
