// The mod's settings page: one button per module.
fn meteor_lite_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::meteor_lite as m;
    if mod_id != m::ID {
        return;
    }
    let game = &*game;
    buttons.extend(m::labels(|key| game.native_setting(m::ID, key)));
}
