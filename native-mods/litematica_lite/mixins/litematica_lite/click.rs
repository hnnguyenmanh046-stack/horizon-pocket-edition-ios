// A tap on the settings page: toggles, cycles or loads.
fn litematica_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::litematica_lite as m;
    if mod_id != m::ID {
        return;
    }
    let feet = game.native_player().map(|p| m::feet([p.x, p.y, p.z]));
    match button {
        0 => {
            let mut st = m::state();
            st.shown = !st.shown;
        }
        1 => {
            let mut st = m::state();
            if st.full {
                st.full = false;
            } else if st.radius >= m::MAX_RADIUS {
                st.full = true;
                st.radius = 8;
            } else {
                st.radius = m::next_radius(st.radius);
            }
        }
        2 => {
            let folder = m::folder();
            let names = m::names(&folder);
            let current = m::state().placed.as_ref().map(|p| p.schematic.name.clone());
            let Some(name) = m::next_name(&names, current.as_deref()) else {
                game.native_chat(&format!("No .litematic files in {}", folder.display()));
                return;
            };
            match m::load_file(&name, &folder.join(format!("{name}.litematic"))) {
                Ok(s) => {
                    let line = m::install(s, feet.unwrap_or([0; 3]));
                    game.native_chat(&line);
                }
                Err(e) => game.native_chat(&format!("Cannot load {name}: {e}")),
            }
        }
        3 => {
            if let Some(at) = feet {
                let mut st = m::state();
                if let Some(min) = st.placed.as_ref().map(|p| p.schematic.min) {
                    st.origin = [at[0] - min[0], at[1] - min[1], at[2] - min[2]];
                }
            }
        }
        4 => {
            let rows = {
                let st = m::state();
                st.placed.as_ref().map(|p| {
                    m::tally(&p.schematic, st.origin, |at| {
                        let state = game.world.block(at[0], at[1], at[2]);
                        game.pack.assets.registry.state(state).map(|s| s.name.to_string())
                    })
                })
            };
            m::state().summary = match rows {
                Some(rows) => m::summary(&rows),
                None => "load a schematic first".to_owned(),
            };
        }
        5 => {
            let mut st = m::state();
            st.placed = None;
            st.summary.clear();
        }
        6 => {
            let mut st = m::state();
            st.mode = (st.mode + 1) % m::MODES.len();
        }
        7 => {
            let mut st = m::state();
            st.alpha = match st.alpha {
                0..=19 => 20,
                20..=34 => 35,
                35..=44 => 45,
                45..=59 => 60,
                60..=74 => 75,
                75..=89 => 90,
                _ => 20,
            };
        }
        8 => {
            let mut st = m::state();
            if st.layer.is_some() {
                st.layer = None;
            } else {
                m::layer_step(&mut st, 0);
            }
        }
        9 | 10 => m::layer_step(&mut m::state(), if button == 9 { 1 } else { -1 }),
        11 => {
            let mut st = m::state();
            st.hints = !st.hints;
        }
        12 => m::show_full(&mut m::state()),
        13 => {
            let mut st = m::state();
            st.through = !st.through;
        }
        _ => {}
    }
}
