// /meteor lists the modules; /meteor <module> switches one.
fn meteor_lite_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::meteor_lite as m;
    let mut words = command.split(' ').filter(|w| !w.is_empty());
    if !game.native_on(m::ID) || words.next() != Some("meteor") {
        return;
    }
    *ran = true;
    let Some(name) = words.next() else {
        let lines = m::labels(|key| game.native_setting(m::ID, key));
        game.native_chat(&format!("{}: {}", m::NAME, lines.join(", ")));
        return;
    };
    let Some(module) = m::Module::parse(name) else {
        game.native_chat(&format!("Unknown module '{name}'. /meteor lists them."));
        return;
    };
    let on = !m::is_on(module, |key| game.native_setting(m::ID, key));
    game.native_set_setting(m::ID, module.key(), m::stored(on));
    game.native_chat(&format!("{}: {}", module.label(), if on { "ON" } else { "OFF" }));
}
