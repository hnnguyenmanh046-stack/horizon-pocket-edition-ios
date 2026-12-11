// A tap on the settings page: toggles, cycles or loads.
fn litematica_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::litematica_lite as m;
    if mod_id != m::ID {
        return;
    }
    let feet = game.camera().map(|c| m::feet(c.position));
    match button {
        0 => {
            let mut st = m::state();
            st.shown = !st.shown;
        }
        1 => {
            let mut st = m::state();
            st.radius = m::next_radius(st.radius);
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
                        game.pack
                            .assets
                            .registry
                            .state(state)
                            .map(|s| s.name.to_string())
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
        _ => {}
    }
}
