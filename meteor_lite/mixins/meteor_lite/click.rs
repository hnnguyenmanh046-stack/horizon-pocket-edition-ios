// A click on the settings page switches that module and keeps the choice.
fn meteor_lite_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::meteor_lite as m;
    if mod_id != m::ID {
        return;
    }
    let Some(module) = m::Module::ALL.get(button).copied() else {
        return;
    };
    let on = !m::is_on(module, |key| game.native_setting(m::ID, key));
    game.native_set_setting(m::ID, module.key(), m::stored(on));
}
