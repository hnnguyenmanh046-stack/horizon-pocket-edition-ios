// /schem: loads a .litematic from the game's schematics folder and moves it about.
fn litematica_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::litematica_lite as m;
    let words: Vec<&str> = command.split_whitespace().collect();
    if !matches!(words.first().copied(), Some("schem" | "litematica")) || !game.native_on(m::ID) {
        return;
    }
    *ran = true;
    let folder = std::env::current_dir()
        .unwrap_or_default()
        .join("schematics");
    let cmd = match m::parse_command(&words[1..]) {
        Ok(cmd) => cmd,
        Err(e) => {
            game.native_chat(&format!("Litematica Lite: {e}"));
            return;
        }
    };
    let feet = || {
        game.camera().map(|c| {
            [
                c.position[0].floor() as i32,
                c.position[1].floor() as i32,
                c.position[2].floor() as i32,
            ]
        })
    };
    let mut say: Vec<String> = Vec::new();
    match cmd {
        m::Command::Help => say.extend(m::HELP.iter().map(|s| s.to_string())),
        m::Command::List => {
            let mut names: Vec<String> = std::fs::read_dir(&folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.strip_suffix(".litematic").map(str::to_owned)
                })
                .collect();
            names.sort();
            if names.is_empty() {
                say.push(format!(
                    "No .litematic files in {}. Put them there.",
                    folder.display()
                ));
            } else {
                say.push(format!("Schematics: {}", names.join(", ")));
            }
        }
        m::Command::Load(name) => match m::safe_name(&name) {
            None => say.push("That name is not allowed.".into()),
            Some(name) => {
                let path = folder.join(format!("{name}.litematic"));
                match m::load_file(&name, &path) {
                    Ok(s) => {
                        let at = feet().unwrap_or([0; 3]);
                        say.push(format!(
                            "Loaded {name}: {} blocks, {}x{}x{}. Placed at {} {} {}; /schem pos or move to change.",
                            s.blocks.len(),
                            s.size[0],
                            s.size[1],
                            s.size[2],
                            at[0] - s.min[0],
                            at[1] - s.min[1],
                            at[2] - s.min[2]
                        ));
                        let mut st = m::state();
                        st.origin = [at[0] - s.min[0], at[1] - s.min[1], at[2] - s.min[2]];
                        st.placed = Some(m::Placed::new(s));
                        st.shown = true;
                    }
                    Err(e) => say.push(format!("Cannot load {name}: {e}")),
                }
            }
        },
        m::Command::Here => {
            let at = feet();
            let mut st = m::state();
            match (st.placed.as_ref().map(|p| p.schematic.min), at) {
                (Some(min), Some(at)) => {
                    st.origin = [at[0] - min[0], at[1] - min[1], at[2] - min[2]];
                    say.push(format!("Moved to your feet: origin {:?}", st.origin));
                }
                _ => say.push("Load a schematic first: /schem load <name>".into()),
            }
        }
        m::Command::Pos(p) => {
            let mut st = m::state();
            st.origin = p;
            say.push(format!("Origin is now {} {} {}", p[0], p[1], p[2]));
        }
        m::Command::Shift(d) => {
            let mut st = m::state();
            for i in 0..3 {
                st.origin[i] += d[i];
            }
            say.push(format!("Origin is now {:?}", st.origin));
        }
        m::Command::Radius(n) => {
            m::state().radius = n;
            say.push(format!("Radius {n}"));
        }
        m::Command::On => {
            m::state().shown = true;
            say.push("Boxes on".into());
        }
        m::Command::Off => {
            m::state().shown = false;
            say.push("Boxes off".into());
        }
        m::Command::Clear => {
            m::state().placed = None;
            say.push("Schematic cleared".into());
        }
        m::Command::Materials => {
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
            match rows {
                None => say.push("Load a schematic first: /schem load <name>".into()),
                Some(rows) => {
                    let missing: u32 = rows.iter().map(|r| r.2).sum();
                    say.push(format!("Still missing {missing} blocks:"));
                    for (name, total, left) in rows.iter().filter(|r| r.2 > 0).take(12) {
                        let stacks = (left + 63) / 64;
                        say.push(format!("{name}: {left} of {total} ({stacks} stacks)"));
                    }
                }
            }
        }
    }
    for line in say {
        game.native_chat(&line);
    }
}
