//! Quest banking at the nearest bank by web-walking ETA (user 2026-11-18: every Steel completes every quest). Every quest
//! bank step used to name the Draynor booth, so a Steel at Baxtorian Falls or the Black Knights' Fortress walked (or
//! sailed through Karamja) to Draynor and back for one item. Specs still say `LOC_BANK_BOOTH_DRAYNOR`; it means "a
//! bank", and [`resolve`] turns it into the booth with the cheapest trip from where the bot stands. Banks are per
//! account, so any booth has the same contents.
//!
//! Cheap: Chebyshev distance picks a few candidates (Draynor always among them, first, so a tie keeps Draynor and a
//! bot near Draynor never does worse), the webwalk renderer prices each with this bot's caps, and the answer is cached
//! per 16×16 cell and caps key.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::ids::{LOC_BANK_BOOTH as B, LOC_BANK_BOOTH_DRAYNOR as DRAYNOR};
use crate::webwalk::render::{Avoid, Search};
use crate::world::World;

pub type Booth = (u16, i32, i32);

/// one booth per bank a Steel can use (locs.json, loc 2213 on level 0). Left out: the Fishing Guild (Fishing 68), the
/// Gnome Stronghold and Canifis (quest/route gated, not on level 0 here), Port Sarim's deposit box (no withdraw).
pub const BANKS: &[(&str, Booth)] = &[
    ("Draynor", DRAYNOR),
    ("Falador west", (B, 2946, 3367)),
    ("Falador east", (B, 3013, 3354)),
    ("Edgeville", (B, 3095, 3491)),
    ("Varrock west", (B, 3186, 3438)),
    ("Varrock east", (B, 3253, 3419)),
    ("Al Kharid", (B, 3268, 3167)),
    ("Catherby", (B, 2809, 3442)),
    ("Seers' Village", (B, 2724, 3494)),
    ("Ardougne north", (B, 2618, 3331)),
    ("Ardougne south", (B, 2656, 3283)),
    ("Yanille", (B, 2614, 3092)),
];

/// renders per decision: the nearest few by straight line, plus Draynor
const CANDIDATES: usize = 3;
const TTL: Duration = Duration::from_secs(30 * 60);

/// (level, cell x, cell z, caps key) → (booth, when)
static CACHE: LazyLock<Mutex<HashMap<(u8, i32, i32, u64), (Booth, Instant)>>> = LazyLock::new(Default::default);
/// one search state for every bot: its arrays span the whole map (~8M nodes), too big per thread
static SEARCH: LazyLock<Mutex<Option<Search>>> = LazyLock::new(Default::default);

pub fn name(b: Booth) -> &'static str { BANKS.iter().find(|e| e.1 == b).map(|e| e.0).unwrap_or("bank") }

/// A spec's booth: Draynor (the generic "a bank") becomes the nearest bank; any other booth stays.
pub fn resolve(booth: Booth, w: &World) -> Booth { if booth == DRAYNOR { nearest(w) } else { booth } }

/// The bank booth with the cheapest web-walking trip from here (Draynor without map data or a position).
pub fn nearest(w: &World) -> Booth {
    let Some((x, z, level)) = w.pos() else { return DRAYNOR };
    let Some(g) = crate::webwalk::graph() else { return DRAYNOR };
    let caps = crate::webwalk::graph::Caps::of(w);
    let key = (level, x >> 4, z >> 4, crate::webwalk::service::caps_key(g, &caps));
    if let Some((b, t)) = CACHE.lock().unwrap().get(&key) { if t.elapsed() < TTL { return *b; } }
    let b = rank(g, (level, x, z), &caps).first().map(|e| e.0).unwrap_or(DRAYNOR);
    CACHE.lock().unwrap().insert(key, (b, Instant::now()));
    b
}

/// The candidates priced from `from`: (booth, ticks), cheapest first; Draynor wins ties. Unreachable ones are left out.
pub fn rank(g: &crate::webwalk::graph::Graph, from: (u8, i32, i32), caps: &crate::webwalk::graph::Caps) -> Vec<(Booth, u32)> {
    let (_, x, z) = from;
    // a dungeon's z is its surface z + 6400
    let sz = if z >= 6400 { z - 6400 } else { z };
    let mut by_line: Vec<Booth> = BANKS.iter().map(|e| e.1).filter(|b| *b != DRAYNOR).collect();
    by_line.sort_by_key(|b| (b.1 - x).abs().max((b.2 - sz).abs()));
    let cands = std::iter::once(DRAYNOR).chain(by_line.into_iter().take(CANDIDATES));
    let mut guard = SEARCH.lock().unwrap();
    let s = guard.get_or_insert_with(|| Search::new(g));
    let mut out: Vec<(Booth, u32)> = vec![];
    for b in cands {
        let Some(goal) = g.loc_goal(b.0, 0, b.1, b.2) else { continue };
        match s.render(g, from, &goal, caps, &Avoid::default()) {
            Ok(r) => out.push((b, r.cost / 1000)),
            Err(e) => if cfg!(test) { eprintln!("bank {}: {e}", name(b)); },
        }
    }
    // stable: Draynor (first) keeps a tie
    out.sort_by_key(|e| e.1);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn booths_are_real_and_reachable() {
        let Some(g) = crate::webwalk::graph() else { return }; // no map data (scripts/gen-webwalk.sh)
        for (n, b) in BANKS { assert!(g.loc_goal(b.0, 0, b.1, b.2).is_some(), "{n}: no booth {b:?} in locs.json"); }
    }

    #[test]
    fn nearest_bank_by_eta() {
        let Some(g) = crate::webwalk::graph() else { return };
        let caps = crate::webwalk::graph::Caps { hp: 38, combat: 36, ..Default::default() };
        // next to Draynor: Draynor
        assert_eq!(rank(g, (0, 3093, 3245), &caps)[0].0, DRAYNOR);
        // Black Knights' Fortress: not Draynor
        let r = rank(g, (0, 3016, 3514), &caps);
        assert_ne!(r[0].0, DRAYNOR, "fortress: {r:?}");
        // Baxtorian Falls (Almera's house): an Ardougne/Seers'/Catherby bank, far cheaper than Draynor
        let r = rank(g, (0, 2521, 3495), &caps);
        assert_ne!(r[0].0, DRAYNOR, "waterfall: {r:?}");
    }

    /// `cargo test -p swarm --release --lib bank_etas -- --ignored --nocapture`: Draynor vs the nearest bank
    #[test]
    #[ignore]
    fn bank_etas() {
        let Some(g) = crate::webwalk::graph() else { return };
        let caps = crate::webwalk::graph::Caps { hp: 38, combat: 36, coins: 300, ..Default::default() };
        for (n, from) in [("Waterfall (Almera)", (0, 2521, 3495)), ("Black Knights' Fortress", (0, 3016, 3514)), ("Varrock square", (0, 3212, 3422)),
            ("Lumbridge castle", (0, 3222, 3218)), ("Draynor", (0, 3093, 3245)), ("Karamja (Musa Point)", (0, 2918, 3176)), ("Rimmington", (0, 2957, 3214))] {
            let r = rank(g, from, &caps);
            let dr = r.iter().find(|e| e.0 == DRAYNOR).map(|e| e.1);
            eprintln!("BANKETA {n}: Draynor {dr:?}t -> {} {}t", name(r[0].0), r[0].1);
        }
    }
}
