// The mod's page (Options > Mods > ReGlass).
fn reglass_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::official_reglass::page(game, mod_id, buttons);
}
