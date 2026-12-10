// The mod's page (Options > Mods > ReAnimated).
fn reanimated_page(game: &mut crate::game::Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    crate::game::official_reanimated::page(game, mod_id, buttons);
}
