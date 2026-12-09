// A click on the mod's page.
fn reanimated_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::official_reanimated::page_click(game, mod_id, button);
}
