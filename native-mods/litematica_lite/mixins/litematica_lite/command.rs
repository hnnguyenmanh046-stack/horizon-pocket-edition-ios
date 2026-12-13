// /schem: loads a .litematic from the game's schematics folder and moves it about.
fn litematica_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::litematica_lite as m;
    let words: Vec<&str> = command.split_whitespace().collect();
    if !matches!(words.first().copied(), Some("schem" | "litematica")) || !game.native_on(m::ID) {
        return;
    }
    *ran = true;
    if words.get(1) == Some(&"demo") {
        if let Some(p) = game.native_player() {
            let (s, at) = m::demo(f64::from(p.yaw), m::feet([p.x, p.y, p.z]));
            let _ = m::install(s, at);
            {
                let mut st = m::state();
                st.mode = 0;
                st.alpha = 45;
                st.hints = true;
            }
            game.native_chat("Ghost demo: 12 blocks ahead. /schem menu or /schem clear");
        } else {
            game.native_chat("Enter a world first.");
        }
        return;
    }
    if words.get(1) == Some(&"menu") {
        if let Some(i) = game
            .settings
            .mods
            .installed
            .iter()
            .position(|row| row.id == m::ID)
        {
            game.native_settings_refresh(i);
            game.open_options_at(false, horizon_client::options_ui::Page::NativeMod(i));
        }
        return;
    }
    if let Some(line) = m::display(&words[1..]) {
        game.native_chat(&line);
        return;
    }
    let folder = m::folder();
    let cmd = match m::parse_command(&words[1..]) {
        Ok(cmd) => cmd,
        Err(e) => {
            game.native_chat(&format!("Litematica Lite: {e}"));
            return;
        }
    };
    let feet = || game.native_player().map(|p| m::feet([p.x, p.y, p.z]));
    let mut say: Vec<String> = Vec::new();
    match cmd {
        m::Command::Help => say.extend(m::HELP.iter().map(|s| s.to_string())),
        m::Command::List => {
            let names = m::names(&folder);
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
                        m::show_full(&mut st);
                        st.simplified = false;
                        st.layer = None;
                        st.summary.clear();
                        st.hint.clear();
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
                st.origin[i] = (st.origin[i] + d[i]).clamp(-30_000_000, 30_000_000);
            }
            say.push(format!("Origin is now {:?}", st.origin));
        }
        m::Command::Radius(n) => {
            let mut st = m::state();
            st.radius = n;
            st.full = false;
            say.push(format!("Radius {n}"));
        }
        m::Command::On => {
            m::state().shown = true;
            say.push("Preview on".into());
        }
        m::Command::Off => {
            m::state().shown = false;
            say.push("Preview off".into());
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
                        game.pack.assets.registry.state(state).map(|s| s.name.to_string())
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
