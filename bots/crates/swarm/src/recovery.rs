//! Getting back after a random-event teleport (docs/RECOVERY.md).
//! A failed Mysterious Old Man / Genie event teleports the player to one of ~37 spots
//! (content: macro_events_teleports.enum, members + free lists), many of them upstairs or in cellars. The maze and
//! mime return you, or drop you in Lumbridge when the return tile is blocked.
//! `bots/tools/gen-routes.mts` precomputes for every spot:
//! - the hops down: per floor, a door-aware route to a stair or ladder plus the op that descends. Landing tiles are
//!   parsed from content/scripts/ladders+stairs.
//! - a ground route `rec_<i>` from the bottom to the Wizards' Tower ladder room (TOWER_OUT), where every job's
//!   `to_tower` leads.
//! - Karamja (an island): walk to the customs officer, pay 30 coins, cross the gangplank off the Ardougne deck, then walk.
//! Runtime: `plan` takes over while the bot is `Region::Elsewhere` (any floor but the Duke's, an unknown cellar) or
//! on Karamja. Back on the mainland, `to_tower` resumes the nearest `rec_*` route.
use crate::army::Job;
use crate::exec::{Action, Cond};
use crate::world::{Region, World};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct Hop { pub level: u8, pub ug: bool, pub route: Option<String>, pub loc: (u16, i32, i32), pub op: u8, pub land: (u8, i32, i32), pub name: String }
#[derive(Debug, Clone)]
pub struct Boat { pub officer: (i32, i32), pub npc: u16, pub deck: (u8, i32, i32), pub plank: (u16, i32, i32), pub route: String }
#[derive(Debug, Clone)]
pub struct Spot { pub name: String, pub at: (u8, i32, i32), pub hops: Vec<Hop>, pub ground: Option<String>, pub boat: Option<Boat> }

pub static SPOTS: OnceLock<Vec<Spot>> = OnceLock::new();
pub fn spots() -> &'static [Spot] { SPOTS.get().map(|v| v.as_slice()).unwrap_or(&[]) }
/// the boat fare off Karamja (customs_officer.rs2)
pub const FARE: u32 = 30;
const COINS: u16 = 995;

pub fn load(path: &str) -> Vec<Spot> {
    let Ok(t) = std::fs::read_to_string(path) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return vec![] };
    let i = |j: &serde_json::Value| j.as_i64().unwrap_or(0) as i32;
    let p2 = |j: &serde_json::Value| (i(&j[0]), i(&j[1]));
    let p3 = |j: &serde_json::Value| (i(&j[0]) as u8, i(&j[1]), i(&j[2]));
    let loc = |j: &serde_json::Value| (i(&j["id"]) as u16, i(&j["x"]), i(&j["z"]));
    v["_recovery"].as_array().map(|a| a.iter().filter(|e| e["ok"].as_bool().unwrap_or(false)).map(|e| Spot {
        name: e["name"].as_str().unwrap_or("").into(),
        at: p3(&e["at"]),
        hops: e["hops"].as_array().map(|h| h.iter().map(|h| Hop {
            level: i(&h["level"]) as u8, ug: h["ug"].as_bool().unwrap_or(false), route: h["route"].as_str().map(String::from),
            loc: loc(&h["loc"]), op: i(&h["op"]) as u8, land: p3(&h["land"]), name: h["name"].as_str().unwrap_or("").into(),
        }).collect()).unwrap_or_default(),
        ground: e["ground"].as_str().map(String::from),
        boat: e["boat"].is_object().then(|| Boat { officer: p2(&e["boat"]["officer"]), npc: i(&e["boat"]["npc"]) as u16, deck: p3(&e["boat"]["deck"]),
            plank: loc(&e["boat"]["plank"]), route: e["boat"]["route"].as_str().unwrap_or("").into() }),
    }).collect()).unwrap_or_default()
}

/// Karamja: north-west of the volcano down to Brimhaven; the only spot here (Brimhaven dock) is 4 tiles from the officer
pub fn on_karamja(w: &World) -> Option<&'static Boat> {
    spots().iter().filter_map(|s| s.boat.as_ref()).find(|b| w.pos().is_some_and(|p| p.2 == 0 && p.1 < 6400) && w.dist(b.officer.0, b.officer.1) <= 40)
}
fn on_deck(w: &World) -> Option<&'static Boat> {
    spots().iter().filter_map(|s| s.boat.as_ref()).find(|b| w.pos().is_some_and(|p| p.2 == b.deck.0) && w.dist(b.deck.1, b.deck.2) <= 12)
}

/// Anywhere on Karamja (quest::role's box + Musa Point) without the fare: webwalk plans no boat it can't pay, so every trip
/// fails "no path" (Miners/BankFerry at 2906,3163, 47 from the Musa officer, outside on_karamja's 40: 3600+ fails, 2026-11-20)
fn broke_on_karamja(w: &World) -> bool { crate::quest::role::on_karamja(w) && w.inv.count(COINS) < FARE }

/// Is this bot somewhere only a teleport puts it? (The planner hands it to `plan` below.)
pub fn lost(job: Job, w: &World) -> bool {
    match w.region() {
        Region::Elsewhere => true,
        // the Wizards' Tower basement (a teleport spot) is work for questers and miners, not for fighters
        Region::Basement | Region::CastleUpstairs => job == Job::Duelist,
        // a fleet bot on Karamja is crossing it on purpose (nav.rs boats: Musa Point → Brimhaven for Ardougne); nav plans
        // its way on from anywhere there, so recovery's "ship home from the nearest officer" would send it back
        Region::Surface => !job.is_fleet() && (on_karamja(w).is_some() || broke_on_karamja(w)),
        _ => false,
    }
}

/// the spot this position most likely came from (for the log)
pub fn nearest_spot(w: &World) -> Option<&'static Spot> {
    let (_, _, l) = w.pos()?;
    spots().iter().filter(|s| s.at.0 == l || s.hops.iter().any(|h| h.level == l)).min_by_key(|s| w.dist(s.at.1, s.at.2))
}

/// standing on a ground-floor teleport spot (Varrock fountain, Edgeville, …)? Mine/altar/portal teleports are not spots.
pub fn at_spot(w: &World) -> bool {
    w.region() == Region::Surface && w.dist(3222, 3218) > 12 // Lumbridge is the death respawn (and home): not a teleport worth a log
        && spots().iter().any(|s| s.at.0 == 0 && s.at.2 < 6400 && w.dist(s.at.1, s.at.2) <= 12)
}

/// What a lost bot does next. `Err(why)` = it can't get back by itself (HELP).
/// bots that took a recovery hop recently (name → when): only they use `exit_route` (the Falador Shield Shop landing is
/// inside the guard camp: the whole pack walked off to the tower, 2026-11-16)
static CAME_DOWN: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>> = std::sync::LazyLock::new(Default::default);

/// the gangplanks off docked ships (loc, x, z; all on level 1, to level 0), from bots/data/webwalk/transports.json
/// (`[oploc1,_gangplank_disembark]`): Brimhaven, Ardougne, from Entrana, Musa Point (sarim ship), Port Sarim (karamja
/// ship), to Entrana
const DECK_PLANKS: [(u16, i32, i32); 6] = [(2086, 2683, 3269), (2088, 2774, 3234), (2415, 2834, 3333), (2082, 2956, 3144), (2084, 3031, 3217), (2413, 3048, 3232)];

pub fn plan(name: &str, job: Job, w: &World, rt: &std::collections::HashMap<String, crate::routes::Route>) -> Option<Result<Vec<Action>, String>> {
    if !lost(job, w) { return None; }
    let (x, z, l) = w.pos()?;
    let ug = z >= 6400;
    if let Some(b) = on_deck(w) {
        return Some(Ok(vec![Action::OpLoc { op: 1, id: b.plank.0, x: b.plank.1, z: b.plank.2, until: Cond::Level(0), timeout: 30, resend: 6 }]));
    }
    // any docked ship's deck (level 1): its gangplank (the webwalk transports' disembark ops). A relog mid-voyage lands
    // on the deck, and Flint (the Buyer) sat on the Musa Point deck relogging for an hour: "no known way down", 2026-11-19
    if l == 1 {
        if let Some(&(id, px, pz)) = DECK_PLANKS.iter().filter(|p| w.dist(p.1, p.2) <= 12).min_by_key(|p| w.dist(p.1, p.2)) {
            return Some(Ok(vec![Action::OpLoc { op: 1, id, x: px, z: pz, until: Cond::Level(0), timeout: 30, resend: 6 }]));
        }
    }
    if on_karamja(w).is_none() && broke_on_karamja(w) {
        if let Some(v) = crate::quest::role::karamja_fare_actions(w, rt) { return Some(Ok(v)); }
        return Some(Err(format!("on Karamja at {x},{z} with {} coins: the boat costs {FARE}", w.inv.count(COINS))));
    }
    if let Some(b) = on_karamja(w) {
        if w.inv.count(COINS) < FARE {
            // earn it at Luthas (10 bananas → the crate → 30 coins), as the questing Steels do
            if let Some(v) = crate::quest::role::karamja_fare_actions(w, rt) { return Some(Ok(v)); }
            return Some(Err(format!("on Karamja at {x},{z} with {} coins: the boat costs {FARE}", w.inv.count(COINS))));
        }
        let mut v = vec![];
        if w.dist(b.officer.0, b.officer.1) > 3 { v.push(Action::Route(b.route.clone())); }
        v.push(Action::OpNpc { op: 1, ntype: b.npc, until: Cond::ChatOpen, timeout: 30 });
        // "Can I journey on this ship?" → "Search away, I have nothing to hide." → "Ok." → the voyage → the Ardougne deck (L1)
        v.push(Action::Dialog { choices: vec!["journey on this ship", "Search away", "Ok."], until: Cond::Level(1), timeout: 60 });
        return Some(Ok(v));
    }
    // the nearest precomputed way down from this floor
    let hop = spots().iter().flat_map(|s| s.hops.iter()).filter(|h| h.level == l && h.ug == ug && w.dist(h.loc.1, h.loc.2) <= 40)
        .min_by_key(|h| w.dist(h.loc.1, h.loc.2));
    if let Some(h) = hop {
        CAME_DOWN.lock().unwrap().insert(name.to_string(), std::time::Instant::now());
        let mut v = vec![];
        if let Some(r) = &h.route { v.push(Action::Route(r.clone())); }
        v.push(Action::OpLoc { op: h.op, id: h.loc.0, x: h.loc.1, z: h.loc.2, until: Cond::LeftFloor(l, ug), timeout: 40, resend: 6 });
        return Some(Ok(v));
    }
    // Carnillean house upstairs (Hazeel Cult's cupboard/Ceril): no precomputed spot, but webwalk knows the stairs
    // (stairstop 2568,3268 L1 -> 2568,3271 L0). "no known way down" at 2573,3268 L1, 2026-11-21
    if l == 1 && !ug && w.dist(2570, 3268) <= 10 {
        return Some(Ok(vec![Action::Travel(crate::webwalk::render::Goal::near(0, 2560, 3264, 3))]));
    }
    // the Duke's floor for a fighter: down the castle stairs like everyone else
    if w.region() == Region::CastleUpstairs || w.region() == Region::Basement { return None; }
    Some(Err(format!("no known way down from level {l} at {x},{z}")))
}

/// Just came down a precomputed stair/ladder (the landing is inside a building): its own door-aware ground route out.
/// The job routes "within 25 tiles" may be behind the building's walls (Rex Steel walled in under the Lumbridge north
/// gate tower ladder, 2026-11-16). Ground-floor spots are open ground: not needed there.
pub fn exit_route(name: &str, w: &World, rt: &std::collections::HashMap<String, crate::routes::Route>) -> Option<&'static str> {
    if w.region() != Region::Surface { return None; }
    if !CAME_DOWN.lock().unwrap().get(name).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(120)) { return None; }
    spots().iter().filter(|s| !s.hops.is_empty()).filter_map(|s| s.ground.as_deref())
        .find(|g| rt.get(*g).is_some_and(|r| w.dist(r.from.0, r.from.1) <= 4 && !on_work_route(rt, r.from)))
}

/// a tile a ground-floor work route passes (≤ 2): landings there (castle stairs, the tower ladder room) are everyday ground, and
/// sending everyone standing on them down a recovery route would loop
fn on_work_route(rt: &std::collections::HashMap<String, crate::routes::Route>, p: (i32, i32)) -> bool {
    let d = |x: i32, z: i32| (x - p.0).abs().max((z - p.1).abs()) <= 2;
    rt.iter().filter(|(n, r)| r.level == 0 && !n.starts_with("rec_") && !n.starts_with("maze_")).any(|(_, r)| d(r.from.0, r.from.1) || d(r.target.0, r.target.1)
        || r.steps.iter().any(|s| matches!(s, crate::routes::Step::Walk(x, z) if d(*x, *z))))
}

/// Recovery ground routes (they all end at the Wizards' Tower ladder room)
pub fn ground_routes() -> impl Iterator<Item = &'static str> { spots().iter().filter_map(|s| s.ground.as_deref()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn karamja(items: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let mut i = 0;
        for (o, n) in items {
            if *o == COINS { w.inv.slots[i] = Some((*o, *n)); i += 1; continue; }
            for _ in 0..*n { w.inv.slots[i] = Some((*o, 1)); i += 1; }
        }
        w.me.pos = Some((2772, 3235, 0)); // Brimhaven
        w
    }

    #[test]
    fn broke_on_karamja_earns_the_fare() {
        let _ = SPOTS.set(load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/routes.json")));
        let rt = Default::default();
        // no coins, empty pack: the banana job (not Err)
        let r = plan("T", Job::Miner, &karamja(&[]), &rt).expect("lost on Karamja");
        assert!(r.is_ok(), "{r:?}");
        // a full pack of ore: drop it first (keeps coins/bananas)
        let r = plan("T", Job::Miner, &karamja(&[(440, 28)]), &rt).unwrap().unwrap();
        assert!(matches!(r.as_slice(), [Action::Drop { .. }]), "{r:?}");
        // the fare in hand: the boat
        let r = plan("T", Job::Miner, &karamja(&[(COINS, 30)]), &rt).unwrap().unwrap();
        assert!(r.iter().any(|a| matches!(a, Action::OpNpc { .. })), "{r:?}");
    }
}
