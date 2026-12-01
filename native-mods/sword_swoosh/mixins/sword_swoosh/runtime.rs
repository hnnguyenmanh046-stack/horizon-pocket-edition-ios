//! Sword swoosh: the sound the Java mod Sounds (IMB11) plays when a sword is swung. The sound
//! event `sounds:item.sword.swoosh` comes from the Sounds resource pack.
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static LAST_MS: AtomicU64 = AtomicU64::new(0);
const COOLDOWN_MS: u64 = 250;
const EVENT: &str = "sounds:item.sword.swoosh";
const VOLUME: f32 = 0.3;
const PITCH: f32 = 1.3;

pub(crate) fn swing(game: &mut crate::game::Game<'_>) {
    let sword = match game.held() {
        Some(stack) => stack.item.ends_with("_sword"),
        None => false,
    };
    if !sword {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    if now.wrapping_sub(LAST_MS.load(Ordering::Relaxed)) <= COOLDOWN_MS {
        return;
    }
    LAST_MS.store(now, Ordering::Relaxed);
    let at = match game.player.as_ref() {
        Some(p) => [p.position.x, p.position.y, p.position.z],
        None => return,
    };
    game.audio.play(EVENT, Some(at), VOLUME, PITCH);
}
