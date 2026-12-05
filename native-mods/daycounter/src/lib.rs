//! Day Counter: the days played tick up above the hotbar every second, like the Day Counter
//! datapack. The count is the session's: it starts over when the server restarts.
use mod_api::{Hooks, ServerHost, ServerTickEvent};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub struct Mod;

/// The server's ticks since the world opened; 24000 of them are one day.
static TICKS: AtomicU64 = AtomicU64::new(0);

/// The day the count starts at (the datapack's "from 1" edition).
const FIRST_DAY: u64 = 1;
/// The ticks in a Minecraft day.
const TICKS_PER_DAY: u64 = 24000;
/// The counter refreshes every second, as the datapack's clock does.
const REFRESH: u64 = 20;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, mod_api::ServerTickPhase::ServerTickEnd { .. }) {
            return;
        }
        let ticks = TICKS.fetch_add(1, Ordering::Relaxed) + 1;
        if ticks % REFRESH == 0 {
            let day = ticks / TICKS_PER_DAY + FIRST_DAY;
            // The same display the datapack drives: vanilla's action bar, above the hotbar.
            let _ = host.commands().run_command(&format!(
                "title @a actionbar {{\"text\":\"Day {day}\",\"bold\":true,\"color\":\"gold\"}}"
            ));
        }
    }
}
