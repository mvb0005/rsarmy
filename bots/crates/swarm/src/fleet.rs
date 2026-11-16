//! The fleet (docs/CURRICULUM.md): bots levelling across the board, spread wide over many small work sites.
//! Separate from the RC army (own accounts, roster, status and control files; binary `fleet`).
//!
//! Doric's Quest is the first quest. It needs 6 clay, 4 copper ore and 2 iron ore (Mining 15), so a **Quartermaster**
//! stands at the Falador west bank holding bank notes of all three, fed by **Gatherers** who mine at Rimmington,
//! note their ore at that bank and trade it over. Each **Quester** takes a kit (notes), un-notes it at the bank, and
//! talks to Doric twice (start, then hand over). Then it gets an interim job: woodcutting, mining or fishing,
//! dealt round-robin over the sites in bots/data/fleet-sites.json so no area gets dense.
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::routes::{Route, Step};
use crate::world::{Region, World};

pub const PASS: &str = "rsarmy-fleet";
// objs (content pack/obj.pack)
pub const CLAY: u16 = 434;
pub const CERT_CLAY: u16 = 435;
pub const COPPER: u16 = 436;
pub const CERT_COPPER: u16 = 437;
pub const TIN: u16 = 438;
pub const IRON: u16 = 440;
pub const CERT_IRON: u16 = 441;
pub const LOGS: u16 = 1511;
pub const NET: u16 = 303;
pub const AXE: u16 = 1351;
pub const TINDERBOX: u16 = 590;
pub const NPC_DORIC: u16 = 284;
pub const STAT_WOODCUTTING: u8 = 8;
pub const STAT_FISHING: u8 = 10;
/// Doric wants 6 clay, 4 copper ore, 2 iron ore: the kit, as (note, ore, count)
pub const KIT: [(u16, u16, u32); 3] = [(CERT_CLAY, CLAY, 6), (CERT_COPPER, COPPER, 4), (CERT_IRON, IRON, 2)];
/// never dropped or banked by the jobs
pub const KEEP: [u16; 5] = [AXE, NET, BRONZE_PICKAXE, TINDERBOX, COINS];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum FJob { Quartermaster, Gatherer, Quester, Woodcutter, Miner, Fisher }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FMember {
    pub name: String,
    pub job: FJob,
    #[serde(default)] pub site: Option<String>,
    #[serde(default)] pub doric: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Site { pub name: String, pub kind: String, pub center: [i32; 2], #[serde(default)] pub locs: Vec<[i32; 3]>,
    #[serde(default)] pub npc: Option<u16>, #[serde(default)] pub cap: usize }

#[derive(Deserialize, Clone, Debug)]
pub struct Sites { pub spawn: [i32; 2], pub qm_spot: [i32; 2], pub fal_w_booth: [i32; 3], pub doric: [i32; 2], pub gather: Site, pub sites: Vec<Site> }

impl Sites {
    pub fn load(path: &str) -> anyhow::Result<Sites> { Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?) }
    pub fn site(&self, name: &str) -> Option<&Site> { self.sites.iter().find(|s| s.name == name) }
    fn qm(&self) -> (i32, i32) { (self.qm_spot[0], self.qm_spot[1]) }
    fn booth(&self) -> (u16, i32, i32) { (self.fal_w_booth[0] as u16, self.fal_w_booth[1], self.fal_w_booth[2]) }
}

#[derive(Default, Clone, Serialize)]
pub struct Live {
    pub online: bool,
    pub pos: Option<(i32, i32, u8)>,
    pub region: String,
    pub pid: Option<u16>,
    pub state: String,
    pub last_error: String,
    pub fails: u32,
    /// (woodcutting, fishing, mining) levels and xp
    pub levels: (u8, u8, u8),
    pub xp: (u32, u32, u32),
    pub energy: u8,
}

/// The Quartermaster's trade desk: one partner at a time, picked from the queue of bots standing at the desk.
#[derive(Default)]
pub struct Desk { pub queue: VecDeque<String>, pub current: Option<String>, pub picked: Option<Instant>, pub req: Option<(String, Instant)>,
    pub opened: bool, pub stock_before: [u32; 3],
    /// "Accepted trade." seen: book it once the inventory update lands (it can trail the message)
    pub done_at: Option<Instant> }

#[derive(Default)]
pub struct Shared {
    pub roster: Vec<FMember>,
    pub roster_path: String,
    pub live: HashMap<String, Live>,
    pub desk: Desk,
    /// notes the Quartermaster holds: clay, copper, iron
    pub stock: [u32; 3],
    pub kits_given: u64,
    pub ore_in: [u64; 3],
    pub doric_done: u64,
    pub events: VecDeque<String>,
    pub paused: HashSet<String>,
    pub shutdown: bool,
    pub started: u64,
    pub spawn_q: Vec<String>,
}

pub fn epoch() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }

impl Shared {
    pub fn event(&mut self, s: String) {
        let s = format!("{} {s}", hms());
        eprintln!("[fleet] {s}");
        self.events.push_back(s);
        if self.events.len() > 300 { self.events.pop_front(); }
    }
    pub fn save_roster(&self) {
        if let Ok(j) = serde_json::to_vec_pretty(&self.roster) { let tmp = format!("{}.tmp", self.roster_path); if std::fs::write(&tmp, j).is_ok() { let _ = std::fs::rename(&tmp, &self.roster_path); } }
    }
    pub fn member(&self, name: &str) -> Option<&FMember> { self.roster.iter().find(|m| m.name == name) }
    pub fn member_mut(&mut self, name: &str) -> Option<&mut FMember> { self.roster.iter_mut().find(|m| m.name == name) }
    pub fn count(&self, j: FJob) -> usize { self.roster.iter().filter(|m| m.job == j).count() }
    fn qm(&self) -> Option<&FMember> { self.roster.iter().find(|m| m.job == FJob::Quartermaster) }
    /// Quest done: deal an interim job and site. Kinds go round-robin (wc, mine, fish, wc, wc, fish…) by the share
    /// of free capacity, and within a kind the least-loaded site wins, so the fleet spreads wide.
    pub fn assign_interim(&mut self, name: &str, sites: &Sites) { self.assign_job(name, sites); }
    pub fn assign_job(&mut self, name: &str, sites: &Sites) {
        let load = |s: &Shared, site: &str| s.roster.iter().filter(|m| m.site.as_deref() == Some(site)).count();
        let best = sites.sites.iter().filter(|s| load(self, &s.name) < s.cap)
            .min_by_key(|s| (load(self, &s.name) * 1000 / s.cap.max(1), s.name.clone()));
        let Some(site) = best.cloned() else { self.event(format!("{name}: every site is full; staying a quester")); return; };
        let job = match site.kind.as_str() { "wc" => FJob::Woodcutter, "mine" => FJob::Miner, _ => FJob::Fisher };
        if let Some(m) = self.member_mut(name) { m.job = job; m.site = Some(site.name.clone()); }
        let done = self.member(name).is_some_and(|m| m.doric);
        self.event(format!("{name}: {} → {job:?} at {}", if done { "Doric's Quest done" } else { "interim job" }, site.name));
        self.save_roster();
    }
    pub fn status_json(&self) -> serde_json::Value {
        let mut jobs: HashMap<String, usize> = HashMap::new();
        for m in &self.roster { *jobs.entry(format!("{:?}", m.job)).or_default() += 1; }
        let mut sites: HashMap<String, usize> = HashMap::new();
        for m in &self.roster { if let Some(s) = &m.site { *sites.entry(s.clone()).or_default() += 1; } }
        let bots: Vec<serde_json::Value> = self.roster.iter().map(|m| {
            let l = self.live.get(&m.name).cloned().unwrap_or_default();
            serde_json::json!({ "name": m.name, "job": format!("{:?}", m.job), "site": m.site, "doric": m.doric, "online": l.online,
                "state": l.state, "pos": l.pos, "levels": [l.levels.0, l.levels.1, l.levels.2], "xp": [l.xp.0, l.xp.1, l.xp.2],
                "energy": l.energy, "fails": l.fails, "last_error": l.last_error })
        }).collect();
        let online = self.live.values().filter(|l| l.online).count();
        let xp: u64 = self.live.values().map(|l| (l.xp.0 + l.xp.1 + l.xp.2) as u64).sum();
        serde_json::json!({ "at": epoch(), "started": self.started, "online": online, "members": self.roster.len(), "jobs": jobs, "sites": sites,
            "qm": { "stock": { "clay": self.stock[0], "copper": self.stock[1], "iron": self.stock[2] }, "kits_given": self.kits_given,
                    "ore_in": { "clay": self.ore_in[0], "copper": self.ore_in[1], "iron": self.ore_in[2] },
                    "queue": self.desk.queue, "current": self.desk.current },
            "doric_done": self.doric_done, "gather_xp_total": xp, "bots": bots,
            "events": self.events.iter().rev().take(40).collect::<Vec<_>>() })
    }
}

fn hms() -> String { let s = epoch() % 86400; format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) }

/// Names: "<Given> <Trade>" (≤ 12 chars), a separate family from the RC army's mineral founders.
const TRADES: [&str; 24] = ["Smith", "Cooper", "Miller", "Baker", "Mason", "Carter", "Fisher", "Turner", "Tanner", "Potter", "Weaver",
    "Thatch", "Fletch", "Wright", "Sawyer", "Dyer", "Glazer", "Brewer", "Chandl", "Slater", "Forger", "Reeve", "Hewer", "Delver"];
pub fn names() -> Vec<String> {
    let mut v = vec![];
    for round in 0..crate::army::GIVEN.len() {
        for (ti, t) in TRADES.iter().enumerate() {
            let g = crate::army::GIVEN[(round + ti * 11) % crate::army::GIVEN.len()];
            let n = format!("{g} {t}");
            if n.len() <= 12 && !v.contains(&n) { v.push(n); }
        }
    }
    v
}

// ---------------------------------------------------------------- planning helpers
type Routes = HashMap<String, Route>;

fn near_route(rt: &Routes, name: &str, w: &World) -> Option<i32> {
    let r = rt.get(name)?;
    // the start tile counts too: the first waypoint can be a whole leg (40 tiles) away from it
    r.steps.iter().filter_map(|s| if let Step::Walk(x, z) = s { Some(w.dist(*x, *z)) } else { None }).chain(std::iter::once(w.dist(r.from.0, r.from.1))).min()
}

/// Walk to `dest`: on arrival nothing; else the candidate route we're closest to (within 25 tiles of a waypoint), or
/// a plain walk when close. None = lost (no route near us).
fn go(rt: &Routes, w: &World, dest: (i32, i32), cands: &[String]) -> Option<Vec<Action>> { go_within(rt, w, dest, cands, 3) }

/// `go` with an explicit arrival radius (Doric's house: 3 tiles can still be outside its wall)
fn go_within(rt: &Routes, w: &World, dest: (i32, i32), cands: &[String], arrive: i32) -> Option<Vec<Action>> {
    if w.dist(dest.0, dest.1) <= arrive { return Some(vec![]); }
    let best = cands.iter().filter_map(|c| near_route(rt, c, w).map(|d| (d, c))).filter(|(d, _)| *d <= 25).min_by_key(|(d, _)| *d);
    match best {
        Some((_, c)) => Some(vec![Action::Route(c.clone()), Action::WalkNear(dest.0, dest.1, arrive.min(2))]),
        None if w.dist(dest.0, dest.1) <= 40 => Some(vec![Action::WalkNear(dest.0, dest.1, arrive.min(2))]),
        None => None,
    }
}

fn to_qm(rt: &Routes, w: &World, s: &Sites) -> Option<Vec<Action>> {
    go(rt, w, s.qm(), &["f_spawn_to_qm".into(), "f_doric_to_qm".into(), "f_rim_to_qm".into()])
}

/// deposit everything but the tools/coins (and `also_keep`), one op per item kind
fn deposit_junk(w: &World, also_keep: &[u16]) -> Vec<BankOp> {
    let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !KEEP.contains(o) && !also_keep.contains(o)).collect();
    v.sort(); v.dedup();
    v.into_iter().map(BankOp::DepositAll).collect()
}

fn has_kit_ores(w: &World) -> bool { KIT.iter().all(|(_, o, n)| w.inv.count(*o) >= *n) }
fn has_notes(w: &World) -> bool { KIT.iter().any(|(c, _, _)| w.has(*c)) }

/// Per-session state the planners keep (rock/tree rotation).
#[derive(Default)]
pub struct Rot { pub i: usize, pub fails: u32 }

pub fn plan(m: &FMember, w: &World, rt: &Routes, s: &Sites, rot: &mut Rot, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    let region = w.region();
    if region == Region::TutorialIsland {
        return vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: NPC_GUIDE, until: Cond::NotRegion(Region::TutorialIsland), timeout: 30 }];
    }
    if region != Region::Surface { return vec![]; }
    let lost = |what: &str| { sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = format!("lost: no route toward {what}"); vec![] };
    match m.job {
        FJob::Quartermaster => to_qm(rt, w, s).unwrap_or_else(|| lost("the desk")),
        FJob::Quester => {
            let doric = (s.doric[0], s.doric[1]);
            if has_kit_ores(w) {
                let Some(mut v) = go_within(rt, w, doric, &["f_qm_to_doric".into()], 1) else { return lost("Doric") };
                if !v.is_empty() { return v; }
                // talk 1 starts the quest (or, if it's already started, takes the ores); talk 2 hands them over
                v.extend([
                    Action::OpNpc { op: 1, ntype: NPC_DORIC, until: Cond::ChatOpen, timeout: 30 },
                    Action::Dialog { choices: vec!["I wanted to use your anvils", "Yes, I will get you materials"], until: Cond::Lacks(u16::MAX), timeout: 60 },
                    Action::OpNpc { op: 1, ntype: NPC_DORIC, until: Cond::Any(vec![Cond::ChatOpen, Cond::Lacks(CLAY)]), timeout: 30 },
                    Action::Dialog { choices: vec!["I wanted to use your anvils", "Yes, I will get you materials"], until: Cond::Lacks(CLAY), timeout: 60 },
                ]);
                return v;
            }
            let Some(v) = to_qm(rt, w, s) else { return lost("the Quartermaster") };
            if !v.is_empty() { return v; }
            if has_notes(w) {
                // un-note at the bank: deposit the notes (a deposit un-notes) and the junk, then withdraw the ores
                let mut ops = deposit_junk(w, &[]);
                for (_, ore, _) in KIT { ops.push(BankOp::Withdraw { obj: ore, got: ore, noted: false, min: 1 }); }
                return vec![Action::BankOps { booth: s.booth(), ops, timeout: 60 }];
            }
            vec![] // at the desk: quester_tick asks for a kit
        }
        FJob::Gatherer => {
            let rim = (s.gather.center[0], s.gather.center[1]);
            let ores = [CLAY, COPPER, IRON, TIN];
            let held: u32 = ores.iter().map(|o| w.inv.count(*o)).sum();
            if has_notes(w) { return to_qm(rt, w, s).unwrap_or_else(|| lost("the Quartermaster")); } // then gatherer_tick trades
            // iron bootstrap: while the desk has copper to spare, the first gatherer power-mines copper to Mining 15
            // (dropping, not walking 188 tiles to the bank with every load)
            let first = sh.lock().unwrap().roster.iter().find(|x| x.job == FJob::Gatherer).is_some_and(|x| x.name == m.name);
            let stock = sh.lock().unwrap().stock;
            if first && w.level(STAT_MINING) < 15 && stock[1] >= 20 && w.free_slots() == 0 && w.dist(rim.0, rim.1) <= 15 {
                return vec![Action::Drop { keep: KEEP.to_vec() }];
            }
            if w.free_slots() == 0 || (held > 0 && w.dist(s.qm_spot[0], s.qm_spot[1]) <= 6) {
                let Some(v) = to_qm(rt, w, s) else { return lost("the bank") };
                if !v.is_empty() { return v; }
                let mut ops = deposit_junk(w, &[]);
                for (c, o, _) in KIT { if w.has(o) || ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if *x == o)) { ops.push(BankOp::Withdraw { obj: o, got: c, noted: true, min: 1 }); } }
                return vec![Action::BankOps { booth: s.booth(), ops, timeout: 60 }];
            }
            let Some(v) = go(rt, w, rim, &["f_spawn_to_rim".into(), "f_qm_to_rim".into()]) else { return lost("Rimmington mine") };
            if !v.is_empty() { return v; }
            // mine what the desk is shortest of, per kit share (iron needs Mining 15)
            let mut want: Vec<(u32, u16)> = KIT.iter().enumerate()
                .filter(|(_, (_, o, _))| *o != IRON || w.level(STAT_MINING) >= 15)
                .map(|(i, (_, o, n))| ((stock[i] + w.inv.count(*o)) * 100 / n, *o)).collect();
            want.sort();
            // iron bootstrap: the first gatherer trains on copper (17.5 xp vs clay's 5) until Mining 15 unlocks iron
            if first && w.level(STAT_MINING) < 15 { want = vec![(0, COPPER)]; }
            let rock_of = |o: u16| -> &'static [u16] { match o { CLAY => &[2108, 2109], COPPER => &[2090, 2091], IRON => &[2092, 2093], _ => &[2094, 2095] } };
            // try the neediest ore's rocks; after repeated misses (all depleted or contested), any rock we can mine
            let pick: Vec<[i32; 3]> = if rot.fails < 4 { s.gather.locs.iter().filter(|l| rock_of(want[0].1).contains(&(l[0] as u16))).cloned().collect() }
                else { s.gather.locs.iter().filter(|l| want.iter().any(|(_, o)| rock_of(*o).contains(&(l[0] as u16)))).cloned().collect() };
            gather_op(w, &pick, rot)
        }
        FJob::Woodcutter | FJob::Miner | FJob::Fisher => {
            let Some(site) = m.site.as_deref().and_then(|n| s.site(n)) else { return vec![] };
            let c = (site.center[0], site.center[1]);
            if w.free_slots() == 0 { return vec![Action::Drop { keep: KEEP.to_vec() }]; }
            let Some(v) = go(rt, w, c, &[format!("f_doric_to_{}", site.name), format!("f_spawn_to_{}", site.name)]) else { return lost(&site.name) };
            if !v.is_empty() && w.dist(c.0, c.1) > 12 { return v; }
            match m.job {
                FJob::Fisher => vec![Action::OpNpc { op: 1, ntype: site.npc.unwrap_or(0), until: Cond::InvFull, timeout: 120 }],
                _ => gather_op(w, &site.locs, rot),
            }
        }
    }
}

/// One op on the next resource loc in rotation (trees fall and rocks deplete after a yield, so every success moves on)
fn gather_op(w: &World, locs: &[[i32; 3]], rot: &mut Rot) -> Vec<Action> {
    if locs.is_empty() { return vec![]; }
    // closest few first: sort by distance, rotate through the nearest 8
    let mut l: Vec<&[i32; 3]> = locs.iter().collect();
    l.sort_by_key(|p| w.dist(p[1], p[2]));
    let n = l.len().min(8);
    let p = l[rot.i % n];
    rot.i += 1;
    let free = w.free_slots();
    vec![Action::OpLoc { op: 1, id: p[0] as u16, x: p[1], z: p[2], until: Cond::FreeAtMost(free.saturating_sub(1)), timeout: 15, resend: 5 }]
}

// ---------------------------------------------------------------- trading at the desk
#[derive(Default)]
pub struct FTrade { requested: Option<Instant>, last: Option<Instant>, acc_main: bool, acc_conf: bool, answered: Option<Instant> }
impl FTrade { fn due(&self, ms: u64) -> bool { self.last.is_none_or(|t| t.elapsed() >= Duration::from_millis(ms)) } }

pub fn in_trade(w: &World) -> bool { matches!(w.main_if, Some(IF_TRADEMAIN) | Some(IF_TRADECONFIRM)) }

/// A gatherer (giving notes) or quester (receiving a kit) at the desk.
pub fn partner_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade, give: bool) {
    let qm_pid = {
        let mut s = sh.lock().unwrap();
        let q = &mut s.desk;
        let has_business = if give { has_notes(w) } else { !has_notes(w) && !has_kit_ores(w) };
        if has_business && !in_trade(w) && q.current.as_deref() != Some(name) && !q.queue.iter().any(|n| n == name) { q.queue.push_back(name.into()); }
        if q.current.as_deref() != Some(name) { return; }
        let Some(qm) = s.qm().map(|m| m.name.clone()) else { return };
        s.live.get(&qm).and_then(|l| l.pid)
    };
    let Some(qm_pid) = qm_pid else { return };
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if give {
                let mut all_in = true;
                for (c, _, _) in KIT {
                    if w.inv.count(c) > 0 { all_in = false; if ft.due(900) { if let Some(slot) = w.inv.first_slot(c) { out.trade_offer_all(c, slot); ft.last = Some(Instant::now()); } } }
                }
                if all_in && w.trade_mine.used() > 0 && (!ft.acc_main || ft.due(3000)) { out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now()); }
            } else {
                let full = KIT.iter().all(|(c, _, n)| w.trade_other.count(*c) >= *n);
                if full && (!ft.acc_main || ft.due(3000)) { out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now()); }
            }
        }
        Some(IF_TRADECONFIRM) => { if !ft.acc_conf || ft.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); ft.acc_conf = true; ft.last = Some(Instant::now()); } }
        _ => {
            ft.acc_main = false; ft.acc_conf = false;
            // exactly one pending request: re-ask only after 5 s with nothing open (a second op in flight closes the window)
            if w.chat.is_none() && ft.requested.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
                out.op_player_trade(qm_pid); ft.requested = Some(Instant::now());
            }
        }
    }
}

/// The Quartermaster: answer the current partner's request once, hand out a kit or take ore notes.
pub fn qm_tick(w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ft: &mut FTrade, qm_spot: (i32, i32)) {
    let mut s = sh.lock().unwrap();
    if !in_trade(w) { s.stock = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)]; }
    let near = |l: &Live| l.online && l.pos.is_some_and(|(x, z, _)| (x - qm_spot.0).abs().max((z - qm_spot.1).abs()) <= 6);
    if s.desk.current.is_none() {
        let can_kit = KIT.iter().enumerate().all(|(i, (_, _, n))| s.stock[i] >= *n);
        let n = s.desk.queue.len();
        for _ in 0..n {
            let Some(c) = s.desk.queue.pop_front() else { break };
            let Some(m) = s.member(&c).cloned() else { continue };
            let here = s.live.get(&c).is_some_and(near);
            if !here { continue; } // walked off: it re-queues when it's back
            if m.job == FJob::Quester && !can_kit { s.desk.queue.push_back(c); continue; }
            s.desk.current = Some(c); s.desk.picked = Some(Instant::now()); s.desk.opened = false; s.desk.stock_before = s.stock; s.desk.done_at = None;
            *ft = FTrade::default();
            break;
        }
    }
    let Some(partner) = s.desk.current.clone() else { return };
    // a completed trade: book it when the stock moved (or after 2 s)
    if let Some(t) = s.desk.done_at {
        let now = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)];
        if !in_trade(w) && (now != s.desk.stock_before || t.elapsed() > Duration::from_secs(2)) { drop(s); book_trade(w, sh); return; }
        return;
    }
    // partner walked off (or logged out) without trading: free the desk
    if !in_trade(w) && !s.live.get(&partner).is_some_and(near) {
        s.event(format!("desk: {partner} left; next")); s.desk.current = None; return;
    }
    let quester = s.member(&partner).is_some_and(|m| m.job == FJob::Quester);
    if in_trade(w) { s.desk.opened = true; s.desk.picked = Some(Instant::now()); }
    if s.desk.picked.is_some_and(|t| t.elapsed() > Duration::from_secs(15)) {
        let m = format!("desk: {partner} never traded (15 s); back of the queue");
        s.event(m); s.desk.current = None; s.desk.queue.push_back(partner);
        drop(s); if in_trade(w) { out.close_modal(); } return;
    }
    let pid = s.live.get(&partner).and_then(|l| l.pid);
    let req = s.desk.req.clone();
    drop(s);
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if quester {
                // offer exactly the kit: offer-5 / offer-1 one op per think, then accept once it's exact
                let mut exact = true;
                for (c, _, n) in KIT {
                    let have = w.trade_mine.count(c);
                    if have < n {
                        exact = false;
                        if ft.due(700) { if let Some(slot) = w.inv.first_slot(c) { out.inv_button(if n - have >= 5 { 2 } else { 1 }, c, slot, COM_TRADESIDE_INV); ft.last = Some(Instant::now()); } }
                        break;
                    } else if have > n {
                        exact = false;
                        if ft.due(700) { if let Some(slot) = w.trade_mine.first_slot(c) { out.inv_button(1, c, slot, COM_TRADEMAIN_INV); ft.last = Some(Instant::now()); } }
                        break;
                    }
                }
                if exact && (!ft.acc_main || ft.due(3000)) { out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now()); }
            } else if w.trade_other.used() > 0 && (!ft.acc_main || ft.due(3000)) {
                out.if_button(COM_TRADEMAIN_ACCEPT); ft.acc_main = true; ft.last = Some(Instant::now());
            }
        }
        Some(IF_TRADECONFIRM) => { if !ft.acc_conf || ft.due(3000) { out.if_button(COM_TRADECONFIRM_ACCEPT); ft.acc_conf = true; ft.last = Some(Instant::now()); } }
        _ => {
            ft.acc_main = false; ft.acc_conf = false;
            if let (Some((who, at)), Some(pid)) = (req, pid) {
                if who == partner && at.elapsed() < Duration::from_secs(4) && ft.answered != Some(at) && w.chat.is_none() {
                    out.op_player_trade(pid); ft.answered = Some(at); ft.last = Some(Instant::now());
                }
            }
            // idle: back to the spot (answering a request walks us next to the partner)
            if ft.answered.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) && w.dist(qm_spot.0, qm_spot.1) > 2 && ft.due(2000) { out.move_click(qm_spot.0, qm_spot.1, false); ft.last = Some(Instant::now()); }
        }
    }
}

/// Called by the Quartermaster's session on "Accepted trade.": qm_tick books it once the inventory update lands.
pub fn qm_trade_done(_w: &World, sh: &Arc<Mutex<Shared>>) {
    let mut s = sh.lock().unwrap();
    if s.desk.current.is_some() { s.desk.done_at = Some(Instant::now()); }
}

fn book_trade(w: &World, sh: &Arc<Mutex<Shared>>) {
    let mut s = sh.lock().unwrap();
    s.desk.done_at = None;
    let Some(p) = s.desk.current.take() else { return };
    let now = [w.inv.count(CERT_CLAY), w.inv.count(CERT_COPPER), w.inv.count(CERT_IRON)];
    let before = s.desk.stock_before;
    s.stock = now;
    if now.iter().zip(before.iter()).all(|(a, b)| a <= b) && now != before {
        s.kits_given += 1;
        s.event(format!("desk: kit → {p} (stock clay {} copper {} iron {})", now[0], now[1], now[2]));
    } else {
        let got: Vec<u32> = now.iter().zip(before.iter()).map(|(a, b)| a.saturating_sub(*b)).collect();
        for i in 0..3 { s.ore_in[i] += got[i] as u64; }
        s.event(format!("desk: {p} → {} clay, {} copper, {} iron (stock {} / {} / {})", got[0], got[1], got[2], now[0], now[1], now[2]));
    }
}

/// Does this role want the desk right now (standing at it with something to trade)?
pub fn wants_desk(m: &FMember, w: &World, s: &Sites) -> bool {
    if w.dist(s.qm_spot[0], s.qm_spot[1]) > 6 || w.region() != Region::Surface { return false; }
    match m.job {
        FJob::Gatherer => has_notes(w) || in_trade(w),
        FJob::Quester => (!has_notes(w) && !has_kit_ores(w) && !m.doric) || in_trade(w),
        _ => false,
    }
}

pub fn exec_label(e: &Exec) -> String { e.label() }
