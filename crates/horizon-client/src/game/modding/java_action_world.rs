// game-module-cfg: feature = "java-world-view-wip"
//! Partial Java world action implementation. Not installed in the tick loop.
//! Only the current authoritative level and already-loaded positions may be written.

use super::{Game, render_control};
use horizon_client::gamerules::Value;
use horizon_jvm::events::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WorldActionResult {
    NotWorld,
    Applied,
    /// The target dimension or chunk is not in place; nothing was changed.
    Unavailable,
    /// Invalid state or rule; nothing was changed. Requires an explicit host decision.
    Invalid,
    /// A call failed after it may have started changing the world; never blindly replay it.
    Uncertain,
}

impl Game<'_> {
    /// Execute a single world action in place without switching levels. The caller must keep
    /// action order and distinguish a refusal before mutation from an uncertain mutation.
    pub(super) fn java_apply_world_action(&mut self, action: &Action) -> WorldActionResult {
        match action {
            Action::SetBlock { dimension, position, state } => {
                // `self.world` is the currently mounted level. A different dimension can
                // be open but parked; never write its coordinates into the mounted world.
                if dimension.as_str() != self.dim.id()
                    || !self.native_level_open(dimension)
                    || !self.world.is_loaded_at(position[0], position[1], position[2])
                {
                    return WorldActionResult::Unavailable;
                }
                let state = match render_control::parse_state(self.pack.assets.registry, state) {
                    Ok(state) => state,
                    Err(_) => return WorldActionResult::Invalid,
                };
                // Non-command set uses the ordinary block-update path and its native hooks.
                match self.place_state(*position, state, false, false) {
                    Ok(_) => WorldActionResult::Applied,
                    Err(_) => WorldActionResult::Uncertain,
                }
            }
            Action::SetBlockEntity { dimension, position, snbt } => {
                use horizon_core::nbt::{Tag, parse_snbt};
                if snbt.len() > 2 * 1024 * 1024 { return WorldActionResult::Invalid; }
                if dimension.as_str() != self.dim.id()
                    || !self.native_level_open(dimension)
                    || !self.world.is_loaded_at(position[0], position[1], position[2]) {
                    return WorldActionResult::Unavailable;
                }
                let Some(level) = self.level(dimension) else { return WorldActionResult::Unavailable; };
                let Some(entity) = self.block_entity(level, *position) else { return WorldActionResult::Unavailable; };
                let Some(kind) = self.block_entity_kind(entity) else { return WorldActionResult::Unavailable; };
                let Ok((tag, end)) = parse_snbt(snbt) else { return WorldActionResult::Invalid; };
                if !snbt.as_bytes()[end..].iter().all(u8::is_ascii_whitespace) {
                    return WorldActionResult::Invalid;
                }
                let Some(Tag::String(id)) = tag.get("id") else { return WorldActionResult::Invalid; };
                if id.to_string_lossy() != self.block_entity_type_key_id(kind) {
                    return WorldActionResult::Invalid;
                }
                for (key, expected) in [("x", position[0]), ("y", position[1]), ("z", position[2])] {
                    if tag.get(key) != Some(&Tag::Int(expected)) { return WorldActionResult::Invalid; }
                }
                let Tag::Compound(mut payload) = tag else { return WorldActionResult::Invalid; };
                for key in ["id", "x", "y", "z"] { payload.remove(&key.into()); }
                // An unchanged payload is a known no-op. Other rejected loads are ambiguous:
                // the native API combines unchanged, unsupported and failed loads as false.
                if self.block_entity_data(entity).as_ref() == Some(&payload) { return WorldActionResult::Applied; }
                match self.block_entity_replace_data(entity, payload) {
                    Ok(true) => WorldActionResult::Applied,
                    Ok(false) | Err(_) => WorldActionResult::Uncertain,
                }
            }
            Action::LevelEvent { dimension, id, position, data, state, except } => {
                // The host event API cannot exclude a source player. Never broadcast one
                // to everybody when Java explicitly excluded someone.
                if except.is_some() { return WorldActionResult::NotWorld; }
                // Java's block-state IDs are not Horizon registry IDs. Java sends the
                // serialized state name for event 2001; resolve it in Horizon's registry.
                // Events 2014/3008 do not yet carry a state name in the Java protocol.
                let event_data = match *id {
                    2001 => {
                        let Some(state) = state.as_deref() else { return WorldActionResult::Invalid; };
                        let Ok(state) = render_control::parse_state(self.pack.assets.registry, state) else {
                            return WorldActionResult::Invalid;
                        };
                        let Ok(id) = i32::try_from(state.0) else { return WorldActionResult::Invalid; };
                        id
                    }
                    2014 | 3008 => return WorldActionResult::NotWorld,
                    _ if state.is_some() => return WorldActionResult::NotWorld,
                    _ => *data,
                };
                if !(-30_000_000..30_000_000).contains(&position[0])
                    || !(-20_000_000..20_000_000).contains(&position[1])
                    || !(-30_000_000..30_000_000).contains(&position[2]) {
                    return WorldActionResult::Invalid;
                }
                if dimension.as_str() != self.dim.id() || !self.native_level_open(dimension) {
                    return WorldActionResult::Unavailable;
                }
                let Some(level) = self.level(dimension) else { return WorldActionResult::Unavailable; };
                // The native path validates the level and sends ordinary event packets to
                // nearby players; it returns false before sending if validation fails.
                if self.level_level_event(level, *id, *position, event_data) {
                    WorldActionResult::Applied
                } else {
                    WorldActionResult::Unavailable
                }
            }
            Action::WorldSpawn { dimension, position, yaw, pitch } => {
                // Horizon's world-spawn fallback is tied to the overworld. Do not silently
                // treat a Java spawn in another dimension as an overworld spawn.
                if dimension != "minecraft:overworld" {
                    return WorldActionResult::Invalid;
                }
                if !yaw.is_finite() || !pitch.is_finite() {
                    return WorldActionResult::Invalid;
                }
                if self.dim.id() != dimension || !self.native_level_open(dimension) {
                    return WorldActionResult::Unavailable;
                }
                // Existing native path updates persisted spawn, clients and native hooks.
                self.set_world_spawn(*position, [*yaw, *pitch]);
                WorldActionResult::Applied
            }
            Action::GameRule { id, value } => {
                let Some(rule) = self.ui.rules.rule(id).cloned() else {
                    return WorldActionResult::Invalid;
                };
                let parsed = match rule.default {
                    Value::Bool(_) => value.parse().ok().map(Value::Bool),
                    Value::Int(_) => value.parse::<i32>().ok()
                        .filter(|v| (rule.min..=rule.max).contains(v)).map(Value::Int),
                };
                let Some(parsed) = parsed else { return WorldActionResult::Invalid; };
                // The native path validates, fires the rule-change hook, and synchronizes it.
                self.set_game_rule(&rule, parsed, None);
                WorldActionResult::Applied
            }
            _ => WorldActionResult::NotWorld,
        }
    }
}
