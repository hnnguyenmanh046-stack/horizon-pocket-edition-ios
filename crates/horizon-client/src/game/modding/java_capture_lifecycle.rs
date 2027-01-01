// game-module-cfg: feature = "java-world-view-wip"
//! Experimental capture of confirmed network-player death and respawn.
//! The separately gated live server hook and mirror are not validated in game.

use super::Game;
use horizon_jvm::events::Event;

impl Game<'_> {
    /// Record only a genuine network player, not a connectionless native fake player.
    pub(super) fn java_capture_death(&mut self, uuid: u128, network: bool, damage: String) {
        if !network || !self.is_logical_server() || !horizon_jvm::events::live_enabled() { return; }
        let event = Event::Died { uuid: horizon_protocol::crypto::uuid_string(uuid), cause: damage };
        if !self.java_event_capture.record(event) {
            log::warn!("Java death event capture incomplete; bridge must stop for this world");
        }
    }

    pub(super) fn java_capture_respawn(&mut self, uuid: u128, network: bool) {
        if !network || !self.is_logical_server() || !horizon_jvm::events::live_enabled() { return; }
        let event = Event::Respawned { uuid: horizon_protocol::crypto::uuid_string(uuid) };
        if !self.java_event_capture.record(event) {
            log::warn!("Java respawn event capture incomplete; bridge must stop for this world");
        }
    }
}
