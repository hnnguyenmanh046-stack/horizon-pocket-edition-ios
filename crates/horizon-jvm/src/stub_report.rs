//! The facade's counted stub calls, as the 0b report: what the mods called, how often, and
//! where each of those methods runs in Horizon.
//!
//! The counter ([`dev.horizonlab.bridge.StubCounter`], in the bridge jar) writes one
//! `count<TAB>class.method(desc)` line per stub, most called first. The bridge's method
//! table (`dev.horizonlab.bridge.fabric.HorizonMethodTable`) says where each of those
//! methods runs: Horizon's Rust, an action Horizon routes to the mirror, an event Horizon
//! fires, or the bridge's Java (the headless client, its screens, data and registries).
//!
//! The report is what the mission's measure is read from: the share of the calls the mods
//! make that go through Horizon's own implementation (the parity-critical ones), and the
//! queue of the methods that are still the game's own code, most called first.
//!
//! The sides come from the method table's rules (by class and method), so the share is an
//! estimate of what Horizon answers — not a proof that every body is implemented. The
//! report says so in its own text.

use std::collections::BTreeMap;

/// One counted call: the stub's id and how often the mods called it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The stub's id: `class.method(desc)`, the class with slashes.
    pub id: String,
    /// How often it was called.
    pub count: u64,
}

/// Where a call is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    /// Horizon's Rust answers it (the mirror's own data, or an action it owns).
    Rust,
    /// An action Horizon routes to the mirror (breaking a block, using an item).
    Routed,
    /// Horizon fires the event there: the mod's injection runs.
    Fired,
    /// The bridge's Java answers it (the headless client, its screens, data, registries).
    Java,
    /// Nothing of Horizon answers it: the game's own code does.
    Vanilla,
}

impl Side {
    /// The side the method table names. An unknown name is [`Side::Vanilla`]: a method
    /// nothing of Horizon answers must not be counted as Horizon's.
    pub fn parse(text: &str) -> Side {
        match text {
            "rust" => Side::Rust,
            "routed" => Side::Routed,
            "fired" => Side::Fired,
            "java" => Side::Java,
            _ => Side::Vanilla,
        }
    }

    /// The name the method table uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Rust => "rust",
            Side::Routed => "routed",
            Side::Fired => "fired",
            Side::Java => "java",
            Side::Vanilla => "vanilla",
        }
    }

    /// Whether Horizon's own implementation answers it: Rust, a routed action or a
    /// fired event. These are the calls the mission's measure counts.
    pub fn measured(self) -> bool {
        matches!(self, Side::Rust | Side::Routed | Side::Fired)
    }

    /// Whether the game's own code answers it (the bridge's Java, or nothing of Horizon):
    /// the calls that are not yet Horizon's own implementation.
    pub fn vanilla(self) -> bool {
        !self.measured()
    }
}

/// One classified call: the count, the id, where it runs and what runs there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub call: Call,
    pub side: Side,
    /// The method table's words: which part of Horizon runs there.
    pub what: String,
}

/// The counter's report: one `count<TAB>class.method(desc)` line per stub, most called
/// first. Lines that are not that shape are skipped (a summary line, an empty one).
pub fn parse(report: &str) -> Vec<Call> {
    let mut out = Vec::new();
    for line in report.lines() {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((count, id)) = line.split_once('\t') else {
            continue;
        };
        let Ok(count) = count.trim().parse::<u64>() else {
            continue;
        };
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        out.push(Call { id: id.to_string(), count });
    }
    out
}

/// The classified rows, in the counter's order (most called first).
pub fn rows(calls: &[Call], sides: &BTreeMap<String, (Side, String)>) -> Vec<Row> {
    calls
        .iter()
        .map(|call| {
            let (side, what) = sides
                .get(&call.id)
                .cloned()
                .unwrap_or((Side::Vanilla, "not classified".to_string()));
            Row { call: call.clone(), side, what }
        })
        .collect()
}

/// What the report says in numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    /// Distinct methods called.
    pub distinct: usize,
    /// Calls in all.
    pub calls: u64,
    /// Calls whose method runs on Horizon's Rust, a routed action or a fired event:
    /// the ones the measure counts.
    pub horizon: u64,
    /// Calls whose method runs in the bridge's Java (the game's own code the bridge
    /// sits on).
    pub bridge_java: u64,
    /// Calls whose method nothing of Horizon answers: the game's own code.
    pub vanilla: u64,
}

impl Summary {
    /// The share of the calls that go through Horizon's own implementation of the
    /// game, in percent. The measure the mission's 90% is read from.
    pub fn horizon_percent(&self) -> f64 {
        if self.calls == 0 {
            return 0.0;
        }
        (self.horizon as f64) * 100.0 / (self.calls as f64)
    }
}

/// The numbers over the classified rows.
pub fn summarise(rows: &[Row]) -> Summary {
    let mut summary = Summary { distinct: rows.len(), ..Summary::default() };
    for row in rows {
        summary.calls += row.call.count;
        match row.side {
            Side::Java => summary.bridge_java += row.call.count,
            Side::Vanilla => summary.vanilla += row.call.count,
            _ => summary.horizon += row.call.count,
        }
    }
    summary
}

/// The report as text: one `count<TAB>id<TAB>side<TAB>what` line per call, most called
/// first, then the summary and the two lists (connected, not connected) the mission's
/// 0b asks for. The machine-readable lines are the ones without a `#`.
pub fn render(rows: &[Row]) -> String {
    let mut out = String::new();
    for row in rows {
        out.push_str(&row.call.count.to_string());
        out.push('\t');
        out.push_str(&row.call.id);
        out.push('\t');
        out.push_str(row.side.as_str());
        out.push('\t');
        out.push_str(&row.what);
        out.push('\n');
    }
    let summary = summarise(rows);
    let connected: u64 = rows.iter().filter(|row| row.side.measured()).map(|row| row.call.count).sum();
    let not_connected: u64 = rows.iter().filter(|row| row.side.vanilla()).map(|row| row.call.count).sum();
    let connected_methods = rows.iter().filter(|row| row.side.measured()).count();
    let not_connected_methods = rows.len() - connected_methods;
    out.push_str(&format!(
        "# {} distinct, {} calls: {} through Horizon's own code ({:.1}%), {} in the bridge's Java, {} the game's own code\n",
        summary.distinct,
        summary.calls,
        summary.horizon,
        summary.horizon_percent(),
        summary.bridge_java,
        summary.vanilla,
    ));
    // The sides come from the method table's rules (by class and method), so the share
    // is an estimate of what Horizon answers, not a proof that each body is written.
    out.push_str("# the sides are the method table's rules: the share is an estimate (xấp xỉ), not a proof that every body is implemented\n");
    out.push_str(&format!("# connected: {connected} calls, {connected_methods} method(s)\n"));
    out.push_str(&format!("# not connected: {not_connected} calls, {not_connected_methods} method(s)\n"));
    out
}

/// The methods the mods called most that nothing of Horizon answers: the queue of what
/// to wire next, most called first.
pub fn queue(rows: &[Row], limit: usize) -> Vec<&Row> {
    let mut pending: Vec<&Row> = rows.iter().filter(|row| row.side.vanilla()).collect();
    pending.sort_by(|a, b| b.call.count.cmp(&a.call.count).then(a.call.id.cmp(&b.call.id)));
    pending.truncate(limit);
    pending
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side_rows() -> Vec<Row> {
        let calls = parse("12\tnet/minecraft/world/entity/Entity.getX()D\n3\tnet/minecraft/core/registries/BuiltInRegistries.bootStrap()V\n");
        let mut sides = BTreeMap::new();
        sides.insert(
            "net/minecraft/world/entity/Entity.getX()D".to_string(),
            (Side::Rust, "entities (Horizon's)".to_string()),
        );
        sides.insert(
            "net/minecraft/core/registries/BuiltInRegistries.bootStrap()V".to_string(),
            (Side::Java, "data, registries, codecs".to_string()),
        );
        rows(&calls, &sides)
    }

    #[test]
    fn parses_the_counter_report_and_skips_other_lines() {
        let calls = parse("12\tnet/minecraft/world/entity/Entity.getX()D\n# summary\n\nnot a row\n3\tnet/minecraft/a/B.c()V\n");
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].id, "net/minecraft/world/entity/Entity.getX()D");
        assert_eq!(calls[0].count, 12);
        assert_eq!(calls[1].count, 3);
    }

    #[test]
    fn an_unclassified_method_is_not_counted_as_horizons() {
        let calls = parse("4\tnet/minecraft/Some.Class.method()V\n");
        let rows = rows(&calls, &BTreeMap::new());
        assert_eq!(rows[0].side, Side::Vanilla);
        assert!(!rows[0].side.measured());
        let summary = summarise(&rows);
        assert_eq!(summary.calls, 4);
        assert_eq!(summary.horizon, 0);
        assert_eq!(summary.vanilla, 4);
        assert_eq!(summary.horizon_percent(), 0.0);
    }

    #[test]
    fn the_measure_is_the_share_of_the_calls_through_horizons_own_code() {
        let rows = side_rows();
        let summary = summarise(&rows);
        assert_eq!(summary.distinct, 2);
        assert_eq!(summary.calls, 15);
        assert_eq!(summary.horizon, 12);
        assert_eq!(summary.bridge_java, 3);
        assert_eq!(summary.vanilla, 0);
        assert!((summary.horizon_percent() - 80.0).abs() < 0.001);
    }

    #[test]
    fn the_queue_is_the_unanswered_methods_most_called_first() {
        let mut calls = parse("5\tnet/minecraft/a/A.x()V\n9\tnet/minecraft/b/B.y()V\n7\tnet/minecraft/c/C.z()V\n");
        calls.reverse();
        let rows = rows(&calls, &BTreeMap::new());
        let queue = queue(&rows, 2);
        assert_eq!(queue.len(), 2);
        assert_eq!(queue[0].call.id, "net/minecraft/b/B.y()V");
        assert_eq!(queue[1].call.id, "net/minecraft/c/C.z()V");
    }

    #[test]
    fn the_report_carries_the_numbers_a_reader_can_take() {
        let text = render(&side_rows());
        assert!(text.contains("12\tnet/minecraft/world/entity/Entity.getX()D\trust\t"));
        assert!(text.contains("# 2 distinct, 15 calls: 12 through Horizon's own code (80.0%)"));
        // The two lists the 0b report asks for: the bridge's Java is the game's own code
        // the bridge sits on, so it is not connected yet.
        assert!(text.contains("# connected: 12 calls, 1 method(s)"));
        assert!(text.contains("# not connected: 3 calls, 1 method(s)"));
        // The share is an estimate, and says so.
        assert!(text.contains("xấp xỉ"));
    }

    #[test]
    fn the_report_says_when_nothing_runs_in_horizons_own_code() {
        let calls = parse("4\tnet/minecraft/a/A.x()V\n2\tnet/minecraft/b/B.y()V\n");
        let rows = rows(&calls, &BTreeMap::new());
        let text = render(&rows);
        assert!(text.contains("# connected: 0 calls, 0 method(s)"));
        assert!(text.contains("# not connected: 6 calls, 2 method(s)"));
    }

    #[test]
    fn sides_round_trip_and_unknown_names_are_the_games_own_code() {
        for side in [Side::Rust, Side::Routed, Side::Fired, Side::Java, Side::Vanilla] {
            assert_eq!(Side::parse(side.as_str()), side);
        }
        assert_eq!(Side::parse("something else"), Side::Vanilla);
        // The bridge's Java is Horizon's, but it is not Horizon's own implementation of
        // the game, so the measure does not count it.
        assert!(!Side::Java.measured() && Side::Java.vanilla());
        assert!(Side::Rust.measured() && Side::Routed.measured() && Side::Fired.measured());
        assert!(!Side::Vanilla.measured());
    }
}
