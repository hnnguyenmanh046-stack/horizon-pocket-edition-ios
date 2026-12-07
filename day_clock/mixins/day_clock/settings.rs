// The mod's page (Options > Mods > Day Clock).
fn day_clock_settings(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::day_clock_glue::page(game, mod_id, buttons);
}
