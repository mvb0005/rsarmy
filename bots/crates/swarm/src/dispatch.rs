//! Just-in-time ferry dispatch for the RC army (user, 2026-11-17): keep N loads waiting at the crafter, no more.
//! Work backwards: the crafter eats one load every C seconds; a ferry released from the bank now trades T seconds from
//! now. With L loads committed (released, not yet traded), the crafter is fed for L·C; to still have N waiting when the
//! next one lands, release a loaded ferry whenever L < T/C + N. Otherwise it holds at the bank (an empty plan: no
//! packets, out of the altar's crowd).
//! - C: the mean interval between back-to-back crafter trades (gaps over 12 s are starvation, not the crafter's pace:
//!   ignored, or a starving crafter would release fewer ferries and starve further). Seed 4.8 s (8 ticks).
//! - T: the mean release → arrival-in-the-altar time (travel + the ruins), NOT → trade: the wait in the queue grows
//!   with the commitment, so counting it fed back into a higher limit (T 88 s, queue 4 instead of 2, 2026-11-17). Seed 60 s.
//! - A release older than max(3T, 180 s) without a trade (death, relog, a failed trade) lapses.
//! - The beat (user, 2026-11-17: "an agent leaves the bank every 8 ticks on the dot"): demand is a metronome, one load
//!   every C, and trips are deterministic, so ferries leave one per C and arrive one per C, each as the last trade
//!   ends. The count rule is the guard rail: behind (L < limit - 1: a death, a failed trade) release at once to catch
//!   up; ahead (L ≥ limit + 1) skip beats; otherwise only on the beat.
use std::collections::{HashMap, VecDeque};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// loads to keep waiting at the crafter
/// (2 left the crafter waiting for its next partner: xph10 145k → 131k, open 5.3 → 6.5 t; 3 measured next, 2026-11-17)
/// (4 at the 7-tick pace: arrivals bunch, gap max 8-18 s a minute, and 3 left 8% of cycles waiting, 2026-12-01)
pub const N: f32 = 4.0;
const SEED_C: f32 = 4.8;
/// the crafter's ideal cycle in seconds (army::IDEAL_CYCLE ticks)
fn ideal_c() -> f32 { crate::army::IDEAL_CYCLE as f32 * 0.6 }
/// the loaded walk Edgeville bank → body ruins (113 tiles at 1 a tick) + the ruins: ~75 s (ferries walk while loaded)
const SEED_T: f32 = 75.0;

struct D { next_beat: Option<Instant>, last_release: Option<Instant>, arrivals: Vec<Instant>, released: HashMap<String, Instant>, arrived: std::collections::HashSet<String>, mid_trip: std::collections::HashSet<String>, trips: VecDeque<f32>, gaps: VecDeque<f32>, last_trade: Option<Instant>, last_log: Option<Instant> }
static S: Mutex<Option<D>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut D) -> R) -> R {
    let mut g = S.lock();
    f(g.get_or_insert_with(|| D { next_beat: None, last_release: None, arrivals: vec![], released: HashMap::new(), arrived: Default::default(), mid_trip: Default::default(), trips: VecDeque::new(), gaps: VecDeque::new(), last_trade: None, last_log: None }))
}
fn mean(v: &VecDeque<f32>, seed: f32) -> f32 { if v.is_empty() { seed } else { v.iter().sum::<f32>() / v.len() as f32 } }

impl D {
    fn t(&self) -> f32 { mean(&self.trips, SEED_T) }
    /// the crafter's pace: never slower than his ideal cycle. Gaps measure supply as well as the crafter: a starved gap
    /// (partner 1-3 ticks late) counted as pace lowered the limit, which starved him more. The beat released one ferry
    /// per measured C and arrivals came one per C, a fixed point at any C (5.44 s held for hours, xph60 ~122k vs ~152k
    /// fed, 2026-12-01). Over-supply only queues a ferry in the altar, which costs nothing.
    fn c(&self) -> f32 { mean(&self.gaps, SEED_C).min(ideal_c()) }
    fn limit(&self) -> f32 { self.t() / self.c() + N }
    fn prune(&mut self) {
        let lapse = Duration::from_secs_f32((3.0 * self.t()).max(180.0));
        self.released.retain(|_, t| t.elapsed() < lapse);
        let r = &self.released; self.arrived.retain(|n| r.contains_key(n)); self.mid_trip.retain(|n| r.contains_key(n));
    }
}

/// A loaded ferry at the bank asks to leave. true: go (it is now committed); false: hold here.
pub fn may_go(name: &str) -> bool {
    with(|d| {
        d.prune();
        if d.released.contains_key(name) { return true; }
        let (l, limit, c) = (d.released.len() as f32, d.limit(), Duration::from_secs_f32(d.c()));
        let now = Instant::now();
        let beat = d.next_beat.is_none_or(|b| now >= b);
        // catch-up is paced too, one release per C/2 at most: releasing every ready ferry at once landed them as a
        // batch (user, 2026-11-17: "they are still arriving in batches occasionally")
        let spaced = d.last_release.is_none_or(|t| now >= t + c / 2);
        let go = spaced && if l < limit - 1.0 { true } else if l >= limit + 1.0 { false } else { beat };
        if go {
            d.last_release = Some(now);
            d.released.insert(name.to_string(), now);
            // the next beat one C after the last (a missed beat doesn't bank releases: a catch-up restarts the beat)
            d.next_beat = Some(match d.next_beat { Some(b) if b + c > now => b + c, _ => now + c });
        }
        if d.last_log.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
            d.last_log = Some(Instant::now());
            // arrival spacing at the altar this minute (on the beat: every gap ≈ C; batches show as gaps near 0)
            let g: Vec<f32> = d.arrivals.windows(2).map(|w| (w[1] - w[0]).as_secs_f32()).collect();
            let sp = if g.is_empty() { "-".into() } else { format!("{} arrivals, gap min {:.1} mean {:.1} max {:.1} s, {} under 2 s", d.arrivals.len(), g.iter().cloned().fold(f32::MAX, f32::min), g.iter().sum::<f32>() / g.len() as f32, g.iter().cloned().fold(0.0, f32::max), g.iter().filter(|x| **x < 2.0).count()) };
            d.arrivals.clear();
            eprintln!("[rcarmy] DISPATCH committed {} · limit {:.1} (T {:.1} s / C {:.2} s + N {N}) · trips {} gaps {} · {sp}", d.released.len(), d.limit(), d.t(), d.c(), d.trips.len(), d.gaps.len());
        }
        go
    })
}

/// A ferry that is loaded away from the bank (after a reload, a re-plan) counts as committed.
/// (registered mid-trip, so its arrival is no T sample: after a reload those were 30 s instead of ~75 and starved the
/// crafter, xph10 116k, 2026-11-17)
/// Only for a ferry within reach of the bank → ruins corridor (the caller checks): five loaded ferries stuck near
/// Yanille re-registered on every re-plan and held a third of the limit with loads that never came (2026-12-01).
pub fn on_the_way(name: &str) { with(|d| { if !d.released.contains_key(name) { d.released.insert(name.to_string(), Instant::now()); d.mid_trip.insert(name.to_string()); } }) }

/// The crafter traded with `name`: its load arrived (T sample), and the crafter's pace (C sample).
pub fn traded(name: &str) {
    with(|d| {
        d.released.remove(name);
        d.arrived.remove(name);
        d.mid_trip.remove(name);
        if let Some(l) = d.last_trade { let g = l.elapsed().as_secs_f32(); if g < 12.0 { d.gaps.push_back(g); if d.gaps.len() > 30 { d.gaps.pop_front(); } } }
        d.last_trade = Some(Instant::now());
    })
}

/// A released ferry entered the altar (joined the queue): its travel time is a T sample (once per release; a trip
/// under 10 s is one that was already there when it registered, after a reload: not a sample).
pub fn arrived(name: &str) {
    with(|d| {
        let Some(t0) = d.released.get(name).copied() else { return };
        if !d.arrived.insert(name.to_string()) { return; }
        d.arrivals.push(Instant::now());
        if d.mid_trip.contains(name) { return; }
        let t = t0.elapsed().as_secs_f32();
        if t >= 10.0 { d.trips.push_back(t); if d.trips.len() > 30 { d.trips.pop_front(); } }
    })
}

/// Back at the bank empty-handed without a trade recorded (a lost load): not committed any more.
pub fn cancel(name: &str) { with(|d| { d.released.remove(name); d.arrived.remove(name); d.mid_trip.remove(name); }) }

/// (committed, limit, T s, C s) for status lines
pub fn status() -> (usize, f32, f32, f32) { with(|d| { d.prune(); (d.released.len(), d.limit(), d.t(), d.c()) }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn releases_up_to_the_limit_then_holds() {
        // twenty ready at once: one goes; the next only after C/2 (no batches), even when far behind
        let goes = (0..20).filter(|i| may_go(&format!("f{i}"))).count();
        assert_eq!(goes, 1);
        assert!(may_go("f0"), "a released ferry stays released");
        assert!(!may_go("f1"), "spaced by C/2");
    }
    #[test]
    fn pace_never_slower_than_the_ideal_cycle() {
        with(|d| { d.gaps = (0..30).map(|_| 5.44).collect(); assert!((d.c() - ideal_c()).abs() < 1e-6); d.gaps = (0..30).map(|_| 4.2).collect(); assert!((d.c() - 4.2).abs() < 1e-6); d.gaps.clear(); });
    }
}
