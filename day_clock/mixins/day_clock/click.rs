// A click on the mod's page.
fn day_clock_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    crate::game::day_clock_glue::page_click(game, mod_id, button);
}
