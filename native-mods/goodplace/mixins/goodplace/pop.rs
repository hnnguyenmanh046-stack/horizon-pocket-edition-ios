// A block was placed: remember one pop for it, unless it never pops.
fn goodplace_place(
    game: &mut crate::game::Game<'_>,
    pos: [i32; 3],
    state: horizon_world::registry::BlockStateId,
) {
    use crate::game::native_goodplace as m;
    if !game.native_on(m::ID) {
        return;
    }
    let placed = game.res.facts().get(state);
    if m::skips(&placed.name) {
        return;
    }
    m::POPS.with(|pops| {
        let mut pops = pops.borrow_mut();
        if pops.len() >= m::CAP {
            pops.remove(0);
        }
        pops.push(m::Pop {
            pos,
            state,
            start: game.world.game_time as i64,
        });
    });
}
