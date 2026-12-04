// Once a tick, before the tick's own uses: the material list's rows (the HUD
// reads them), then Easy Place's next blocks. Litematica's Easy Place: the
// schematic's missing spots get their block from the hotbar, one click per
// spot, without you aiming at anything.
fn litematica_lite_tick(game: &mut crate::game::Game<'_>) {
    use crate::game::litematica_lite as m;
    if !game.native_on(m::ID) {
        return;
    }
    // The material list's rows, counted again a second apart, for the HUD.
    if m::rows_stale() {
        let rows = {
            let st = m::state();
            st.placed.as_ref().map(|p| {
                m::tally(&p.schematic, st.origin, |at| {
                    let state = game.world.block(at[0], at[1], at[2]);
                    game.pack
                        .assets
                        .registry
                        .state(state)
                        .map(|s| s.name.to_string())
                })
            })
        };
        m::store_rows(rows);
    }
    if !m::placing()
        || game.screen != crate::game::Screen::Playing
        || game.sleeping.is_some()
        || game.using.is_some()
        || game.title.is_some()
    {
        return;
    }
    let Some(player) = game
        .player
        .as_ref()
        .map(|p| [p.position.x, p.position.y, p.position.z])
    else {
        return;
    };
    let eye = [player[0], player[1] + f64::from(game.eye), player[2]];
    // The schematic's spots in reach, the nearest first, with what each wants.
    let mut want: Vec<([i32; 3], String)> = Vec::new();
    {
        let st = m::state();
        let Some(placed) = st.placed.as_ref() else {
            return;
        };
        let layer = st.layer;
        let mut near: Vec<([i32; 3], usize)> = Vec::new();
        placed.near(st.origin, eye, m::REACH as i32, |b, at| {
            if layer.is_some_and(|y| at[1] != y) {
                return;
            }
            near.push((at, usize::from(b.name)));
        });
        near.sort_by_cached_key(|(at, _)| {
            (0..3)
                .map(|i| (at[i] as f64 - eye[i]).powi(2))
                .sum::<f64>()
                .to_bits()
        });
        for (at, id) in near {
            want.push((at, placed.schematic.palette[id].clone()));
        }
    }
    let held = game.held().cloned();
    let mut left = m::MAX_PER_TICK;
    let mut missing_from_hotbar: Option<String> = None;
    for (at, name) in want {
        if left == 0 {
            break;
        }
        // What the world has there: unloaded, or already right, or a block that
        // would have to be broken first — the spot waits. A replaceable block
        // (grass, water) makes way, as vanilla's placement does.
        let state = game.world.block(at[0], at[1], at[2]);
        let has = game.res.facts().get(state);
        if has.name.to_string() == name || (!m::is_air(&has.name) && !has.replaceable) {
            continue;
        }
        // A neighbour's face the click can land on.
        let Some((n, face, point)) = m::support_face(at, |n| {
            let s = game.world.block(n[0], n[1], n[2]);
            let f = game.res.facts().get(s);
            !m::is_air(&f.name) && !f.replaceable
        }) else {
            continue;
        };
        if !m::in_reach(eye, point, m::REACH) {
            continue;
        }
        // The hotbar slot whose stack places this block; it becomes the selected
        // one, the server hearing of the pick with this tick's carried item.
        let mut slot = None;
        for i in 0..9 {
            let Some(stack) = game.inventory[i].as_ref() else {
                continue;
            };
            let places = game
                .items()
                .get(&stack.item)
                .and_then(|info| info.block)
                .and_then(|s| game.pack.assets.registry.state(s))
                .map(|s| s.name.to_string());
            if places.as_deref() == Some(&name) {
                slot = Some(i);
                break;
            }
        }
        let Some(slot) = slot else {
            if missing_from_hotbar.is_none() {
                missing_from_hotbar = Some(name);
            }
            continue;
        };
        game.selected = slot;
        let hit = crate::game::Hit {
            pos: n,
            face,
            point,
            inside: false,
        };
        let hand = held.clone();
        if game
            .remote_block_reacts(&hit, hand.as_ref())
            .0
            .consumes_action()
        {
            continue;
        }
        let before = game.world.block(at[0], at[1], at[2]);
        let kept = game.tick_hit.replace(Some(Some(hit)));
        game.remote_use(mod_api::InteractionAttempt::Press);
        game.tick_hit.set(kept);
        if game.world.block(at[0], at[1], at[2]) != before {
            left -= 1;
        }
    }
    if let Some(name) = missing_from_hotbar {
        if m::hint_due(&name) {
            game.native_chat(&format!(
                "Litematica Lite easy place: {} is not in your hotbar",
                m::short(&name)
            ));
        }
    }
}
