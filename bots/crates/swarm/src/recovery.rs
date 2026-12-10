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
use crate::army::{Job, Member};
use crate::webwalk::render::Goal;
use crate::webwalk::service::Lookup;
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
        // the Edgeville dungeon is a fighter's pen (farm::GIANTS), not a cellar it fell into
        // (and an underground fleet site is a Digger's work: the Mining Guild, fleet::at_underground_site)
        // (and upstairs in the Champions' Guild a Steel is shopping: supply::guild_plan walks it out)
        Region::Elsewhere => !(job == Job::Duelist && (crate::farm::in_dungeon(w) || crate::supply::in_guild(w))) && !(job == Job::Digger && crate::fleet::at_underground_site(w)),
        // the Wizards' Tower basement (a teleport spot) is work for questers and miners, not for fighters
        Region::Basement | Region::CastleUpstairs => job == Job::Duelist,
        // a fleet bot on Karamja is crossing it on purpose (nav.rs boats: Musa Point → Brimhaven for Ardougne); nav plans
        // its way on from anywhere there, so recovery's "ship home from the nearest officer" would send it back
        // (crafter 2's nature line works on Karamja: its Ferries and haulers were shipped home from the landing, 2026-11-26)
        Region::Surface => !job.is_fleet() && !(matches!(job, Job::Crafter2 | Job::Feeder) && crate::crafter2::nature()) && (on_karamja(w).is_some() || broke_on_karamja(w)),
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
static CAME_DOWN: std::sync::LazyLock<parking_lot::Mutex<std::collections::HashMap<String, std::time::Instant>>> = std::sync::LazyLock::new(Default::default);

/// the gangplanks off docked ships (loc, x, z; all on level 1, to level 0), from bots/data/webwalk/transports.json
/// (`[oploc1,_gangplank_disembark]`): Brimhaven, Ardougne, from Entrana, Musa Point (sarim ship), Port Sarim (karamja
/// ship), to Entrana
const DECK_PLANKS: [(u16, i32, i32); 6] = [(2086, 2683, 3269), (2088, 2774, 3234), (2415, 2834, 3333), (2082, 2956, 3144), (2084, 3031, 3217), (2413, 3048, 3232)];

pub fn plan(m: &Member, w: &World, rt: &std::collections::HashMap<String, crate::routes::Route>) -> Option<Result<Vec<Action>, String>> {
    let (name, job) = (m.name.as_str(), m.job);
    if !lost(job, w) { return None; }
    let (x, z, l) = w.pos()?;
    let ug = z >= 6400;
    if let Some(b) = on_deck(w) {
        return Some(Ok(vec![Action::OpLoc { op: 1, id: b.plank.0, x: b.plank.1, z: b.plank.2, until: Cond::Level(0), timeout: 30, resend: 6 }]));
    }
    // the Gnome course's upper platforms and pipe tube: only the obstacle chain leads down (web walking has no path)
    if let Some(v) = crate::quest::train::pocket_actions(w) { return Some(Ok(v)); }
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
        CAME_DOWN.lock().insert(name.to_string(), std::time::Instant::now());
        let mut v = vec![];
        if let Some(r) = h.route.as_ref().filter(|r| safe_route(w, rt, r)) { v.push(Action::Route(r.clone())); }
        v.push(Action::OpLoc { op: h.op, id: h.loc.0, x: h.loc.1, z: h.loc.2, until: Cond::LeftFloor(l, ug), timeout: 40, resend: 6 });
        return Some(Ok(v));
    }
    // the Duke's floor for a fighter: down the castle stairs like everyone else
    if w.region() == Region::CastleUpstairs || w.region() == Region::Basement { return None; }
    // no precomputed hop: web walking knows every parsed stair, ladder, door and boat (the Carnillean house upstairs,
    // 1,2573,3268: five Steels "no known way down", 2026-11-21). HELP only when it refuses too, with its reason.
    let base = format!("no known way down from level {l} at {x},{z}");
    Some(via_webwalk(base, home(m), (x, z, l), |g| crate::travel::ask(w, g)))
}

/// Where a lost bot web-walks to when no precomputed hop knows its floor: its job's own home. The RC family and the
/// fighters: the Wizards' Tower ladder room (every `to_tower` ends there); desks and the farm: their spot. A fleet bot:
/// its own site, never the tower (user, 2026-11-17); with no site, nothing (it keeps the old HELP).
pub fn home(m: &Member) -> Option<(i32, i32, i32, &'static str)> {
    if m.job.is_fleet() {
        let s = crate::fleet::try_sites()?;
        if m.job == Job::Quartermaster { let q = s.qm(); return Some((q.0, q.1, 2, "the Quartermaster desk")); }
        let site = s.site(m.site.as_deref()?)?;
        // a tier of trees anywhere has no centre to walk to
        if site.spread { return None; }
        return Some((site.center[0], site.center[1], 3, "its site"));
    }
    Some(match m.job {
        Job::Buyer => (crate::supply::HUB.0, crate::supply::HUB.1, 2, "the Buyer's hub"),
        Job::HideRunner => (crate::farm::DESK.0, crate::farm::DESK.1, 3, "the hide desk"),
        Job::Mule => { let b = crate::site::site().bank; (b.0, b.1, 2, "the ferry bank") }
        _ => (crate::army::TOWER_OUT.0, crate::army::TOWER_OUT.1, 1, "the Wizards' Tower"),
    })
}

/// The web-walking fallback, given how the render service answers (`ask`: None = no map data). Home first; if webwalk
/// refuses that (no path, or over the bot's risk cap: White Wolf Mountain for an hp-30 Steel), just the ground below,
/// and the job's own planner takes it from there. Pending counts as a way: the Travel waits for the render, and a
/// refusal comes back here as Failed (cached) on the next plan.
fn via_webwalk(base: String, home: Option<(i32, i32, i32, &'static str)>, at: (i32, i32, u8), ask: impl Fn(&Goal) -> Option<Lookup>) -> Result<Vec<Action>, String> {
    let (x, z, _) = at;
    let mut why = vec![];
    let ground = Goal::near(0, x, if z >= 6400 { z - 6400 } else { z }, 15);
    for (goal, what) in home.map(|h| (Goal::near(0, h.0, h.1, h.2), h.3)).into_iter().chain([(ground, "the ground below")]) {
        match ask(&goal) {
            None => return Err(base), // no map data: the old HELP
            Some(Lookup::Failed(e)) => why.push(format!("webwalk to {what}: {e}")),
            Some(_) => return Ok(vec![Action::Travel(goal)]),
        }
    }
    Err(format!("{base}; {}", why.join("; ")))
}

/// Just came down a precomputed stair/ladder (the landing is inside a building): its own door-aware ground route out.
/// The job routes "within 25 tiles" may be behind the building's walls (Rex Steel walled in under the Lumbridge north
/// gate tower ladder, 2026-11-16). Ground-floor spots are open ground: not needed there.
pub fn exit_route(name: &str, w: &World, rt: &std::collections::HashMap<String, crate::routes::Route>) -> Option<&'static str> {
    if w.region() != Region::Surface { return None; }
    if !CAME_DOWN.lock().get(name).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(120)) { return None; }
    spots().iter().filter(|s| !s.hops.is_empty()).filter_map(|s| s.ground.as_deref())
        .find(|g| rt.get(*g).is_some_and(|r| w.dist(r.from.0, r.from.1) <= 4 && !on_work_route(rt, r.from)) && safe_route(w, rt, g))
}

/// THE choke point for recovery's rec_* routes (every planner that names one passes it: the hop approach, `exit_route`, the
/// tower fallback in army::to_tower): false for a route over White Wolf Mountain when the bot is fragile (the same budget
/// exec's walk guard refuses with). The planner then falls through to the job's own trip, which is gated by army::fare_gate
/// (Tourmaline relogged forever on rec_29 from 2622,3293: refused by the guard, re-planned, "too many failures", 2026-11-24).
pub fn safe_route(w: &World, rt: &std::collections::HashMap<String, crate::routes::Route>, name: &str) -> bool {
    !rt.get(name).is_some_and(|r| r.crosses_mountain() && crate::webwalk::graph::Caps::of(w).risk_budget() < 340)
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
        let r = plan(&member(Job::Miner), &karamja(&[]), &rt).expect("lost on Karamja");
        assert!(r.is_ok(), "{r:?}");
        // a full pack of ore: drop it first (keeps coins/bananas)
        let r = plan(&member(Job::Miner), &karamja(&[(440, 28)]), &rt).unwrap().unwrap();
        assert!(matches!(r.as_slice(), [Action::Drop { .. }]), "{r:?}");
        // the fare in hand: the boat
        let r = plan(&member(Job::Miner), &karamja(&[(COINS, 30)]), &rt).unwrap().unwrap();
        assert!(r.iter().any(|a| matches!(a, Action::OpNpc { .. })), "{r:?}");
    }

    fn member(job: Job) -> Member { Member { name: "T".into(), job, stage: 0, retired: false, site: None, anvil: None } }

    fn travel_goal(r: &Result<Vec<Action>, String>) -> Option<Goal> {
        match r { Ok(v) => match v.as_slice() { [Action::Travel(g)] => Some(g.clone()), _ => None }, _ => None }
    }

    const TOWER: (i32, i32, i32, &str) = (3105, 3162, 1, "the Wizards' Tower");

    #[test]
    fn unknown_floor_falls_back_to_webwalk() {
        let base = || "no known way down from level 1 at 2573,3268".to_string();
        let home = Goal::near(0, 3105, 3162, 1);
        // a render on its way (or ready) counts as a way: Travel home
        let r = via_webwalk(base(), Some(TOWER), (2573, 3268, 1), |_| Some(Lookup::Pending));
        assert_eq!(travel_goal(&r), Some(home.clone()), "{r:?}");
        // home refused (over the risk cap): the ground below instead
        let r = via_webwalk(base(), Some(TOWER), (2573, 3268, 1), |g| Some(if *g == home { Lookup::Failed("no safe path: exposed 418 > 330".into()) } else { Lookup::Pending }));
        assert_eq!(travel_goal(&r), Some(Goal::near(0, 2573, 3268, 15)), "{r:?}");
        // a cellar: the ground below is 6400 tiles north
        let r = via_webwalk(base(), None, (3100, 9700, 0), |_| Some(Lookup::Pending));
        assert_eq!(travel_goal(&r), Some(Goal::near(0, 3100, 3300, 15)), "{r:?}");
        // webwalk refuses both: HELP, with its reasons
        let r = via_webwalk(base(), Some(TOWER), (2573, 3268, 1), |_| Some(Lookup::Failed("no path (8 tiles searched)".into())));
        let e = r.unwrap_err();
        assert!(e.starts_with("no known way down from level 1 at 2573,3268; webwalk to the Wizards' Tower: no path"), "{e}");
        assert!(e.contains("webwalk to the ground below: no path"), "{e}");
        // no map data: the old HELP, unchanged
        assert_eq!(via_webwalk(base(), Some(TOWER), (2573, 3268, 1), |_| None).unwrap_err(), base());
    }

    #[test]
    fn fleet_home_is_never_the_tower() {
        // no fleet sites loaded / no site: no home (the old HELP), not the tower
        let mut m = member(Job::Woodcutter);
        assert_eq!(home(&m), None);
        m.site = Some("nowhere".into());
        assert_eq!(home(&m), None);
        assert_eq!(home(&member(Job::Duelist)).map(|h| (h.0, h.1)), Some(crate::army::TOWER_OUT));
    }

    /// With the real map data (scripts/gen-webwalk.sh): an upstairs spot no precomputed hop knows plans a Travel
    fn wait_ready(w: &World, g: &Goal) -> bool {
        for _ in 0..600 {
            match crate::travel::ask(w, g) { Some(Lookup::Pending) => std::thread::sleep(std::time::Duration::from_millis(50)), Some(Lookup::Ready(_)) => return true, _ => return false }
        }
        false
    }

    #[test]
    fn unknown_upstairs_spot_travels_with_graph() {
        if crate::webwalk::service::Service::get().is_none() { eprintln!("SKIPPED: no bots/data/webwalk/collision.bin (scripts/gen-webwalk.sh)"); return; }
        let _ = SPOTS.set(load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/routes.json")));
        let rt = Default::default();
        // the Carnillean house upstairs (Hazeel Cult), 2026-11-21: no rec_* hop on that floor
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.me.pos = Some((2573, 3268, 1));
        assert!(lost(Job::Duelist, &w));
        // a sturdy Steel (60s): the tower across White Wolf Mountain is within its risk cap
        for s in [0u8, 1, 2, 3] { w.stats.insert(s, (273_742, 60)); }
        let home = Goal::near(0, 3105, 3162, 1);
        assert!(wait_ready(&w, &home), "webwalk should route 1,2573,3268 to the tower for a 60-hp bot");
        let r = plan(&member(Job::Duelist), &w, &rt).expect("lost upstairs");
        assert_eq!(travel_goal(&r), Some(home), "{r:?}");
        // the Carnillean level-2 floor (2,2572,3271): its ladder lands in a level-1 room webwalk sees as sealed (wall 2854,
        // the Hazeel Cult passage, isn't a parsed door). Webwalk refuses both goals: HELP with its reason. (If the map
        // data learns that wall, pick another sealed spot for this check.)
        let mut c = World::default();
        c.inv.slots = vec![None; 28];
        c.me.pos = Some((2572, 3271, 2));
        for s in [0u8, 1, 2, 3] { c.stats.insert(s, (273_742, 60)); }
        assert!(!wait_ready(&c, &Goal::near(0, 3105, 3162, 1)) && !wait_ready(&c, &Goal::near(0, 2572, 3271, 15)));
        let e = plan(&member(Job::Duelist), &c, &rt).unwrap().unwrap_err();
        assert!(e.starts_with("no known way down from level 2 at 2572,3271; webwalk to the Wizards' Tower: "), "{e}");
    }
}

// ---- boxed in (docs/RECOVERY.md "Boxed in on the ground")
/// A fleet bot on the ground whose every trip is refused over its risk cap ("no safe path ... exposed 483 > 330") for
/// this long is boxed in: Nia Cooper stood in the north pocket of White Wolf Mountain (2832,3536) for a day and a half,
/// 36 refusals an hour, with a pack and full hitpoints (2026-12-09). Waiting does not clear a pocket.
pub const BOXED_AFTER: std::time::Duration = std::time::Duration::from_secs(600);
/// refusals further apart than this are separate episodes (the hold between two refusals is 120 s)
const BOXED_GAP: std::time::Duration = std::time::Duration::from_secs(400);
/// one escape per bot per hour: a dash that failed is not repeated at once
const BOXED_AGAIN: std::time::Duration = std::time::Duration::from_secs(3600);
#[derive(Clone, Copy)]
struct Boxed { first: std::time::Instant, last: std::time::Instant, dashed: Option<std::time::Instant> }
static BOXED: std::sync::LazyLock<parking_lot::Mutex<std::collections::HashMap<String, Boxed>>> = std::sync::LazyLock::new(Default::default);

/// Safe hubs a boxed-in bot dashes to (banks; the home side of White Wolf Mountain first: a 10-hp bot dealt east-side
/// sites must not end up west of it). West-side hubs are for bots already well west.
const HUBS_EAST: [(i32, i32, &str); 7] = [(2946, 3368, "Falador west bank"), (3013, 3355, "Falador east bank"), (3093, 3243, "Draynor bank"),
    (3222, 3218, "Lumbridge"), (3185, 3436, "Varrock west bank"), (3094, 3491, "Edgeville bank"), (3269, 3167, "Al Kharid bank")];
const HUBS_WEST: [(i32, i32, &str); 4] = [(2809, 3441, "Catherby bank"), (2725, 3492, "Seers' bank"), (2655, 3283, "Ardougne bank"), (2612, 3093, "Yanille bank")];
pub fn hub(at: (i32, i32)) -> (i32, i32, &'static str) {
    let d = |h: &(i32, i32, &str)| (h.0 - at.0).abs().max((h.1 - at.1).abs());
    let pool: &[(i32, i32, &str)] = if at.0 < 2760 { &HUBS_WEST } else { &HUBS_EAST };
    *pool.iter().min_by_key(|h| d(h)).unwrap()
}

/// A trip of `name` was just refused over the risk cap and it has no other site to take (fleet::think holds it).
/// Some(goal, hub name) when it has now been boxed in for BOXED_AFTER: the caller grants the dash and travels.
/// Fleet jobs on the surface only: never the RC army (Runelord's line is planned in army.rs and never comes here).
pub fn boxed_in(m: &Member, w: &World) -> Option<(Goal, &'static str)> { boxed_at(m, w, std::time::Instant::now()) }
fn boxed_at(m: &Member, w: &World, now: std::time::Instant) -> Option<(Goal, &'static str)> {
    if !m.job.is_fleet() || w.region() != Region::Surface { return None; }
    let p = w.pos()?;
    if p.2 != 0 { return None; }
    let mut b = BOXED.lock();
    let e = b.entry(m.name.clone()).or_insert(Boxed { first: now, last: now, dashed: None });
    if now.duration_since(e.last) > BOXED_GAP { e.first = now; }
    e.last = now;
    if now.duration_since(e.first) < BOXED_AFTER || e.dashed.is_some_and(|t| now.duration_since(t) < BOXED_AGAIN) { return None; }
    e.dashed = Some(now);
    e.first = now;
    let h = hub((p.0, p.1));
    Some((Goal::near(0, h.0, h.1, 4), h.2))
}
/// a trip arrived: whatever boxed the bot in is behind it (the hour between two dashes still holds)
pub fn unboxed(name: &str) { if let Some(e) = BOXED.lock().get_mut(name) { let n = std::time::Instant::now(); e.first = n; e.last = n - BOXED_GAP - std::time::Duration::from_secs(1); } }

#[cfg(test)]
mod boxed_tests {
    use super::*;
    use std::time::{Duration, Instant};
    fn bot(name: &str, job: Job) -> (Member, World) {
        let m = Member { name: name.into(), job, stage: 0, retired: false, site: None, anvil: None };
        let mut w = World::default(); w.me.pos = Some((2832, 3536, 0));
        (m, w)
    }
    #[test]
    fn ten_minutes_of_refusals_is_boxed_in_once_an_hour() {
        let (m, w) = bot("box one", Job::Woodcutter);
        let t0 = Instant::now();
        assert!(boxed_at(&m, &w, t0).is_none(), "the first refusal only starts the clock");
        for k in 1..5 { assert!(boxed_at(&m, &w, t0 + Duration::from_secs(120 * k)).is_none(), "{k}: under ten minutes"); }
        let (g, hub) = boxed_at(&m, &w, t0 + Duration::from_secs(600)).expect("boxed in after ten minutes of refusals");
        assert_eq!((g.key(), hub), (Goal::near(0, 2946, 3368, 4).key(), "Falador west bank"), "the nearest east-side hub from the mountain's north pocket");
        for k in 6..35 { assert!(boxed_at(&m, &w, t0 + Duration::from_secs(120 * k)).is_none(), "{k}: one dash an hour"); }
        assert!(boxed_at(&m, &w, t0 + Duration::from_secs(600 + 3600 + 120)).is_some(), "still boxed in an hour on: dash again");
    }
    #[test]
    fn a_gap_between_refusals_restarts_the_clock() {
        let (m, w) = bot("box two", Job::Fisher);
        let t0 = Instant::now();
        assert!(boxed_at(&m, &w, t0).is_none());
        assert!(boxed_at(&m, &w, t0 + Duration::from_secs(300)).is_none());
        assert!(boxed_at(&m, &w, t0 + Duration::from_secs(1000)).is_none(), "700 s without a refusal: it got somewhere in between");
        assert!(boxed_at(&m, &w, t0 + Duration::from_secs(1300)).is_none());
        assert!(boxed_at(&m, &w, t0 + Duration::from_secs(1600)).is_some());
    }
    #[test]
    fn never_the_rc_army_and_never_off_the_ground() {
        let t0 = Instant::now();
        for job in [Job::Crafter, Job::Runner, Job::BankFerry, Job::Duelist] {
            let (m, w) = bot("box rc", job);
            assert!(boxed_at(&m, &w, t0).is_none());
            assert!(boxed_at(&m, &w, t0 + Duration::from_secs(900)).is_none(), "{job:?} is not a fleet job");
        }
        let (m, mut w) = bot("box up", Job::Woodcutter);
        w.me.pos = Some((3218, 3418, 1));
        assert!(boxed_at(&m, &w, t0).is_none());
        assert!(boxed_at(&m, &w, t0 + Duration::from_secs(900)).is_none(), "upstairs is the teleport recovery's case");
    }
    #[test]
    fn hubs_keep_to_the_bots_side_of_the_mountain() {
        assert_eq!(hub((2832, 3536)).2, "Falador west bank");
        assert_eq!(hub((2700, 3480)).2, "Seers' bank");
        assert_eq!(hub((3060, 3311)).2, "Falador east bank");
    }
}
