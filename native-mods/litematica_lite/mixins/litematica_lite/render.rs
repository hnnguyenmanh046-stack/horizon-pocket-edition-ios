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
    let mut found = Vec::new();
    let scheme = &placed.schematic;
    placed.near(st.origin, camera, st.radius, |block, at| {
        if st.layer.is_some_and(|y| at[1] != y) {
            return;
        }
        let idx = usize::from(block.name);
        let wanted = &scheme.palette[idx];
        let Some(actual) = registry.state(game.world.block(at[0], at[1], at[2])) else {
            return;
        };
        let color = match m::status(Some(actual.name.as_str()), wanted) {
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
        };
        let dist = (0..3)
            .map(|i| (f64::from(at[i]) + 0.5 - camera[i]).powi(2))
            .sum::<f64>();
        found.push((dist, at, idx, color));
    });
    let compare = |a: &(f64, [i32; 3], usize, u32), b: &(f64, [i32; 3], usize, u32)| {
        a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
    };
    if found.len() > m::MAX_BOXES {
        found.select_nth_unstable_by(m::MAX_BOXES, compare);
        found.truncate(m::MAX_BOXES);
    }
    found.sort_unstable_by(compare);
    let mut target = None;
    if let Some((eye, dir)) = aim.filter(|_| st.hints) {
        target = found
            .iter()
            .filter_map(|&(_, at, idx, color)| Some((m::ray_cell(eye, dir, at)?, at, idx, color)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
    }
    let usage = draw.usage();
    let mut room = usage.quad_capacity.saturating_sub(usage.quads) as usize;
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
            if *full {
                solid.insert(at);
            }
        }
    }
    let mut batches = Vec::new();
    let mut faces = Vec::new();
    let mut lines = Vec::new();
    // Reserve space for nearer blocks first. Reverse the batches for alpha compositing.
    for &(_, at, i, color) in &found {
        let highlighted = target.is_some_and(|t| t.1 == at);
        let wrong = color != m::MISSING;
        let mut fallback = st.mode == 2;
        if let Some((full, mesh)) = models.get(&i) {
            fallback = mesh.is_empty();
            let start = faces.len();
            for q in mesh.chunks_exact(4) {
                if let Some((axis, sign)) = m::boundary([q[0].pos, q[1].pos, q[2].pos, q[3].pos]) {
                    let mut next = at;
                    next[axis] += sign;
                    if solid.contains(&next) {
                        continue;
                    }
                    if *full && (camera[axis] - f64::from(at[axis]) - 0.5) * f64::from(sign) < 0.5 {
                        continue;
                    }
                }
                if (faces.len() - start) / 4 >= room {
                    faces.truncate(start);
                    fallback = true;
                    break;
                }
                let alpha = u32::from(st.alpha) * 255 / 100;
                for v in q {
                    let mut v = *v;
                    for j in 0..3 {
                        let local = if wrong {
                            (v.pos[j] - 0.5) * 1.006 + 0.5
                        } else {
                            v.pos[j]
                        };
                        v.pos[j] = (f64::from(at[j]) - camera[j]) as f32 + local;
                    }
                    v.color = (v.color & 0x00FF_FFFF) | (alpha << 24);
                    faces.push(v);
                }
            }
            if faces.len() > start {
                room -= (faces.len() - start) / 4;
                batches.push(start..faces.len());
            }
        }
        if (fallback || wrong || highlighted || st.mode == 1) && lines.len() + 12 <= line_limit {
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
                    mod_api::WorldDepth::Tested,
                ));
            }
        }
    }
    if !faces.is_empty() {
        let mut sorted = Vec::with_capacity(faces.len());
        for range in batches.into_iter().rev() {
            sorted.extend_from_slice(&faces[range]);
        }
        let _ = draw.schematic_faces(&sorted);
    }
    if !lines.is_empty() {
        let _ = draw.lines(&lines);
    }
    if let Some((_, [x, y, z], idx, color)) = target {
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
        st.hint = format!(
            "{action}: {} {props} | {x} {y} {z}",
            m::short(&scheme.palette[idx])
        );
    }
}
