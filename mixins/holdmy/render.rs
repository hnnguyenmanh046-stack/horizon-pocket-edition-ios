// The hook: vanilla when the player's scales change nothing, the sized
// hands otherwise.
fn render_holdmy(
    game: &mut crate::game::Game<'_>,
    alpha: f64,
) -> std::ops::ControlFlow<(Vec<Vertex>, Vec<(u32, i32)>)> {
    crate::game::holdmy_hands::render(game, alpha)
}
