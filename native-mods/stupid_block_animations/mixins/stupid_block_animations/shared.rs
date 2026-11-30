// Stupid Block Animations for Horizon: the half that lives next to the section mesher.
//
// The animated blocks are drawn turned, every frame, by the game crate's `draw`. Their still copy
// in the section mesh would show through, so the mesher's worker threads take the quads that lie
// inside those blocks out of each section they build (`strip`). The game crate says which blocks
// (`set_hidden`) and then marks their sections dirty, so they are built again.

use crate::mesher::{SectionMesh, TerrainVertex};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

static ANY: AtomicBool = AtomicBool::new(false);
static HIDDEN: Mutex<Vec<[i32; 3]>> = Mutex::new(Vec::new());

/// The blocks (world positions) left out of meshes from now on.
pub fn set_hidden(positions: &[[i32; 3]]) {
    let mut hidden = HIDDEN.lock().unwrap_or_else(|e| e.into_inner());
    hidden.clear();
    hidden.extend_from_slice(positions);
    ANY.store(!hidden.is_empty(), Ordering::Release);
}

/// Whether any block is left out: one load, asked once for each section meshed.
pub fn any_hidden() -> bool {
    ANY.load(Ordering::Acquire)
}

/// Takes the quads that lie inside a hidden block out of `mesh`, a section whose lowest corner is
/// the world position `origin`.
pub fn strip(mesh: &mut SectionMesh, origin: [i32; 3]) {
    let blocks: Vec<[f32; 3]> = {
        let hidden = HIDDEN.lock().unwrap_or_else(|e| e.into_inner());
        hidden
            .iter()
            .filter_map(|p| {
                let local = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
                local
                    .iter()
                    .all(|c| (0..16).contains(c))
                    .then(|| local.map(|c| c as f32))
            })
            .collect()
    };
    if blocks.is_empty() {
        return;
    }
    strip_quads(&mut mesh.solid, &blocks);
    strip_quads(&mut mesh.translucent, &blocks);
}

/// A quad is four vertices; it goes when all four lie in the unit box of one of `blocks` (corners,
/// section-relative). A quad on the box's boundary plane that belongs to a neighbour goes too only
/// if all four corners also lie in the box, which is a face the neighbour shares with it.
fn strip_quads(vertices: &mut Vec<TerrainVertex>, blocks: &[[f32; 3]]) {
    const EPS: f32 = 0.001;
    let inside = |v: &TerrainVertex, b: &[f32; 3]| {
        (0..3).all(|i| v.pos[i] >= b[i] - EPS && v.pos[i] <= b[i] + 1.0 + EPS)
    };
    let mut kept = Vec::with_capacity(vertices.len());
    for quad in vertices.chunks(4) {
        let gone = quad.len() == 4
            && blocks
                .iter()
                .any(|b| quad.iter().all(|v| inside(v, b)));
        if !gone {
            kept.extend_from_slice(quad);
        }
    }
    *vertices = kept;
}
