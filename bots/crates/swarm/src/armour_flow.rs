//! The armour pipeline's per-link progress (user task 2026-11-22: "the next stall is obvious"). One counter and a
//! last-progress time per link, in the status as `fleet.armour_flow`, and triage.py flags a link silent for 20 min.
//!   smelted → ferried → made → handed → delivered → equipped
//! (bars smelted by the furnace Smiths, bars the couriers handed the anvil Smiths, wares the anvil Smiths finished, wares the
//! Smiths handed a courier at `ware_in`, wares the couriers gave the Steels `supply_out:*`, orders filled = equipped).
//! Counts are since the pod started; the clock starts at the first look, so a fresh pod does not read as stalled at once.
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

pub const LINKS: [&str; 6] = ["smelted", "ferried", "made", "handed", "delivered", "equipped"];
struct Link { n: u64, last: Instant, seen: Option<u64> }
static LINKS_STATE: LazyLock<Mutex<HashMap<&'static str, Link>>> = LazyLock::new(Default::default);

fn link<'a>(m: &'a mut HashMap<&'static str, Link>, k: &'static str) -> &'a mut Link { m.entry(k).or_insert_with(|| Link { n: 0, last: Instant::now(), seen: None }) }
/// `n` more of `link` happened now
pub fn bump(k: &'static str, n: u64) { if n > 0 { let mut m = LINKS_STATE.lock().unwrap(); let l = link(&mut m, k); l.n += n; l.last = Instant::now(); } }
/// a link measured by a running total (a desk's moved count, bars held): the rise since the last look is progress; the first look is the baseline
pub fn observe(k: &'static str, total: u64) {
    let mut m = LINKS_STATE.lock().unwrap(); let l = link(&mut m, k);
    if let Some(was) = l.seen { if total > was { l.n += total - was; l.last = Instant::now(); } }
    l.seen = Some(total);
}
/// the desk totals + bar stock the Shared state holds (the caller holds Shared: BOOK is taken inside, the usual order)
pub fn observe_all(s: &crate::army::Shared, bars_total: u64) {
    let moved = |k: &str| s.desks.get(k).map_or(0, |d| d.moved);
    observe("smelted", bars_total);
    observe("ferried", moved("bar_anvil"));
    observe("handed", s.desks.get("ware_in").map_or(0, |d| d.moved));
    observe("delivered", s.desks.iter().filter(|(k, _)| k.starts_with("supply_out:")).map(|(_, d)| d.moved).sum());
    observe("equipped", crate::supply::given_total());
}
pub fn status() -> serde_json::Value {
    let m = LINKS_STATE.lock().unwrap();
    LINKS.iter().map(|k| (k.to_string(), match m.get(k) { Some(l) => serde_json::json!({ "n": l.n, "idle_s": l.last.elapsed().as_secs() }), None => serde_json::json!({ "n": 0, "idle_s": 0 }) })).collect::<serde_json::Map<_, _>>().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observe_counts_rises_only() {
        observe("t_obs", 10); observe("t_obs", 15); observe("t_obs", 12); observe("t_obs", 14);
        let m = LINKS_STATE.lock().unwrap();
        assert_eq!(m["t_obs"].n, 7, "5 + 2; the first look and falls count nothing");
    }
    #[test]
    fn status_lists_every_link() {
        bump("made", 2);
        let v = status();
        for k in LINKS { assert!(v.get(k).is_some(), "{k}"); }
        assert!(v["made"]["n"].as_u64().unwrap() >= 2);
    }
}
