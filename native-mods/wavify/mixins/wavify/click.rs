// A click on the mod's page.
fn wavify_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_wavify::page_click(game, mod_id, button);
}
