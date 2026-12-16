// The engine already resolves block models, resource-pack UVs, tint and face shade.
// Reuse its output, changing only position and alpha in a separate blended pass.
fn litematica_lite_render(
    game: &crate::game::Game<'_>,
    stage: mod_api::RenderLevelStage,
    draw: &mut horizon_client::world_geometry::WorldGeometry,
) {
    use crate::game::litematica_lite as m;
    use std::collections::{HashMap, HashSet};
    if !matches!(stage, mod_api::RenderLevelStage::AfterLevel) || !game.native_on(m::ID) {
        return;
    }
    let mut st = m::state();
    st.hint.clear();
    st.target = None;
    // The area a save takes, once both of its corners are set.
    if let (Some(a), Some(b)) = (st.corner1, st.corner2) {
        let lines: Vec<mod_api::WorldLine> = m::area_edges(a, b)
            .into_iter()
            .map(|(from, to)| {
                mod_api::WorldLine::new(
                    from,
                    to,
                    0xFF46_CFFA,
                    2.0,
                    if st.through {
                        mod_api::WorldDepth::ThroughWalls
                    } else {
                        mod_api::WorldDepth::Tested
                    },
                )
            })
            .collect();
        let _ = draw.lines(&lines);
    }
    let Some(placed) = st.placed.as_ref().filter(|_| st.shown) else {
        return;
    };
    let camera = draw.camera();
    let registry = game.pack.assets.registry;
    let aim = game.native_player().map(|p| {
        let (sy, cy) = f64::from(p.yaw).to_radians().sin_cos();
        let (sp, cp) = f64::from(p.pitch).to_radians().sin_cos();
        let height = game
            .player
            .as_ref()
            .map_or(1.62, |pl| f64::from(pl.dimensions.eye_height));
        ([p.x, p.y + height, p.z], [-sy * cp, -sp, cy * cp])
    });
    let scheme = &placed.schematic;
    let room = draw.schematic_room();
    let mut overview = st.full && (scheme.blocks.len() > 65536 || st.simplified && st.layer.is_none());
    // The ghost block under the crosshair, for pick block; the hint shows it only when it is on.
    let mut picked: Option<([i32; 3], u16)>;
    let (hint, reduced) = loop {
        let mut found = Vec::new();
        let mut tiles = Vec::new();
        let mut exact = |block: &m::Block, at: [i32; 3]| {
            if st.layer.is_some_and(|y| at[1] != y) {
                return;
            }
            let idx = usize::from(block.name);
            let wanted = &scheme.palette[idx];
            let color = if let Some(actual) = registry.state(game.world.block(at[0], at[1], at[2])) {
                match m::status(Some(actual.name.as_str()), wanted) {
                    m::Status::Missing => m::MISSING,
                    m::Status::Wrong => m::WRONG,
                    m::Status::Correct => {
                        if scheme.properties[idx].iter().any(|(k, v)| {
                            m::placement_key(k) && actual.properties.get(k.as_str()).is_some_and(|a| a != v)
                        }) {
                            m::WRONG_AXIS
                        } else {
                            return;
                        }
                    }
                }
            } else {
                m::MISSING
            };
            let dist = (0..3)
                .map(|i| (f64::from(at[i]) + 0.5 - camera[i]).powi(2))
                .sum::<f64>();
            found.push((dist, at, idx, color));
        };
        if !st.full {
            placed.near(st.origin, camera, st.radius, &mut exact);
        } else if overview {
            placed.overview_visit(st.origin, camera, st.layer, &mut exact, |tile| tiles.push(tile));
        } else {
            for block in &scheme.blocks {
                exact(block, std::array::from_fn(|j| block.pos[j] + st.origin[j]));
            }
        }

        for tile in &tiles {
            let at = std::array::from_fn(|j| tile.lo[j] + st.origin[j]);
            let dist = (0..3)
                .map(|i| (f64::from(at[i]) + 0.5 - camera[i]).powi(2))
                .sum::<f64>();
            found.push((dist, at, usize::from(scheme.blocks[tile.sample as usize].name), 0));
        }
        let bounds: HashMap<[i32; 3], [i32; 3]> = tiles
            .iter()
            .map(|t| {
                (
                    std::array::from_fn(|j| t.lo[j] + st.origin[j]),
                    std::array::from_fn(|j| t.hi[j] - t.lo[j] + 1),
                )
            })
            .collect();
        let compare = |a: &(f64, [i32; 3], usize, u32), b: &(f64, [i32; 3], usize, u32)| {
            a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
        };
        found.sort_unstable_by(compare);
        if st.mode != 2 {
            found.reverse();
        }
        let mut target = None;
        if let Some((eye, dir)) = aim {
            target = found
                .iter()
                .filter(|v| v.3 != 0)
                .filter_map(|&(_, at, idx, color)| Some((m::ray_cell(eye, dir, at)?, at, idx, color)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
        }
        picked = target.map(|(_, at, idx, _)| (at, idx as u16));
        let usage = draw.usage();
        let mut room = room;
        let line_limit = usage.line_capacity.saturating_sub(usage.lines) as usize;
        let mut models = HashMap::new();
        let mut solid = HashSet::new();
        if st.mode != 2 {
            for &(_, at, i, _) in &found {
                let (full, _) = models.entry(i).or_insert_with(|| {
                    let mut vertices = Vec::new();
                    let Some(id) = registry.default_state(&scheme.palette[i]) else {
                        return (false, vertices);
                    };
                    let state = registry
                        .state(id)
                        .and_then(|base| {
                            let mut exact = base.clone();
                            for (key, value) in &scheme.properties[i] {
                                if exact.properties.get(key.as_str()).is_some() {
                                    exact.properties.insert(key.clone(), value.clone());
                                }
                            }
                            registry.id(&exact)
                        })
                        .unwrap_or(id);
                    game.block_model_vertices(state, 0, glam::Mat4::IDENTITY, 0, false, &mut vertices);
                    (game.pack.context.tables.opaque_cube(state), vertices)
                });
                if *full && !bounds.contains_key(&at) {
                    solid.insert(at);
                }
            }
        }
        let mut cube = Vec::new();
        if st.mode != 2 {
            if let Some(id) = registry.default_state("minecraft:stone") {
                game.block_model_vertices(id, 0, glam::Mat4::IDENTITY, 0, false, &mut cube);
            }
        }
        let mut lines = Vec::new();
        let mut faces = Vec::new();
        let mut overflow = false;
        // Process far to near, without duplicating the entire vertex buffer.
        // Reserve three camera-facing sides per distant tile. High-cost models
        // may be simplified, but no distant region loses its entire allocation.
        let mut pending = if overview { 3 * found.len() } else { 0 };
        let mut detailed = room.saturating_sub(pending);
        for &(_, at, i, color) in &found {
            let highlighted = st.hints && target.is_some_and(|t| t.1 == at);
            let wrong = color != 0 && color != m::MISSING;
            let mut fallback = st.mode == 2;
            if let Some((full, mesh)) = models.get(&i) {
                let scale = if color == 0 { bounds[&at] } else { [1; 3] };
                let simplified = color == 0 || mesh.is_empty() || overview && mesh.len() / 4 > 3 + detailed;
                let proxy = simplified && (!*full || mesh.is_empty() || mesh.len() > 24);
                let src = if proxy { &cube } else { mesh };
                let mut sides = [false; 6];
                let start = faces.len();
                fallback = src.is_empty();
                for q in src.chunks_exact(4) {
                    if let Some((axis, sign)) = m::boundary([q[0].pos, q[1].pos, q[2].pos, q[3].pos]) {
                        let mut next = at;
                        next[axis] += sign;
                        if color != 0 && solid.contains(&next) {
                            continue;
                        }
                        let edge = f64::from(at[axis]) + if sign > 0 { f64::from(scale[axis]) } else { 0. };
                        if (*full || proxy) && (camera[axis] - edge) * f64::from(sign) < 0. {
                            continue;
                        }
                        if simplified {
                            let key = axis * 2 + usize::from(sign > 0);
                            if sides[key] {
                                continue;
                            }
                            sides[key] = true;
                        }
                    } else if simplified {
                        continue;
                    }
                    if (faces.len() - start) / 4 >= room {
                        faces.truncate(start);
                        overflow = true;
                        fallback = true;
                        break;
                    }
                    let alpha = u32::from(st.alpha) * 255 / 100;
                    for (k, v) in q.iter().enumerate() {
                        let mut v = *v;
                        if proxy {
                            if let Some(original) = mesh.get(k) {
                                v.uv = original.uv;
                            } else {
                                v.color = 0xffefb267;
                            }
                        }
                        for j in 0..3 {
                            let local = if wrong {
                                (v.pos[j] - 0.5) * 1.006 + 0.5
                            } else {
                                v.pos[j]
                            };
                            v.pos[j] = (f64::from(at[j]) - camera[j]) as f32 + local * scale[j] as f32;
                        }
                        v.color = (v.color & 0x00FF_FFFF) | (alpha << 24);
                        faces.push(v);
                    }
                }
                let used = (faces.len() - start) / 4;
                room -= used;
                pending = pending.saturating_sub(3);
                detailed = room.saturating_sub(pending);
            }
            if overflow && st.full && !overview {
                break;
            }
            if (fallback || wrong || highlighted || st.mode == 1)
                && lines.len() + 12
                    <= if highlighted {
                        line_limit
                    } else {
                        line_limit.saturating_sub(12)
                    }
            {
                let tint = if wrong {
                    color
                } else if highlighted {
                    0xFFFF_FFC0
                } else if fallback {
                    m::MISSING
                } else {
                    0x6846_CFFA
                };
                for (from, to) in m::box_edges(at) {
                    lines.push(mod_api::WorldLine::new(
                        from,
                        to,
                        tint,
                        if highlighted { 2.5 } else { 1.25 },
                        if st.through {
                            mod_api::WorldDepth::ThroughWalls
                        } else {
                            mod_api::WorldDepth::Tested
                        },
                    ));
                }
            }
        }
        if overflow && st.full && !overview {
            overview = true;
            continue;
        }
        if !faces.is_empty() {
            let _ = draw.schematic_faces(&faces, st.through);
        }
        if !lines.is_empty() {
            let _ = draw.lines(&lines);
        }
        let hint = match target {
            Some((_, [x, y, z], idx, color)) if st.hints => {
            let props = scheme.properties[idx]
                .iter()
                .filter(|(k, _)| m::placement_key(k))
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(" ");
            let action = if color == m::WRONG_AXIS {
                "Rotate"
            } else if color == m::WRONG {
                "Replace"
            } else {
                "Place"
            };
            format!(
                "{action}: {} {props} | {x} {y} {z}",
                m::short(&scheme.palette[idx])
            )
            }
            _ => String::new(),
        };
        break (hint, overview || overflow);
    };
    st.hint = hint;
    st.simplified = reduced;
    st.target = picked;
}
