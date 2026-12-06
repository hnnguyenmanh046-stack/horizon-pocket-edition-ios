// A click on the settings page flips the button's setting.
fn veinminer_click(
    game: &mut crate::game::Game<'_>,
    mod_id: &str,
    button: usize,
) {
    if mod_id != "veinminer" {
        return;
    }
    game.veinminer_click(button);
}
