// A block was placed. The Game that hears it may be a server's (single player has one), so it only
// leaves a note; the window's tick picks it up once its own world shows the block.
fn stupid_block_animations_place(pos: [i32; 3], state: horizon_world::registry::BlockStateId) {
    crate::game::native_stupid_block_animations::placed(pos, state);
}
