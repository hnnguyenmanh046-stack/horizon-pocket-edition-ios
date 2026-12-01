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

/// `(axis, positive)` for a quad that lies in an axis plane, found as the mesher sorts it
/// (`mesher/sides.rs`): corners counter-clockwise seen from +axis face +axis. None for any other quad.
fn facing(p: &[[f32; 3]; 4]) -> Option<(usize, bool)> {
    for axis in 0..3 {
        if p.iter().any(|v| (v[axis] - p[0][axis]).abs() > 1e-4) {
            continue;
        }
        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
        let area = |a: usize, b: usize, c: usize| {
            (p[b][u] - p[a][u]) * (p[c][w] - p[a][w]) - (p[b][w] - p[a][w]) * (p[c][u] - p[a][u])
        };
        let (first, second) = (area(0, 1, 2), area(0, 2, 3));
        let positive = first >= 0.0 && second >= 0.0;
        let negative = first <= 0.0 && second <= 0.0;
        if positive == negative {
            return None;
        }
        return Some((axis, positive));
    }
    None
}

/// Whether `quad` is a face of the block whose corner is `b`, and not a neighbour's face that
/// happens to lie on one of its sides. A face on the block's low plane that looks out looks the
/// negative way, on its high plane the positive way; a neighbour's face on the same plane looks at
/// the block, the other way, and stays.
fn belongs(quad: &[TerrainVertex], b: &[f32; 3]) -> bool {
    const EPS: f32 = 0.001;
    let p = [quad[0].pos, quad[1].pos, quad[2].pos, quad[3].pos];
    let inside = p
        .iter()
        .all(|v| (0..3).all(|i| v[i] >= b[i] - EPS && v[i] <= b[i] + 1.0 + EPS));
    if !inside {
        return false;
    }
    match facing(&p) {
        Some((axis, positive)) => {
            let plane = p[0][axis];
            if (plane - b[axis]).abs() <= EPS {
                !positive
            } else if (plane - (b[axis] + 1.0)).abs() <= EPS {
                positive
            } else {
                true
            }
        }
        None => true,
    }
}

/// A quad is four vertices; those that belong to a hidden block go.
fn strip_quads(vertices: &mut Vec<TerrainVertex>, blocks: &[[f32; 3]]) {
    let mut kept = Vec::with_capacity(vertices.len());
    for quad in vertices.chunks(4) {
        let gone = quad.len() == 4 && blocks.iter().any(|b| belongs(quad, b));
        if !gone {
            kept.extend_from_slice(quad);
        }
    }
    *vertices = kept;
}
