//! Experimental one-way channel for geometry and material a Java mod wants Horizon to draw,
//! the mesh half of the audit's "Java -> Horizon mesh/material contract".
//! This is NOT a renderer: it validates, fences to world/player/age, and stores a frame.
//! Nothing here proves a mod's mesh was ever drawn, and the Java side that would produce
//! one (a renderer seam or a `@Mixin`) does not exist in this build yet.
//!
//! The vertex layout is deliberately the one Horizon's entity pipelines already consume
//! (`horizon_client_render::render_geometry::Vertex`: pos, uv, RGBA color, face normal) so a
//! consumer can fill a real vertex without inventing a second geometry language. Vertices are
//! twelve f32 each: `[px, py, pz, u, v, r, g, b, a, nx, ny, nz]`, position in Java's model
//! space, the part's `matrix` (its ModelPose, column-major) carrying the transform.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Parts per frame: a first-person arm rig is a handful of cubes per limb, and GeckoLib
/// models keep every group under a dozen named parts. More than this is not a hand.
pub const MAX_PARTS: usize = 8;
pub const FLOATS_PER_VERTEX: usize = 12;
pub const MAX_PART_VERTICES: usize = 2048;
/// Triangle corners per part: two triangles per quad, four quads per cube face edge.
pub const MAX_PART_INDICES: usize = 6144;
pub const MAX_NAME_BYTES: usize = 64;
pub const MAX_TEXTURE_BYTES: usize = 192;
/// Model-space coordinates: Java's model units are blocks of 16 pixels, and nothing in a
/// hand rig is a thousand units wide. Out of range is refused, not clamped, so a wild
/// matrix cannot park geometry at the sky.
pub const MAX_COORD: f32 = 1024.0;
/// A ModelPose matrix element: translation is at most a screen of blocks, scale and rotation
/// are near one. Generous bound, still far from overflow.
pub const MAX_MATRIX: f32 = 100_000.0;
/// Packed block-and-sky light (vanilla's two sixteen-bit halves) must stay inside them.
pub const MAX_LIGHT: u32 = 0x00FF_FFFF;

#[derive(Clone, Debug, PartialEq)]
pub struct MeshPart {
    /// The mod's own part name (`right`, `body`, a group from `player.geo.json`). Printable
    /// ASCII, for the log and for a consumer that keeps a per-part cache.
    pub name: String,
    /// Resource location of the texture (`punchy:textures/entity/arm.png`), namespace required:
    /// an unnamespaced string is not a resource location this bridge will guess a domain for.
    pub texture: String,
    /// The part blends rather than cuts (`RenderType::glint`-style translucent quads).
    pub translucent: bool,
    /// Draw back faces too: GeckoLib arms are single-sided boxes seen from inside.
    pub two_sided: bool,
    /// Packed light the Java client had for the model, sky low block high. A consumer may
    /// override it with live lighting; the number itself is validated to stay in range.
    pub light: u32,
    /// ModelPose, column-major, the last column's w row omitted (it is 1 in every real pose).
    pub matrix: [f32; 16],
    /// `FLOATS_PER_VERTEX` floats per vertex, layout as in the module comment.
    pub vertices: Vec<f32>,
    /// Triangle corners into `vertices`, always a whole number of triangles.
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshFrame {
    pub epoch: u64,
    pub player: u128,
    pub parts: Vec<MeshPart>,
}

fn printable(text: &str, max: usize) -> bool {
    !text.is_empty() && text.len() <= max && text.chars().all(|c| c.is_ascii_graphic())
}

fn numbers_are_sane(values: &[f32], bound: f32) -> bool {
    values.iter().all(|v| v.is_finite() && v.abs() <= bound)
}

impl MeshPart {
    fn valid(&self) -> bool {
        printable(&self.name, MAX_NAME_BYTES)
            && printable(&self.texture, MAX_TEXTURE_BYTES)
            && self.texture.contains(':')
            && self.light <= MAX_LIGHT
            && !self.indices.is_empty()
            && self.indices.len() % 3 == 0
            && self.indices.len() <= MAX_PART_INDICES
            && self.vertices.len() % FLOATS_PER_VERTEX == 0
            && self.vertices.len() / FLOATS_PER_VERTEX <= MAX_PART_VERTICES
            && numbers_are_sane(&self.vertices, MAX_COORD)
            && numbers_are_sane(&self.matrix, MAX_MATRIX)
            && {
                // Color components are 0..=1, normals stay unit-ish. The position bounds are
                // covered by numbers_are_sane over the whole slice; these tighten the ranges
                // that a real vertex must respect.
                self.vertices.chunks(FLOATS_PER_VERTEX).all(|v| {
                    (0.0..=1.0).contains(&v[5]) && (0.0..=1.0).contains(&v[6])
                        && (0.0..=1.0).contains(&v[7]) && (0.0..=1.0).contains(&v[8])
                        && v[9].abs() <= 1.5 && v[10].abs() <= 1.5 && v[11].abs() <= 1.5
                })
            }
            && {
                let count = self.vertices.len() / FLOATS_PER_VERTEX;
                self.indices.iter().all(|i| (*i as usize) < count)
            }
    }
}

impl MeshFrame {
    fn valid(&self) -> bool {
        self.epoch != 0
            && !self.parts.is_empty()
            && self.parts.len() <= MAX_PARTS
            && self.parts.iter().all(MeshPart::valid)
    }
}

#[derive(Default)]
struct Mailbox(Option<(Instant, MeshFrame)>);

impl Mailbox {
    fn publish(&mut self, frame: MeshFrame, now: Instant) -> Result<(), &'static str> {
        if !frame.valid() {
            self.0 = None;
            return Err("invalid Java mesh frame");
        }
        self.0 = Some((now, frame));
        Ok(())
    }
    fn read(&self, epoch: u64, player: u128, now: Instant, max_age: Duration) -> Option<MeshFrame> {
        let (when, frame) = self.0.as_ref()?;
        if epoch == 0 || frame.epoch != epoch || frame.player != player
            || now.checked_duration_since(*when)? > max_age {
            return None;
        }
        Some(frame.clone())
    }
    fn clear(&mut self) {
        self.0 = None;
    }
    fn clear_epoch(&mut self, epoch: u64) {
        if epoch != 0 && self.0.as_ref().is_some_and(|(_, frame)| frame.epoch == epoch) {
            self.0 = None;
        }
    }
}

static INPUT: OnceLock<Mutex<Mailbox>> = OnceLock::new();
fn mailbox() -> &'static Mutex<Mailbox> {
    INPUT.get_or_init(|| Mutex::new(Mailbox::default()))
}

/// Publish a complete mesh frame. Invalid input clears any previous one: a mod whose geometry
/// went out of range mid-animation leaves nothing on screen rather than half a frame.
pub fn publish(frame: MeshFrame) -> Result<(), &'static str> {
    mailbox().lock().map_err(|_| "mesh input mailbox poisoned")?.publish(frame, Instant::now())
}

/// Read a recent frame only for the same authenticated world and local player.
pub fn latest(epoch: u64, player: u128, max_age: Duration) -> Result<Option<MeshFrame>, &'static str> {
    Ok(mailbox().lock().map_err(|_| "mesh input mailbox poisoned")?
        .read(epoch, player, Instant::now(), max_age))
}

/// Discard frames when no first-person view is up or a world closes.
pub fn clear() {
    if let Ok(mut m) = mailbox().lock() {
        m.clear();
    }
}

/// Retire a world's frame without removing a newer frame from another world. Consumers must
/// still re-check epoch and age on every read; this only stops an old frame from surviving.
pub fn clear_epoch(epoch: u64) {
    if let Ok(mut m) = mailbox().lock() {
        m.clear_epoch(epoch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn quad() -> MeshPart {
        MeshPart {
            name: "right".into(),
            texture: "punchy:textures/entity/arm.png".into(),
            translucent: false,
            two_sided: true,
            light: 0x00F0_F000,
            matrix: {
                let mut m = [0.0f32; 16];
                m[0] = 1.0; m[5] = 1.0; m[10] = 1.0; m[15] = 1.0;
                m
            },
            // Two triangles of a unit quad, white, normals +z.
            vertices: vec![
                0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0,
                1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0,
                1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0,
                0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0,
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }
    fn frame() -> MeshFrame { MeshFrame { epoch: 1, player: 9, parts: vec![quad()] } }
    #[test] fn frame_is_scoped_to_world_player_and_age() {
        let now = Instant::now();
        let mut m = Mailbox::default();
        m.publish(frame(), now).unwrap();
        assert_eq!(m.read(1, 9, now, Duration::from_millis(100)), Some(frame()));
        assert!(m.read(2, 9, now, Duration::from_secs(1)).is_none());
        assert!(m.read(1, 10, now, Duration::from_secs(1)).is_none());
        assert!(m.read(1, 9, now + Duration::from_millis(101), Duration::from_millis(100)).is_none());
    }
    #[test] fn invalid_frame_clears_previous_snapshot() {
        let now = Instant::now();
        let mut m = Mailbox::default();
        m.publish(frame(), now).unwrap();
        let mut bad = frame();
        bad.parts[0].vertices[0] = f32::NAN;
        assert!(m.publish(bad, now).is_err());
        assert!(m.read(1, 9, now, Duration::from_secs(1)).is_none());
    }
    #[test] fn retiring_epoch_preserves_other_world_and_clears_own_frame() {
        let now = Instant::now();
        let mut m = Mailbox::default();
        m.publish(frame(), now).unwrap();
        m.clear_epoch(0);
        m.clear_epoch(2);
        assert!(m.read(1, 9, now, Duration::from_secs(1)).is_some());
        m.clear_epoch(1);
        assert!(m.read(1, 9, now, Duration::from_secs(1)).is_none());
    }
    #[test] fn refuses_out_of_range_geometry_and_identifiers() {
        let mut f = frame();
        f.epoch = 0;
        assert!(!f.valid());
        f.epoch = 1;
        f.parts[0].texture = "no_namespace.png".into();
        assert!(!f.valid());
        f.parts[0].texture = "punchy:textures/entity/arm.png".into();
        let mut wild = quad();
        wild.vertices[0] = MAX_COORD + 1.0;
        assert!(!MeshFrame { epoch: 1, player: 9, parts: vec![wild] }.valid());
        let mut far_index = quad();
        far_index.indices[0] = 4;
        assert!(!MeshFrame { epoch: 1, player: 9, parts: vec![far_index] }.valid());
        let mut ragged = quad();
        ragged.vertices.truncate(30);
        assert!(!MeshFrame { epoch: 1, player: 9, parts: vec![ragged] }.valid());
        assert!(!MeshFrame { epoch: 1, player: 9, parts: vec![] }.valid());
    }
}
