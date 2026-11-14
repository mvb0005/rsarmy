//! The RC army: one Crafter (stands in the Air Altar, crafts every load it is traded) and N Runners (do Rune
//! Mysteries once, then loop: Sedridor teleport → mine essence → walk to the ruins → enter → trade the Crafter →
//! portal out → walk back). No cheats. Roles plan from the bot's *current* region + inventory, so a bot that dies,
//! gets kicked or restarts just re-derives what to do next.
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::exec::{Action, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::routes::{Route, Step};
use crate::world::{Region, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job { Crafter, Runner, /** holds a talisman, waits outside the ruins, carries haulers' essence in to the crafter */ Ferry }

/// Exit-portal arrival tile, outside the Air ruins: where the Ferry waits (haulers arrive next to it on (2984,3288)).
pub const FERRY_SPOT: (i32, i32) = (2983, 3288);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Desk { Crafter, Ferry }

/// Rune Mysteries progress (the varp isn't transmitted to clients, so we persist it in the roster).
pub mod stage {
    pub const TUTORIAL: u8 = 0;
    pub const DUKE: u8 = 1;      // talk to the Duke → air talisman
    pub const SEDRIDOR1: u8 = 2; // give talisman → research package
    pub const AUBURY: u8 = 3;    // package → research notes
    pub const SEDRIDOR2: u8 = 4; // notes → talisman back, quest complete
    pub const DONE: u8 = 5;
    pub fn name(s: u8) -> &'static str {
        ["tutorial", "duke", "sedridor", "aubury", "sedridor-2", "quest done"].get(s as usize).copied().unwrap_or("?")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member { pub name: String, pub job: Job, pub stage: u8 }

#[derive(Debug, Clone, Default, Serialize)]
pub struct Live {
    pub online: bool,
    pub state: String,
    pub region: String,
    pub pos: Option<(i32, i32, u8)>,
    pub pid: Option<u16>,
    pub trips: u64,
    pub ess_delivered: u64,
    pub fails: u64,
    pub last_error: String,
    pub mining_lvl: u8,
    pub run_energy: u8,
    pub ess_held: u32,
    pub inv: Vec<(u16, u32)>,
}

#[derive(Default, Serialize)]
pub struct MainStats {
    pub name: String,
    pub xp: u32,
    pub level: u8,
    pub runes: u32,
    pub crafts: u64,
    pub ess_crafted: u64,
    pub start_xp: Option<u32>,
    pub start_epoch: Option<u64>,
    #[serde(skip)]
    pub samples: VecDeque<(u64, u32)>, // (epoch s, xp) every ~5 s
}

#[derive(Default)]
pub struct TradeQ { pub queue: VecDeque<String>, pub current: Option<String>, pub since: Option<Instant>,
    /// latest "<name>:tradereq:" the crafter saw: (name, when)
    pub req: Option<(String, Instant)> }

#[derive(Default)]
pub struct Shared {
    pub roster: Vec<Member>,
    pub live: HashMap<String, Live>,
    pub main: MainStats,
    pub trade: TradeQ,
    /// the ferry's own trade desk (haulers → ferry, outside the ruins)
    pub ferry_q: TradeQ,
    pub events: VecDeque<String>,
    pub roster_path: String,
    pub paused: std::collections::HashSet<String>,
    /// stuck for good this run (broke: no pickaxe/coins/sellables/bank): logged out, not polled from the control file
    pub parked: std::collections::HashSet<String>,
    pub started: u64,
    /// graceful stop requested (SIGTERM / control file): every bot logs out, then the process exits
    pub shutdown: bool,
}

pub fn epoch() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() }

impl Shared {
    pub fn event(&mut self, s: String) {
        eprintln!("[rcarmy] {s}");
        self.events.push_back(format!("{} {s}", chrono_hms()));
        if self.events.len() > 60 { self.events.pop_front(); }
    }
    pub fn save_roster(&self) {
        if let Ok(j) = serde_json::to_string_pretty(&self.roster) {
            let tmp = format!("{}.tmp", self.roster_path);
            if std::fs::write(&tmp, j).is_ok() { let _ = std::fs::rename(&tmp, &self.roster_path); }
        }
    }
    pub fn set_stage(&mut self, name: &str, st: u8) {
        if let Some(m) = self.roster.iter_mut().find(|m| m.name == name) {
            if m.stage != st { m.stage = st; self.save_roster(); }
        }
        self.event(format!("{name}: quest stage → {}", stage::name(st)));
    }
    pub fn set_job(&mut self, name: &str, job: Job) {
        if let Some(m) = self.roster.iter_mut().find(|m| m.name == name) { if m.job != job { m.job = job; self.save_roster(); } }
        self.event(format!("{name}: job → {job:?}"));
    }
    /// runners who finished the quest but lost the talisman (deaths): they mine and hand essence to the ferry
    pub fn hauler_count(&self) -> usize {
        self.roster.iter().filter(|m| m.job == Job::Runner && m.stage == stage::DONE)
            .filter(|m| self.live.get(&m.name).is_some_and(|l| l.online && !l.inv.iter().any(|(o, _)| *o == AIR_TALISMAN))).count()
    }
    pub fn crafter(&self) -> Option<&Member> { self.roster.iter().find(|m| m.job == Job::Crafter) }
    pub fn ferry(&self) -> Option<&Member> { self.roster.iter().find(|m| m.job == Job::Ferry) }
    pub fn desk(&mut self, d: Desk) -> &mut TradeQ { match d { Desk::Crafter => &mut self.trade, Desk::Ferry => &mut self.ferry_q } }
    pub fn desk_owner(&self, d: Desk) -> Option<String> { match d { Desk::Crafter => self.crafter(), Desk::Ferry => self.ferry() }.map(|m| m.name.clone()) }

    /// xp/h over the last `secs` seconds (from 5 s samples).
    pub fn xp_rate(&self, secs: u64) -> f64 {
        let s = &self.main.samples;
        let Some(&(t1, x1)) = s.back() else { return 0.0 };
        let Some(&(t0, x0)) = s.iter().find(|(t, _)| t1 - *t <= secs) else { return 0.0 };
        if t1 <= t0 { return 0.0; }
        (x1 - x0) as f64 * 3600.0 / (t1 - t0) as f64
    }

    pub fn status_json(&self) -> serde_json::Value {
        let now = epoch();
        let total_h = self.main.start_epoch.map(|t| (now.saturating_sub(t)) as f64 / 3600.0).unwrap_or(0.0);
        let gained = self.main.start_xp.map(|x| self.main.xp.saturating_sub(x)).unwrap_or(0);
        let spark: Vec<f64> = {
            // xp gained per minute over the last 30 min
            let s = &self.main.samples;
            (0..30).rev().map(|m| {
                let hi = now.saturating_sub(m * 60); let lo = hi.saturating_sub(60);
                let at = |t: u64| s.iter().rev().find(|(ts, _)| *ts <= t).map(|(_, x)| *x);
                match (at(hi), at(lo)) { (Some(a), Some(b)) => (a.saturating_sub(b)) as f64, _ => 0.0 }
            }).collect()
        };
        let bots: Vec<serde_json::Value> = self.roster.iter().map(|m| {
            let l = self.live.get(&m.name).cloned().unwrap_or_default();
            serde_json::json!({ "name": m.name, "job": format!("{:?}", m.job), "stage": stage::name(m.stage), "online": l.online,
                "state": l.state, "region": l.region, "pos": l.pos, "trips": l.trips, "ess_delivered": l.ess_delivered,
                "fails": l.fails, "last_error": l.last_error, "mining": l.mining_lvl, "energy": l.run_energy, "ess_held": l.ess_held, "inv": l.inv, "pid": l.pid,
                "paused": self.paused.contains(&m.name) })
        }).collect();
        serde_json::json!({
            "updated": now, "started": self.started,
            "main": { "name": self.main.name, "xp": self.main.xp, "level": self.main.level.max(1), "runes": self.main.runes,
                      "crafts": self.main.crafts, "ess_crafted": self.main.ess_crafted, "xp_gained": gained,
                      "xph_10m": self.xp_rate(600).round(), "xph_60m": self.xp_rate(3600).round(),
                      "xph_total": if total_h > 0.0 { (gained as f64 / total_h).round() } else { 0.0 },
                      "xp_per_min_30": spark },
            "trade": { "current": self.trade.current, "queue": self.trade.queue },
            "bots": bots,
            "events": self.events,
        })
    }
}

fn chrono_hms() -> String { let s = epoch() % 86400; format!("{:02}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60) }

// ---------------------------------------------------------------------------------------------------------------

fn nearest(points: &[(i32, i32)], w: &World) -> (i32, i32) { *points.iter().min_by_key(|(x, z)| w.dist(*x, *z)).unwrap() }

const TOWER_OUT: (i32, i32) = (3105, 3162); // ladder-room tile: basement ladder arrival + laddertop approach
const SPAWN: (i32, i32) = (3222, 3222);
const RUINS_OUTSIDE: (i32, i32) = (2983, 3288);
pub const CRAFTER_SPOT: (i32, i32) = (2842, 4833); // engine-verified approach tile of the air altar

pub fn nearest_portal(w: &World) -> (u16, i32, i32) { let p = nearest(&MINE_PORTALS, w); (LOC_MINE_PORTAL, p.0, p.1) }

fn op_loc(op: u8, l: (u16, i32, i32), until: Cond, timeout: u64) -> Action { Action::OpLoc { op, id: l.0, x: l.1, z: l.2, until, timeout, resend: 6 } }

pub type Routes = HashMap<String, Route>;

/// Does `name` pass within `d` tiles of us (so Exec can resume it)?
fn on_route(rt: &Routes, name: &str, w: &World, d: i32) -> bool {
    rt.get(name).is_some_and(|r| w.dist(r.from.0, r.from.1) <= d || r.steps.iter().any(|s| matches!(s, Step::Walk(x, z) if w.dist(*x, *z) <= d)))
}

/// Lost (off every route): walk ≤ 50 tiles toward the nearest waypoint of any surface route, then re-plan.
fn toward_nearest_waypoint(w: &World, rt: &Routes) -> Action {
    let Some((px, pz, _)) = w.pos() else { return Action::Wait { until: Cond::Msg("never"), timeout: 3 } };
    let best = rt.values().filter(|r| r.level == 0).flat_map(|r| r.steps.iter())
        .filter_map(|s| if let Step::Walk(x, z) = s { (*z < 6400).then_some((*x, *z)) } else { None })
        .min_by_key(|(x, z)| (x - px).abs().max((z - pz).abs()));
    match best {
        Some((x, z)) => {
            let d = (x - px).abs().max((z - pz).abs());
            if d <= 50 { Action::WalkTo(x, z) } else { let f = 50.0 / d as f64; Action::WalkTo(px + ((x - px) as f64 * f) as i32, pz + ((z - pz) as f64 * f) as i32) }
        }
        None => Action::WalkTo(TOWER_OUT.0, TOWER_OUT.1),
    }
}

/// From a surface position anywhere, how to get to the tower ladder room.
fn to_tower(w: &World, rt: &Routes) -> Vec<Action> {
    if w.dist(TOWER_OUT.0, TOWER_OUT.1) <= 2 { return vec![]; }
    for r in ["castle_to_tower_ladder", "air_exit_to_tower_ladder", "aubury_to_tower_ladder", "bob_to_tower_ladder"] {
        if on_route(rt, r, w, 25) && !(r == "castle_to_tower_ladder" && w.dist(SPAWN.0, SPAWN.1) <= 12) { return vec![Action::Route(r.into())]; }
    }
    if w.dist(RUINS_OUTSIDE.0, RUINS_OUTSIDE.1) <= 25 { vec![Action::Route("air_exit_to_tower_ladder".into())] }
    else if w.dist(3253, 3400) <= 30 { vec![Action::Route("aubury_to_tower_ladder".into())] }
    else if w.dist(SPAWN.0, SPAWN.1) <= 30 || w.dist(3205, 3209) <= 10 {
        let mut v = vec![];
        if w.dist(3205, 3209) > 3 { v.push(Action::Route("spawn_to_castle_stairs".into())); }
        v.push(Action::Route("castle_to_tower_ladder".into()));
        v
    } else { vec![toward_nearest_waypoint(w, rt)] }
}

fn down_ladder() -> Action { op_loc(1, LOC_TOWER_LADDERTOP, Cond::Region(Region::Basement), 40) }
fn up_ladder() -> Vec<Action> {
    vec![Action::Route("sedridor_to_basement_ladder".into()), op_loc(1, LOC_BASEMENT_LADDER, Cond::NotRegion(Region::Basement), 40)]
}

/// Quest + work planning for any member. Returns an empty plan when the role's own loop (trade/craft) should run.
pub fn plan(m: &Member, w: &World, rt: &Routes) -> Vec<Action> {
    let region = w.region();
    if m.stage == stage::TUTORIAL || region == Region::TutorialIsland {
        return vec![Action::AcceptDesign, Action::OpNpc { op: 1, ntype: NPC_GUIDE, until: Cond::NotRegion(Region::TutorialIsland), timeout: 30 }];
    }
    let duke = |from_upstairs: bool| {
        let mut v = vec![];
        if !from_upstairs {
            if w.dist(3205, 3209) > 3 {
                if w.dist(SPAWN.0, SPAWN.1) <= 30 { v.push(Action::Route("spawn_to_castle_stairs".into())); }
                else { if !on_route(rt, "tower_to_castle_stairs", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_castle_stairs".into())); }
            }
            v.push(op_loc(1, LOC_CASTLE_STAIRS, Cond::Level(1), 30));
        }
        v.extend([
            Action::Route("castle_l1_to_duke".into()),
            Action::OpNpc { op: 1, ntype: NPC_DUKE, until: Cond::ChatOpen, timeout: 30 },
            Action::Dialog { choices: vec!["any quests", "Sure, no problem"], until: Cond::Has(AIR_TALISMAN), timeout: 120 },
            Action::Route("duke_to_castle_l1_stairs".into()),
            op_loc(3, LOC_CASTLE_STAIRS_MID, Cond::Level(0), 30),
        ]);
        v
    };
    if region == Region::CastleUpstairs {
        // only ever up here for the Duke; leave via the stairs once we hold a talisman
        return if w.has(AIR_TALISMAN) { vec![Action::Route("duke_to_castle_l1_stairs".into()), op_loc(3, LOC_CASTLE_STAIRS_MID, Cond::Level(0), 30)] } else { duke(true) };
    }
    // no talisman before Sedridor has it (fresh, or lost on death): the Duke hands out another while the quest runs
    if (m.stage == stage::DUKE || m.stage == stage::SEDRIDOR1) && !w.has(AIR_TALISMAN) && region == Region::Surface { return duke(false); }
    if (m.stage == stage::DUKE || m.stage == stage::SEDRIDOR1) && !w.has(AIR_TALISMAN) && region == Region::Basement { return up_ladder(); }

    match m.job {
        Job::Crafter => match region {
            Region::AirAltar => {
                // keep only runes + essence: the ferry brings 27 (a talisman slot would leave 26). The talisman isn't
                // needed in here; if we're ever thrown out, the quest is mid-way and the Duke hands out another.
                let junk = w.inv.slots.iter().flatten().any(|(o, _)| ![AIR_RUNE, ESSENCE].contains(o));
                if junk && !in_trade(w) { vec![Action::Drop { keep: vec![AIR_RUNE, ESSENCE] }] }
                // stand on the altar's approach tile: crafting needs no walk, and runners (who arrive on the entry tile
                // 2841,4830) never share our tile, which breaks player-to-player ops
                else if w.dist(CRAFTER_SPOT.0, CRAFTER_SPOT.1) > 1 && w.main_if.is_none() { vec![Action::WalkNear(CRAFTER_SPOT.0, CRAFTER_SPOT.1, 1)] }
                else { vec![] }
            }
            Region::Surface => {
                let mut v = vec![];
                if w.dist(LOC_AIR_RUINS.1, LOC_AIR_RUINS.2) > 25 {
                    if !on_route(rt, "tower_to_air_ruins", w, 25) { v.extend(to_tower(w, rt)); }
                    v.push(Action::Route("tower_to_air_ruins".into()));
                }
                v.push(Action::UseOnLoc { id: LOC_AIR_RUINS.0, x: LOC_AIR_RUINS.1, z: LOC_AIR_RUINS.2, obj: AIR_TALISMAN, until: Cond::Region(Region::AirAltar), timeout: 40 });
                v
            }
            Region::Basement => up_ladder(),
            Region::Mine => vec![{ let p = nearest(&MINE_PORTALS, w); op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::Region(Region::Basement), 40) }],
            _ => vec![],
        },
        // the ferry never mines (it gives up its pickaxe for slots): it lives at the ruins and in the altar
        Job::Ferry if m.stage == stage::DONE && w.has(AIR_TALISMAN) && matches!(region, Region::Surface | Region::AirAltar) => {
            if region == Region::AirAltar || in_trade(w) { vec![] } // ferry_tick: trade to the crafter / exit
            else if w.dist(FERRY_SPOT.0, FERRY_SPOT.1) > 30 {
                let mut v = vec![];
                if !on_route(rt, "tower_to_air_ruins", w, 25) { v.extend(to_tower(w, rt)); }
                v.push(Action::Route("tower_to_air_ruins".into()));
                v.push(Action::WalkTo(FERRY_SPOT.0, FERRY_SPOT.1));
                v
            }
            else if w.inv.count(ESSENCE) > 0 { vec![enter_ruins()] }
            // haulers carry 27 (no talisman slot): the ferry needs 27 free slots, so it keeps nothing but the talisman
            else if w.inv.slots.iter().flatten().any(|(o, _)| *o != AIR_TALISMAN) { vec![Action::Drop { keep: vec![AIR_TALISMAN, ESSENCE] }] }
            else if w.dist(FERRY_SPOT.0, FERRY_SPOT.1) > 0 { vec![Action::WalkTo(FERRY_SPOT.0, FERRY_SPOT.1)] }
            else { vec![] }
        }
        Job::Runner | Job::Ferry => {
            let sed1 = || sedridor_talk(vec!["looking for the head wizard", "Ok, here you are", "Yes, certainly"], Cond::Has(RESEARCH_PACKAGE));
            let sed_pkg_again = || sedridor_talk(vec![], Cond::Has(RESEARCH_PACKAGE)); // "I lost the package" is automatic
            let sed2 = || sedridor_talk(vec![], Cond::All(vec![Cond::Lacks(RESEARCH_NOTES), Cond::Has(AIR_TALISMAN)]));
            let to_basement = |w: &World| { let mut v = to_tower(w, rt); v.push(down_ladder()); v };
            let aubury = |w: &World, until: Cond| {
                let mut v = vec![];
                // NPCs are only visible within ~15 tiles: get close before trying to talk
                if w.dist(3253, 3400) > 30 { if !on_route(rt, "tower_to_aubury", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_aubury".into())); }
                else if w.dist(3253, 3400) > 6 { v.push(Action::WalkNear(3253, 3400, 3)); }
                v.push(Action::OpNpc { op: 1, ntype: NPC_AUBURY, until: Cond::ChatOpen, timeout: 40 });
                v.push(Action::Dialog { choices: vec!["sent here with a package"], until, timeout: 120 });
                v
            };
            // quest stages: the stage names the NPC to visit next; lost items (deaths) send us back a step
            let quest: Option<Vec<Action>> = match (m.stage, region) {
                (stage::SEDRIDOR1, Region::Basement) => Some(sed1()),
                (stage::SEDRIDOR1, Region::Surface) => Some({ let mut v = to_basement(w); v.extend(sed1()); v }),
                (stage::AUBURY, Region::Basement) if w.has(RESEARCH_PACKAGE) => Some(up_ladder()),
                (stage::AUBURY, Region::Surface) if w.has(RESEARCH_PACKAGE) => Some(aubury(w, Cond::Has(RESEARCH_NOTES))),
                (stage::AUBURY, Region::Basement) => Some(sed_pkg_again()),
                (stage::AUBURY, Region::Surface) => Some({ let mut v = to_basement(w); v.extend(sed_pkg_again()); v }),
                (stage::SEDRIDOR2, Region::Basement) if w.has(RESEARCH_NOTES) => Some(sed2()),
                (stage::SEDRIDOR2, Region::Surface) if w.has(RESEARCH_NOTES) => Some({ let mut v = to_basement(w); v.extend(sed2()); v }),
                (stage::SEDRIDOR2, Region::Basement) => Some(up_ladder()),
                (stage::SEDRIDOR2, Region::Surface) => Some(aubury(w, Cond::Has(RESEARCH_NOTES))), // "I lost them" is automatic
                _ => None,
            };
            if let Some(q) = quest { return q; }
            // lost the pickaxe (death keeps only 3 items): sell starter gear at the general store, buy one from Bob
            if m.stage == stage::DONE && !w.has(BRONZE_PICKAXE) && m.job != Job::Ferry {
                return match region {
                    Region::Mine => { let p = nearest(&MINE_PORTALS, w); vec![op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::Region(Region::Basement), 40)] }
                    Region::Basement => up_ladder(),
                    Region::AirAltar if w.inv.count(ESSENCE) == 0 && !in_trade(w) => vec![op_loc(1, LOC_AIR_EXIT_PORTAL, Cond::NotRegion(Region::AirAltar), 30)],
                    // coins: the tutorial leaves 25 in every bank (selling gear fails once the general store is
                    // flooded with the same starter items: its price drops to 0)
                    // coins, first choice: sell what we carry (essence kept on death sells for ~1 gp; a pickaxe is 1 gp)
                    Region::Surface if w.inv.count(COINS) == 0 && w.inv.slots.iter().flatten().any(|(o, _)| ![AIR_TALISMAN, COINS].contains(o)) => {
                        let mut v = vec![];
                        if w.dist(3210, 3246) > 10 {
                            if w.dist(SPAWN.0, SPAWN.1) <= 30 { v.push(Action::Route("spawn_to_general_store".into())); }
                            else { if !on_route(rt, "tower_to_general_store", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_general_store".into())); }
                        }
                        let sell: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| ![AIR_TALISMAN, COINS].contains(o)).collect();
                        v.push(Action::Shop { npc: NPC_GENERAL_STORE, sell, buy: None, until: Cond::Has(COINS), timeout: 60 });
                        v
                    }
                    Region::Surface if w.inv.count(COINS) == 0 => {
                        let mut v = vec![];
                        if w.dist(3092, 3243) > 6 {
                            if w.dist(SPAWN.0, SPAWN.1) <= 30 { v.push(Action::Route("spawn_to_draynor_bank".into())); }
                            else { if !on_route(rt, "tower_to_draynor_bank", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_draynor_bank".into())); }
                        }
                        v.push(Action::Bank { booth: LOC_BANK_BOOTH_DRAYNOR, obj: COINS, until: Cond::Has(COINS), timeout: 60 });
                        v
                    }
                    Region::Surface => {
                        let mut v = vec![];
                        if w.dist(3231, 3204) > 10 {
                            if on_route(rt, "draynor_bank_to_bob", w, 25) { v.push(Action::Route("draynor_bank_to_bob".into())); }
                            else if w.dist(3210, 3246) <= 25 { v.push(Action::Route("general_store_to_bob".into())); }
                            else { v.push(Action::WalkNear(3231, 3204, 3)); }
                        }
                        v.push(Action::Shop { npc: NPC_BOB, sell: vec![], buy: Some((BRONZE_PICKAXE, 0)), until: Cond::Has(BRONZE_PICKAXE), timeout: 60 });
                        v
                    }
                    _ => vec![],
                };
            }
            match (m.stage, region) {
                // ---- work loop (quest done)
                (_, Region::Basement) => {
                    if w.inv.count(ESSENCE) > 0 { let mut v = up_ladder(); v.push(Action::Route("tower_to_air_ruins".into())); v.push(enter_ruins()); v }
                    else {
                        let mut v = vec![];
                        if w.dist(3104, 9572) > 4 { v.push(Action::Route("basement_to_sedridor".into())); }
                        v.push(Action::OpNpc { op: 3, ntype: NPC_SEDRIDOR, until: Cond::Region(Region::Mine), timeout: 40 });
                        v
                    }
                }
                (_, Region::Mine) => {
                    let junk = w.inv.slots.iter().flatten().any(|(o, _)| ![BRONZE_PICKAXE, AIR_TALISMAN, ESSENCE].contains(o));
                    if junk { vec![Action::Drop { keep: vec![BRONZE_PICKAXE, AIR_TALISMAN, ESSENCE] }] }
                    else if w.free_slots() > 0 {
                        let r = nearest(&ESSENCE_ROCKS, w);
                        // the rock is 5x5; aim the walk at its centre (server moves near), op its origin tile
                        vec![Action::OpLoc { op: 1, id: LOC_ESSENCE_ROCK, x: r.0, z: r.1, until: Cond::Any(vec![Cond::InvFull, Cond::Msg("too full")]), timeout: 300, resend: 30 }]
                    } else { let p = nearest(&MINE_PORTALS, w); vec![op_loc(1, (LOC_MINE_PORTAL, p.0, p.1), Cond::Region(Region::Basement), 40)] }
                }
                (_, Region::Surface) if in_trade(w) => vec![], // hauler mid-trade with the ferry: offered essence left the inventory
                (_, Region::Surface) => {
                    if w.inv.count(ESSENCE) > 0 {
                        let mut v = vec![];
                        if w.dist(LOC_AIR_RUINS.1, LOC_AIR_RUINS.2) > 25 { if !on_route(rt, "tower_to_air_ruins", w, 25) { v.extend(to_tower(w, rt)); } v.push(Action::Route("tower_to_air_ruins".into())); }
                        // hauler (talisman lost after the quest: the Duke won't give another): hand it to the ferry
                        if !w.has(AIR_TALISMAN) { if w.dist(2984, 3288) > 0 { v.push(Action::WalkTo(2984, 3288)); } }
                        else { v.push(enter_ruins()); }
                        v
                    } else {
                        let mut v = to_tower(w, rt);
                        v.push(down_ladder());
                        v.push(Action::Route("basement_to_sedridor".into()));
                        v
                    }
                }
                (_, Region::AirAltar) => {
                    // offering moves essence out of the inventory into the trade: still "delivering" until the window closes
                    if w.inv.count(ESSENCE) > 0 || in_trade(w) { vec![] } // trade loop
                    else { vec![op_loc(1, LOC_AIR_EXIT_PORTAL, Cond::NotRegion(Region::AirAltar), 30)] }
                }
                _ => vec![],
            }
        }
    }
}

pub fn in_trade(w: &World) -> bool { matches!(w.main_if, Some(IF_TRADEMAIN) | Some(IF_TRADECONFIRM)) }

fn sedridor_talk(choices: Vec<&'static str>, until: Cond) -> Vec<Action> {
    vec![
        Action::Route("basement_to_sedridor".into()),
        Action::OpNpc { op: 1, ntype: NPC_SEDRIDOR, until: Cond::ChatOpen, timeout: 30 },
        Action::Dialog { choices, until, timeout: 240 },
    ]
}

fn enter_ruins() -> Action {
    Action::UseOnLoc { id: LOC_AIR_RUINS.0, x: LOC_AIR_RUINS.1, z: LOC_AIR_RUINS.2, obj: AIR_TALISMAN, until: Cond::Region(Region::AirAltar), timeout: 40 }
}

/// Advance the persisted quest stage from what the bot now holds/where it is.
pub fn update_stage(m: &Member, w: &World) -> Option<u8> {
    let s = m.stage;
    let next = match s {
        stage::TUTORIAL if w.region() != Region::TutorialIsland && w.region() != Region::Unknown => stage::DUKE,
        stage::DUKE if w.has(AIR_TALISMAN) => stage::SEDRIDOR1,
        stage::SEDRIDOR1 if w.has(RESEARCH_PACKAGE) => stage::AUBURY,
        stage::AUBURY if w.has(RESEARCH_NOTES) => stage::SEDRIDOR2,
        // Aubury takes the package in one conversation and hands over the notes on the *next* one
        stage::AUBURY if !w.has(RESEARCH_PACKAGE) && w.dist(3253, 3402) <= 12 => stage::SEDRIDOR2,
        stage::SEDRIDOR2 if !w.has(RESEARCH_NOTES) && w.has(AIR_TALISMAN) => stage::DONE,
        _ => s,
    };
    (next != s).then_some(next)
}

// ---------------------------------------------------------------------------------------------------------------
// Trade loop (both sides). The worker requests first; the crafter answers with its own OPPLAYER4, which opens the
// trade (trade.rs2 [opplayer4,_]). Worker offers all essence (INV_BUTTON4), both accept twice.

pub struct TradeCtl { last: Option<Instant>, accepted_main: bool, accepted_confirm: bool, ess_before: u32, answered: Option<Instant>, req_seq: u64 }

impl Default for TradeCtl { fn default() -> Self { TradeCtl { last: None, accepted_main: false, accepted_confirm: false, ess_before: 0, answered: None, req_seq: 0 } } }

impl TradeCtl {
    fn due(&self, ms: u64) -> bool { self.last.map(|t| t.elapsed() >= Duration::from_millis(ms)).unwrap_or(true) }
}

pub fn runner_trade(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, desk: Desk) {
    let mut s = sh.lock().unwrap();
    let q = s.desk(desk);
    if !q.queue.contains(&name.to_string()) && q.current.as_deref() != Some(name) { q.queue.push_back(name.into()); }
    if q.current.as_deref() != Some(name) { return; }
    let owner = s.desk_owner(desk).unwrap_or_default();
    let Some(main_pid) = s.live.get(&owner).and_then(|l| l.pid) else { return };
    drop(s);
    let dbg = |s: &str| sh.lock().unwrap().event(format!("{name}: {s} (main_if {:?} side {:?} chat {:?} mine_ess {} other_ess {})", w.main_if, w.side_if, w.chat, w.trade_mine.count(ESSENCE), w.trade_other.count(ESSENCE)));
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if w.trade_mine.count(ESSENCE) == 0 {
                if tc.due(1500) { if let Some(slot) = w.inv.first_slot(ESSENCE) { out.trade_offer_all(ESSENCE, slot); tc.last = Some(Instant::now()); dbg(&format!("offer-all slot {slot}")); } }
            } else if !tc.accepted_main || tc.due(4000) { out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.last = Some(Instant::now()); dbg("accept"); }
        }
        Some(IF_TRADECONFIRM) => { if !tc.accepted_confirm || tc.due(4000) { out.if_button(COM_TRADECONFIRM_ACCEPT); tc.accepted_confirm = true; tc.last = Some(Instant::now()); dbg("confirm"); } }
        other => {
            if other.is_some() && tc.due(3000) { dbg("unexpected interface open"); }
            tc.accepted_main = false; tc.accepted_confirm = false;
            // Strict handshake: exactly one op per side. We request once and wait; the desk answers once (we're adjacent
            // by then, so its op fires instantly). A second pending op on either side makes that player walk to the
            // other *after* the window opened, which closes it ("Other player declined trade").
            let busy = w.msg_since(tc.req_seq, "is busy at the moment"); // desk was mid-craft: retry soon
            if (tc.due(20000) || (busy && tc.due(2500))) && w.chat.is_none() { out.op_player_trade(main_pid); tc.last = Some(Instant::now()); tc.req_seq = w.msg_seq; }
        }
    }
}

pub fn crafter_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    {
        let mut s = sh.lock().unwrap();
        // stats for the dashboard
        let xp = w.xp(STAT_RUNECRAFT);
        if xp > 0 {
            if s.main.start_xp.is_none() { s.main.start_xp = Some(xp); s.main.start_epoch = Some(epoch()); }
            if xp > s.main.xp && s.main.xp > 0 { s.main.crafts += 1; s.main.ess_crafted += ((xp - s.main.xp) / 5) as u64; }
            s.main.xp = xp;
            s.main.level = w.level(STAT_RUNECRAFT);
            let now = epoch();
            if s.main.samples.back().map(|(t, _)| now >= t + 5).unwrap_or(true) { s.main.samples.push_back((now, xp)); if s.main.samples.len() > 2000 { s.main.samples.pop_front(); } }
        }
        s.main.runes = w.inv.count(AIR_RUNE);
        s.main.name = name.into();
    }
    if w.region() != Region::AirAltar || exec.busy() { return; }
    // craft whatever we hold as soon as no trade window is open
    if !in_trade(w) && w.inv.count(ESSENCE) > 0 {
        exec.set(vec![Action::OpLoc { op: 1, id: LOC_AIR_ALTAR.0, x: LOC_AIR_ALTAR.1, z: LOC_AIR_ALTAR.2, until: Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }]);
        return;
    }
    desk_tick(w, out, sh, tc, Desk::Crafter);
}

/// The ferry: outside the ruins it is a trade desk for haulers; with essence it goes in and is a runner to the crafter.
pub fn ferry_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    if exec.busy() || !w.has(AIR_TALISMAN) { return; }
    let desk_busy = sh.lock().unwrap().ferry_q.current.is_some();
    match w.region() {
        Region::AirAltar => {
            if w.inv.count(ESSENCE) > 0 || in_trade(w) { runner_trade(name, w, out, sh, tc, Desk::Crafter); }
            else { exec.set(vec![op_loc(1, LOC_AIR_EXIT_PORTAL, Cond::NotRegion(Region::AirAltar), 30)]); }
        }
        Region::Surface if w.dist(FERRY_SPOT.0, FERRY_SPOT.1) <= 3 => {
            if w.inv.count(ESSENCE) > 0 && !in_trade(w) && !desk_busy { exec.set(vec![enter_ruins()]); }
            else { desk_tick(w, out, sh, tc, Desk::Ferry); }
        }
        _ => {}
    }
}

/// Receiving side of a trade (crafter in the altar, ferry at the ruins): pick the next queued partner who is here,
/// answer their request once, accept both screens.
fn desk_tick(w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, desk: Desk) {
    let mut s = sh.lock().unwrap();
    let here = |l: &Live| match desk {
        Desk::Crafter => l.region == "AirAltar",
        Desk::Ferry => l.region == "Surface" && l.pos.is_some_and(|(x, z, _)| (x - FERRY_SPOT.0).abs().max((z - FERRY_SPOT.1).abs()) <= 3),
    };
    if s.desk(desk).current.is_none() {
        while let Some(n) = s.desk(desk).queue.pop_front() {
            if s.live.get(&n).is_some_and(|l| l.online && here(l)) { let q = s.desk(desk); q.current = Some(n); q.since = Some(Instant::now()); tc.ess_before = w.inv.count(ESSENCE); break; }
        }
    }
    let Some(partner) = s.desk(desk).current.clone() else { return };
    if s.desk(desk).since.is_some_and(|t| t.elapsed() > Duration::from_secs(45)) {
        s.event(format!("{desk:?} desk: trade with {partner} timed out; requeueing"));
        let q = s.desk(desk); q.current = None; q.queue.push_back(partner);
        drop(s);
        out.close_modal();
        return;
    }
    let Some(pid) = s.live.get(&partner).and_then(|l| l.pid) else { return };
    let req = s.desk(desk).req.clone();
    drop(s);
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if w.trade_other.count(ESSENCE) > 0 && (!tc.accepted_main || tc.due(4000)) { out.if_button(COM_TRADEMAIN_ACCEPT); tc.accepted_main = true; tc.last = Some(Instant::now()); }
            // (the trade script resets both accepts whenever an offer changes, so re-accepting every 4 s is harmless)
        }
        Some(IF_TRADECONFIRM) => { if !tc.accepted_confirm || tc.due(4000) { out.if_button(COM_TRADECONFIRM_ACCEPT); tc.accepted_confirm = true; tc.last = Some(Instant::now()); } }
        _ => {
            tc.accepted_main = false; tc.accepted_confirm = false;
            // answer the partner's own request exactly once: a second op landing after the window opened would restart
            // the interaction and close the trade ("Other player declined trade")
            if let Some((who, at)) = req {
                if who == partner && at.elapsed() < Duration::from_secs(4) && tc.answered != Some(at) {
                    out.op_player_trade(pid); tc.answered = Some(at); tc.last = Some(Instant::now());
                }
            }
        }
    }
}

/// Called by a desk owner's session when its essence count rises (trade completed): closes the trade slot.
pub fn desk_trade_done(sh: &Arc<Mutex<Shared>>, got: u32, desk: Desk) {
    let mut s = sh.lock().unwrap();
    if let Some(p) = s.desk(desk).current.take() {
        if let Some(l) = s.live.get_mut(&p) { l.trips += 1; l.ess_delivered += got as u64; }
        s.event(format!("{p} → {}: {got} essence", if desk == Desk::Crafter { "crafter" } else { "ferry" }));
    }
}

pub fn names() -> Vec<&'static str> {
    vec!["Runelord", "Pebble", "Flint", "Shale", "Cobble", "Quartz", "Basalt", "Gneiss", "Slate", "Grit", "Marble", "Jasper",
         "Onyx", "Garnet", "Agate", "Chert", "Mica", "Pumice", "Gabbro", "Talc", "Scoria", "Obsidia", "Feldspar", "Dolomite", "Tuff",
         "Beryl", "Topaz", "Opalis", "Zircon", "Galena", "Pyrite", "Hematite", "Calcite", "Fluorite", "Bauxite", "Cinnabar",
         "Malachite", "Azurite", "Rhodonite", "Sodalite", "Olivine", "Spinel", "Tourmaline", "Peridot", "Coral", "Amber", "Jet",
         "Lapis", "Turquois", "Iolite", "Kyanite", "Larimar", "Prehnite", "Sunstone", "Moonstone", "Bloodstn", "Tigereye",
         "Cuprite", "Barite", "Gypsum"]
}
