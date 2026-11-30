fn mining(game: &mut crate::game::Game<'_>, pos: [i32; 3]) -> core::ops::ControlFlow<Result<()>> {
    use crate::game::veinminer_switch as sw;
    // Off (here or in Options > Mods): the block breaks as it would without the mod.
    let on = game.native_on(sw::ID) && {
        let game = &*game;
        sw::is_on(|key| game.native_setting(sw::ID, key))
    };
    if !on {
        return core::ops::ControlFlow::Continue(());
    }
    core::ops::ControlFlow::Break(game.with_player_actor(|game| game.veinminer_break_block(pos)))
}
