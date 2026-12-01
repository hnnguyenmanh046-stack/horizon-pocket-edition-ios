// Stupid Block Animations for Horizon: the half that lives next to the section mesher.
//
// The animated blocks are drawn turned, every frame, by the game crate's `draw`. For the section
// mesher they are air (`pad.rs`, once the block cells of a section are filled in): the still copy is
// not drawn, and the faces of their neighbours that looked at them are, so nothing is missing
// behind a turning block. The game crate says which blocks (`set_hidden`) and then marks their
// sections dirty, so they are built again.

use std::cell::Cell;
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

// The mesher fills a section's padded cells run by run, `fill_run` called in a fixed order: for each
// layer y from -B, each row z from -B, the west border, the section's own cells and the east border.
// `begin` notes which section is being meshed and every call counts itself, so a run's place is
// known from the parameters a hook can read (the blocks and `x0`), and nothing else.
const B: i32 = 2;
const P: usize = 16 + 2 * B as usize;
thread_local! {
    static CURSOR: Cell<Option<([i32; 3], usize)>> = const { Cell::new(None) };
}

/// A section is about to be meshed on this thread: its lowest corner in the world, or None.
pub fn begin(origin: Option<[i32; 3]>) {
    let start = origin.filter(|_| any_hidden()).map(|o| (o, 0));
    CURSOR.with(|c| c.set(start));
}

/// One run of cells was filled in: `blocks` start at x = `x0` (section-relative).
pub fn run(blocks: &mut [u32], x0: i32) {
    CURSOR.with(|c| {
        let Some((origin, n)) = c.get() else {
            return;
        };
        let (kind, row) = (n % 3, n / 3);
        // Out of step with the mesher (it changed): left alone rather than wrong.
        if row >= P * P || x0 != [-B, 0, 16][kind] {
            c.set(None);
            return;
        }
        c.set(Some((origin, n + 1)));
        let (y, z) = ((row / P) as i32 - B, (row % P) as i32 - B);
        air_in_run(blocks, origin[0] + x0, origin[1] + y, origin[2] + z);
    });
}
