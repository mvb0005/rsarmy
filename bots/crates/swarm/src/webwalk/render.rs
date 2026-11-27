//! The renderer: from a tile to a goal over the whole map, in ticks.
//!
//! Dijkstra over every tile (all levels, underground included) with three edge kinds:
//! - steps (the engine's canTravel, doors closed), plus door steps: blocked shut, open once the door is opened in
//!   place (+ the op's tick);
//! - transports from their approach tiles (stairs, ladders, trapdoors, walk-through doors, boats), when the bot meets
//!   the requirements and, cumulatively along the path, can pay the fares;
//! - teleports usable anywhere (spells, jewelry), from the start tile only (teleporting later never beats teleporting
//!   now).
//! Costs are in milliticks: a step is `STEP_MT` (a run/walk blend; the ETA simulates energy exactly), transports
//! their script ticks, consumables `COIN_MT` per coin of store value, and `DANGER_MT` per unit of danger in reach of a
//! tile (nav.rs risk: a trip over `MAX_RISK` is refused). A fragile bot's unit is one hostile spawn; a sturdy bot's is
//! ⌊16·maxhit/hp⌋ per spawn that attacks it (graph.rs `Danger::view`).
//!
//! The tile path is then cut into legs the server walks exactly: each leg is one move click, certified with the
//! server's own BFS (pathfinder.rs) to reach its end in the same number of steps, ≤ 25 turn points.
use serde::{Deserialize, Serialize};

use super::graph::{Act, AllOpen, Caps, Graph, Open};
use super::pathfinder::{can_travel, reached, walk_tiles, PathFinder, Target};

/// bump when the meaning of a render changes (arrival rule, costs): the cache drops renders of other versions
pub const RENDER_VERSION: u32 = 15; // 15: a no-go box on the third Karamja jungle-spider nest (2838-2859, 3048-3069), north of the nature landing; 14: a fragile bot weighs each spawn by its max hit against the bot's hitpoints (overlapping throwers add up: the Trollheim plateau, the Karamja jungle nests); 13: a leg's server walk may not cross more hostile reach than the planned tiles (equal-length BFS paths ran through the Dark Wizards' Tower); 12: walls and reach from the npc data (danger-npcs.json wall flag: + the Mort Myre nasty trees; danger.json reach counts a caster's attackrange); 11: no step onto a tile walled by a stationary npc (the Karamja fly traps); 10: close a just-opened door behind you when its open variant walls off the way on (flush_to); 5: legs round a just-opened door (round_door); 6: no-go boxes can be left; 7: level-relative danger for sturdy bots (Danger::view); 8: a last leg the open door blocks ends on another goal tile (end_round_door); 9: the goal's own no-go box doesn't block (View::box_of)
/// round_door: how far past a blocked step to look, and how many extra steps the server may take going round
const ROUND_AHEAD: usize = 8;
/// refused steps one render searches round before it gives up
const MAX_BANNED: usize = 3;
const ROUND_EXTRA: usize = 6;
pub const STEP_MT: u32 = 750;
pub const DOOR_MT: u32 = 1000;
pub const COIN_MT: u32 = 1000;
/// one step per hostile spawn in reach, as nav.rs priced exposure (cost = tiles + risk)
pub const DANGER_MT: u32 = 750;
pub const MAX_RISK: i32 = 330;
/// path tiles per move click (the server's box is ±64; ≤ 25 turn points is checked per leg)
pub const MAX_LEG: usize = 60;
/// stop searching past this many milliticks (~67 minutes of travel)
const MAX_COST: u32 = 2_400_000;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Goal {
    /// any tile within `r` (Chebyshev) of (x, z) on `level`
    Near { level: u8, x: i32, z: i32, r: i32 },
    /// a tile from which a loc of this shape can be operated (the engine's reached(): forceapproach-aware)
    Loc { level: u8, x: i32, z: i32, w: i32, h: i32, angle: i32, shape: i32, block_access: i32 },
    /// whichever of these is nearest by path (one search: the nearest bank, the nearest range)
    Any(Vec<Goal>),
}
impl Goal {
    pub fn near(level: u8, x: i32, z: i32, r: i32) -> Self { Goal::Near { level, x, z, r } }
    pub fn center(&self) -> (u8, i32, i32) {
        match self { Goal::Near { level, x, z, .. } | Goal::Loc { level, x, z, .. } => (*level, *x, *z), Goal::Any(v) => v.first().map(|g| g.center()).unwrap_or((0, 0, 0)) }
    }
    /// Within `r` WALKING steps of the centre (doors closed), not Chebyshev: a tile 3 away behind a shut door isn't
    /// there. The centre may be a loc (a bank booth): the walk starts from the standable tiles next to it.
    #[inline]
    pub fn reached(&self, g: &Graph, level: u8, x: i32, z: i32) -> bool {
        if let Goal::Any(v) = self { return v.iter().any(|goal| goal.reached(g, level, x, z)); }
        match *self {
            Goal::Near { level: l, x: gx, z: gz, r } => level == l && (x - gx).abs().max((z - gz).abs()) <= r && within_walk(g, l, (gx, gz), (x, z), r),
            Goal::Loc { level: l, x: gx, z: gz, w, h, angle, shape, block_access } => level == l && reached(&g.map, level, x, z, gx, gz, w, h, angle, shape, block_access),
            Goal::Any(_) => false,
        }
    }
    pub fn key(&self) -> String {
        match self {
            Goal::Near { level, x, z, r } => format!("{level},{x},{z}~{r}"),
            Goal::Loc { level, x, z, w, h, angle, shape, block_access } => format!("loc{level},{x},{z},{w}x{h},a{angle},s{shape},b{block_access}"),
            Goal::Any(v) => format!("any[{}]", v.iter().map(|g| g.key()).collect::<Vec<_>>().join(";")),
        }
    }
}

/// One thing the bot does. A trip is a list of these; `sched` turns them into a tick timeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Step {
    /// one move click: the server walks `tiles` steps from where the previous step left us to `to` (certified)
    Walk { level: u8, to: (i32, i32), tiles: u16 },
    /// op1 the door (it opens in place for 500 ticks); the next Walk passes it
    Door { id: u16, x: i32, z: i32, level: u8 },
    /// op a loc from the approach tile we stand on (stairs, ladders, trapdoors, walk-through doors) → `land`
    Loc { id: u16, x: i32, z: i32, op: u8, land: (u8, i32, i32), ticks: u16, name: String, #[serde(default)] use_obj: Option<u16>, #[serde(default)] pre: Option<u16> },
    /// talk to the sailor, the choices pay the fare and sail, the plank gets us off the deck → `land`
    Boat { npc: u16, choices: Vec<String>, deck: (u8, i32, i32), plank: (u16, i32, i32), land: (u8, i32, i32), ticks: u16, coins: u32, name: String },
    /// cast a teleport (one IF_BUTTON) → within `radius` of `land`
    Spell { button: u16, land: (u8, i32, i32), radius: i32, ticks: u16, name: String },
    /// rub a carried item (opheld `op`) and pick the place → within `radius` of `land`
    Item { objs: Vec<u16>, op: u8, choices: Vec<String>, land: (u8, i32, i32), radius: i32, ticks: u16, name: String },
}
impl Step {
    /// where this step leaves the bot (Door: unchanged)
    pub fn end(&self) -> Option<(u8, i32, i32)> {
        match self {
            Step::Walk { level, to, .. } => Some((*level, to.0, to.1)),
            Step::Door { .. } => None,
            Step::Loc { land, .. } | Step::Boat { land, .. } | Step::Spell { land, .. } | Step::Item { land, .. } => Some(*land),
        }
    }
    pub fn label(&self) -> String {
        match self {
            Step::Walk { to, tiles, .. } => format!("walk {tiles} → {},{}", to.0, to.1),
            Step::Door { id, x, z, .. } => format!("door {id} at {x},{z}"),
            Step::Loc { name, land, .. } => format!("{name} → {},{},{}", land.1, land.2, land.0),
            Step::Boat { name, .. } => format!("boat {name}"),
            Step::Spell { name, .. } | Step::Item { name, .. } => name.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Render {
    pub from: (u8, i32, i32),
    pub goal: Goal,
    pub steps: Vec<Step>,
    /// tiles walked, doors opened, the search cost (milliticks), danger exposure, coins spent (fares + consumables)
    pub tiles: u32,
    pub doors: u32,
    pub cost: u32,
    pub risk: i32,
    pub coins: u32,
    /// render time (ms), graph version
    pub ms: u32,
    pub version: String,
}
impl Render {
    /// the polyline for painting: start, then every step end (levels change across transports)
    pub fn poly(&self) -> Vec<(u8, i32, i32)> {
        let mut v = vec![self.from];
        for s in &self.steps { if let Some(e) = s.end() { v.push(e); } }
        v
    }
}

/// Dynamic layers the renderer must respect (learned: deaths, failures). Cheap to clone per request.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Avoid {
    /// tiles (level 0) within `DEATH_R` of `DEATHS_BLOCK` recent deaths: no-go
    pub deaths: Vec<(i32, i32)>,
    /// transport ids that failed repeatedly
    pub transports: Vec<String>,
}
pub const DEATH_R: i32 = 4;
pub const DEATHS_BLOCK: usize = 2;
impl Avoid {
    #[inline]
    fn dead(&self, level: u8, x: i32, z: i32) -> bool {
        level == 0 && self.deaths.len() >= DEATHS_BLOCK && self.deaths.iter().filter(|(dx, dz)| (dx - x).abs().max((dz - z).abs()) <= DEATH_R).count() >= DEATHS_BLOCK
    }
}

const VIA_WALK: u32 = 0;
const VIA_DOOR: u32 = 0x8000_0000;
const VIA_TRANSPORT: u32 = 0x4000_0000;
const VIA_TELEPORT: u32 = 0x2000_0000;
const DIRS: [(i32, i32); 8] = [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1)];

/// A render worker's search state: dense arrays over every node, reused across renders (generation-stamped).
pub struct Search {
    dist: Vec<u32>, prev: Vec<u32>, gen: Vec<u16>, spent: Vec<u16>, via: std::collections::HashMap<u32, u32>, cur: u16, pf: PathFinder,
    /// walking steps (level, from, to) the leg certification refused in this render: the search avoids them on its retry
    banned: Vec<(u8, (i32, i32), (i32, i32))>,
    /// the step the last certification refused
    refused: Option<(u8, (i32, i32), (i32, i32))>,
    /// the danger view of the render being built (legs are certified against it)
    dv: Option<std::sync::Arc<super::graph::View>>,
}

impl Search {
    pub fn new(g: &Graph) -> Self {
        let n = g.map.nodes();
        Search { dist: vec![0; n], prev: vec![0; n], gen: vec![0; n], spent: vec![0; n], via: Default::default(), cur: 0, pf: PathFinder::new(), banned: vec![], refused: None, dv: None }
    }
    #[inline]
    fn d(&self, n: u32) -> u32 { if self.gen[n as usize] == self.cur { self.dist[n as usize] } else { u32::MAX } }

    /// Render a trip, or say why there is none. A fragile bot's trip must stay under `MAX_RISK`: when the cheapest
    /// path is too exposed, search again with danger weighted 4× and 16× (a safer, longer way: the boats instead of
    /// White Wolf Mountain) before giving up.
    pub fn render(&mut self, g: &Graph, from: (u8, i32, i32), goal: &Goal, caps: &Caps, avoid: &Avoid) -> Result<Render, String> {
        // a start inside a loc (a site centre, a stale position): the nearest tile a player can stand on
        let from = if g.map.standable(from.1, from.2, from.0) { from } else { standable_near(g, from, 3).ok_or_else(|| format!("start {from:?}: no standable tile within 3"))? };
        let mut unsafe_path: Option<String> = None;
        // the danger layer as this bot sees it (fragile: every spawn and box; sturdy: the monsters that can hurt it)
        let dv = g.danger.view(caps);
        self.banned.clear();
        for mult in [1, 4, 16] {
            // a step the server can't take (the leg certification refused it): search again without it, a few times,
            // instead of failing the same way on every retry (Rex Steel relogged 408 times on one, 2026-11-21)
            let mut once = self.render_once(g, from, goal, caps, avoid, mult);
            while once.is_err() && self.banned.len() < MAX_BANNED {
                let Some(bad) = self.refused.take() else { break };
                self.banned.push(bad);
                once = self.render_once(g, from, goal, caps, avoid, mult).map_err(|e| format!("{e} (after refusing {:?})", self.banned));
            }
            match once {
                Ok(r) if dv.empty || caps.fast || r.risk <= caps.risk_budget() || std::env::var("WEBWALK_NOCAP").is_ok() => return Ok(r),
                Ok(r) => unsafe_path = Some(format!("no safe path to {}: the shortest is exposed {} > {} (danger weight {mult}x)", goal.key(), r.risk, caps.risk_budget())),
                // a heavier danger weight can push the only path past MAX_COST: the unsafe one is the real answer
                Err(e) => return Err(unsafe_path.unwrap_or(e)),
            }
            if dv.empty || caps.fast { break; }
        }
        Err(unsafe_path.unwrap_or_default())
    }

    fn render_once(&mut self, g: &Graph, from: (u8, i32, i32), goal: &Goal, caps: &Caps, avoid: &Avoid, mult: u32) -> Result<Render, String> {
        let t0 = std::time::Instant::now();
        self.refused = None;
        let dv = g.danger.view(caps);
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 { self.gen.fill(0); self.cur = 1; }
        self.via.clear();
        let start = g.map.node(from.1, from.2, from.0).ok_or_else(|| format!("start {from:?} is off the map"))?;
        let mut heap = std::collections::BinaryHeap::new();
        let set = |s: &mut Self, n: u32, d: u32, p: u32, via: u32, spent: u16| {
            s.gen[n as usize] = s.cur; s.dist[n as usize] = d; s.prev[n as usize] = p; s.spent[n as usize] = spent;
            if via == VIA_WALK { s.via.remove(&n); } else { s.via.insert(n, via); }
        };
        set(self, start, 0, start, VIA_WALK, 0);
        heap.push(std::cmp::Reverse((0u32, start)));
        // teleports from the start tile only
        for &k in &g.anywhere {
            let t = &g.transports[k as usize];
            if !caps.meets(&t.req) || avoid.transports.contains(&t.id) { continue; }
            let to = t.edges[0].to;
            let Some(land) = standable_near(g, to, t.radius) else { continue };
            let Some(n) = g.map.node(land.1, land.2, land.0) else { continue };
            let c = t.ticks * 1000 + g.spend(t) * COIN_MT;
            if c < self.d(n) { set(self, n, c, start, VIA_TELEPORT | k, 0); heap.push(std::cmp::Reverse((c, n))); }
        }
        let mut found = None;
        let mut popped = 0u32;
        let area = goal_tiles(g, goal);
        // the goal's own box doesn't block (graph.rs View::box_of)
        let gbox = { let (gl, gx, gz) = goal.center(); dv.box_of(gl, gx, gz) };
        while let Some(std::cmp::Reverse((d, u))) = heap.pop() {
            if d > self.d(u) { continue; }
            popped += 1;
            let (l, x, z) = g.map.node_pos(u);
            if match &area { Some(a) => a.contains(&(l, x, z)), None => goal.reached(g, l, x, z) } { found = Some(u); break; }
            if d > MAX_COST { break; }
            let spent_u = self.spent[u as usize];
            // a no-go box keeps routes out, but a bot already inside one (an imp hunter chasing a teleporting imp
            // into the 2990-3027,3260-3297 box: Ula Steel "no path … 1 tiles searched", 2026-11-18) must walk out:
            // only stepping *into* a box from outside is refused
            let in_box = dv.no_go_but(l, x, z, gbox);
            for (dx, dz) in DIRS {
                let (nx, nz) = (x + dx, z + dz);
                if avoid.dead(l, nx, nz) || g.danger.wall(l, nx, nz) || (!in_box && dv.no_go_but(l, nx, nz, gbox)) { continue; }
                let Some(v) = g.map.node(nx, nz, l) else { continue };
                if !self.banned.is_empty() && self.banned.iter().any(|b| *b == (l, (x, z), (nx, nz))) { continue; }
                let mut c = STEP_MT;
                let mut via = VIA_WALK;
                if !can_travel(&g.map, l, x, z, dx, dz, 0) {
                    let near_door = g.has_door_bits(l, nx, nz) || g.has_door_bits(l, x, z) || (dx != 0 && dz != 0 && (g.has_door_bits(l, x + dx, z) || g.has_door_bits(l, x, z + dz)));
                    if !near_door || !can_travel(&AllOpen { g }, l, x, z, dx, dz, 0) { continue; }
                    // diagonal through a door gap: take the straight steps instead (the door op approaches straight on)
                    if dx != 0 && dz != 0 { continue; }
                    // the door whose own bits block this step
                    let Some(door) = g.doors_near(l, &[(nx, nz), (x, z)]).into_iter().find(|d| can_travel(&Open { g, doors: &[*d] }, l, x, z, dx, dz, 0)) else { continue };
                    // never wait for a door on the tile its open variant takes (another bot may have opened it: a
                    // diagonal door then blocks that tile, the Wizards' Tower ladder room, 2026-11-17)
                    if g.blocked_when_open(door, l, x, z) { continue; }
                    c += DOOR_MT;
                    via = VIA_DOOR | door;
                }
                if !caps.fast { c += dv.spawns(l, nx, nz) as u32 * DANGER_MT * mult; }
                let nd = d + c;
                if nd < self.d(v) { set(self, v, nd, u, via, spent_u); heap.push(std::cmp::Reverse((nd, v))); }
            }
            for &(k, e) in g.transports_from(l, x, z) {
                let t = &g.transports[k as usize];
                if !caps.meets(&t.req) || avoid.transports.contains(&t.id) { continue; }
                if spent_u as u32 + t.coins > caps.coins { continue; }
                let to = t.edges[e as usize].to;
                let Some(v) = g.map.node(to.1, to.2, to.0) else { continue };
                if dv.no_go_but(to.0, to.1, to.2, gbox) || g.danger.wall(to.0, to.1, to.2) { continue; }
                let nd = d + t.ticks * 1000 + g.spend(t) * COIN_MT;
                if nd < self.d(v) { set(self, v, nd, u, VIA_TRANSPORT | (k << 8) | (e & 0xff), spent_u + t.coins as u16); heap.push(std::cmp::Reverse((nd, v))); }
            }
        }
        let Some(end) = found else {
            return Err(format!("no path from {from:?} to {} ({popped} tiles searched, {} ms)", goal.key(), t0.elapsed().as_millis()));
        };
        // the node sequence, start → goal, with how each node was reached
        let mut seq = vec![];
        let mut n = end;
        loop {
            seq.push((n, if n == start { VIA_WALK } else { self.via.get(&n).copied().unwrap_or(VIA_WALK) }));
            if n == start { break; }
            n = self.prev[n as usize];
        }
        seq.reverse();
        let cost = self.d(end);
        let mut r = self.build(g, from, goal, &seq, caps)?;
        r.cost = cost;
        r.ms = t0.elapsed().as_millis() as u32;
        Ok(r)
    }

    fn build(&mut self, g: &Graph, from: (u8, i32, i32), goal: &Goal, seq: &[(u32, u32)], caps: &Caps) -> Result<Render, String> {
        let mut steps = vec![];
        let dv = g.danger.view(caps);
        self.dv = Some(dv.clone());
        let (mut tiles, mut doors, mut risk, mut coins) = (0u32, 0u32, 0i32, 0u32);
        let mut level = from.0;
        let mut run: Vec<(i32, i32)> = vec![(from.1, from.2)];
        let mut open: Vec<u32> = vec![];
        for w in seq.windows(2) {
            let (n, via) = (w[1].0, w[1].1);
            let (l, x, z) = g.map.node_pos(n);
            if via & VIA_DOOR != 0 {
                let d = via & !VIA_DOOR;
                self.flush(g, level, &run, &open, &mut steps)?;
                let door = &g.doors[d as usize];
                steps.push(Step::Door { id: door.id, x: door.x, z: door.z, level: door.level });
                doors += 1;
                run = vec![*run.last().unwrap(), (x, z)];
                open = vec![d];
            } else if via & VIA_TRANSPORT != 0 || via & VIA_TELEPORT != 0 {
                let (k, e) = if via & VIA_TELEPORT != 0 { (via & !VIA_TELEPORT, 0) } else { ((via & !VIA_TRANSPORT) >> 8, via & 0xff) };
                let t = &g.transports[k as usize];
                self.flush(g, level, &run, &open, &mut steps)?;
                let land = (l, x, z);
                let ticks = t.ticks as u16;
                coins += g.spend(t);
                steps.push(match &t.act {
                    Act::Loc { id, x: lx, z: lz, op, use_obj, pre } => Step::Loc { id: *id, x: *lx, z: *lz, op: *op, land, ticks, name: t.name.clone(), use_obj: *use_obj, pre: *pre },
                    Act::Boat { npc, choices, deck, plank } => Step::Boat { npc: *npc, choices: choices.clone(), deck: *deck, plank: *plank, land, ticks, coins: t.coins, name: t.name.clone() },
                    Act::Spell { button } => Step::Spell { button: *button, land: t.edges[e as usize].to, radius: t.radius, ticks, name: t.name.clone() },
                    Act::Item { objs, op, choices } => Step::Item { objs: objs.clone(), op: *op, choices: choices.clone(), land: t.edges[e as usize].to, radius: t.radius, ticks, name: t.name.clone() },
                });
                level = l;
                run = vec![(x, z)];
                open = vec![];
            } else {
                run.push((x, z));
                tiles += 1;
                risk += dv.spawns(l, x, z) as i32;
            }
        }
        self.flush_to(g, level, &run, &open, &mut steps, Some(goal))?;
        Ok(Render { from, goal: goal.clone(), steps, tiles, doors, cost: 0, risk, coins, ms: 0, version: g.version.clone() })
    }

    /// After a door: the first planned tile past `run[i]` (up to `ROUND_AHEAD` tiles on) that the server reaches with the
    /// door open in at most `ROUND_EXTRA` steps more than planned → (its index, the server's steps).
    fn round_door(&mut self, g: &Graph, level: u8, run: &[(i32, i32)], i: usize, open: &[u32]) -> Option<(usize, usize)> {
        for k in (i + 2)..=(i + ROUND_AHEAD).min(run.len() - 1) {
            let wps = self.pf.find_path(&Open { g, doors: open }, level, run[i], Target::tile(run[k].0, run[k].1), false, 25);
            let walked = walk_tiles(run[i], &wps).len();
            if wps.last() == Some(&run[k]) && walked <= (k - i) + ROUND_EXTRA { return Some((k, walked)); }
        }
        None
    }

    /// Cut a walking run into move clicks the server walks exactly (its own BFS from each leg start reaches the leg
    /// end in the same number of steps, ≤ 25 turn points), with `open` doors open.
    fn flush(&mut self, g: &Graph, level: u8, run: &[(i32, i32)], open: &[u32], steps: &mut Vec<Step>) -> Result<(), String> {
        self.flush_to(g, level, run, open, steps, None)
    }

    /// The trip's last run just past a door ends on a goal tile the door's open variant cuts off (Pirate's Treasure's
    /// spade, Falador park shed, 2026-11-18: door 1530 at 2982,3371 swings onto 2982,3370's west edge, and the search
    /// picked 2981,3370 north of the table). Another goal tile the server reaches from `run[i]` with the door open, in
    /// at most `ROUND_EXTRA` + 1 steps (here 2982,3369, one south) → (that tile, the server's steps).
    fn end_round_door(&mut self, g: &Graph, level: u8, at: (i32, i32), open: &[u32], goal: &Goal) -> Option<((i32, i32), usize)> {
        let r = ROUND_EXTRA as i32 + 1;
        let mut best: Option<((i32, i32), usize)> = None;
        for x in at.0 - r..=at.0 + r {
            for z in at.1 - r..=at.1 + r {
                if (x, z) == at || !goal.reached(g, level, x, z) { continue; }
                let wps = self.pf.find_path(&Open { g, doors: open }, level, at, Target::tile(x, z), false, 25);
                let walked = walk_tiles(at, &wps).len();
                if wps.last() == Some(&(x, z)) && walked <= r as usize && best.is_none_or(|(_, b)| walked < b) { best = Some(((x, z), walked)); }
            }
        }
        best
    }

    /// The server's own walk for the leg crosses no more hostile reach than the planned tiles: its BFS picks among
    /// equal-length paths by its own order, and one ran through the Dark Wizards' Tower while the plan went round it
    /// (Pip Chandl, 2026-11-23, the 7th death there).
    fn no_riskier(&self, level: u8, run: &[(i32, i32)], i: usize, j: usize, wps: &[(i32, i32)]) -> bool {
        let Some(dv) = &self.dv else { return true };
        if dv.empty || j == i + 1 { return true; }
        let planned: u32 = run[i + 1..=j].iter().map(|t| dv.spawns(level, t.0, t.1) as u32).sum();
        let walked: u32 = walk_tiles(run[i], wps).iter().map(|t| dv.spawns(level, t.0, t.1) as u32).sum();
        walked <= planned
    }

    fn flush_to(&mut self, g: &Graph, level: u8, run: &[(i32, i32)], open: &[u32], steps: &mut Vec<Step>, goal: Option<&Goal>) -> Result<(), String> {
        let mut open = open;
        let mut i = 0;
        'legs: while i + 1 < run.len() {
            let mut j = (i + MAX_LEG).min(run.len() - 1);
            // just past a door, its open variant can block a step the search took (it plans with doors closed): the
            // server goes round, so legs there may run up to 2 steps longer; the ETA counts the server's steps
            let slack = if open.is_empty() { 0 } else { 2 };
            let tiles;
            loop {
                let want = j - i;
                let wps = if open.is_empty() { self.pf.find_path(&g.map, level, run[i], Target::tile(run[j].0, run[j].1), false, 25) }
                    else { self.pf.find_path(&Open { g, doors: open }, level, run[i], Target::tile(run[j].0, run[j].1), false, 25) };
                let walked = walk_tiles(run[i], &wps).len();
                if wps.last() == Some(&run[j]) && walked >= want && walked <= want + slack && self.no_riskier(level, run, i, j, &wps) { tiles = walked; break; }
                if j == i + 1 {
                    // just through a door whose open variant blocks the very next planned step (Hetty's house: door
                    // 1530 at 2965,3206 swings onto 2964,3206's north edge, 2026-11-18): the search planned it closed.
                    // A later tile the server reaches round the door, within a few extra steps, is the leg instead.
                    if let Some((k, t)) = (!open.is_empty()).then(|| self.round_door(g, level, run, i, open)).flatten() { j = k; tiles = t; break; }
                    if let (Some(goal), false, true) = (goal, open.is_empty(), j == run.len() - 1) {
                        if let Some((end, t)) = self.end_round_door(g, level, run[i], open, goal) {
                            steps.push(Step::Walk { level, to: end, tiles: t as u16 });
                            return Ok(());
                        }
                    }
                    // past the door, its open variant walls off the only way on (Mourner HQ: door 1530 at
                    // 2546,3325 swings onto the south edge of 2547,3325, a one-tile vestibule; Rex Steel relogged
                    // 408 times, 2026-11-21): close it behind you, then walk on as the search planned (doors closed)
                    if i >= 1 && !open.is_empty() {
                        if let Some((id, ox, oz)) = open.iter().find_map(|&d| g.doors[d as usize].open)
                            .filter(|_| can_travel(&g.map, level, run[i].0, run[i].1, run[i + 1].0 - run[i].0, run[i + 1].1 - run[i].1, 0)) {
                            steps.push(Step::Door { id, x: ox, z: oz, level });
                            open = &[];
                            continue 'legs;
                        }
                    }
                    self.refused = Some((level, run[i], run[j]));
                    return Err(format!("leg {:?} → {:?} on level {level}: the server can't take that step", run[i], run[j]));
                }
                j -= 1;
            }
            steps.push(Step::Walk { level, to: run[j], tiles: tiles as u16 });
            i = j;
        }
        Ok(())
    }
}

/// The tiles that count as "arrived within `r` of `c`" (see below). 2026-11-17: "largest area" sent cooks beside the
/// Rimmington range out of the room (the yard outside its east wall is bigger): 1,722 re-plans in minutes.
pub fn arrival_area(g: &Graph, level: u8, c: (i32, i32), r: i32) -> std::collections::HashSet<(i32, i32)> {
    // every walkable area (doors closed) among the standable tiles within r of the centre
    let mut comps: Vec<std::collections::HashSet<(i32, i32)>> = vec![];
    let mut seen: std::collections::HashSet<(i32, i32)> = Default::default();
    for x in c.0 - r..=c.0 + r {
        for z in c.1 - r..=c.1 + r {
            if seen.contains(&(x, z)) || !g.map.standable(x, z, level) { continue; }
            let mut comp = std::collections::HashSet::from([(x, z)]);
            seen.insert((x, z));
            let mut q = std::collections::VecDeque::from([(x, z)]);
            while let Some(t) = q.pop_front() {
                for (dx, dz) in DIRS {
                    let n = (t.0 + dx, t.1 + dz);
                    if (n.0 - c.0).abs().max((n.1 - c.1).abs()) > r || seen.contains(&n) { continue; }
                    if can_travel(&g.map, level, t.0, t.1, dx, dz, 0) { seen.insert(n); comp.insert(n); q.push_back(n); }
                }
            }
            comps.push(comp);
        }
    }
    // the areas that touch the centre (hold it, or a tile next to it): the cooks' range room, both sides of a bank
    // counter, Juliet's room (not the corridor outside her shut door). A tiny enclosed pocket that alone touches it (a
    // willow site centre between trees and the river) doesn't count: then any area within r.
    let touching: Vec<&std::collections::HashSet<(i32, i32)>> = comps.iter().filter(|a| a.iter().any(|t| (t.0 - c.0).abs().max((t.1 - c.1).abs()) <= 1)).collect();
    let n: usize = touching.iter().map(|a| a.len()).sum();
    let pick: Vec<&std::collections::HashSet<(i32, i32)>> = if n > 4 { touching } else { comps.iter().collect() };
    pick.into_iter().flatten().copied().collect()
}

/// Has a bot at `p` arrived within `r` of `c` (on `level`)? See `arrival_area`.
pub fn within_walk(g: &Graph, level: u8, c: (i32, i32), p: (i32, i32), r: i32) -> bool {
    if (p.0 - c.0).abs().max((p.1 - c.1).abs()) > r { return false; }
    p == c || arrival_area(g, level, c, r).contains(&p)
}

/// Every arrival tile of a goal made of Near goals (None: it has a loc goal, checked with reached() per tile)
fn goal_tiles(g: &Graph, goal: &Goal) -> Option<std::collections::HashSet<(u8, i32, i32)>> {
    match goal {
        Goal::Near { level, x, z, r } => Some(arrival_area(g, *level, (*x, *z), *r).into_iter().map(|(x, z)| (*level, x, z)).collect()),
        Goal::Any(v) => { let mut s = std::collections::HashSet::new(); for sub in v { s.extend(goal_tiles(g, sub)?); } Some(s) }
        Goal::Loc { .. } => None,
    }
}

/// `to` if a player can stand there, else the nearest standable tile within `r` (teleports land via map_findsquare)
fn standable_near(g: &Graph, to: (u8, i32, i32), r: i32) -> Option<(u8, i32, i32)> {
    if g.map.standable(to.1, to.2, to.0) { return Some(to); }
    for d in 1..=r.max(1) {
        for dx in -d..=d { for dz in -d..=d {
            if dx.abs().max(dz.abs()) == d && g.map.standable(to.1 + dx, to.2 + dz, to.0) { return Some((to.0, to.1 + dx, to.2 + dz)); }
        } }
    }
    None
}

/// Is this step (closed doors) possible? (re-exported for callers that validate a cached render's first leg)
pub fn step_ok(g: &Graph, level: u8, x: i32, z: i32, dx: i32, dz: i32) -> bool { can_travel(&g.map, level, x, z, dx, dz, 0) }
