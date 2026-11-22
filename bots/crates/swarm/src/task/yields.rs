//! Yield metrics: what a gather source really gives, in server ticks (World.frames), per task and source. One `YIELD`
//! line per (task, source) per minute, the way exec's `LINK` lines are aggregated (a line per step at ~1,000 bots
//! would flood the log):
//!   `YIELD wc 1276: n 212 · items 212 · p50 6t p90 14t per item · 600/h per bot`
//! These are the measured yields the item planner (TOOLKIT.md slice 2) costs sources with.
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Agg { n: u64, items: u64, ticks: u64, per_item: Vec<u32> }

static AGG: Mutex<Option<(Instant, HashMap<(String, u16), Agg>)>> = Mutex::new(None);
const EVERY: Duration = Duration::from_secs(60);

/// one finished gather step: `items` gained over `ticks` server ticks from source `src` (a loc or npc type)
pub fn record(task: &str, src: u16, items: u32, ticks: u64) {
    if items == 0 { return; }
    let mut g = AGG.lock().unwrap();
    let (_, m) = g.get_or_insert_with(|| (Instant::now(), HashMap::new()));
    let a = m.entry((task.to_string(), src)).or_default();
    a.n += 1; a.items += items as u64; a.ticks += ticks;
    let per = (ticks / items as u64) as u32;
    for _ in 0..items.min(28) { a.per_item.push(per); }
}

/// the lines for the past minute, once a minute (empty otherwise); resets the window
pub fn take_due() -> Vec<String> {
    let mut g = AGG.lock().unwrap();
    let Some((t, m)) = g.as_mut() else { return vec![] };
    if t.elapsed() < EVERY { return vec![]; }
    let mut keys: Vec<_> = m.keys().cloned().collect();
    keys.sort();
    let lines = keys.iter().map(|k| { let a = m.get_mut(k).unwrap(); line(&k.0, k.1, a) }).collect();
    *t = Instant::now(); m.clear();
    lines
}

fn line(task: &str, src: u16, a: &mut Agg) -> String {
    a.per_item.sort_unstable();
    let q = |p: usize| a.per_item.get(((a.per_item.len() - 1) * p) / 100).copied().unwrap_or(0);
    // items per bot-hour while gathering: 6000 ticks an hour
    let rate = if a.ticks > 0 { a.items * 6000 / a.ticks } else { 0 };
    format!("YIELD {task} {src}: n {} · items {} · p50 {}t p90 {}t per item · {rate}/h per bot", a.n, a.items, q(50), q(90))
}

#[cfg(test)]
mod tests {
    #[test]
    fn line_quotes_ticks_per_item_and_hourly_rate() {
        let mut a = super::Agg::default();
        for (i, t) in [(1u32, 6u64), (1, 8), (2, 20)] { a.n += 1; a.items += i as u64; a.ticks += t; for _ in 0..i { a.per_item.push((t / i as u64) as u32); } }
        assert_eq!(super::line("wc", 1276, &mut a), "YIELD wc 1276: n 3 · items 4 · p50 8t p90 10t per item · 705/h per bot");
    }
}
