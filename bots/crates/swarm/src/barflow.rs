//! Per-hop counters of the bar chain (BACKLOG 56), so the flow is measured, not inferred from xp:
//!   smelt (per furnace Smith, per bar) → bank → keeper's notes → `bar_note` trade → courier walk → `bar_anvil` trade (→ anvil Smith's pack)
//! Counts are a window (since the last DIAG line, every `WINDOW`). `fleet::bar_flow_diag` formats them with the bar holdings.
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// the DIAG line comes this often
pub const WINDOW: Duration = Duration::from_secs(600);

/// trades, bars (notes) moved and ticks spent, of one bar type at one desk
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Hop { pub trades: u64, pub bars: u64, pub ticks: u64 }

struct State {
    /// a furnace Smith's pack count of a bar at the last look (a rise is bars smelted; a fall is a bank step or a trade)
    last_pack: HashMap<(String, u16), u32>,
    smelted: BTreeMap<(String, u16), u64>,
    desks: BTreeMap<(&'static str, u16), Hop>,
    since: Instant,
}
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { last_pack: HashMap::new(), smelted: BTreeMap::new(), desks: BTreeMap::new(), since: Instant::now() }));

/// a furnace Smith's pack holds `now` of `bar`: the rise since the last look is smelted bars
pub fn observe_pack(name: &str, bar: u16, now: u32) {
    let mut s = STATE.lock();
    let k = (name.to_string(), bar);
    if let Some(&was) = s.last_pack.get(&k) { if now > was { *s.smelted.entry(k.clone()).or_default() += (now - was) as u64; } }
    s.last_pack.insert(k, now);
}

/// The bar runs of the window (BACKLOG 57): per bar type runs started, runs that left the bar spot with their notes (and the seconds from
/// registration to that), timeouts, and how long a courier that was ready for a run waited for the slot.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Runs { pub started: u64, pub paid: u64, pub secs: u64 }
#[derive(Default, Clone, Debug, PartialEq)]
pub struct RunStats { pub by_bar: BTreeMap<u16, Runs>, pub timeouts: u64, pub slot_waits: u64, pub slot_wait_secs: u64, pub max_out: u64 }
static RUNS: LazyLock<Mutex<RunStats>> = LazyLock::new(Default::default);
/// a courier ready for a bar run is held up by the slot: remembered from its first hold-up
static BLOCKED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// a courier registered for a run of `bar`; `out` runs are out now, this one included
pub fn run_start(name: &str, bar: u16, out: u64) {
    let mut r = RUNS.lock();
    r.by_bar.entry(bar).or_default().started += 1;
    r.max_out = r.max_out.max(out);
    if let Some(t) = BLOCKED.lock().remove(name) { r.slot_waits += 1; r.slot_wait_secs += t.elapsed().as_secs(); }
}
/// the courier left the bar spot with notes of `bar`, `secs` after registering
pub fn run_paid(bar: u16, secs: u64) { let mut r = RUNS.lock(); let x = r.by_bar.entry(bar).or_default(); x.paid += 1; x.secs += secs; }
/// a run waited out CARRY_MAX with no keeper
pub fn run_timeout() { RUNS.lock().timeouts += 1; }
/// a courier that would start a run is held up by the slot (counted once until it starts one)
pub fn run_blocked(name: &str) { BLOCKED.lock().entry(name.to_string()).or_insert_with(Instant::now); }
/// a courier no longer wants a run (nothing short): forget its hold-up
pub fn run_unblocked(name: &str) { BLOCKED.lock().remove(name); }
/// the window's run counts, and a reset (called with `take_window`)
pub fn take_runs() -> RunStats { std::mem::take(&mut *RUNS.lock()) }
/// one finished trade at a bar desk: `n` bars (notes) of `bar`, `ticks` from pick to done
pub fn desk_done(desk: &'static str, bar: u16, n: u64, ticks: u64) {
    if n == 0 { return; }
    let mut s = STATE.lock();
    let h = s.desks.entry((desk, bar)).or_default();
    h.trades += 1; h.bars += n; h.ticks += ticks;
}
/// the window's counts, and a reset, once `WINDOW` has passed since the last take: (seconds, smelted by (Smith, bar), desks by (desk, bar))
pub fn take_window(force: bool) -> Option<(u64, BTreeMap<(String, u16), u64>, BTreeMap<(&'static str, u16), Hop>)> {
    let mut s = STATE.lock();
    if !force && s.since.elapsed() < WINDOW { return None; }
    let secs = s.since.elapsed().as_secs().max(1);
    s.since = Instant::now();
    Some((secs, std::mem::take(&mut s.smelted), std::mem::take(&mut s.desks)))
}
#[cfg(test)]
pub fn reset() { *RUNS.lock() = RunStats::default(); BLOCKED.lock().clear(); let mut s = STATE.lock(); s.last_pack.clear(); s.smelted.clear(); s.desks.clear(); s.since = Instant::now(); }

#[cfg(test)]
mod tests {
    use super::*;
    static LOCK: Mutex<()> = Mutex::new(());
    /// a pack rising 0 → 12 → 27 smelted 27; the bank step (27 → 0) and the next rise count only the rise
    #[test]
    fn pack_rises_are_smelted_bars() {
        let _g = LOCK.lock(); reset();
        observe_pack("A", 2351, 5); // the first look is a baseline
        observe_pack("A", 2351, 12); observe_pack("A", 2351, 27);
        observe_pack("A", 2351, 0); observe_pack("A", 2351, 14);
        observe_pack("B", 2353, 3); observe_pack("B", 2353, 4);
        let (_, sm, _) = take_window(true).unwrap();
        assert_eq!(sm[&("A".to_string(), 2351)], 22 + 14);
        assert_eq!(sm[&("B".to_string(), 2353)], 1);
    }
    #[test]
    fn desk_trades_add_up() {
        let _g = LOCK.lock(); reset();
        desk_done("bar_note", 2351, 16, 15); desk_done("bar_note", 2351, 30, 17); desk_done("bar_anvil", 2353, 0, 20);
        let (_, _, d) = take_window(true).unwrap();
        assert_eq!(d[&("bar_note", 2351)], Hop { trades: 2, bars: 46, ticks: 32 });
        assert!(!d.contains_key(&("bar_anvil", 2353)), "an empty trade is not a hop");
        assert!(take_window(false).is_none(), "a window has not passed");
    }
    /// runs: starts, paid runs with their seconds, timeouts, and the slot wait of a courier held up until it starts
    #[test]
    fn runs_are_counted() {
        let _g = LOCK.lock(); reset();
        run_blocked("T"); run_blocked("T");
        run_start("T", 2351, 2); run_start("U", 2361, 1);
        run_paid(2351, 140); run_paid(2351, 100); run_timeout();
        let r = take_runs();
        assert_eq!(r.by_bar[&2351], Runs { started: 1, paid: 2, secs: 240 });
        assert_eq!(r.by_bar[&2361].started, 1);
        assert_eq!((r.timeouts, r.slot_waits, r.max_out), (1, 1, 2));
        assert_eq!(take_runs(), RunStats::default(), "taken once");
    }
}
