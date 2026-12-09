// A click on the mod's page.
fn reglass_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_reglass::page_click(game, mod_id, button);
}
