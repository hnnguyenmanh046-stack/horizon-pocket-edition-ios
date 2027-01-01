// game-module-cfg: feature = "java-world-view-wip"
//! Experimental player snapshots, used only by the separately gated Java live hook.
//!
//! The authoritative server owns the guest list. Never read it from a client game, while a
//! guest is temporarily swapped into the acting player, or without its owner server thread.

use super::Game;
use horizon_client::lan::guest::Guest;
use horizon_jvm::events::{Player, INVENTORY_SLOTS};

fn snapshot_guest(guest: &Guest) -> Result<Player, &'static str> {
    let selected = u8::try_from(guest.selected).map_err(|_| "invalid selected slot")?;
    if selected > 8 { return Err("invalid selected slot"); }
    if guest.inventory.len() < 36 { return Err("incomplete guest inventory"); }
    if !guest.position.iter().all(|v| v.is_finite()) || !guest.yaw.is_finite() || !guest.pitch.is_finite() {
        return Err("invalid guest position or rotation");
    }
    // Exhaustion belongs to the live body; a saved body is the fallback between restores.
    // Do not invent a value when neither exists.
    let exhaustion = guest.motion.as_ref().map(|p| p.health.food.exhaustion)
        .or_else(|| guest.loaded_body.as_ref().map(|p| p.food_exhaustion))
        .ok_or("guest body is not available")?;
    // NaN or infinity must never cross JNI into Java's player/food state. Keep finite
    // out-of-range values untouched: mods or server rules may intentionally alter them.
    if !guest.health.is_finite() || !guest.saturation.is_finite() || !exhaustion.is_finite() {
        return Err("invalid guest health or food values");
    }
    let inventory: Vec<String> = (0..INVENTORY_SLOTS).map(|slot| {
        let stack = match slot {
            0..=35 => guest.inventory.get(slot).and_then(Option::as_ref),
            // Horizon's armor is head..feet; Java inventory is feet..head.
            36..=39 => guest.armor[39-slot].as_ref(),
            _ => guest.offhand.as_ref(),
        };
        stack.map_or_else(String::new, |stack| {
            horizon_client::snbt::to_snbt(&horizon_items::item_nbt::item_to_nbt(stack))
        })
    }).collect();
    Ok(Player {
        uuid: horizon_protocol::crypto::uuid_string(guest.uuid),
        name: guest.name.clone(), position: guest.position,
        yaw: guest.yaw, pitch: guest.pitch, dimension: guest.dimension.clone(),
        game_mode: guest.game_mode, health: guest.health, food: guest.food,
        saturation: guest.saturation, exhaustion, permission: guest.permission,
        sneaking: guest.sneaking, selected, input: guest.input, inventory: Some(inventory),
    })
}

impl Game<'_> {
    /// Take a complete snapshot of the hub's online, placed network players.
    /// Refuse rather than report an empty server when the authoritative hub is unavailable.
    pub(super) fn java_server_players(&self) -> Result<Vec<Player>, &'static str> {
        if !self.is_logical_server() { return Err("not an authoritative server"); }
        let host = self.lan.as_ref().ok_or("server hub is unavailable")?;
        host.hub.guests.iter().filter(|g| g.placed && g.participates_online())
            .map(snapshot_guest).collect()
    }
}
