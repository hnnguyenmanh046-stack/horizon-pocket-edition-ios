//! Derive player connection events from two snapshots of one server world.
//!
//! This helper does not deliver ticks or manage world lifetime. The caller must keep the
//! previous snapshot per server instance, reset it on world shutdown, and decide when to
//! replace it after dispatch. In particular, never reuse it across different worlds.

use super::Event;
use std::collections::BTreeSet;

/// Return leaves followed by joins in stable UUID order. Duplicate or empty IDs indicate
/// a bad snapshot; rejecting it avoids fabricating a disconnect/reconnect for another player.
pub fn changes(previous: &[String], current: &[String]) -> Result<Vec<Event>, &'static str> {
    fn ids(values: &[String]) -> Result<BTreeSet<&str>, &'static str> {
        let mut result = BTreeSet::new();
        for id in values {
            if id.is_empty() || !result.insert(id.as_str()) {
                return Err("empty or duplicate player UUID in snapshot");
            }
        }
        Ok(result)
    }
    let previous = ids(previous)?;
    let current = ids(current)?;
    let mut events = Vec::new();
    events.extend(previous.difference(&current).map(|uuid| Event::Left {
        uuid: (*uuid).to_owned(),
    }));
    events.extend(current.difference(&previous).map(|uuid| Event::Joined {
        uuid: (*uuid).to_owned(),
    }));
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }
    #[test]
    fn first_snapshot_joins_in_stable_order() {
        assert_eq!(changes(&[], &names(&["b", "a"])).unwrap(), vec![
            Event::Joined { uuid: "a".into() }, Event::Joined { uuid: "b".into() }
        ]);
    }
    #[test]
    fn leaves_precede_joins_and_unchanged_players_are_not_repeated() {
        assert_eq!(changes(&names(&["b", "a"]), &names(&["c", "b"])).unwrap(), vec![
            Event::Left { uuid: "a".into() }, Event::Joined { uuid: "c".into() }
        ]);
    }
    #[test]
    fn order_changes_do_not_create_events() {
        assert!(changes(&names(&["a", "b"]), &names(&["b", "a"])).unwrap().is_empty());
    }
    #[test]
    fn rejects_bad_snapshots_without_events() {
        assert!(changes(&[], &names(&["a", "a"])).is_err());
        assert!(changes(&names(&[""]), &[]).is_err());
    }
}
