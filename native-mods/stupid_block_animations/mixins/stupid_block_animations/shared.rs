// Stupid Block Animations for Horizon: the half that lives next to the section mesher.
//
// The animated blocks are drawn turned, every frame, by the game crate's `draw`. For the section
// mesher they are air (`pad.rs`, once the block cells of a section are filled in): the still copy is
// not drawn, and the faces of their neighbours that looked at them are, so nothing is missing
// behind a turning block. The game crate says which blocks (`set_hidden`) and then marks their
// sections dirty, so they are built again.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static ANY: AtomicBool = AtomicBool::new(false);
static HIDDEN: Mutex<Vec<[i32; 3]>> = Mutex::new(Vec::new());

/// The blocks (world positions) that are air for meshes from now on.
pub fn set_hidden(positions: &[[i32; 3]]) {
    let mut hidden = HIDDEN.lock().unwrap_or_else(|e| e.into_inner());
    hidden.clear();
    hidden.extend_from_slice(positions);
    ANY.store(!hidden.is_empty(), Ordering::Release);
}

/// Whether any block is air: one load, asked once for each section meshed.
pub fn any_hidden() -> bool {
    ANY.load(Ordering::Acquire)
}

/// Makes air of the hidden blocks that lie in a run of cells: `blocks` are the cells from world
/// position `(x, y, z)` along +x.
pub fn air_in_run(blocks: &mut [u32], x: i32, y: i32, z: i32) {
    let hidden = HIDDEN.lock().unwrap_or_else(|e| e.into_inner());
    for p in hidden.iter() {
        if p[1] == y && p[2] == z {
            let k = p[0] - x;
            if k >= 0 && (k as usize) < blocks.len() {
                blocks[k as usize] = 0;
            }
        }
    }
}
