// remote_use_item holds a nested item, which a RETURN injection cannot cross: the
// attempt is reported at the head instead of its result at the return.
fn used_attempt(game: &crate::game::Game<'_>, hand: horizon_client::first_person::Hand) {
    crate::game::punchy::used(game, hand, true);
}
