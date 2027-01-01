// game-module-cfg: feature = "java-world-view-wip"
//! Partial Java player actions on the authoritative server thread.
use super::Game;

impl Game<'_> {
    /// Same-level player teleport through the native server path. False may be ambiguous;
    /// callers must not replay after a failed attempt. Cross-level transfer is not wired here.
    pub(super) fn java_teleport_player(&mut self, player: mod_api::PlayerRef, dimension: &str, position: [f64; 3], yaw: f32, pitch: f32) -> bool {
        self.entity_teleport_to_level(player.entity(), dimension, position, Some([yaw, pitch]))
    }

    /// Apply both food fields during one existing player swap, retaining native guest save
    /// and synchronization behavior. False after entering the host path is ambiguous to the
    /// caller, which must stop rather than retry a possibly-applied update.
    pub(super) fn java_set_player_food(&mut self, player: mod_api::PlayerRef, level: i32, saturation: f32) -> bool {
        if !saturation.is_finite() { return false; }
        let mut written = false;
        let accepted = self.native_as_player_handle(player, |game| {
            if let Some(body) = game.player.as_mut() {
                body.health.food.food = level;
                body.health.food.saturation = saturation;
                written = true;
            }
        });
        accepted && written
    }
}
