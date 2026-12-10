//! Route-graph navigation: every surface route we have (RC army + fleet, `bots/data/*routes.json`) is an edge, so a bot
//! anywhere near any route gets the shortest chain of routes to its destination instead of "a route from a fixed hub,
//! else walk to the Wizards' Tower first" (2026-11-17: woodcutters rebalanced from Draynor Manor to Catherby went south
//! to the tower, then 576 tiles back north-west).
//!
//! - Joining: a bot may join a route at any waypoint within `JOIN` tiles (exec.rs `Action::Route` resumes from the
//!   nearest waypoint within 25), and rides it to its end.
//! - Finishing: from any node within `FINAL` tiles of the destination, a plain walk (`WalkNear`).
//! - Cost: tiles walked (Chebyshev between waypoints) + `DOOR_COST` per door.
//! - Danger (`bots/data/danger.json`, gen-fleet-sites.py: every monster that attacks a level-3 bot, reach = huntrange
//!   + wanderrange): each route costs its exposure on top of its length (tiles sampled every 2, × spawns in reach), and a
//!   route over `MAX_RISK` isn't used at all (every route over White Wolf Mountain is 360-780; the busiest safe ones:
//!   Lumbridge → Draynor bank 300, Rimmington fishing 230).
//! - Deaths: a route passing within `DEATH_R` of `DEATHS_BLOCK` fleet deaths in the last hour is left out (learned
//!   danger: whatever the config misses).
//! - Blocked routes: a route whose legs time out `BLOCK_FAILS` times within `BLOCK_FOR` (any bot) is left out until
//!   the failures age off, so bots detour instead of retrying the same blocked path.
//! - Boats (fleet-routes.json `_boats`, gen-fleet-sites.py BOATS; user 2026-11-17): a paid crossing is an edge from
//!   the sailor's tile to the landing, joinable only at the sailor's tile, usable while we carry the fare. It plans as
//!   talk → the sailor's choices (pays, sails, drops us on the deck) → cross the plank. Port Sarim ↔ Karamja and
//!   Brimhaven ↔ Ardougne put the west (Ardougne, Yanille) behind a boat instead of White Wolf Mountain.
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::Arc;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::exec::{Action, Cond};
use crate::routes::{Route, Step};
use crate::world::World;

const JOIN: i32 = 25;
/// a boat crossing's cost in tiles (the voyage is ~7 ticks plus talk; the fare is the real price)
const BOAT_COST: i32 = 60;
/// every sailor here charges 30 coins (sailors.rs2, customs_officer.rs2)
const FARE: u32 = 30;

#[derive(Clone, Debug)]
pub struct Boat { pub name: String, pub stand: (i32, i32), pub npc: u16, pub choices: Vec<String>, pub deck: (u8, i32, i32), pub plank: (u16, i32, i32), pub land: (i32, i32) }
pub fn boats() -> &'static [Boat] {
    static B: std::sync::OnceLock<Vec<Boat>> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let t = ["bots/data/fleet-routes.json", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-routes.json")].iter().find_map(|p| std::fs::read_to_string(p).ok());
        let v: serde_json::Value = t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let i = |j: &serde_json::Value| j.as_i64().unwrap_or(0) as i32;
        v["_boats"].as_array().map(|a| a.iter().map(|b| Boat {
            name: b["name"].as_str().unwrap_or("").into(), stand: (i(&b["stand"][0]), i(&b["stand"][1])), npc: i(&b["npc"]) as u16,
            choices: b["choices"].as_array().map(|c| c.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            deck: (i(&b["deck"][0]) as u8, i(&b["deck"][1]), i(&b["deck"][2])), plank: (i(&b["plank"][0]) as u16, i(&b["plank"][1]), i(&b["plank"][2])),
            land: (i(&b["land"][0]), i(&b["land"][1])),
        }).collect()).unwrap_or_default()
    })
}
/// a boat crossing as actions: talk, the sailor's choices until we're on the deck, then down the plank
fn boat_actions(b: &Boat) -> Vec<Action> {
    // Dialog takes &'static str choices: the boats are loaded once and live for the process
    let choices: Vec<&'static str> = b.choices.iter().map(|c| &*Box::leak(c.clone().into_boxed_str())).collect();
    vec![
        Action::OpNpc { op: 1, ntype: b.npc, until: Cond::ChatOpen, timeout: 30 },
        Action::Dialog { choices, until: Cond::Level(b.deck.0), timeout: 60 },
        Action::OpLoc { op: 1, id: b.plank.0, x: b.plank.1, z: b.plank.2, until: Cond::Level(0), timeout: 30, resend: 6 },
    ]
}
const FINAL: i32 = 40;
const DOOR_COST: i32 = 6;
const BLOCK_FAILS: usize = 3;
const BLOCK_FOR: Duration = Duration::from_secs(600);
const MAX_RISK: i32 = 330;
const DEATH_R: i32 = 4;
const DEATHS_BLOCK: usize = 2;
const DEATH_FOR: Duration = Duration::from_secs(3600);

static DEATHS: Mutex<Vec<(i32, i32, Instant)>> = Mutex::new(Vec::new());

/// A bot died at (x, z): routes through here get avoided for an hour once it happens twice.
/// A bot with no way on holds its position and calls for help instead of walking off (user, 2026-11-17: never run back
/// to the Wizards' Tower when stuck). Returns the HELP event line at most once per 5 min per bot (the caller logs it).
pub fn help(name: &str, pos: Option<(i32, i32, u8)>, why: &str) -> Option<String> {
    static LAST: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);
    let mut g = LAST.lock();
    let m = g.get_or_insert_with(HashMap::new);
    if m.get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(300)) { return None; }
    m.insert(name.into(), Instant::now());
    Some(format!("{name}: HELP stuck at {pos:?}: {why}; holding position"))
}

/// deaths in the last hour (webwalk's avoid layer: tiles near `DEATHS_BLOCK` of them are no-go)
pub fn recent_deaths() -> Vec<(i32, i32)> { let mut d = DEATHS.lock(); d.retain(|e| e.2.elapsed() < DEATH_FOR); d.iter().map(|e| (e.0, e.1)).collect() }

pub fn death_at(x: i32, z: i32) { let mut d = DEATHS.lock(); d.retain(|e| e.2.elapsed() < DEATH_FOR); d.push((x, z, Instant::now())); }

/// danger spawns bucketed by 32×32 for the risk sampler: (x, z, reach)
fn danger() -> &'static HashMap<(i32, i32), Vec<(i32, i32, i32)>> {
    static D: std::sync::OnceLock<HashMap<(i32, i32), Vec<(i32, i32, i32)>>> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let mut m: HashMap<(i32, i32), Vec<(i32, i32, i32)>> = HashMap::new();
        let t = ["bots/data/danger.json", concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/danger.json")].iter().find_map(|p| std::fs::read_to_string(p).ok());
        let v: Vec<[i32; 4]> = t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        for [x, z, r, _] in v { m.entry((x.div_euclid(32), z.div_euclid(32))).or_default().push((x, z, r)); }
        m
    })
}
fn spawns_in_reach(p: (i32, i32)) -> i32 {
    let d = danger(); let (gx, gz) = (p.0.div_euclid(32), p.1.div_euclid(32));
    let mut k = 0;
    for x in gx - 1..=gx + 1 { for z in gz - 1..=gz + 1 { if let Some(v) = d.get(&(x, z)) { k += v.iter().filter(|(dx, dz, r)| cheb(p, (*dx, *dz)) <= *r).count() as i32; } } }
    k
}

/// Hostile spawns whose reach (plus `margin`, a chasing npc's extra steps) covers p: a flee target to avoid.
pub fn spawns_near(p: (i32, i32), margin: i32) -> i32 {
    let d = danger(); let (gx, gz) = (p.0.div_euclid(32), p.1.div_euclid(32));
    let mut k = 0;
    for x in gx - 1..=gx + 1 { for z in gz - 1..=gz + 1 { if let Some(v) = d.get(&(x, z)) { k += v.iter().filter(|(dx, dz, r)| cheb(p, (*dx, *dz)) <= *r + margin).count() as i32; } } }
    k
}

/// The nearest tile outside every hostile spawn's reach (plus `margin`) for a bot that stands still in `p`'s reach, or None
/// when `p` is already clear. A bot holding (an empty plan, a back-off) must never hold in a caster's reach: Wyn Cooper
/// stood idle at 2916,3335 beside the Dark Wizards' Tower (reach 8) and died, the 5th woodcutter death there.
pub fn safe_hold(p: (i32, i32), margin: i32) -> Option<(i32, i32)> {
    if spawns_near(p, margin) == 0 { return None; }
    for r in 1..=30i32 {
        let mut best: Option<(i32, i32)> = None;
        for dx in -r..=r { for dz in -r..=r {
            if dx.abs().max(dz.abs()) != r { continue; }
            let t = (p.0 + dx, p.1 + dz);
            if spawns_near(t, margin) == 0 && best.is_none_or(|b| dx * dx + dz * dz < (b.0 - p.0).pow(2) + (b.1 - p.1).pow(2)) { best = Some(t); }
        } }
        if best.is_some() { return best; }
    }
    None
}

/// how far (walking steps) an escape searches for a clear tile
pub const ESCAPE_STEPS: u32 = 40;

/// Where a bot standing in a hostile spawn's reach steps out to: the nearest tile BY WALKING (the server's collision, doors
/// as the map has them) outside every spawn's reach plus `margin`, within `max_steps`. None: `p` is clear already.
/// Some(None): no clear tile within reach of a walk (hold; a Travel there would be refused too).
/// The straight-line nearest (safe_hold) can be across a cliff: Ivo Hewer and Hal Fisher at 2848,3528 on White Wolf
/// Mountain were sent to 2848,3531, three tiles north and a 291-tile walk away, and web walking refused that "escape" as
/// exposed (391 > 330), 742 relogs (2026-11-28). The bot walks out by the server's own path (a plain click): an escape is
/// never refused for the danger it starts in. Without map data: safe_hold's straight-line answer.
pub fn escape_tile(p: (i32, i32), margin: i32, max_steps: u32) -> Option<Option<(i32, i32)>> {
    if spawns_near(p, margin) == 0 { return None; }
    let Some(g) = crate::webwalk::graph() else { return Some(safe_hold(p, margin)) };
    Some(escape_on(&g.map, p, margin, max_steps))
}

/// escape_tile's search on a collision map (BFS over the server's walking rule: the first clear tile reached is the nearest)
pub fn escape_on<M: crate::webwalk::pathfinder::Flags + ?Sized>(m: &M, p: (i32, i32), margin: i32, max_steps: u32) -> Option<(i32, i32)> {
    const DIRS: [(i32, i32); 8] = [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1)];
    let mut seen: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::from([p]);
    let mut q = std::collections::VecDeque::from([(p, 0u32)]);
    while let Some(((x, z), d)) = q.pop_front() {
        // a tile the exec's mountain guard would refuse a click to is no way out (the click is never sent)
        if (x, z) != p && spawns_near((x, z), margin) == 0 && !crate::routes::segment_enters_mountain(p, (x, z)) && roomy(m, (x, z), 0) { return Some((x, z)); }
        if d >= max_steps { continue; }
        for (dx, dz) in DIRS {
            let t = (x + dx, z + dz);
            if seen.contains(&t) || !crate::webwalk::pathfinder::can_travel(m, 0, x, z, dx, dz, 0) { continue; }
            seen.insert(t);
            q.push_back((t, d + 1));
        }
    }
    None
}

/// a clear tile big enough to leave by: its clear area (walking, never through reach) holds ESCAPE_ROOM tiles. The nearest
/// clear tile from 2848,3528 (2837,3531, 16 steps) is a pocket walled by the band: every trip out of it, even to the tree
/// 6 tiles off, was exposed 483 > 330, the same trap one step over. Its clear area is 58 tiles; the strip the bots came in by
/// (2872,3524, rendered safe from 2875,3497) is 379, the open ground east of the band thousands (measured 2026-11-28).
const ESCAPE_ROOM: usize = 300;
fn roomy<M: crate::webwalk::pathfinder::Flags + ?Sized>(m: &M, t: (i32, i32), margin: i32) -> bool { clear_area(m, t, margin, ESCAPE_ROOM) >= ESCAPE_ROOM }
/// Is `t` a place a bot can leave again: outside every hostile spawn's reach, on clear ground big enough to walk out of
/// (not a pocket walled in by reach: the north pocket of White Wolf Mountain holds 58 clear tiles)? A flee that ends in a
/// pocket leaves the bot with every trip refused (Nia Cooper, 2832,3536, 2026-12-09).
pub fn leavable<M: crate::webwalk::pathfinder::Flags + ?Sized>(m: &M, t: (i32, i32)) -> bool { spawns_near(t, 0) == 0 && roomy(m, t, 0) }

/// the clear tiles reachable from `t` without entering reach (+margin), counted up to `cap`
fn clear_area<M: crate::webwalk::pathfinder::Flags + ?Sized>(m: &M, t: (i32, i32), margin: i32, cap: usize) -> usize {
    const DIRS: [(i32, i32); 8] = [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1)];
    let mut seen: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::from([t]);
    let mut q = std::collections::VecDeque::from([t]);
    while let Some((x, z)) = q.pop_front() {
        if seen.len() >= cap { return seen.len(); }
        for (dx, dz) in DIRS {
            let n = (x + dx, z + dz);
            if seen.contains(&n) || spawns_near(n, margin) > 0 || !crate::webwalk::pathfinder::can_travel(m, 0, x, z, dx, dz, 0) { continue; }
            seen.insert(n);
            q.push_back(n);
        }
    }
    seen.len()
}

/// Would a click toward `to` (the server's path: a loc target, or a tile) walk a bot from a clear `from` into a hostile spawn's
/// reach? false when `from` is in reach already (it's leaving, or the whole site is in reach) or without map data.
/// The trees north of White Wolf Mountain are calm, but the server walks a bot from 2872,3524 to them along the reach-22 band
/// (2848,3528), where Ivo Hewer and Hal Fisher stuck (2026-11-28).
pub fn walk_exposed(from: (i32, i32), to: crate::webwalk::pathfinder::Target) -> bool {
    if spawns_near(from, 0) > 0 { return false; }
    let Some(g) = crate::webwalk::graph() else { return false };
    walk_exposed_on(&g.map, from, to)
}
pub fn walk_exposed_on<M: crate::webwalk::pathfinder::Flags + ?Sized>(m: &M, from: (i32, i32), to: crate::webwalk::pathfinder::Target) -> bool {
    thread_local! { static PF: std::cell::RefCell<crate::webwalk::pathfinder::PathFinder> = std::cell::RefCell::new(crate::webwalk::pathfinder::PathFinder::new()); }
    let wps = PF.with(|pf| pf.borrow_mut().find_path(m, 0, from, to, true, 25));
    crate::webwalk::pathfinder::walk_tiles(from, &wps).into_iter().any(|t| spawns_near(t, 0) > 0)
}

static FAILS: Mutex<Option<HashMap<String, Vec<Instant>>>> = Mutex::new(None);

/// Record a leg timeout on `route` (exec.rs failure "<route>: leg N to x,z timed out").
pub fn route_failed(route: &str) {
    let mut g = FAILS.lock();
    let v = g.get_or_insert_with(HashMap::new).entry(route.to_string()).or_default();
    v.retain(|t| t.elapsed() < BLOCK_FOR);
    v.push(Instant::now());
}

/// The route name in an exec failure message, if it was a route leg timing out.
pub fn failed_route(why: &str) -> Option<&str> { why.split_once(": leg ").map(|(r, _)| r) }

fn blocked() -> std::collections::HashSet<String> {
    let mut g = FAILS.lock();
    let m = g.get_or_insert_with(HashMap::new);
    m.retain(|_, v| { v.retain(|t| t.elapsed() < BLOCK_FOR); !v.is_empty() });
    m.iter().filter(|(_, v)| v.len() >= BLOCK_FAILS).map(|(k, _)| k.clone()).collect()
}

fn cheb(a: (i32, i32), b: (i32, i32)) -> i32 { (a.0 - b.0).abs().max((a.1 - b.1).abs()) }

/// A route reduced to what the planner needs: its waypoints and, per waypoint, the cost from there to the end.
/// `rest`: cost from each waypoint to the end (tiles + doors + danger exposure); `samples`: the path every 2 tiles
struct Edge { name: String, pts: Vec<(i32, i32)>, rest: Vec<i32>, rest_risk: Vec<i32>, samples: Vec<(i32, i32)>, risk: i32, boat: Option<usize> }

struct Graph { edges: Vec<Edge> }

static GRAPH: Mutex<Option<(usize, Arc<Graph>)>> = Mutex::new(None);

fn graph(rt: &HashMap<String, Route>) -> Arc<Graph> {
    let key = rt as *const _ as usize ^ rt.len();
    let mut g = GRAPH.lock();
    if let Some((k, gr)) = g.as_ref() { if *k == key { return gr.clone(); } }
    let mut edges = vec![];
    for (name, r) in rt {
        // surface walking only: no mazes (exact tiles), no upstairs routes, nothing underground / in other planes
        if r.level != 0 || r.exact || name.starts_with("maze") || r.from.1 > 5000 || r.target.1 > 5000 { continue; }
        // the start tile is a waypoint too: a long route's first step can be over JOIN from where it starts (the boat
        // landing at Musa Point is 30+ tiles from f_musa_to_brim_dock's first step)
        let mut pts = vec![r.from]; let mut doors_after = vec![0];
        for s in &r.steps { match s { Step::Walk(x, z) => { pts.push((*x, *z)); doors_after.push(0); } Step::Door { .. } => { for d in doors_after.iter_mut() { *d += 1; } } } }
        if pts.len() < 2 { continue; }
        let mut rest = vec![0; pts.len()];
        let mut samples = vec![]; let mut seg_risk = vec![0; pts.len()];
        for (k, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]); let m = cheb(a, b).max(1);
            for t in (0..m).step_by(2) {
                let q = (a.0 + (b.0 - a.0) * t / m, a.1 + (b.1 - a.1) * t / m);
                samples.push(q);
                seg_risk[k] += 2 * spawns_in_reach(q); // risk of the leg from pts[k] to pts[k+1]
            }
        }
        let risk: i32 = seg_risk.iter().sum();
        let mut rest_risk = vec![0; pts.len()];
        for i in (0..pts.len() - 1).rev() { rest[i] = rest[i + 1] + cheb(pts[i], pts[i + 1]) + seg_risk[i]; rest_risk[i] = rest_risk[i + 1] + seg_risk[i]; }
        for i in 0..pts.len() { rest[i] += doors_after[i] * DOOR_COST; }
        edges.push(Edge { name: name.clone(), pts, rest, rest_risk, samples, risk, boat: None });
    }
    for (k, b) in boats().iter().enumerate() {
        edges.push(Edge { name: format!("boat:{}", b.name), pts: vec![b.stand, b.land], rest: vec![BOAT_COST, 0], rest_risk: vec![0, 0], samples: vec![], risk: 0, boat: Some(k) });
    }
    edges.sort_by(|a, b| a.name.cmp(&b.name));
    let gr = Arc::new(Graph { edges });
    *g = Some((key, gr.clone()));
    gr
}

/// May a caller walk this named route on its own (the fallback when no chain is found)? Not when nav would refuse it:
/// over MAX_RISK, blocked, or through recent deaths. 2026-11-17: fleet go()'s fallback walked a Hauler onto
/// f_tower_to_iron_zoo (White Wolf Mountain) after nav had found no safe chain.
pub fn route_safe(rt: &HashMap<String, Route>, name: &str) -> bool {
    let g = graph(rt);
    let bad = blocked();
    let deaths: Vec<(i32, i32)> = { let mut d = DEATHS.lock(); d.retain(|e| e.2.elapsed() < DEATH_FOR); d.iter().map(|e| (e.0, e.1)).collect() };
    let deadly = |e: &Edge| deaths.len() >= DEATHS_BLOCK && e.samples.iter().any(|q| deaths.iter().filter(|d| cheb(*q, **d) <= DEATH_R).count() >= DEATHS_BLOCK);
    g.edges.iter().find(|e| e.name == name).is_none_or(|e| e.risk <= MAX_RISK && !bad.contains(&e.name) && !deadly(e))
}

/// Shortest chain of routes from where `w` stands to within `arrive` of `dest`. None = no chain (caller falls back).
pub fn plan(rt: &HashMap<String, Route>, w: &World, dest: (i32, i32), arrive: i32) -> Option<Vec<Action>> { plan_trip(rt, w, dest, arrive).map(|t| t.actions) }

/// A planned trip: the actions, its cost (tiles + doors + exposure) and its danger exposure alone.
pub struct Trip { pub actions: Vec<Action>, pub cost: i32, pub risk: i32 }

pub fn plan_trip(rt: &HashMap<String, Route>, w: &World, dest: (i32, i32), arrive: i32) -> Option<Trip> {
    let me = w.pos().map(|p| (p.0, p.1))?;
    if cheb(me, dest) <= arrive { return Some(Trip { actions: vec![], cost: 0, risk: 0 }); }
    if cheb(me, dest) <= FINAL { return Some(Trip { actions: vec![Action::WalkNear(dest.0, dest.1, arrive.min(2))], cost: cheb(me, dest), risk: 0 }); }
    let g = graph(rt);
    let bad = blocked();
    let deaths: Vec<(i32, i32)> = { let mut d = DEATHS.lock(); d.retain(|e| e.2.elapsed() < DEATH_FOR); d.iter().map(|e| (e.0, e.1)).collect() };
    let deadly = |e: &Edge| deaths.len() >= DEATHS_BLOCK && e.samples.iter().any(|q| deaths.iter().filter(|d| cheb(*q, **d) <= DEATH_R).count() >= DEATHS_BLOCK);
    // both legs' fares from the mainland east (every trip west takes two boats: 30-59 coins would strand a bot on
    // Karamja); past Port Sarim (Karamja, Ardougne) one fare is the next boat (Jo Miller held at Brimhaven with 41)
    let need = if me.0 < 2970 { FARE } else { 2 * FARE };
    let fare = w.inv.count(crate::ids::COINS) >= need;
    let usable: Vec<usize> = (0..g.edges.len()).filter(|i| { let e = &g.edges[*i]; !bad.contains(&e.name) && e.risk <= MAX_RISK && !deadly(e) && (e.boat.is_none() || fare) }).collect();
    // nodes: 0 = start, 1 + k = the end of edge k; goal reached from any node within FINAL of dest
    let n = g.edges.len() + 1;
    let pos = |node: usize| if node == 0 { me } else { *g.edges[node - 1].pts.last().unwrap() };
    let mut dist = vec![i32::MAX; n];
    let mut prev: Vec<Option<usize>> = vec![None; n];
    let mut riskacc = vec![0; n];
    let mut best_goal: Option<(i32, usize)> = None;
    let mut heap = BinaryHeap::new();
    dist[0] = 0; heap.push(Reverse((0, 0usize)));
    while let Some(Reverse((d, u))) = heap.pop() {
        if d > dist[u] { continue; }
        if best_goal.is_some_and(|(bd, _)| d >= bd) { break; }
        let p = pos(u);
        let to_goal = cheb(p, dest);
        if to_goal <= FINAL && best_goal.is_none_or(|(bd, _)| d + to_goal < bd) { best_goal = Some((d + to_goal, u)); }
        for &k in &usable {
            if u == k + 1 { continue; }
            let e = &g.edges[k];
            // the cheapest waypoint to join at: walk there, then ride to the end
            // a boat is boarded at the sailor's tile only (its "end" is across the water)
            let joinable = if e.boat.is_some() { 1 } else { e.pts.len() };
            let Some((c, rr)) = e.pts.iter().zip(e.rest.iter().zip(&e.rest_risk)).take(joinable).filter_map(|(q, (r, rr))| { let j = cheb(p, *q); (j <= JOIN).then_some((j + r, *rr)) }).min() else { continue };
            let v = k + 1;
            if d + c < dist[v] { dist[v] = d + c; prev[v] = Some(u); riskacc[v] = riskacc[u] + rr; heap.push(Reverse((d + c, v))); }
        }
    }
    let (cost, mut at) = best_goal?;
    let risk = riskacc[at];
    let mut chain = vec![];
    while at != 0 {
        let e = &g.edges[at - 1];
        match e.boat {
            // reversed below: plank, dialog, talk, then the walk to the sailor
            Some(k) => { let b = &boats()[k]; for a in boat_actions(b).into_iter().rev() { chain.push(a); } chain.push(Action::WalkNear(b.stand.0, b.stand.1, 2)); }
            None => chain.push(Action::Route(e.name.clone())),
        }
        at = prev[at]?;
    }
    chain.reverse();
    chain.push(Action::WalkNear(dest.0, dest.1, arrive.min(2)));
    Some(Trip { actions: chain, cost, risk })
}

#[cfg(test)]
mod tests {
    #[test]
    fn safe_hold_leaves_the_dark_wizards_reach() {
        // Wyn Cooper's hold tile (2026-11-23): the tower's spawns reach 8 around 2905-2910,3331-3337
        assert_eq!(super::safe_hold((2950, 3300), 1), None, "clear tile: stay");
        let t = super::safe_hold((2916, 3335), 1).expect("2916,3335 is in reach");
        assert_eq!(super::spawns_near(t, 1), 0, "{t:?}");
        assert!((t.0 - 2916).abs().max((t.1 - 3335).abs()) <= 12, "{t:?}");
    }


    /// audit F12 (Ivo Hewer and Hal Fisher, 2026-11-28): from 2848,3528 the straight-line nearest clear tile (2848,3531) is a
    /// 291-tile walk; the escape is the nearest clear tile by walking, a short plain walk away, and never into the mountain box
    #[test]
    fn escape_walks_out_of_the_white_wolf_band() {
        let Some(g) = crate::webwalk::graph() else { eprintln!("SKIPPED: no webwalk collision.bin"); return };
        let p = (2848, 3528);
        assert_eq!(super::safe_hold(p, 1), Some((2848, 3531)), "the old answer: across the cliff");
        let t = super::escape_tile(p, 1, super::ESCAPE_STEPS).expect("in reach").expect("a way out within 40 steps");
        assert_eq!(super::spawns_near(t, 1), 0, "{t:?}");
        assert!(!crate::routes::segment_enters_mountain(p, t), "{t:?}: the exec guard would refuse the click");
        // the server's own path there is short (a plain click, no web walking)
        let wps = crate::webwalk::pathfinder::PathFinder::new().move_click(&g.map, 0, p, t);
        let tiles = crate::webwalk::pathfinder::walk_tiles(p, &wps);
        assert_eq!(tiles.last(), Some(&t), "the server walks all the way: {wps:?}");
        assert!(tiles.len() <= 40, "{} tiles to {t:?}", tiles.len());
        println!("escape {p:?} → {t:?}: {} tiles", tiles.len());
        // and no new trap: a fragile woodcutter there (hp 10) gets a trip to a bank under the risk cap (2837,3531, the nearest
        // clear tile, was a pocket: every trip out exposed 483)
        assert_ne!(t, (2837, 3531));
        let caps = crate::webwalk::graph::Caps { fragile: true, hp: 10, combat: 3, ..Default::default() };
        let r = crate::webwalk::render::Search::new(g).render(g, (0, t.0, t.1), &crate::webwalk::render::Goal::near(0, 2947, 3367, 3), &caps, &Default::default());
        assert!(r.is_ok(), "from {t:?}: {:?}", r.err());
        assert_eq!(super::escape_tile((2950, 3300), 1, 40), None, "clear: stay");
    }

    /// the hop that put them there: from a clear tile by the mountain's north trees, a click on a calm tree north of the band
    /// walks the reach-22 band (2848,3528); one beside us does not
    #[test]
    fn a_calm_tree_behind_the_band_is_an_exposed_walk() {
        use crate::webwalk::pathfinder::Target;
        let Some(g) = crate::webwalk::graph() else { eprintln!("SKIPPED: no webwalk collision.bin"); return };
        let from = (2872, 3524);
        assert_eq!(super::spawns_near(from, 0), 0);
        let exposed: Vec<(i32, i32)> = [(2860, 3533), (2852, 3531), (2849, 3534), (2866, 3540), (2871, 3535)].into_iter()
            .filter(|&(x, z)| super::walk_exposed_on(&g.map, from, Target::tile(x, z))).collect();
        println!("exposed from {from:?}: {exposed:?}");
        assert!(!exposed.is_empty(), "some tree north of the band is reached through it");
        assert!(!super::walk_exposed_on(&g.map, from, Target::tile(2871, 3525)), "the tree beside us");
        assert!(!super::walk_exposed((2848, 3528), Target::tile(2871, 3525)), "a bot inside the reach is leaving: never exposed");
    }

    use super::*;
    fn at(x: i32, z: i32) -> World { let mut w = World::default(); w.me.pos = Some((x, z, 0)); w }
    fn with_fare(x: i32, z: i32) -> World { let mut w = at(x, z); w.inv.slots = vec![Some((crate::ids::COINS, 100))]; w }
    /// with the fare, Falador ↔ Ardougne goes by boat (Port Sarim → Karamja → Brimhaven → Ardougne), never over the mountain
    #[test]
    fn boats_reach_ardougne() {
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/");
        let Ok(mut rt) = crate::routes::load(&format!("{d}routes.json")) else { return };
        rt.extend(crate::routes::load(&format!("{d}fleet-routes.json")).unwrap());
        if boats().is_empty() { return; }
        for (from, to, what) in [((2946, 3370), (2595, 3234), "qm → iron zoo"), ((2655, 3284), (2946, 3370), "ardougne bank → qm"), ((3222, 3222), (2629, 3144), "spawn → fight arena iron")] {
            let tr = plan_trip(&rt, &with_fare(from.0, from.1), to, 3);
            println!("{what}: risk {:?} cost {:?} {:?}", tr.as_ref().map(|t| t.risk), tr.as_ref().map(|t| t.cost), tr.as_ref().map(|t| tiles(&rt, &t.actions)));
            let t = tr.unwrap_or_else(|| panic!("{what}: no chain with the fare"));
            assert!(t.actions.iter().any(|a| matches!(a, Action::Dialog { .. })), "{what}: no boat");
            assert!(plan_trip(&rt, &at(from.0, from.1), to, 3).is_none(), "{what}: a chain without the fare (over the mountain?)");
        }
    }
    fn tiles(rt: &HashMap<String, Route>, v: &[Action]) -> Vec<String> {
        v.iter().map(|a| match a { Action::Route(r) => format!("{r} ({}→{:?})", rt[r].steps.len(), rt[r].target), a => a.label() }).collect()
    }
    #[test]
    fn plans_on_real_routes() {
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/");
        let Ok(mut rt) = crate::routes::load(&format!("{d}routes.json")) else { return };
        rt.extend(crate::routes::load(&format!("{d}fleet-routes.json")).unwrap());
        for (from, to, what) in [((3095, 3336), (2843, 3432), "draynor manor → catherby"), ((3276, 3449), (2991, 3168), "varrock → rimmington fish"),
                                 ((3222, 3222), (3307, 3432), "spawn → oak dig site"), ((2843, 3432), (3092, 3243), "catherby → draynor bank"),
                                 ((3222, 3222), (2991, 3168), "spawn → rimmington fish"), ((3222, 3222), (3095, 3336), "spawn → draynor manor wc"), ((3095, 3336), (3231, 3205), "draynor manor → bob"),
                                 ((2655, 3284), (2946, 3370), "ardougne bank → qm (catherby-hauler)"), ((2613, 3098), (2946, 3370), "yanille bank → qm (catherby-hauler)"),
                                 ((2946, 3370), (2595, 3234), "qm → iron zoo (catherby-digger)"), ((3252, 3420), (2946, 3370), "varrock e bank → qm"),
                                 ((3011, 3355), (2946, 3370), "falador e bank → qm")] {
            let t = Instant::now();
            let tr = plan_trip(&rt, &at(from.0, from.1), to, 3);
            let p = tr.as_ref().map(|t| t.actions.clone());
            println!("{what}: risk {:?} cost {:?} {:?} in {:?}", tr.as_ref().map(|t| t.risk), tr.as_ref().map(|t| t.cost), p.as_ref().map(|v| tiles(&rt, v)), t.elapsed());
            if what.contains("catherby") { if what.starts_with("draynor") { assert!(p.is_none(), "{what}: crosses White Wolf Mountain"); } continue; }
            assert!(p.is_some(), "{what}: no chain");
        }
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, GRAPH);
    crate::held!(v, FAILS);
    crate::held!(v, DEATHS);
}
