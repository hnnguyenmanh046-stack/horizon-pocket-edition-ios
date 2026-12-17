fn litematica_lite_easy_place_restore(
    game: &mut crate::game::Game<'_>,
    value: (),
) -> () {
    let _ = value;
    crate::game::litematica_lite::easy_place_restore(game);
}
