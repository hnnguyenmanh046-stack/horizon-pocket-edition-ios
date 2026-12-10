// Hook helper: native_explosion_start
fn explosive_enhancement_explosion(
    game: &mut crate::game::Game<'_>,
    explosion: &crate::game::native_hooks::ExplosionStart<'_>,
    cancel: &mut bool,
) {
    let _ = cancel;
    crate::game::official_explosive_enhancement::explosion(
        game,
        explosion.center,
        f64::from(explosion.radius),
        explosion.fire,
    );
}
