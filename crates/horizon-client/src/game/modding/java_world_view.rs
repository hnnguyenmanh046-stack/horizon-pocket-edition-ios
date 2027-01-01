// game-module-cfg: feature = "java-world-view-wip"
//! Borrowed, read-only Java view of the authoritative server's loaded chunks.
//!
//! Experimental; only a separately gated live tick calls it. A view must not outlive the call into
//! Java or be moved to another thread. Missing dimensions/chunks/states return None rather
//! than fabricating air. Block entities and biome palettes have guarded snapshots;
//! chunk revision tracking and light updates remain incomplete.

use super::Game;
use horizon_client::chunk_map::ChunkMap;
use horizon_world::registry::{BlockRegistry, BlockStateId};

pub(super) struct JavaWorldView<'a, 'game> {
    game: &'a Game<'game>,
    registry: &'a BlockRegistry,
    dimensions: Vec<(&'static str, &'a ChunkMap)>,
}

impl<'a, 'game> JavaWorldView<'a, 'game> {
    /// Borrow the level currently in place and the other parked server levels.
    /// Call only on the authoritative server thread, outside level swaps.
    pub(super) fn from_game(game: &'a Game<'game>) -> Self {
        let mut dimensions = vec![(game.dim.id(), &game.world.chunks)];
        for dim in game.levels.parked_dims() {
            if let Some(world) = game.levels.parked_world(dim) {
                dimensions.push((dim.id(), &world.chunks));
            }
        }
        Self { game, registry: game.pack.assets.registry, dimensions }
    }

    fn chunks(&self, dimension: &str) -> Option<&ChunkMap> {
        self.dimensions.iter().find(|(id, _)| *id == dimension).map(|(_, chunks)| *chunks)
    }

    fn state_name(&self, id: BlockStateId) -> Option<String> {
        let state = self.registry.state(id)?;
        if state.properties.is_empty() {
            return Some(state.name.clone());
        }
        let properties = state.properties.iter().map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>().join(",");
        Some(format!("{}[{properties}]", state.name))
    }
}

impl horizon_jvm::world::Blocks for JavaWorldView<'_, '_> {
    fn block(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
        let chunk = self.chunks(dimension)?.get(&(x >> 4, z >> 4))?;
        self.state_name(chunk.block(x & 15, y, z & 15))
    }

    fn light(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<u8> {
        let chunk = self.chunks(dimension)?.get(&(x >> 4, z >> 4))?;
        Some(chunk.light(x & 15, y, z & 15))
    }

    fn light_section(&self, dimension: &str, sx: i32, sy: i32, sz: i32, out: &mut [i8]) -> Option<()> {
        if out.len() != 4096 { return None; }
        // Reject coordinates that cannot be represented as block coordinates, including
        // in release builds. A loaded chunk's out-of-height light is defined by Chunk.
        let bx = sx.checked_mul(16)?;
        let by = sy.checked_mul(16)?;
        let bz = sz.checked_mul(16)?;
        bx.checked_add(15)?; by.checked_add(15)?; bz.checked_add(15)?;
        let chunk = self.chunks(dimension)?.get(&(sx, sz))?;
        let mut values = [0i8; 4096];
        for (i, value) in values.iter_mut().enumerate() {
            let i = i as i32;
            *value = chunk.light(i & 15, by + (i >> 8), (i >> 4) & 15) as i8;
        }
        out.copy_from_slice(&values);
        Some(())
    }

    fn section_ids(&self, dimension: &str, cx: i32, sy: i32, cz: i32, out: &mut [i32]) -> Option<bool> {
        if out.len() != 4096 { return None; }
        let Some(chunk) = self.chunks(dimension)?.get(&(cx, cz)) else { return Some(false); };
        let min_y = sy.checked_mul(16)?;
        if min_y < chunk.min_y() || min_y.checked_add(16)? > chunk.max_y() { return None; }
        let mut ids = [0i32; 4096];
        for y in 0..16i32 {
            let world_y = min_y.checked_add(y)?;
            for z in 0..16i32 {
                for x in 0..16i32 {
                    let id = chunk.block(x, world_y, z);
                    self.registry.state(id)?;
                    ids[((y * 16 + z) * 16 + x) as usize] = i32::try_from(id.0).ok()?;
                }
            }
        }
        out.copy_from_slice(&ids);
        Some(true)
    }

    fn state_name(&self, id: i32) -> Option<String> {
        self.state_name(BlockStateId(u32::try_from(id).ok()?))
    }

    fn surface(&self, dimension: &str, x: i32, z: i32) -> Option<i32> {
        use horizon_world::heightmap::HeightmapState;
        use horizon_world::worldgen::terrain::TerrainBlockStates;
        let chunk = self.chunks(dimension)?.get(&(x >> 4, z >> 4))?;
        let (min, max) = (chunk.min_y(), chunk.max_y());
        // Avoid unbounded scans on malformed columns. Match WORLD_SURFACE's actual
        // air fact, including cave/void air, not a collision test or name heuristic.
        let height = max.checked_sub(min)?;
        if !(1..=4096).contains(&height) { return None; }
        for y in (min..max).rev() {
            let id = chunk.block(x & 15, y, z & 15);
            self.registry.state(id)?; // refuse an unknown state, not fabricated air
            if !self.game.pack.assets.properties.heightmap_state(id).is_air() {
                return y.checked_add(1);
            }
        }
        Some(min)
    }

    fn column(&self, dimension: &str, cx: i32, cz: i32, min_y: i32, out: &mut [i32]) -> Option<Vec<String>> {
        // The Java interface is indexed as (y * 16 + z) * 16 + x. Refuse malformed or
        // oversized requests and do not expose a partially filled buffer on failure.
        if out.is_empty() || out.len() % 256 != 0 || out.len() > 1024 * 256 { return None; }
        let chunk = self.chunks(dimension)?.get(&(cx, cz))?;
        let height = i32::try_from(out.len() / 256).ok()?;
        if min_y < chunk.min_y() || min_y.checked_add(height)? > chunk.max_y() { return None; }
        let mut indices = Vec::with_capacity(out.len());
        let mut palette = Vec::new();
        let mut lookup = std::collections::HashMap::<u32, i32>::new();
        for dy in 0..(out.len() / 256) {
            let y = min_y.checked_add(i32::try_from(dy).ok()?)?;
            for z in 0..16i32 {
                for x in 0..16i32 {
                    let id = chunk.block(x, y, z);
                    let index = if let Some(index) = lookup.get(&id.0) { *index } else {
                        let name = self.state_name(id)?;
                        let index = i32::try_from(palette.len()).ok()?;
                        lookup.insert(id.0, index);
                        palette.push(name);
                        index
                    };
                    indices.push(index);
                }
            }
        }
        out.copy_from_slice(&indices);
        Some(palette)
    }

    fn column_biomes(&self, dimension: &str, cx: i32, cz: i32, min_y: i32, out: &mut [i32]) -> Option<Vec<String>> {
        // One entry per 4x4x4 cell, ordered y,z,x. Never return an invented plains
        // for a stale or removed biome ID: the Java registry may not contain it.
        if min_y.rem_euclid(4) != 0 || out.is_empty() || out.len() % 16 != 0 || out.len() > 4096 { return None; }
        let chunk = self.chunks(dimension)?.get(&(cx, cz))?;
        let biomes = self.game.world_biomes.as_ref()?;
        let height = i32::try_from(out.len() / 16).ok()?.checked_mul(4)?;
        if min_y < chunk.min_y() || min_y.checked_add(height)? > chunk.max_y() { return None; }
        let mut indices = Vec::with_capacity(out.len());
        let mut palette = Vec::new();
        let mut lookup = std::collections::HashMap::<u16, i32>::new();
        for qy in 0..(out.len() / 16) {
            let y = min_y.checked_add(i32::try_from(qy).ok()?.checked_mul(4)?)?;
            for qz in 0..4i32 {
                for qx in 0..4i32 {
                    let id = chunk.biome(qx * 4, y, qz * 4);
                    let index = if let Some(&index) = lookup.get(&id) { index } else {
                        let name = biomes.list.get(usize::from(id))?.name.clone();
                        let index = i32::try_from(palette.len()).ok()?;
                        lookup.insert(id, index);
                        palette.push(name);
                        index
                    };
                    indices.push(index);
                }
            }
        }
        out.copy_from_slice(&indices);
        Some(palette)
    }

    fn chunk_revision(&self, dimension: &str, cx: i32, cz: i32) -> i64 {
        // Loaded but no proven revision: permit a fresh copy, never reuse an old one.
        // -1 is reserved for a caller that cannot determine availability (e.g. no view).
        if self.chunks(dimension).is_some_and(|chunks| chunks.contains_key(&(cx, cz))) { -3 } else { -2 }
    }

    fn block_entity(&self, dimension: &str, x: i32, y: i32, z: i32) -> Option<String> {
        use horizon_core::nbt::Tag;
        // Resolve through the native read handle: this excludes unloaded chunks and stale
        // entities. The view is borrowed only for the current server-thread JNI call.
        let level = self.game.level(dimension)?;
        let entity = self.game.block_entity(level, [x, y, z])?;
        let kind = self.game.block_entity_kind(entity)?;
        let mut data = self.game.block_entity_data(entity)?;
        data.insert("id".into(), Tag::String(self.game.block_entity_type_key_id(kind).as_str().into()));
        data.insert("x".into(), Tag::Int(x));
        data.insert("y".into(), Tag::Int(y));
        data.insert("z".into(), Tag::Int(z));
        Some(horizon_client::snbt::to_snbt(&Tag::Compound(data)))
    }
}

impl Game<'_> {
    /// Forward one server tick while lending Java the game-owned world view.
    /// The caller must run on the authoritative server thread, supply the complete player
    /// snapshot and events for this tick, and apply every returned action on that same thread.
    /// The experimental live caller is disabled by default and shutdown is not implemented.
    pub(super) fn java_tick_with_world_view(
        &self,
        adapter: &mut horizon_jvm::events::server_adapter::ServerAdapter,
        players: &[horizon_jvm::events::Player],
        events: &[horizon_jvm::events::Event],
    ) -> Result<horizon_jvm::events::server_adapter::TickOutcome, String> {
        let tick = i64::try_from(self.ticks).map_err(|_| "server tick exceeds Java range")?;
        let view = JavaWorldView::from_game(self);
        adapter.tick(tick, self.world.game_time, self.level.seed, &view, players, events)
    }
}

impl Game<'_> {
    /// Assemble the player snapshot and world view for a Java tick. This seam is not called
    /// by default; the experimental live feature does not make its missing actions complete.
    pub(super) fn java_server_tick_snapshot(
        &self,
        adapter: &mut horizon_jvm::events::server_adapter::ServerAdapter,
        events: &[horizon_jvm::events::Event],
    ) -> Result<horizon_jvm::events::server_adapter::TickOutcome, String> {
        let players = self.java_server_players().map_err(str::to_owned)?;
        self.java_tick_with_world_view(adapter, &players, events)
    }
}
