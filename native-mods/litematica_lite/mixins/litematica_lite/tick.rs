// Each tick: what the menu asked for, and easy place.
fn litematica_lite_tick(game: &mut crate::game::Game<'_>) {
    crate::game::litematica_lite_menu::tick(game);
}
