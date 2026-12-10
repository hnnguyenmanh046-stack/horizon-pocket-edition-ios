// The mod's page (Options > Mods).
fn wavify_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::official_wavify::page(game, mod_id, buttons);
}
