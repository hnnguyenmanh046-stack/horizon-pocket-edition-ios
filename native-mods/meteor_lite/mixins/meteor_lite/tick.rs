// Auto respawn: while the death screen shows and the module is on, press its
// button as the player would. The screen's own wait (a second after dying) and
// its confirmation (hardcore) still apply, so this never skips either.
fn meteor_lite_tick(game: &mut crate::game::Game<'_>) {
    use crate::game::meteor_lite as m;
    if !game.native_on(m::ID) || game.screen != crate::game::Screen::Dead {
        return;
    }
    if !m::is_on(m::Module::AutoRespawn, |key| game.native_setting(m::ID, key)) {
        return;
    }
    if game.ui.death_confirm.is_some() {
        return;
    }
    let _ = game.death_click();
}
