//! The Crafting trainer (autonomy iteration 7, docs/AUTONOMY.md): serves the ninth altar's `train craft 0 -> 46 (stafforb)` order.
//!
//! - **Route** (content, scripts/skill_crafting): clay from the Quartermaster's stock (the Diggers' clay, 4,000+ notes, handed over by
//!   steward.py `potter_moves`), a bucket of water from the Edgeville well (`bucket_empty` on `well`, general_use/water_sources.rs2),
//!   soft clay (clay on the water: `make_softclay`, the bucket comes back empty), then the potter's wheel in Barbarian Village
//!   (`craft_pottery_interface`, a skill_multi3 menu): pot (1, 6.3 xp), pie dish (7, 15 xp), bowl (8, 18 xp). The oven's 15 xp more per
//!   bowl is left out (5 ticks a piece and a failure roll), and so is every unfired piece: they are banked.
//!   46 is ~68k xp, ~3,800 clay; one bucket does all of it (it comes back empty after every soft clay).
//! - **Who**: control "orders" `{train, skill: "craft", house: "ninth-altar", level}` (fleet::train_target). rcarmy.rs deals one online
//!   Miner of the RC pod to it, like the altar lines; on disk it stays a Miner and rides `Job::Altar` while it trains. The order closing
//!   (Crafting reached) gives the Miner back.
//! - **Station**: Barbarian Village's wheel, the Edgeville bank and well are within 90 tiles of each other (webwalk risk 0 for a hp 10 bot).
//! - **Materials**: clay by hand-over into the bank (bank to bank); the bucket from the bank, else a ground spawn (BUCKET_SPOTS). Missing
//!   either, it waits at the bank and says so in status `potters` (`want`).
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

use crate::army::{self, Routes, Shared};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::site;
use crate::world::{Region, World};

pub const HOUSE: &str = "ninth-altar";
pub const SKILL: &str = "craft";
pub const STAT_CRAFTING: u8 = 12;
pub const CLAY: u16 = 434;
pub const SOFTCLAY: u16 = 1761;
pub const BUCKET: u16 = 1925;
pub const BUCKET_WATER: u16 = 1929;
/// the Edgeville well (loc 884, 2x2, map m48_54) and the Barbarian Village potter's wheels (loc 2642 at 3087,3409 and 3087,3410, forceapproach east, rotation 2)
pub const WELL: (u16, i32, i32) = (884, 3084, 3502);
pub const WHEEL: (u16, i32, i32) = (2642, 3087, 3409);
const AT_WELL: (i32, i32) = (3086, 3500);
/// the wheels' open side is the WEST one (loc rotation 2 turns forceapproach=east round): from 3088,3409 the server said "I can't reach that!"
/// (live 2026-12-01); webwalk reaches 3086,3409 from the east side by the hut's door, 10 tiles
const AT_WHEEL: (i32, i32) = (3086, 3409);
/// bucket_empty spawns (map obj 1925) the web walk reaches, the cheapest from the Edgeville bank first (risk 19, 31, 47). The Lumbridge one at
/// 3225,3294 is walled in (webwalk: no path; live 2026-12-01 "I can't reach that!")
pub const BUCKET_SPOTS: [(i32, i32); 3] = [(3026, 3289), (3020, 3291), (3121, 3359)];
/// skill_multi3 (interface 8880): the first / second / third option's Make X (pot, pie dish, bowl)
const IF_MULTI3: u16 = 8880;
const MAKEX_A: u16 = 8886;
const MAKEX_B: u16 = 8890;
const MAKEX_C: u16 = 8894;
/// soft clays made per plan (a plan is a few dozen steps; the next think carries on)
const BATCH: u32 = 12;
/// the dealt trainer is kept this long after the order closes (the same dwell as the altar lines)
pub const DWELL: Duration = crate::altar::DWELL;

/// the dealt trainer survives a restart (a deploy re-reads the control file, and a fresh deal would take another Miner while this one holds
/// a pack of clay: Bloodstn, 2026-12-01); the volume keeps `.tui`
const SAVE_PATH: &str = ".tui/potter.json";
static TRAINERS: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(|| Mutex::new(std::fs::read_to_string(SAVE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()));
static SEEN: Mutex<Option<(u8, Instant)>> = Mutex::new(None);

/// Whether the account is dealt as the Crafting trainer
pub fn is(name: &str) -> bool { TRAINERS.lock().contains(name) }
pub fn trainers() -> BTreeSet<String> { TRAINERS.lock().clone() }
/// apply the dealt set; the event line when it changed
pub fn set_trainers(t: BTreeSet<String>) -> Option<String> {
    let mut cur = TRAINERS.lock();
    if *cur == t { return None; }
    let line = format!("orders: crafting trainer → {:?}", t);
    let _ = std::fs::write(SAVE_PATH, serde_json::to_string(&t).unwrap_or_default());
    *cur = t;
    Some(line)
}
/// the Crafting level the house's open order wants now, or the last one while inside the dwell. Pure over its inputs.
pub fn wanted_with(order: Option<u8>, last: Option<(u8, Duration)>) -> Option<u8> {
    match (order, last) { (Some(l), _) => Some(l), (None, Some((l, ago))) if ago < DWELL => Some(l), _ => None }
}
/// `wanted_with` over the control orders, remembering the order for the dwell
pub fn wanted() -> Option<u8> {
    let order = crate::fleet::train_target(HOUSE, SKILL);
    let mut seen = SEEN.lock();
    if let Some(l) = order { *seen = Some((l, Instant::now())); }
    wanted_with(order, seen.map(|(l, t)| (l, t.elapsed())))
}
/// The one trainer: the one already dealt while `valid`, else the first of `candidates` (online Miners, in name order). Pure.
pub fn deal(want: bool, cur: &BTreeSet<String>, candidates: &[String], valid: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    if !want { return BTreeSet::new(); }
    if let Some(c) = cur.iter().find(|c| valid(c)) { return BTreeSet::from([c.clone()]); }
    candidates.first().map(|c| BTreeSet::from([c.clone()])).unwrap_or_default()
}

/// What the wheel makes at this level: (option button, name). Pot 1, pie dish 7, bowl 8 (pottery.struct unfired_*).
pub fn pick(level: u8) -> (u16, &'static str) {
    if level >= 8 { (MAKEX_C, "bowl") } else if level >= 7 { (MAKEX_B, "pie dish") } else { (MAKEX_A, "pot") }
}

fn bucket_held(w: &World) -> bool { w.has(BUCKET) || w.has(BUCKET_WATER) }
/// why the trainer can't work now (status `want`): None when it has what it needs
pub fn waiting_for(w: &World) -> Option<&'static str> {
    let clay = w.inv.count(CLAY) + w.inv.count(SOFTCLAY) > 0 || !w.bank_seen || w.bank.count(CLAY) > 0 || w.has(CLAY + 1);
    if !clay { return Some("clay"); }
    None
}

fn go(w: &World, rt: &Routes, dest: (i32, i32), r: i32, what: &str) -> Vec<Action> { crate::altar::go(w, rt, dest, r, what) }

/// The trainer's planner. Empty = stand.
pub fn plan(_name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let (clay, soft) = (w.inv.count(CLAY), w.inv.count(SOFTCLAY));
    // soft clay and no clay left to soften: the wheel
    if soft > 0 && clay == 0 {
        // (the exact tile: from 3088,3409, two tiles off, the server cannot reach the wheel)
        if w.pos().is_none_or(|p| (p.0, p.1) != AT_WHEEL) { return go(w, rt, AT_WHEEL, 0, "the potter's wheel"); }
        let (button, _) = pick(w.level(STAT_CRAFTING));
        return vec![Action::MakeAtLoc { id: WHEEL.0, x: WHEEL.1, z: WHEEL.2, item: SOFTCLAY, menu: IF_MULTI3, button, timeout: 40 + 6 * soft as u64 }];
    }
    // clay and a bucket: soften at the well, a bucket of water and the clay on it, one soft clay (and a bucket back) at a time
    if clay > 0 && bucket_held(w) {
        if w.dist(AT_WELL.0, AT_WELL.1) > 3 { return go(w, rt, AT_WELL, 2, "the well"); }
        let mut v = vec![];
        for k in 0..clay.min(BATCH) {
            if !(k == 0 && w.has(BUCKET_WATER)) {
                v.push(Action::UseOnLoc { id: WELL.0, x: WELL.1, z: WELL.2, obj: BUCKET, until: Cond::Has(BUCKET_WATER), timeout: 20 });
            }
            v.push(Action::UseOnHeld { obj: CLAY, onto: BUCKET_WATER, until: Cond::AtLeast(SOFTCLAY, soft + k + 1), timeout: 20 });
        }
        return v;
    }
    // no bucket anywhere but the ground: the cheapest spawn that shows one (or the first, to look)
    if !bucket_held(w) && w.bank_seen && w.bank.count(BUCKET) == 0 {
        let spot = BUCKET_SPOTS.iter().find(|(x, z)| w.objs.get(&(*x, *z)).is_some_and(|v| v.iter().any(|(o, _)| *o == BUCKET))).copied();
        let (x, z) = spot.unwrap_or(BUCKET_SPOTS[0]);
        if w.dist(x, z) > 8 { return go(w, rt, (x, z), 4, "a bucket"); }
        if spot.is_some() { return vec![Action::TakeObj { x, z, obj: BUCKET, timeout: 20 }]; }
        return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }];
    }
    // the bank: everything but the bucket (and the tools) in, the bucket and a pack of clay out
    let bank = site::BODY.bank;
    if w.dist(bank.0, bank.1) > 3 { return crate::altar::to_bank(w, rt, bank); }
    if waiting_for(w) == Some("clay") && clay == 0 && soft == 0 { return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }]; }
    vec![Action::BankOps { booth: site::BODY.booth, ops: bank_ops(w), timeout: 45 }]
}

/// the bank visit: deposit everything but the bucket (clay notes are un-noted by the deposit), take the bucket, then fill the pack with clay
pub fn bank_ops(w: &World) -> Vec<BankOp> {
    let mut ops: Vec<BankOp> = crate::fleet::deposit_junk(w).into_iter().filter(|o| !matches!(o, BankOp::DepositAll(x) if *x == BUCKET || *x == BUCKET_WATER)).collect();
    if !bucket_held(w) { ops.push(BankOp::WithdrawOne(BUCKET)); }
    ops.push(BankOp::Withdraw { obj: CLAY, got: CLAY, noted: false, min: 1 });
    ops
}

// ---------------------------------------------------------------- status and the role loop
#[derive(Clone, Default, Serialize)]
pub struct View { pub level: u8, pub xp: u32, pub xp_gained: u32, pub xp_h: u32, pub bank_clay: Option<u32>, pub bucket: bool, pub want: Option<String>, pub making: &'static str }
static VIEWS: LazyLock<Mutex<BTreeMap<String, View>>> = LazyLock::new(Default::default);
/// (xp, epoch) at the first reading of each trainer in this process
static START: LazyLock<Mutex<BTreeMap<String, (u32, u64)>>> = LazyLock::new(Default::default);

/// status JSON `potters`: {account: View} for the dealt trainers
pub fn status() -> serde_json::Value {
    let v = VIEWS.lock();
    serde_json::json!(trainers().into_iter().map(|n| { let view = v.get(&n).cloned().unwrap_or_default(); (n, view) }).collect::<BTreeMap<_, _>>())
}

/// the role loop, every think: the view (level, xp gained since this process saw it, the clay the bank holds, what it waits for)
pub fn tick(name: &str, w: &World, _out: &mut crate::net::Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>) {
    let (xp, level) = (w.xp(STAT_CRAFTING), w.level(STAT_CRAFTING));
    let now = army::epoch();
    let (start_xp, start_at) = *START.lock().entry(name.to_string()).or_insert((xp, now));
    let gained = xp.saturating_sub(start_xp);
    let xph = if now > start_at + 120 { (gained as f64 * 3600.0 / (now - start_at) as f64) as u32 } else { 0 };
    let want = waiting_for(w).map(String::from).or_else(|| (!bucket_held(w) && w.bank_seen && w.bank.count(BUCKET) == 0).then(|| "a bucket".to_string()));
    let mut v = VIEWS.lock();
    let e = v.entry(name.to_string()).or_default();
    let prev_level = e.level;
    *e = View { level, xp, xp_gained: gained, xp_h: xph, bank_clay: w.bank_seen.then(|| w.bank.count(CLAY) + w.inv.count(CLAY) + w.inv.count(SOFTCLAY)), bucket: bucket_held(w) || w.bank.count(BUCKET) > 0,
                want: want.clone(), making: pick(level).1 };
    if level != prev_level {
        drop(v);
        sh.lock().event(format!("{name}: POTTER Crafting {level} ({xp} xp, +{gained}, {xph} xp/h), making {}{}", pick(level).1, want.map(|x| format!(", wants {x}")).unwrap_or_default()));
    }
    let _ = exec;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(at: (i32, i32), craft_xp: u32) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.stats.insert(STAT_CRAFTING, (craft_xp, crate::world::level_for_xp(craft_xp)));
        w.me.pos = Some((at.0, at.1, 0));
        w
    }
    fn fill(w: &mut World, obj: u16, n: usize) { let mut k = 0; for s in w.inv.slots.iter_mut() { if s.is_none() && k < n { *s = Some((obj, 1)); k += 1; } } }
    fn bank(w: &mut World, items: &[(u16, u32)]) { w.bank_seen = true; w.bank.slots = items.iter().map(|i| Some(*i)).collect(); }

    #[test]
    fn the_wheel_makes_what_the_level_allows() {
        assert_eq!(pick(1), (MAKEX_A, "pot"));
        assert_eq!(pick(7), (MAKEX_B, "pie dish"));
        assert_eq!(pick(8), (MAKEX_C, "bowl"));
        assert_eq!(pick(46), (MAKEX_C, "bowl"));
    }

    #[test]
    fn one_trainer_for_an_open_order_and_the_dwell_after() {
        assert_eq!(wanted_with(Some(46), None), Some(46));
        assert_eq!(wanted_with(None, Some((46, Duration::from_secs(60)))), Some(46));
        assert_eq!(wanted_with(None, Some((46, DWELL + Duration::from_secs(1)))), None);
        assert_eq!(wanted_with(None, None), None);
        let cands = vec!["Ash".to_string(), "Bo".to_string()];
        let none = BTreeSet::new();
        assert_eq!(deal(true, &none, &cands, &|_| true), BTreeSet::from(["Ash".to_string()]));
        // kept while valid, replaced when not, released with the order
        let cur = BTreeSet::from(["Bo".to_string()]);
        assert_eq!(deal(true, &cur, &cands, &|_| true), cur);
        assert_eq!(deal(true, &cur, &cands, &|a| a != "Bo"), BTreeSet::from(["Ash".to_string()]));
        assert!(deal(false, &cur, &cands, &|_| true).is_empty());
        assert!(deal(true, &none, &[], &|_| true).is_empty());
    }

    #[test]
    fn bank_visit_takes_the_bucket_and_a_pack_of_clay() {
        let mut w = world(site::BODY.bank, 0);
        bank(&mut w, &[(CLAY, 900), (BUCKET, 1)]);
        fill(&mut w, 1436, 5);
        fill(&mut w, 1791, 2);
        let ops = bank_ops(&w);
        assert!(ops.contains(&BankOp::DepositAll(1436)) && ops.contains(&BankOp::DepositAll(1791)), "junk in: {ops:?}");
        assert!(ops.contains(&BankOp::WithdrawOne(BUCKET)));
        assert!(matches!(ops.last(), Some(BankOp::Withdraw { obj: CLAY, .. })));
        // holding the bucket: it stays
        fill(&mut w, BUCKET, 1);
        let ops = bank_ops(&w);
        assert!(!ops.contains(&BankOp::DepositAll(BUCKET)) && !ops.contains(&BankOp::WithdrawOne(BUCKET)));
    }

    #[test]
    fn plan_walks_the_cycle_bank_well_wheel() {
        let rt = Routes::new();
        // at the bank with a bucket and clay in it: the bank visit
        let mut w = world(site::BODY.bank, 0);
        bank(&mut w, &[(CLAY, 900), (BUCKET, 1)]);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::BankOps { .. }]));
        // clay and a bucket in the pack, at the well: bucket on the well, clay on the water, per clay
        let mut w = world(AT_WELL, 0);
        fill(&mut w, BUCKET, 1); fill(&mut w, CLAY, 3);
        let v = plan("T", &w, &rt);
        assert_eq!(v.len(), 6);
        assert!(matches!(&v[0], Action::UseOnLoc { id: 884, obj: BUCKET, .. }));
        assert!(matches!(&v[1], Action::UseOnHeld { obj: CLAY, onto: BUCKET_WATER, until: Cond::AtLeast(SOFTCLAY, 1), .. }));
        assert!(matches!(&v[5], Action::UseOnHeld { until: Cond::AtLeast(SOFTCLAY, 3), .. }));
        // a bucket of water already: no first fill
        let mut w = world(AT_WELL, 0);
        fill(&mut w, BUCKET_WATER, 1); fill(&mut w, CLAY, 1);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::UseOnHeld { .. }]));
        // soft clay only, at the wheel: the bowl batch (Crafting 8 = 801 xp)
        let mut w = world(AT_WHEEL, 801);
        fill(&mut w, BUCKET, 1); fill(&mut w, SOFTCLAY, 12);
        match plan("T", &w, &rt).as_slice() { [Action::MakeAtLoc { id: 2642, item: SOFTCLAY, button: MAKEX_C, .. }] => {} o => panic!("{o:?}") }
        // no clay in the bank, none held: wait at the bank and say so
        let mut w = world(site::BODY.bank, 0);
        bank(&mut w, &[(BUCKET, 1)]);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Wait { .. }]));
        assert_eq!(waiting_for(&w), Some("clay"));
        // a note from the hand-over counts as clay to come (the bank un-notes it)
        let mut w = world(site::BODY.bank, 0);
        bank(&mut w, &[(BUCKET, 1)]); fill(&mut w, CLAY + 1, 1);
        assert_eq!(waiting_for(&w), None);
    }

    #[test]
    fn no_bucket_anywhere_goes_for_a_ground_one() {
        let rt = Routes::new();
        let mut w = world(BUCKET_SPOTS[0], 0);
        bank(&mut w, &[(CLAY, 900)]);
        // the spawn shows nothing: wait there
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::Wait { .. }]));
        w.objs.insert(BUCKET_SPOTS[0], vec![(BUCKET, 1)]);
        assert!(matches!(plan("T", &w, &rt).as_slice(), [Action::TakeObj { obj: BUCKET, .. }]));
    }
}
