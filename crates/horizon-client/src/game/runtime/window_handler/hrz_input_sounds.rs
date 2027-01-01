//! Opt-in input sounds compatible with CreamyKeys event identifiers.
//! No sounds are bundled; users must supply a compatible resource pack themselves.
//! Behavior informed by CreamyKeys (cutebow, MIT), see HRZ-CreamyKeys-NOTICE.txt.
use std::sync::{OnceLock, atomic::{AtomicU64, Ordering}};
fn enabled_text(text: &str) -> bool {
    let mut values=text.lines().filter_map(|s| s.split_once(':')).filter(|(k,_)|*k=="enabled").map(|(_,v)|v.trim());
    let value=values.next(); value==Some("true") && values.next().is_none()
}
pub(crate) fn enabled() -> bool {
    static VALUE: OnceLock<bool> = OnceLock::new();
    *VALUE.get_or_init(|| std::env::var_os("HORIZON_HOME").and_then(|h| std::fs::read_to_string(std::path::PathBuf::from(h).join("hrz-input-sounds.txt")).ok()).is_some_and(|s|enabled_text(&s)))
}
fn event_name(secondary: bool, number: u32) -> String {
    let pack=if secondary {"cherrymx_blue_abs_2"} else {"cherrymx_black_pbt"};
    format!("creamykeys:keyboards.{pack}.key_{:02}", 1 + number % 40)
}
pub(crate) fn next_event(secondary: bool) -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    // A changing selector, not a security or user-input identifier.
    let tick=N.fetch_add(1, Ordering::Relaxed).wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    event_name(secondary, (tick >> 32) as u32)
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn disabled_by_default_and_duplicates() {assert!(!enabled_text(""));assert!(enabled_text("enabled:true\n"));assert!(!enabled_text("enabled:true\nenabled:false\n"));}
 #[test] fn names_match_resource_events() {assert_eq!(event_name(false,0),"creamykeys:keyboards.cherrymx_black_pbt.key_01");assert_eq!(event_name(true,39),"creamykeys:keyboards.cherrymx_blue_abs_2.key_40");assert!(event_name(true,40).ends_with("key_01"));}
}
