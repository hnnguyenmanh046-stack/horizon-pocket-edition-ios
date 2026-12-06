// The mod's settings page: the master toggle and the sneak gate.
fn veinminer_page(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    buttons: &mut Vec<String>,
) {
    if mod_id != "veinminer" {
        return;
    }
    buttons.extend(game.veinminer_page());
}
