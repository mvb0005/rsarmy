//! Crafter 2 and its ferry line (user 2026-11-26, docs/toolkit/12-second-crafter.md). "The new runecrafter needs its own
//! runners, and half of the essence needs to go to it." A second runecrafter, levelling now and crafting nature runes
//! at Runecraft 44, fed by its own ferries (`Job::Feeder`). It never touches Runelord's line: other job, other desk,
//! other altar, and Runelord's 35 BankFerries stay as they are.
//!
//! - **Who**: control `"crafter2": "<name>"` (Quartz). Feeders are **new accounts**: a fresh Runner that finishes Rune
//!   Mysteries holding an air talisman becomes a Feeder while the line is short (rcarmy's role switch; Runelord's ferries
//!   are filled first). On disk both are Miners (a Feeder with site "feeder"); the control key and `army::parse_roster` re-apply them.
//! - **Where**: the Air Altar. Air needs no talisman beyond the quest's, and air 1 → 44 is ~11k essence, a few hours fed.
//!   Crafter 2 stands on the altar's approach tile and owns `DESK` (swarm::desk, to-owner, order-agnostic: no login-order
//!   rule); each Feeder walks Falador east bank → ruins → the desk with FEEDER_LOAD essence, trades, portals out.
//! - **Essence, split**: each Feeder's own bank. Empty, it holds the miners' desk at Edgeville for one trade and the
//!   courier there deals it `CHUNK` notes, banked on the spot (bank-to-bank). The line's size follows the split: target
//!   = share × (mined − Runelord's use) per hour ÷ FEEDER_ESS_H (control `crafter2_share`, default 0.5;
//!   `crafter2_feeders_max`, default 15). Couriers keep STOCK_FLOOR: below it no Feeder takes notes. Status `split`.
//! - **Safety** (rune-training-safety): crafter 2 banks its runes every RUNE_BANK_AT, portals out when hurt or
//!   poisoned, and flees attackers. On the nature line (the Karamja jungle) crafter 2, its Ferries and its haulers carry
//!   FOOD_NATURE lobsters and tick-eat (`eat_tick`, quest::survive's Eater); the food comes from a food desk's stock by a
//!   noted hand-over (handover.rs, BACKLOG 12), and no one leaves the mainland without it. The air line carries none.
//!   With no Feeder online it crafts from its own bank, one load at a time.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::army::{self, Job, Routes, Shared, TradeCtl};
use crate::desk::{DeskCtl, DeskSpec, Flow, Requeue};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::site::{self, Site};
use crate::world::{Region, World};

/// crafter 2's line: the Air Altar to Runecraft 44, then nature (crafter 2's tick flips it once it holds or banks a
/// nature talisman at 44; kept in LINE_PATH across deploys)
static NATURE_ON: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(std::fs::read_to_string(LINE_PATH).is_ok_and(|t| t.trim() == "nature")));
const LINE_PATH: &str = ".tui/crafter2-line";
pub fn nature() -> bool { NATURE_ON.load(Ordering::Relaxed) }
pub fn line() -> &'static Site { if nature() { &site::NATURE } else { &site::AIR } }
/// control `crafter2_line`: "air" pins the line on air (the haulers can't survive the jungle: BACKLOG 9), "auto" (the
/// default) moves to nature at 44 with a nature talisman
static PIN_AIR: AtomicBool = AtomicBool::new(false);
pub fn set_line_control(v: Option<&str>) { PIN_AIR.store(v == Some("air"), Ordering::Relaxed); }
pub fn pinned_air() -> bool { PIN_AIR.load(Ordering::Relaxed) }
/// set the line (true: nature); returns whether it changed
pub fn set_nature(on: bool) -> bool {
    let was = NATURE_ON.swap(on, Ordering::Relaxed);
    if was != on { let _ = std::fs::write(LINE_PATH, if on { "nature" } else { "air" }); }
    was != on
}
/// the nature line's level (runecraft.dbrow runecraft_nature level)
pub const NATURE_LEVEL: u8 = 44;
/// the boat fare each way (Ardougne ⇄ Brimhaven): a nature trip leaves the bank with at least two
pub const FARE: u32 = 60;
/// coins a nature-line bank visit tops the pack up to: one round trip, so a death in the jungle (spiders killed 4 haulers
/// in the first 10 min, 2026-11-26) costs at most that and the bank still pays the next one
pub const FARE_KEEP: u32 = FARE;
/// a hauler within this of the portal landing trades its Ferry (the planner walks no closer, the tick stops the walk)
pub const LANDING_R: i32 = 4;
/// at most this many Feeders holding a nature talisman ferry (the rest haul)
pub const MAX_FERRIES: usize = 2;
/// notes one desk trade deals a Feeder (or a solo crafter 2): ~11 h of a Feeder's trips
pub const CHUNK: u32 = 8100;
/// the courier's notes: a Feeder takes the desk only while the courier holds more than this (Runelord's ferries' chunks first)
pub const COURIER_KEEPS: u32 = 20_000;
/// both couriers' notes together: below this no Feeder draws (the half of the 3.37M banked surplus kept for Runelord's line)
pub const STOCK_FLOOR: u32 = 1_700_000;
/// a Feeder's load on the air line: crafter 2 holds its talisman and a rune stack, so 25 fit
pub const FEEDER_LOAD: u32 = 25;
/// the nature line's load (hauler → Ferry → crafter 2): crafter 2 holds its talisman, the fare coins, its rune stack and
/// FOOD_NATURE food, so 23 fit (rune-training-safety: food on every jungle leg, at 8% of a trip's essence)
pub const NATURE_LOAD: u32 = 23;
pub fn load() -> u32 { if nature() { NATURE_LOAD } else { FEEDER_LOAD } }
/// essence per hour one Feeder delivers (a BankFerry's measured air round trip, ~2.2 min)
pub const FEEDER_ESS_H: f64 = 680.0;
/// a nature hauler: Ardougne south ⇄ the ruins by boat, ~210 s each way at full energy, ~5 min with the walking (est.)
pub const FEEDER_ESS_H_NATURE: f64 = 300.0;
fn feeder_ess_h() -> f64 { if nature() { FEEDER_ESS_H_NATURE } else { FEEDER_ESS_H } }
/// crafter 2 banks its runes at this many (a death drops them); nature runes walk through the Karamja jungle
pub const RUNE_BANK_AT: u32 = 5000;
pub const RUNE_BANK_AT_NATURE: u32 = 2000;
fn rune_bank_at() -> u32 { if nature() { RUNE_BANK_AT_NATURE } else { RUNE_BANK_AT } }
/// the Feeders' marker on disk (save_roster writes a Feeder as a Miner with this site)
pub const FEEDER_SITE: &str = "feeder";
/// xp per essence ×10 (runecraft.dbrow `experience`)
const AIR_XP10: u32 = 50;
const BODY_XP10: u32 = 75;
const NATURE_XP10: u32 = 90;
/// food carried on the nature line (survive::FOOD; the pantry's lobsters by hand-over): two jungle-spider bites (max 5)
/// kill a 10-hp hauler, one lobster heals 12
pub const FOOD_NATURE: u32 = 2;
/// a line member with less food than this (pack + bank) is "short" in the status: time for another hand-over
pub const FOOD_LOW: u32 = 10;
/// food to carry now: FOOD_NATURE on the nature line, none on the air line (no hostile npc on its walks)
pub fn food_cap() -> u32 { if nature() { FOOD_NATURE } else { 0 } }
/// crafter 2 carries more on its nature legs (it ate down to hp 3 by the ruins with 2, 2026-11-27): FOOD_C2_TRIP out of the
/// bank, and in the temple it eats down to FOOD_NATURE before it takes a load (eat_tick; a 23 load needs the slots)
pub const FOOD_C2_TRIP: u32 = 4;
fn c2_cap() -> u32 { if nature() { FOOD_C2_TRIP } else { 0 } }
/// on Karamja a line member eats at this many hp under its base (a jungle spider hits 5): one more hit never kills
pub const EAT_MARGIN: u8 = 6;
/// CRAFTER2 status line period
const STATUS_EVERY: Duration = Duration::from_secs(300);

/// the trade desk in the Air Altar: Feeders give, crafter 2 takes
pub static DESK: DeskSpec = DeskSpec { name: "crafter2", flow: Flow::ToOwner, at: (2842, 4833), level: 0, radius: 8,
    timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };
/// the same in the nature temple: the Ferries give
pub static DESK_NATURE: DeskSpec = DeskSpec { name: "crafter2_nature", flow: Flow::ToOwner, at: (2400, 4839), level: 0, radius: 8,
    timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };
pub fn desk() -> &'static DeskSpec { if nature() { &DESK_NATURE } else { &DESK } }
/// the Ferries' desks at the exit portal's landing by the nature ruins: a hauler (a Feeder without a talisman) gives its
/// 25, the Ferry takes them in (the army's 2026-11-14 Ferry pattern, on swarm::desk). Radius LANDING_R: a hauler is picked
/// only where it holds still. Both desks share the tile: each answers only its own current partner (desk.rs), proven live
pub static FERRY_DESKS: [DeskSpec; MAX_FERRIES] = [
    DeskSpec { name: "c2ferry0", flow: Flow::ToOwner, at: (2865, 3022), level: 0, radius: LANDING_R, timeout: Duration::from_secs(15), requeue: Requeue::IfHolding },
    DeskSpec { name: "c2ferry1", flow: Flow::ToOwner, at: (2865, 3022), level: 0, radius: LANDING_R, timeout: Duration::from_secs(15), requeue: Requeue::IfHolding },
];
/// Feeders holding (or banking) a nature talisman, by name: the first MAX_FERRIES (sorted) ferry
static HOLDERS: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn note_holder(name: &str, holds: bool) {
    let mut h = HOLDERS.lock().unwrap();
    let i = h.iter().position(|n| n == name);
    match (holds, i) { (true, None) => { h.push(name.to_string()); h.sort(); } (false, Some(i)) => { h.remove(i); } _ => {} }
}
pub fn ferries() -> Vec<String> { HOLDERS.lock().unwrap().iter().take(MAX_FERRIES).cloned().collect() }
/// this Feeder's ferry desk index when it ferries
pub fn ferry_index(name: &str) -> Option<usize> { ferries().iter().position(|n| n == name) }
/// a hauler's ferry: its name hashed over the ferries (stable while the ferries are)
pub fn ferry_for(name: &str) -> Option<(usize, String)> {
    let f = ferries();
    if f.is_empty() { return None; }
    let i = name.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % f.len();
    Some((i, f[i].clone()))
}
fn holds_nature(w: &World) -> bool { w.has(NATURE_TALISMAN) || (w.bank_seen && w.bank.count(NATURE_TALISMAN) > 0) }

// ---- the split (control keys, set by rcarmy's control poll; read by the role switch and the status)
static SHARE_PCT: AtomicU32 = AtomicU32::new(50);
static FEEDERS_MAX: AtomicUsize = AtomicUsize::new(15);
/// Feeders wanted now (crafter 2's think sets it; rcarmy's role switch reads it)
pub static FEEDER_TARGET: AtomicUsize = AtomicUsize::new(0);
static FEEDERS_ONLINE: AtomicUsize = AtomicUsize::new(0);
/// crafter 2's essence crafted per hour (its 10-60 min window)
static C2_ESS_H: AtomicU64 = AtomicU64::new(0);
pub fn set_control(share: f64, max: usize) { SHARE_PCT.store((share.clamp(0.0, 1.0) * 100.0).round() as u32, Ordering::Relaxed); FEEDERS_MAX.store(max, Ordering::Relaxed); }
pub fn feeder_target() -> usize { FEEDER_TARGET.load(Ordering::Relaxed) }

/// Feeders for a split: share × surplus per hour (mined − Runelord's use), FEEDER_ESS_H each, at most `max`
pub fn target_for(mined_h: f64, used_h: f64, share: f64, max: usize) -> usize {
    (((mined_h - used_h).max(0.0) * share / feeder_ess_h()).round() as usize).min(max)
}

/// (mined, Runelord's use) per hour, from the last 60 minutes of `ess_flow` (scaled up when it holds less)
pub fn flow_per_hour(s: &Shared) -> (f64, f64) {
    let now = army::epoch() / 60;
    let rows: Vec<_> = s.ess_flow.iter().filter(|b| b.0 + 60 > now && b.0 < now).collect();
    if rows.is_empty() { return (0.0, 0.0); }
    let k = 60.0 / rows.len() as f64;
    (rows.iter().map(|b| b.1 as f64).sum::<f64>() * k, rows.iter().map(|b| b.2 as f64).sum::<f64>() * k)
}

fn couriers_notes(s: &Shared) -> u32 {
    s.roster.iter().filter(|m| m.job == Job::Courier).filter_map(|m| s.live.get(&m.name))
        .map(|l| l.inv.iter().filter(|(o, _)| *o == ESSENCE_NOTE).map(|(_, n)| *n).sum::<u32>()).sum()
}

/// each line member's food, pack + bank (as last seen at a bank): the status's food_short names who needs a hand-over
static FOOD_BOOK: LazyLock<Mutex<std::collections::BTreeMap<String, u32>>> = LazyLock::new(Default::default);
/// eats on the line since this process started (eat_tick)
static EATS: AtomicU64 = AtomicU64::new(0);
/// each line member's coins, pack + bank (as last seen at a bank): the status's fare_want names who can't pay a round trip
static FARE_BOOK: LazyLock<Mutex<std::collections::BTreeMap<String, u32>>> = LazyLock::new(Default::default);
/// line members standing at a bank now: only they are served by `food_auto` (a hand-over pulled two loaded haulers off
/// their trip back to Falador, 2026-11-27); an errand once started runs to its end
static AT_BANK: LazyLock<Mutex<std::collections::BTreeSet<String>>> = LazyLock::new(Default::default);
fn note_food(name: &str, w: &World) {
    let at_bank = w.region() == Region::Surface && crate::fleet::BANKS.iter().any(|b| w.dist(b.1, b.2) <= 4);
    { let mut a = AT_BANK.lock().unwrap(); if at_bank { a.insert(name.to_string()); } else { a.remove(name); } }
    if !w.bank_seen { return; }
    let n = food_count(w) + bank_food_count(w);
    FOOD_BOOK.lock().unwrap().insert(name.to_string(), n);
    FARE_BOOK.lock().unwrap().insert(name.to_string(), w.inv.count(COINS) + w.bank.count(COINS));
}
/// the nature line's online members whose coins (pack + bank, last seen) can't pay a round trip: control `food_auto`'s
/// `"want": "fare"` templates (handover.rs; 8 new Feeders waited broke at a bank and were retired as stranded, 2026-11-27)
pub fn fare_want(s: &Shared) -> Vec<String> {
    if !nature() { return vec![]; }
    let b = FARE_BOOK.lock().unwrap();
    let a = AT_BANK.lock().unwrap();
    line_members(s).into_iter().filter(|n| b.get(n).is_some_and(|c| *c < FARE) && a.contains(n) && s.live.get(n).is_some_and(|l| l.online)).collect()
}
/// line members (by name, among `live`) with less than FOOD_LOW food
pub fn food_short(live: &[String]) -> Vec<String> {
    let b = FOOD_BOOK.lock().unwrap();
    live.iter().filter(|n| b.get(*n).is_none_or(|k| *k < FOOD_LOW)).cloned().collect()
}
/// the nature line's members that are online and short of food: the receivers of control `food_auto` (handover.rs).
/// Online only: the giver serves entries in order and waits up to 20 min on each
pub fn food_want(s: &Shared) -> Vec<String> {
    if !nature() { return vec![]; }
    let a = AT_BANK.lock().unwrap();
    food_short(&line_members(s)).into_iter().filter(|n| a.contains(n) && s.live.get(n).is_some_and(|l| l.online)).collect()
}
fn line_members(s: &Shared) -> Vec<String> { s.roster.iter().filter(|m| matches!(m.job, Job::Feeder | Job::Crafter2) && !m.retired).map(|m| m.name.clone()).collect() }

/// Every think of crafter 2 and its Feeders: tick-eat (quest::survive's Eater: on a predicted lethal hit, or hurt to half
/// and hit lately; a poison in peril) with the food the nature line carries. Fleeing is EventCtl's (flee_attackers).
pub fn eat_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>) {
    static EATERS: LazyLock<Mutex<std::collections::HashMap<String, crate::quest::survive::Eater>>> = LazyLock::new(Default::default);
    static TOPUP: LazyLock<Mutex<std::collections::HashMap<String, u64>>> = LazyLock::new(Default::default);
    if army::in_trade(w) || (food_count(w) == 0 && crate::quest::survive::poison_cure(w).is_none()) { return; }
    let hp = w.level(3);
    let base = w.base_level(3);
    // crafter 2 in the temple eats its trip's extra food down to FOOD_NATURE (the load's slots); on Karamja anyone eats at
    // base − EAT_MARGIN, so one more spider hit never kills (the Eater alone let Quartz fall to hp 3 by the ruins)
    let in_temple = w.region() == Region::NatureAltar && food_count(w) > FOOD_NATURE;
    let topup = on_karamja(w) && hp > 0 && hp + EAT_MARGIN <= base;
    if in_temple || topup {
        let mut t = TOPUP.lock().unwrap();
        if t.get(name).is_none_or(|f| w.frames >= f + 4 || w.frames < *f) {
            if let Some((o, slot)) = food_ids().find_map(|o| w.inv.first_slot(o).map(|s| (o, s))) {
                out.op_held1(o, slot);
                t.insert(name.to_string(), w.frames);
                drop(t);
                EATS.fetch_add(1, Ordering::Relaxed);
                let why = if in_temple { "the trip's extra food, in the temple" } else { "on Karamja under the margin" };
                sh.lock().unwrap().event(format!("{name}: CRAFTER2 FOOD ate at hp {hp}/{base} ({why}) at {:?} ({} food left)", w.pos(), food_count(w).saturating_sub(1)));
                return;
            }
        }
        if in_temple { return; }
    }
    let (ate, flee) = {
        let mut e = EATERS.lock().unwrap();
        let e = e.entry(name.to_string()).or_default();
        if e.cure(w, out) { (true, None) } else {
            match e.tick(w, out) { crate::quest::survive::Tick::Ate => (true, None), crate::quest::survive::Tick::Flee(why) => (false, Some(why)), _ => (false, None) }
        }
    };
    if ate { EATS.fetch_add(1, Ordering::Relaxed); }
    let line = if ate { Some(format!("{name}: CRAFTER2 FOOD ate at hp {hp} at {:?} ({} food left)", w.pos(), food_count(w).saturating_sub(1))) }
        else { flee.map(|why| format!("{name}: CRAFTER2 FOOD {why} (EventCtl flees)")) };
    if let Some(l) = line { sh.lock().unwrap().event(l); }
}

/// the status's `split`: where the essence goes, per hour
pub fn split_json(s: &Shared) -> serde_json::Value {
    let (mined, used) = flow_per_hour(s);
    let feeders = s.roster.iter().filter(|m| m.job == Job::Feeder && !m.retired).count();
    serde_json::json!({
        "share": SHARE_PCT.load(Ordering::Relaxed) as f64 / 100.0, "mined_h": mined.round(), "runelord_ess_h": used.round(),
        "surplus_h": (mined - used).round(), "crafter2_ess_h": C2_ESS_H.load(Ordering::Relaxed),
        "feeders": feeders, "feeders_online": FEEDERS_ONLINE.load(Ordering::Relaxed), "feeders_target": feeder_target(),
        "courier_notes": couriers_notes(s), "stock_floor": STOCK_FLOOR,
        "line": line().name, "ferries": ferries(), "line_control": if pinned_air() { "air" } else { "auto" }, "load": load(),
        "food_short": food_short(&line_members(s)), "food_want": food_want(s), "fare_want": fare_want(s), "food": FOOD_BOOK.lock().unwrap().clone(), "eats": EATS.load(Ordering::Relaxed),
    })
}

fn food_count(w: &World) -> u32 { crate::quest::survive::food_count(w) }
fn is_food(o: u16) -> bool { crate::quest::survive::FOOD.iter().any(|(f, _)| *f == o) }
fn bank_food(w: &World) -> Option<u16> { crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.bank_seen && w.bank.count(*o) > 0) }
fn bank_food_count(w: &World) -> u32 { if w.bank_seen { crate::quest::survive::FOOD.iter().map(|(o, _)| w.bank.count(*o)).sum() } else { 0 } }
/// food notes from a hand-over in the pack (banked at the nearest bank, where they become food)
fn food_notes(w: &World) -> bool { crate::courier::food::KINDS.iter().any(|k| w.has(crate::courier::food::note(*k))) }
/// a food in the pack that's kept (not junk): any food while we carry no more than the line's cap
fn food_kept(w: &World, o: u16) -> bool { food_kept_cap(w, o, food_cap()) }
fn food_kept_cap(w: &World, o: u16, cap: u32) -> bool { is_food(o) && food_count(w) <= cap }
fn food_ids() -> impl Iterator<Item = u16> { crate::quest::survive::FOOD.iter().map(|(o, _)| *o) }
/// a nature trip may leave the mainland: FOOD_NATURE carried, or what's left when the bank has none, or already on the island
pub fn food_ok(w: &World) -> bool {
    let n = food_count(w);
    !nature() || n >= FOOD_NATURE || (n >= 1 && w.bank_seen && bank_food(w).is_none()) || on_karamja(w)
}
/// no food anywhere (pack and bank seen empty): the nature line waits at the bank for a food hand-over
fn no_food(w: &World) -> bool { nature() && food_count(w) == 0 && w.bank_seen && bank_food(w).is_none() && !food_notes(w) && !on_karamja(w) }
/// A bank visit's food on the nature line: up to FOOD_NATURE of the kind we hold (if banked), else the best banked.
/// `held` is the food the pack keeps after the visit's deposits.
fn food_ops(w: &World, held: u32, target: u32, ops: &mut Vec<BankOp>) {
    if !nature() || held >= target { return; }
    let have = food_ids().find(|o| held > 0 && w.has(*o) && w.bank_seen && w.bank.count(*o) > 0);
    let Some(f) = have.or_else(|| bank_food(w)) else { return };
    let mine = if held > 0 { w.inv.count(f) } else { 0 };
    ops.push(BankOp::WithdrawN { obj: f, n: target - held + mine });
}
fn runes(w: &World) -> u32 { site::RUNES.iter().map(|r| w.inv.count(*r)).sum() }

/// web walking (or the route graph) to a tile
fn go(w: &World, rt: &Routes, dest: (i32, i32), r: i32, what: &str) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, dest, r, what) { return v; }
    crate::nav::plan(rt, w, dest, r).unwrap_or_else(|| vec![Action::WalkNear(dest.0, dest.1, r)])
}
fn to_bank(w: &World, rt: &Routes, bank: (i32, i32)) -> Vec<Action> { let mut v = go(w, rt, bank, 1, "the bank"); v.push(Action::WalkNear(bank.0, bank.1, 1)); v }
/// into the line's altar: one web walk with the talisman on the ruins, or the route + the ruins
fn to_altar(w: &World, rt: &Routes, r: i32) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, line().crafter_spot, r, "the altar") { return v; }
    let mut v = go(w, rt, line().outside, 2, "the ruins");
    v.push(Action::UseOnLoc { id: line().ruins.0, x: line().ruins.1, z: line().ruins.2, obj: line().talisman, until: Cond::Region(line().region), timeout: 40 });
    v
}
/// out of essence: to the ferries' bank (Edgeville), where the tick holds the miners' desk
fn for_notes(w: &World, rt: &Routes) -> Vec<Action> {
    let b = site::site().bank;
    if w.dist(b.0, b.1) <= 3 { vec![] } else { to_bank(w, rt, b) }
}
/// where to bank: the ferries' bank when standing at it with notes (after the desk trade), else the line's; on the nature
/// line off Karamja without the fare, the nearest bank (any bank pays it: the walk to Ardougne crosses White Wolf
/// Mountain, which the mountain guard refuses a fragile bot)
fn bank_here(w: &World) -> ((i32, i32), (u16, i32, i32)) {
    let fb = site::site().bank;
    if w.has(ESSENCE_NOTE) && w.dist(fb.0, fb.1) <= 6 { return (fb, site::site().booth); }
    // food notes from a hand-over (any bank's booth): banked where we got them (banks are one per account)
    if food_notes(w) {
        if let Some((x, z, _)) = w.pos() {
            let b = crate::chatmarket::bank_booth(crate::chatmarket::nearest_bank_to(x, z));
            if w.dist(b.1, b.2) <= 6 { return ((b.1, b.2), b); }
        }
    }
    if nature() && !fare_ok(w) {
        if let Some((x, z, _)) = w.pos() {
            let b = crate::chatmarket::bank_booth(crate::chatmarket::nearest_bank_to(x, z));
            if (b.1, b.2) != (line().booth.1, line().booth.2) { return ((b.1, b.2), b); }
        }
    }
    (line().bank, line().booth)
}

/// on Karamja (Brimhaven, Musa Point, the jungle up to the nature ruins): the boat back needs no bank visit first
pub fn on_karamja(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 0 && (2740..2960).contains(&x) && (2880..3240).contains(&z)) }
/// a nature trip may leave: the fare there and back in the pack (or already on the island)
fn fare_ok(w: &World) -> bool { !nature() || w.inv.count(COINS) >= FARE || on_karamja(w) }
/// a nature bank visit: coins up to FARE_KEEP when under a round trip's fare (what the bank holds)
fn fare_ops(w: &World, ops: &mut Vec<BankOp>) {
    if !nature() { return; }
    let mut have = w.inv.count(COINS);
    // more than the fare in the pack (a hand-over's 1,000): the rest stays banked
    if have > FARE_KEEP { ops.push(BankOp::DepositAll(COINS)); have = 0; }
    let banked = if w.bank_seen { w.bank.count(COINS) + w.inv.count(COINS) - have } else { 0 };
    // (WithdrawN's n is the count to hold, not to take: "FARE_KEEP - have" with 48 held was done at once, and Quartz and
    // Jo Bloodstn looped empty bank visits at Ardougne until the livelock relog, 2026-11-27)
    if have < FARE && banked > 0 { ops.push(BankOp::WithdrawN { obj: COINS, n: FARE_KEEP.min(have + banked) }); }
}

/// Crafter 2's planner. Empty = stand (the tick runs the desk and crafts what lands).
pub fn plan(w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    let solo = FEEDERS_ONLINE.load(Ordering::Relaxed) == 0;
    let stock = w.bank_seen && w.bank.count(ESSENCE) > 0;
    if let Some(here) = site::of_region(w.region()) {
        // essence in the line's altar: the tick crafts it once the desk has booked the trade (the planner runs the moment
        // the window closes: crafting here read every trade as failed, 2026-11-26)
        if std::ptr::eq(here, line()) && w.inv.count(ESSENCE) > 0 && !w.in_danger() { return vec![]; }
        // only the talisman, the rune stack and the line's food: anything else (a random event's gift) takes a slot a load needs
        // (both lines' talismans and coins are never junk, nor food in the other line's altar: pinned to air in the nature
        // temple, Quartz dropped its nature talisman and food, then looped on a Drop that kept its coins: 20 min idle, 2026-11-27)
        let off_line = !std::ptr::eq(here, line());
        if w.inv.slots.iter().flatten().any(|(o, _)| !(*o == ESSENCE || *o == AIR_TALISMAN || *o == NATURE_TALISMAN || *o == COINS || site::RUNES.contains(o)
            || food_kept_cap(w, *o, c2_cap()) || (off_line && is_food(*o)))) {
            let mut keep = vec![ESSENCE, AIR_TALISMAN, NATURE_TALISMAN, COINS]; keep.extend(site::RUNES);
            if off_line || food_count(w) <= c2_cap() { keep.extend(food_ids()); }
            return vec![Action::Drop { keep }];
        }
        if !std::ptr::eq(here, line()) || w.in_danger() || runes(w) >= rune_bank_at() || (solo && stock) { return vec![site::exit_altar(w)]; }
        let s = line().crafter_spot;
        return if w.dist(s.0, s.1) > 0 { vec![Action::WalkTo(s.0, s.1)] } else { vec![] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let food_ok = food_ok(w);
    let junk = w.inv.slots.iter().flatten().any(|(o, _)| !(*o == ESSENCE || *o == line().talisman || (nature() && *o == COINS) || food_kept_cap(w, *o, c2_cap())));
    let loaded = w.inv.count(ESSENCE) > 0 && w.free_slots() == 0;
    // the desk (fed) or a full load (solo): in, with the talisman and food
    if w.has(line().talisman) && food_ok && !junk && fare_ok(w) && (!solo || loaded) { return to_altar(w, rt, 0); }
    // solo, nothing banked: notes from the courier
    if solo && !junk && w.inv.count(ESSENCE) == 0 && w.bank_lacks(ESSENCE) && w.has(line().talisman) && food_ok { return for_notes(w, rt); }
    let (bank, booth) = bank_here(w);
    // no food carried or banked on the nature line: wait at the bank for the food hand-over (control "handover", noted)
    if no_food(w) && !junk && w.has(line().talisman) && !w.has(ESSENCE_NOTE) && w.dist(bank.0, bank.1) <= 3 { return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }]; }
    if w.dist(bank.0, bank.1) > 3 { return to_bank(w, rt, bank); }
    vec![Action::BankOps { booth, ops: bank_ops(w, solo), timeout: 45 }]
}

/// Crafter 2's bank visit: everything but the essence, the talisman and the line's food goes in; the talisman and (on
/// the nature line) FOOD_NATURE food come out, and (solo) a load of essence.
pub fn bank_ops(w: &World, solo: bool) -> Vec<BankOp> {
    let mut ops: Vec<BankOp> = vec![];
    for (o, _) in w.inv.slots.iter().flatten() {
        let keep = *o == ESSENCE || *o == line().talisman || food_kept_cap(w, *o, c2_cap()) || (nature() && *o == COINS);
        if !keep && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    if !w.has(line().talisman) { ops.push(BankOp::WithdrawOne(line().talisman)); }
    fare_ops(w, &mut ops);
    food_ops(w, if food_count(w) <= c2_cap() { food_count(w) } else { 0 }, FOOD_C2_TRIP, &mut ops);
    if solo { ops.push(BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 }); }
    ops
}

/// A Feeder's planner: its bank (Falador east) → FEEDER_LOAD essence → the crafter-2 desk in the Air Altar → out.
/// On the nature line: a Ferry or a hauler (nature_feeder_plan).
pub fn feeder_plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    if nature() { return nature_feeder_plan(name, w, rt); }
    let ess = w.inv.count(ESSENCE);
    if let Some(here) = site::of_region(w.region()) {
        // (a load is exactly FEEDER_LOAD, offered by count: what's left over goes back at the bank)
        return if std::ptr::eq(here, line()) && ess >= FEEDER_LOAD { vec![] } else { vec![site::exit_altar(w)] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != ESSENCE && *o != line().talisman).collect();
    if ess >= FEEDER_LOAD && w.has(line().talisman) && junk.is_empty() { return to_altar(w, rt, 4); }
    if junk.is_empty() && ess == 0 && w.bank_lacks(ESSENCE) && w.has(line().talisman) { return for_notes(w, rt); }
    let (bank, booth) = bank_here(w);
    if w.dist(bank.0, bank.1) > 3 { return to_bank(w, rt, bank); }
    vec![Action::BankOps { booth, ops: feeder_bank_ops(w, false), timeout: 45 }]
}

/// The nature line (no talisman for every Feeder, BACKLOG 9): a **Ferry** (one of the first MAX_FERRIES Feeders holding a
/// nature talisman) waits at the exit portal's landing by the ruins, takes a hauler's 25 there, goes in and gives them to
/// crafter 2, and comes out by the portal onto the same tile. A **hauler** banks at Ardougne south: 25 essence and the boat
/// fare, the boat to Brimhaven, the jungle path to the landing, its 25 to its Ferry, and back.
pub fn nature_feeder_plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    let ess = w.inv.count(ESSENCE);
    let ld = load();
    let ferry = ferry_index(name).is_some();
    if let Some(here) = site::of_region(w.region()) {
        return if ferry && std::ptr::eq(here, &site::NATURE) && ess >= ld { vec![] } else { vec![site::exit_altar(w)] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let keep = |o: u16| o == ESSENCE || o == COINS || (ferry && o == NATURE_TALISMAN) || food_kept(w, o);
    // (on the island food is never junk: there's no bank to put it in, and it's what the walk back eats)
    let junk = if on_karamja(w) { w.inv.slots.iter().flatten().any(|(o, _)| !keep(*o) && !is_food(*o)) } else { w.inv.slots.iter().flatten().any(|(o, _)| !keep(*o)) };
    let trip_ok = fare_ok(w) && food_ok(w);
    let landing = site::NATURE.outside;
    if ferry && w.has(NATURE_TALISMAN) {
        // a gift or a short load (a failed trade) on the island: dropped, the bank is 3.5 min away
        if (junk || (1..ld).contains(&ess)) && on_karamja(w) { let mut k = vec![COINS, NATURE_TALISMAN]; k.extend(food_ids()); return vec![Action::Drop { keep: k }]; }
        if !junk && ess >= ld { return to_altar(w, rt, 4); }
        if !junk && ess == 0 && trip_ok { return if w.dist(landing.0, landing.1) > 0 { let mut v = go(w, rt, landing, 0, "the ferry landing"); v.push(Action::WalkTo(landing.0, landing.1)); v } else { vec![] }; }
    } else if !ferry && !junk && ess >= ld && trip_ok {
        // (LANDING_R: the tick trades from there; a walk still running when the Ferry's window opened declined it, 2026-11-27)
        return if w.dist(landing.0, landing.1) > LANDING_R { go(w, rt, landing, 2, "the ferry landing") } else { vec![] };
    }
    if !ferry && !junk && ess == 0 && w.bank_lacks(ESSENCE) { return for_notes(w, rt); }
    let (bank, booth) = bank_here(w);
    // no fare or no food anywhere (both die with us in the jungle): wait at whichever bank we stand at, never re-open it
    // every think (7 haulers looped empty bank visits, 2026-11-26); coins and food come by hand-over (handover.rs)
    let broke = w.inv.count(COINS) + w.bank.count(COINS) < FARE || no_food(w);
    if w.bank_seen && !on_karamja(w) && broke && w.dist(bank.0, bank.1) <= 3 && !junk && (ferry || ess >= ld) {
        return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }];
    }
    if w.dist(bank.0, bank.1) > 3 { return to_bank(w, rt, bank); }
    vec![Action::BankOps { booth, ops: feeder_bank_ops(w, ferry), timeout: 45 }]
}

pub fn feeder_bank_ops(w: &World, ferry: bool) -> Vec<BankOp> {
    if nature() {
        let ld = load();
        let mut ops: Vec<BankOp> = vec![];
        for (o, _) in w.inv.slots.iter().flatten() {
            let keep = *o == ESSENCE || *o == COINS || (ferry && *o == NATURE_TALISMAN) || food_kept(w, *o);
            if !keep && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
        }
        if (1..ld).contains(&w.inv.count(ESSENCE)) || (ferry && w.has(ESSENCE)) { ops.push(BankOp::DepositAll(ESSENCE)); }
        if ferry && !w.has(NATURE_TALISMAN) { ops.push(BankOp::WithdrawOne(NATURE_TALISMAN)); }
        fare_ops(w, &mut ops);
        food_ops(w, if food_count(w) <= food_cap() { food_count(w) } else { 0 }, FOOD_NATURE, &mut ops);
        if !ferry && w.inv.count(ESSENCE) < ld { ops.push(BankOp::WithdrawN { obj: ESSENCE, n: ld }); }
        return ops;
    }
    let mut ops: Vec<BankOp> = vec![];
    for (o, _) in w.inv.slots.iter().flatten() {
        if *o != ESSENCE && *o != line().talisman && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    // a leftover under a load (the 2 a 27-essence trip keeps) goes back, then a full load comes out
    if (1..FEEDER_LOAD).contains(&w.inv.count(ESSENCE)) { ops.push(BankOp::DepositAll(ESSENCE)); }
    if !w.has(line().talisman) { ops.push(BankOp::WithdrawOne(line().talisman)); }
    ops.push(BankOp::WithdrawN { obj: ESSENCE, n: FEEDER_LOAD });
    ops
}

/// What the CRAFTER2 line reports, kept in `.tui/crafter2.json` across hot reloads.
#[derive(Default, Serialize, Deserialize)]
pub struct Stats { pub name: String, pub start_xp: u32, pub start_epoch: u64, pub xp: u32, pub ess: u64,
    #[serde(skip)] pub samples: std::collections::VecDeque<(u64, u32, u64)>, #[serde(skip)] pub logged: Option<Instant> }
const STATS_PATH: &str = ".tui/crafter2.json";
static STATS: Mutex<Option<Stats>> = Mutex::new(None);

impl Stats {
    /// a new xp reading in `region`; returns the essence crafted since the last one
    pub fn observe(&mut self, xp: u32, region: Region, now: u64) -> u32 {
        if self.start_epoch == 0 { self.start_xp = xp; self.start_epoch = now; self.xp = xp; }
        let mut n = 0;
        if xp > self.xp {
            let per = match site::of_region(region) { Some(s) if std::ptr::eq(s, &site::BODY) => BODY_XP10, Some(s) if std::ptr::eq(s, &site::NATURE) => NATURE_XP10, _ => AIR_XP10 };
            n = ((xp - self.xp) * 10 + per / 2) / per;
            self.ess += n as u64;
        }
        self.xp = xp;
        if self.samples.back().is_none_or(|(t, _, _)| now >= t + 30) { self.samples.push_back((now, xp, self.ess)); }
        while self.samples.front().is_some_and(|(t, _, _)| now > t + 3600) { self.samples.pop_front(); }
        n
    }
    /// xp/h since the start, xp/h and essence/h over the samples kept (≤ 60 min of this process)
    pub fn rates(&self, now: u64) -> (f64, f64, f64) {
        let total = if now > self.start_epoch + 60 { (self.xp - self.start_xp) as f64 * 3600.0 / (now - self.start_epoch) as f64 } else { 0.0 };
        let (w, e) = self.samples.front().filter(|(t, _, _)| now > t + 60)
            .map(|(t, x, e)| ((self.xp - x) as f64 * 3600.0 / (now - t) as f64, (self.ess - e) as f64 * 3600.0 / (now - t) as f64)).unwrap_or((0.0, 0.0));
        (total, w, e)
    }
}

/// Hours from `xp` to Runecraft `to` at `xph`.
pub fn hours_to(xp: u32, to: u8, xph: f64) -> f64 {
    let need = crate::world::xp_for_level(to).saturating_sub(xp) as f64;
    if xph > 0.0 { need / xph } else { f64::INFINITY }
}

/// Crafter 2's role loop, every think: stats and the split, its desk in the altar (and the instant craft), and the
/// miners' desk at the ferries' bank while it runs solo with an empty bank.
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, dc: &mut DeskCtl) {
    let xp = w.xp(STAT_RUNECRAFT);
    let level = w.base_level(STAT_RUNECRAFT);
    let now = army::epoch();
    // the line: nature from 44 once we hold or bank a nature talisman; back to air if it's gone (a death)
    let holds = holds_nature(w);
    note_food(name, w);
    if nature() && pinned_air() && set_nature(false) { sh.lock().unwrap().event(format!("CRAFTER2 {name}: control crafter2_line \"air\": the line goes back to air")); }
    if !nature() && !pinned_air() && level >= NATURE_LEVEL && holds && set_nature(true) { sh.lock().unwrap().event(format!("CRAFTER2 {name}: Runecraft {level} with a nature talisman: the line moves to nature (Karamja, bank Ardougne south)")); }
    if nature() && w.bank_seen && !holds && set_nature(false) { sh.lock().unwrap().event(format!("CRAFTER2 {name}: no nature talisman held or banked: the line goes back to air")); }
    // a hand-over waiting for us (handover.rs starts on the surface): out of the altar
    if crate::handover::pending(name) && site::in_altar(w) && !army::in_trade(w) && !exec.busy() { exec.set(vec![site::exit_altar(w)]); return; }
    let report = if xp > 0 {
        let mut g = STATS.lock().unwrap();
        let st = g.get_or_insert_with(|| {
            let s: Stats = std::fs::read_to_string(STATS_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            if s.name == name { s } else { Stats { name: name.into(), ..Default::default() } }
        });
        if st.observe(xp, w.region(), now) > 0 { if let Ok(j) = serde_json::to_string(&*st) { let _ = std::fs::write(STATS_PATH, j); } }
        let (total, window, ess_h) = st.rates(now);
        C2_ESS_H.store(ess_h.round() as u64, Ordering::Relaxed);
        if st.logged.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
            st.logged = Some(Instant::now());
            let rate = if window > 0.0 { window } else { total };
            Some((st.start_epoch, st.start_xp, st.ess, rate, total, ess_h))
        } else { None }
    } else { None };
    {
        let mut s = sh.lock().unwrap();
        let online = s.roster.iter().filter(|m| m.job == Job::Feeder && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online)).count();
        FEEDERS_ONLINE.store(online, Ordering::Relaxed);
        let (mined, used) = flow_per_hour(&s);
        let share = SHARE_PCT.load(Ordering::Relaxed) as f64 / 100.0;
        let t = target_for(mined, used, share, FEEDERS_MAX.load(Ordering::Relaxed));
        // (an empty flow window right after a restart is no reason to drop the line: keep the last target)
        if mined > 0.0 && t != feeder_target() { FEEDER_TARGET.store(t, Ordering::Relaxed); s.event(format!("CRAFTER2 feeders target → {t} (mined {mined:.0}/h, Runelord {used:.0}/h, share {share:.2})")); }
        if let Some((t0, x0, ess, rate, total, ess_h)) = report {
            let stock = if w.bank_seen { w.bank.count(ESSENCE).to_string() } else { "?".into() };
            let feeders = s.roster.iter().filter(|m| m.job == Job::Feeder && !m.retired).count();
            let notes = couriers_notes(&s);
            let short = food_short(&line_members(&s));
            s.event(format!("CRAFTER2 {name}: line {}{}, load {}, food short {short:?}, eats {}, ferries {:?}, Runecraft {level} ({xp} xp, +{} in {}m), {rate:.0} xp/h ({total:.0} over the run), essence used {ess} ({ess_h:.0}/h), \
                feeders {online}/{feeders} (target {}), split: mined {mined:.0}/h, Runelord {used:.0}/h, crafter 2 {ess_h:.0}/h (share {share:.2}), couriers {} notes, \
                bank essence {stock}, {:.1} h to 20, {:.1} h to 44",
                line().name, if pinned_air() { " (pinned)" } else { "" }, load(), EATS.load(Ordering::Relaxed), ferries(), xp - x0, now.saturating_sub(t0) / 60, feeder_target(), notes, hours_to(xp, 20, rate), hours_to(xp, 44, rate)));
        }
    }
    if let Some(here) = site::of_region(w.region()).filter(|h| std::ptr::eq(*h, line())) {
        // craft the moment a load lands (the planner waits 3 s after a trade window), once the desk has booked the trade:
        // it judges success by our essence count, and crafting first read every trade as failed ("closed without the
        // load", desk resets, 2026-11-26)
        let booked = crate::desk::current(sh, desk()).is_none();
        if !army::in_trade(w) && w.inv.count(ESSENCE) > 0 && !exec.busy() && !w.in_danger() && booked {
            exec.set(vec![Action::OpLoc { op: 1, id: here.altar.0, x: here.altar.1, z: here.altar.2, until: Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }]);
            return;
        }
        if exec.busy() && !army::in_trade(w) { return; }
        // the trip's extra food is eaten first (eat_tick): a load needs the slots
        if !army::in_trade(w) && food_count(w) > FOOD_NATURE { return; }
        // exactly load() a trade (offered by count): our talisman, runes, fare and food leave room for that many, never 27
        crate::desk::owner_tick(name, &[desk()], w, out, sh, dc, &|_: &Shared, _: &DeskSpec, _: &str| Some(vec![(ESSENCE, load())]));
        return;
    }
    if FEEDERS_ONLINE.load(Ordering::Relaxed) == 0 { notes_desk_tick(name, w, out, exec, sh, tc); }
}

/// A Feeder's role loop: give its load at the crafter-2 desk; hold the miners' desk at Edgeville while its bank is empty.
pub fn feeder_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, dc: &mut DeskCtl) {
    if w.has(NATURE_TALISMAN) || w.bank_seen { note_holder(name, holds_nature(w)); }
    note_food(name, w);
    if crate::handover::pending(name) && site::in_altar(w) && !army::in_trade(w) && !exec.busy() { exec.set(vec![site::exit_altar(w)]); return; }
    if nature() {
        let ess = w.inv.count(ESSENCE);
        let landing = site::NATURE.outside;
        let at_landing = w.region() == Region::Surface && w.dist(landing.0, landing.1) <= LANDING_R;
        if let Some(i) = ferry_index(name) {
            // made a Ferry on the island while a hauler's trip to the bank runs: drop it, the planner takes it in
            if on_karamja(w) && w.has(NATURE_TALISMAN) && exec.traveling() && !army::in_trade(w) && exec.label().contains(&format!("{},{}", line().bank.0, line().bank.1)) { exec.set(vec![]); }
            if w.region() == Region::NatureAltar {
                let owner = { let s = sh.lock().unwrap(); s.roster.iter().find(|m| m.job == Job::Crafter2 && !m.retired).map(|m| m.name.clone()) };
                if let Some(owner) = owner { if ess >= NATURE_LOAD || army::in_trade(w) { crate::desk::partner_tick(name, &owner, &DESK_NATURE, &vec![(ESSENCE, NATURE_LOAD)], w, out, sh, dc); } }
                return;
            }
            let spec = &FERRY_DESKS[i];
            if at_landing && (ess == 0 || army::in_trade(w) || crate::desk::current(sh, spec).is_some()) && (!exec.busy() || army::in_trade(w)) {
                crate::desk::owner_tick(name, &[spec], w, out, sh, dc, &|_: &Shared, _: &DeskSpec, _: &str| Some(vec![(ESSENCE, NATURE_LOAD)]));
            }
            return;
        }
        // at the landing with a load: the walk there stops now (any step while the Ferry's window is open declines it: 43
        // "closed without the load" in 30 min, 2026-11-27)
        if at_landing && ess >= NATURE_LOAD && exec.traveling() && !army::in_trade(w) { exec.set(vec![]); }
        if at_landing && (ess >= NATURE_LOAD || army::in_trade(w)) && (!exec.busy() || army::in_trade(w)) {
            if let Some((i, f)) = ferry_for(name) { crate::desk::partner_tick(name, &f, &FERRY_DESKS[i], &vec![(ESSENCE, NATURE_LOAD)], w, out, sh, dc); }
            return;
        }
        notes_desk_tick(name, w, out, exec, sh, tc);
        return;
    }
    if site::of_region(w.region()).is_some_and(|h| std::ptr::eq(h, line())) {
        let owner = { let s = sh.lock().unwrap(); s.roster.iter().find(|m| m.job == Job::Crafter2 && !m.retired).map(|m| m.name.clone()) };
        if let Some(owner) = owner { if w.inv.count(ESSENCE) >= FEEDER_LOAD || army::in_trade(w) { crate::desk::partner_tick(name, &owner, desk(), &vec![(ESSENCE, FEEDER_LOAD)], w, out, sh, dc); } }
        return;
    }
    notes_desk_tick(name, w, out, exec, sh, tc);
}

/// The miners' desk at the ferries' bank, for one trade while our bank is empty and the couriers are flush; released the
/// moment the notes land (the planner banks them).
fn notes_desk_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    let b = site::site().bank;
    let at_bank = w.region() == Region::Surface && w.dist(b.0, b.1) <= 4;
    let recent = army::in_trade(w) || tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let mut s = sh.lock().unwrap();
    let mine = s.bank_owner.as_deref() == Some(name);
    if mine && release_desk(w, at_bank, recent) {
        let partner = s.bank_q.current.take();
        s.bank_owner = None;
        s.event(format!("{name}: CRAFTER2 desk released ({} notes, partner {partner:?})", w.inv.count(ESSENCE_NOTE)));
        return;
    }
    let need = at_bank && !exec.busy() && w.bank_lacks(ESSENCE) && w.inv.count(ESSENCE) == 0 && !w.has(ESSENCE_NOTE) && w.free_slots() >= 1;
    if !mine && need && s.bank_owner.is_none() && couriers_notes(&s) > STOCK_FLOOR {
        let flush = s.fal_courier.as_ref().and_then(|c| s.live.get(c)).is_some_and(|l| l.online
            && l.inv.iter().filter(|(o, _)| *o == ESSENCE_NOTE).map(|(_, n)| *n).sum::<u32>() > COURIER_KEEPS
            && l.pos.is_some_and(|(x, z, _)| (x - b.0).abs().max((z - b.1).abs()) <= 4));
        if flush { s.bank_owner = Some(name.into()); s.event(format!("{name}: CRAFTER2 bank empty; holding the miners' desk for {CHUNK} notes")); }
    }
    let mine = s.bank_owner.as_deref() == Some(name);
    drop(s);
    if mine && (need || army::in_trade(w)) { army::desk_tick_pub(w, out, sh, tc, army::Desk::Bank); }
}

/// Give the miners' desk up: the moment the notes are in the pack with no window open (one trade only: the courier still
/// holds notes and re-queues at once, so waiting out the 3 s after a window dealt it 8,100 six times, 2026-11-26), or
/// once off the bank and out of a trade.
pub fn release_desk(w: &World, at_bank: bool, recent: bool) -> bool {
    !army::in_trade(w) && (w.has(ESSENCE_NOTE) || (!at_bank && !recent))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world(level_xp: u32) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.stats.insert(STAT_RUNECRAFT, (level_xp, crate::world::level_for_xp(level_xp)));
        w.me.pos = Some((3013, 3356, 0)); // Falador east bank
        w
    }
    fn fill(w: &mut World, obj: u16, n: usize) { let mut k = 0; for s in w.inv.slots.iter_mut() { if s.is_none() && k < n { *s = Some((obj, 1)); k += 1; } } }
    /// FEEDERS_ONLINE and FOOD_TRY are process-wide: the tests that set them take turns
    static SERIAL: Mutex<()> = Mutex::new(());
    fn to_altar_plan(v: &[Action]) -> bool { matches!(v.last(), Some(Action::UseOnLoc { .. }) | Some(Action::Travel(_))) }

    /// the split: half the surplus (mined − Runelord's use) at FEEDER_ESS_H each, capped; none without a surplus
    #[test]
    fn feeders_follow_the_split() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner()); // (the line is process-wide: the nature tests flip it)
        assert_eq!(target_for(41_000.0, 20_500.0, 0.5, 15), 15); // 10,250/h → 15.07
        assert_eq!(target_for(41_000.0, 20_500.0, 0.5, 30), 15);
        assert_eq!(target_for(30_000.0, 20_500.0, 0.5, 30), 7);
        assert_eq!(target_for(20_000.0, 20_500.0, 0.5, 30), 0, "no surplus: no feeders");
        assert_eq!(target_for(41_000.0, 20_500.0, 0.0, 30), 0);
    }

    /// crafter 2 in the Air Altar crafts what it holds, then stands on the desk tile while fed; solo with essence banked
    /// it leaves for the next load; full of runes it banks them
    #[test]
    fn crafter2_in_the_altar() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        let mut w = world(0);
        w.me.pos = Some((2841, 4830, 0));
        fill(&mut w, ESSENCE, 25);
        assert!(plan(&w, &rt).is_empty(), "the tick crafts, after the desk books the trade");
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((AIR_RUNE, 100));
        FEEDERS_ONLINE.store(3, Ordering::Relaxed);
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::WalkTo(2842, 4833)]), "fed: to the desk tile");
        w.me.pos = Some((2842, 4833, 0));
        assert!(plan(&w, &rt).is_empty());
        w.inv.slots[1] = Some((1891, 1)); w.inv.slots[2] = Some((1891, 1)); // a gift: two cakes
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::Drop { .. }]), "a gift takes a load's slot: dropped");
        w.inv.slots[1] = None; w.inv.slots[2] = None;
        w.inv.slots[0] = Some((AIR_RUNE, RUNE_BANK_AT));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0), "runes to the bank");
        w.inv.slots[0] = Some((AIR_RUNE, 100));
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500))];
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0), "solo: out for a load");
        // below 20 in the body altar: out
        let mut w = world(0);
        w.me.pos = Some((2523, 4833, 0)); fill(&mut w, ESSENCE, 25);
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::BODY.portal.0));
    }

    /// on the surface: runes, junk and food banked (solo: a load comes out; the air line carries no food), then in with the talisman
    #[test]
    fn crafter2_bank_and_trip() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
        let mut w = world(0);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((AIR_TALISMAN, 1)), Some((SHRIMPS, 1))];
        w.inv.slots[0] = Some((AIR_RUNE, 26)); w.inv.slots[1] = Some((ESSENCE_NOTE, 5)); w.inv.slots[2] = Some((BRONZE_PICKAXE, 1));
        let v = plan(&w, &rt);
        let Some(Action::BankOps { ops, .. }) = v.first() else { panic!("{v:?}") };
        assert_eq!(ops, &vec![BankOp::DepositAll(AIR_RUNE), BankOp::DepositAll(ESSENCE_NOTE), BankOp::DepositAll(BRONZE_PICKAXE),
            BankOp::WithdrawOne(AIR_TALISMAN), BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 }]);
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); fill(&mut w, ESSENCE, 27);
        assert!(to_altar_plan(&plan(&w, &rt)));
        // fed: in with nothing but the talisman; a food on the air line is banked
        FEEDERS_ONLINE.store(2, Ordering::Relaxed);
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        assert!(to_altar_plan(&plan(&w, &rt)));
        w.inv.slots[1] = Some((SHRIMPS, 1));
        assert!(matches!(plan(&w, &rt).first(), Some(Action::WalkNear(..)) | Some(Action::BankOps { .. }) | Some(Action::Travel(_))), "{:?}", plan(&w, &rt));
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
    }

    /// the nature line's food: crafter 2 takes FOOD_NATURE out with its fare, leaves only with it, and with none banked
    /// waits at the bank (the hand-over brings it); food notes from a hand-over are banked at the bank they came to
    #[test]
    fn crafter2_carries_food_on_the_nature_line() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        set_nature(true);
        FEEDERS_ONLINE.store(3, Ordering::Relaxed);
        let ard = (2655, 3283, 0);
        let mut w = world(0);
        w.me.pos = Some(ard); w.bank_seen = true; w.bank.slots = vec![Some((COINS, 10_000)), Some((379, 100))];
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((COINS, 300));
        let v = plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if ops.last() == Some(&BankOp::WithdrawN { obj: 379, n: FOOD_C2_TRIP })), "{v:?}");
        w.inv.slots[2] = Some((379, 1));
        let v = plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if ops.last() == Some(&BankOp::WithdrawN { obj: 379, n: FOOD_C2_TRIP })), "one held: the rest: {v:?}");
        w.inv.slots[3] = Some((379, 1)); w.inv.slots[4] = Some((379, 1)); w.inv.slots[5] = Some((379, 1));
        assert!(to_altar_plan(&plan(&w, &rt)), "four lobsters and the fare: in: {:?}", plan(&w, &rt));
        // five: the extra goes back
        w.inv.slots[6] = Some((379, 1));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::BankOps { ops, .. }] if ops.contains(&BankOp::DepositAll(379))));
        // none anywhere: wait at the bank
        let mut w = world(0);
        w.me.pos = Some(ard); w.bank_seen = true; w.bank.slots = vec![Some((COINS, 10_000))];
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((COINS, 300));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::Wait { .. }]), "{:?}", plan(&w, &rt));
        // the last lobster with none banked: it goes with what it has
        w.inv.slots[2] = Some((379, 1));
        assert!(to_altar_plan(&plan(&w, &rt)));
        // in the temple: two lobsters, the fare, the runes and the talisman leave room for a 23 load
        let mut w = world(0);
        w.me.pos = Some((2400, 4839, 0));
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((COINS, 300)); w.inv.slots[2] = Some((NATURE_RUNE, 50));
        w.inv.slots[3] = Some((379, 1)); w.inv.slots[4] = Some((379, 1));
        assert!(plan(&w, &rt).is_empty(), "food kept in the temple: {:?}", plan(&w, &rt));
        assert_eq!(w.free_slots() as u32, NATURE_LOAD);
        w.inv.slots[5] = Some((379, 1)); w.inv.slots[6] = Some((379, 1));
        assert!(plan(&w, &rt).is_empty(), "the trip's four are kept (eat_tick eats two before a load): {:?}", plan(&w, &rt));
        // food notes from Ada's hand-over at Falador west: banked there
        let mut w = world(0);
        w.me.pos = Some((2946, 3368, 0)); w.bank_seen = true; w.bank.slots = vec![Some((COINS, 1000))];
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((380, 100));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::BankOps { booth, ops, .. }] if booth.1 == 2947 && ops.contains(&BankOp::DepositAll(380))), "{:?}", plan(&w, &rt));
        // pinned to air: the line goes back at once, whatever it holds
        set_line_control(Some("air"));
        // ...and crafter 2 standing in the nature temple keeps its nature talisman, coins and food, and leaves
        set_nature(false);
        let mut w = world(0);
        w.me.pos = Some((2400, 4839, 0));
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((COINS, 42)); w.inv.slots[2] = Some((NATURE_RUNE, 137)); w.inv.slots[3] = Some((379, 1));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::NATURE.portal.0), "{:?}", plan(&w, &rt));
        set_nature(true);
        assert!(pinned_air());
        set_line_control(Some("auto"));
        assert!(!pinned_air());
        set_nature(false);
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
    }

    /// a Feeder: bank → 25 essence → the altar; in the altar it stands (the tick trades) until empty, then out; an empty
    /// bank sends it for notes, which it banks at the ferries' bank
    #[test]
    fn feeder_loop() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        let mut w = world(0);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500))];
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); w.inv.slots[1] = Some((BRONZE_PICKAXE, 1)); w.inv.slots[2] = Some((COINS, 25));
        let v = feeder_plan("Fee", &w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if *ops == vec![BankOp::DepositAll(BRONZE_PICKAXE), BankOp::DepositAll(COINS), BankOp::WithdrawN { obj: ESSENCE, n: FEEDER_LOAD }]), "{v:?}");
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); fill(&mut w, ESSENCE, FEEDER_LOAD as usize);
        assert!(to_altar_plan(&feeder_plan("Fee", &w, &rt)));
        w.me.pos = Some((2841, 4831, 0));
        assert!(feeder_plan("Fee", &w, &rt).is_empty(), "loaded in the altar: the desk");
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        assert!(matches!(feeder_plan("Fee", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0));
        // 27 in the altar: it stays and trades 25 by count; the 2 left over send it out, and back into the bank
        fill(&mut w, ESSENCE, 27);
        assert!(feeder_plan("Fee", &w, &rt).is_empty());
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((AIR_TALISMAN, 1)); fill(&mut w, ESSENCE, 2);
        assert!(matches!(feeder_plan("Fee", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0));
        w.me.pos = Some((3013, 3356, 0)); w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500))];
        assert!(matches!(feeder_plan("Fee", &w, &rt).first(), Some(Action::BankOps { ops, .. }) if ops.contains(&BankOp::DepositAll(ESSENCE))));
        // empty bank → the ferries' bank; the notes banked there
        let mut w = world(0);
        w.me.pos = Some((3253, 3420, 0));
        w.bank_seen = true; w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        assert!(feeder_plan("Fee", &w, &rt).iter().any(|a| matches!(a, Action::WalkNear(x, z, _) if (*x, *z) == site::site().bank)));
        let b = site::site().bank;
        w.me.pos = Some((b.0, b.1, 0));
        assert!(feeder_plan("Fee", &w, &rt).is_empty());
        w.inv.slots[1] = Some((ESSENCE_NOTE, CHUNK));
        assert!(matches!(feeder_plan("Fee", &w, &rt).first(), Some(Action::BankOps { booth, ops, .. }) if *booth == site::site().booth && ops.contains(&BankOp::DepositAll(ESSENCE_NOTE))));
    }

    /// one trade, then the desk goes: notes in the pack with no window open release it at once, even right after a window
    #[test]
    fn desk_released_after_one_trade() {
        let mut w = world(0);
        assert!(!release_desk(&w, true, true), "waiting at the bank for the courier");
        w.inv.slots[0] = Some((ESSENCE_NOTE, CHUNK));
        assert!(release_desk(&w, true, true), "notes landed: release, though a window closed < 3 s ago");
        w.main_if = Some(IF_TRADECONFIRM);
        assert!(!release_desk(&w, true, true), "mid-trade: never");
        let w = world(0);
        assert!(release_desk(&w, false, false), "off the bank");
    }

    /// the nature line: crafter 2 keeps its fare coins in the temple, banks runes at 2,000, and leaves the mainland only
    /// with a round trip's fare; a Ferry stands at the landing, goes in with 25, and comes out empty; a hauler brings 25
    /// to the landing and waits at the bank without a fare
    #[test]
    fn the_nature_line() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        set_nature(true);
        assert!(std::ptr::eq(line(), &site::NATURE) && std::ptr::eq(desk(), &DESK_NATURE));
        FEEDERS_ONLINE.store(3, Ordering::Relaxed);
        // crafter 2 in the temple
        let mut w = world(0);
        w.me.pos = Some((2400, 4835, 0));
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((COINS, 240)); w.inv.slots[2] = Some((NATURE_RUNE, 50));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::WalkTo(2400, 4839)]), "coins are no junk: {:?}", plan(&w, &rt));
        w.inv.slots[2] = Some((NATURE_RUNE, RUNE_BANK_AT_NATURE));
        assert!(matches!(plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::NATURE.portal.0), "runes to the bank at 2,000");
        // on the mainland under a round trip's fare: the bank tops it up
        let mut w = world(0);
        w.me.pos = Some((2655, 3283, 0)); w.bank_seen = true; w.bank.slots = vec![Some((COINS, 10_000)), Some((ESSENCE, 500))];
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((SHRIMPS, 1)); w.inv.slots[2] = Some((COINS, 25));
        let v = plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if ops.contains(&BankOp::WithdrawN { obj: COINS, n: FARE_KEEP }) && !ops.contains(&BankOp::DepositAll(COINS))), "{v:?}");
        w.inv.slots[2] = Some((COINS, 300));
        assert!(to_altar_plan(&plan(&w, &rt)));
        // a Ferry
        note_holder("Fer", true);
        assert_eq!(ferry_index("Fer"), Some(0));
        assert_eq!(ferry_for("Hal"), Some((0, "Fer".into())));
        let landing = site::NATURE.outside;
        let mut w = world(0);
        w.me.pos = Some((landing.0, landing.1, 0)); w.inv.slots[0] = Some((NATURE_TALISMAN, 1)); w.inv.slots[1] = Some((COINS, 100));
        assert!(feeder_plan("Fer", &w, &rt).is_empty(), "at the landing: the desk");
        fill(&mut w, ESSENCE, 25);
        assert!(to_altar_plan(&feeder_plan("Fer", &w, &rt)));
        w.me.pos = Some((2400, 4836, 0));
        assert!(feeder_plan("Fer", &w, &rt).is_empty(), "in the temple with 25: crafter 2's desk");
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((NATURE_TALISMAN, 1));
        assert!(matches!(feeder_plan("Fer", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::NATURE.portal.0));
        // a gift on the island: dropped (a cake would be food: kept)
        w.me.pos = Some((landing.0, landing.1, 0)); w.inv.slots[1] = Some((BRONZE_PICKAXE, 1));
        assert!(matches!(feeder_plan("Fer", &w, &rt).as_slice(), [Action::Drop { .. }]));
        // a hauler: the fare, two lobsters and 23 out of the bank, then to the landing; without a fare or food it waits at the bank
        let mut w = world(0);
        w.me.pos = Some((2655, 3283, 0)); w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((COINS, 900)), Some((379, 90))];
        w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        let v = feeder_plan("Hal", &w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if *ops == vec![BankOp::DepositAll(AIR_TALISMAN), BankOp::WithdrawN { obj: COINS, n: FARE_KEEP }, BankOp::WithdrawN { obj: 379, n: FOOD_NATURE }, BankOp::WithdrawN { obj: ESSENCE, n: NATURE_LOAD }]), "{v:?}");
        w.inv.slots[0] = Some((COINS, 300)); fill(&mut w, ESSENCE, 23);
        let v = feeder_plan("Hal", &w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if ops.last() == Some(&BankOp::WithdrawN { obj: 379, n: FOOD_NATURE })), "no food yet: {v:?}");
        w.inv.slots[25] = Some((379, 1)); w.inv.slots[26] = Some((379, 1));
        let v = feeder_plan("Hal", &w, &rt);
        assert!(!v.is_empty() && !matches!(v.first(), Some(Action::BankOps { .. })), "to the landing: {v:?}");
        w.bank.slots = vec![Some((ESSENCE, 500)), Some((COINS, 900))]; w.inv.slots[25] = None; w.inv.slots[26] = None;
        assert!(matches!(feeder_plan("Hal", &w, &rt).as_slice(), [Action::Wait { .. }]), "no food anywhere: wait at the bank");
        w.bank.slots.push(Some((379, 90)));
        // on the island, food is never junk; a short load is
        w.me.pos = Some((landing.0 + 1, landing.1, 0)); w.inv.slots[25] = Some((379, 1)); w.inv.slots[26] = Some((379, 1)); w.inv.slots[27] = Some((379, 1));
        assert!(feeder_plan("Hal", &w, &rt).is_empty(), "three lobsters on the island: still at the desk");
        w.inv.slots[25] = None; w.inv.slots[26] = None; w.inv.slots[27] = None;
        w.me.pos = Some((landing.0 + 1, landing.1, 0));
        assert!(feeder_plan("Hal", &w, &rt).is_empty(), "at the landing: its Ferry's desk");
        w.me.pos = Some((landing.0 + LANDING_R, landing.1, 0));
        assert!(feeder_plan("Hal", &w, &rt).is_empty(), "within LANDING_R: no walk while the tick trades");
        // the Ferry desks serve exactly the haulers that hold still (a hauler picked at 5-6 tiles kept walking)
        assert!(FERRY_DESKS.iter().all(|d| d.radius == LANDING_R && d.at == landing));
        // the gap frame between the two trade screens: the offered 23 read as 0 and the plan is the bank trip. That is why
        // rcarmy holds the planner while the desk window is recent (DeskCtl::recent): 355 of 355 fails, 2026-11-27
        let held = w.inv.slots.clone();
        for s in w.inv.slots.iter_mut() { if s.is_some_and(|(o, _)| o == ESSENCE) { *s = None; } }
        assert!(!feeder_plan("Hal", &w, &rt).is_empty(), "the gap frame plans the walk back: rcarmy must gate it");
        w.inv.slots = held;
        w.me.pos = Some((2655, 3283, 0)); w.inv.slots[0] = Some((COINS, 25)); w.bank.slots = vec![Some((ESSENCE, 500))];
        assert!(matches!(feeder_plan("Hal", &w, &rt).as_slice(), [Action::Wait { .. }]), "no fare: wait at the bank");
        // off the island without a fare (respawned at Lumbridge after the spiders): the nearest bank pays it, never Ardougne
        let mut w = world(0);
        w.me.pos = Some((3222, 3218, 0)); w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((COINS, 900))];
        let v = feeder_plan("Hal", &w, &rt);
        assert!(v.iter().any(|a| matches!(a, Action::WalkNear(x, z, _) if (*x, *z) == (3252, 3419) || (*x, *z) == (3091, 3243))), "{v:?}");
        // a hand-over's 1,000 in the pack: back to the bank but the fare
        w.me.pos = Some((2655, 3283, 0)); w.inv.slots[0] = Some((COINS, 1000));
        let mut ops = vec![]; fare_ops(&w, &mut ops);
        assert_eq!(ops, vec![BankOp::DepositAll(COINS), BankOp::WithdrawN { obj: COINS, n: FARE_KEEP }]);
        // 48 held (one fare spent): WithdrawN holds FARE_KEEP, it doesn't take 12
        w.inv.slots[0] = Some((COINS, 48)); let mut ops = vec![]; fare_ops(&w, &mut ops);
        assert_eq!(ops, vec![BankOp::WithdrawN { obj: COINS, n: FARE_KEEP }]);
        note_holder("Fer", false);
        assert_eq!(ferry_for("Hal"), None);
        set_nature(false);
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
    }

    /// food_auto's wants: online nature-line members short of coins (or food), only while they stand at a bank
    #[test]
    fn fare_and_food_wants_at_a_bank() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        set_nature(true);
        let mut s = Shared::default();
        s.roster = vec![crate::army::Member { name: "Fa".into(), job: Job::Feeder, stage: crate::army::stage::DONE, retired: false, site: None, anvil: None }];
        s.live.insert("Fa".into(), crate::army::Live { online: true, ..Default::default() });
        let mut w = world(0);
        w.me.pos = Some((2655, 3283, 0)); w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((379, 50))];
        w.inv.slots[0] = Some((COINS, 20));
        note_food("Fa", &w);
        assert_eq!(fare_want(&s), vec!["Fa".to_string()]);
        assert!(food_want(&s).is_empty(), "52 food: not short");
        w.me.pos = Some((2800, 3100, 0)); note_food("Fa", &w);
        assert!(fare_want(&s).is_empty(), "on the way: never pulled off its trip");
        w.me.pos = Some((2655, 3283, 0)); w.inv.slots[0] = Some((COINS, 600)); note_food("Fa", &w);
        assert!(fare_want(&s).is_empty());
        set_nature(false);
    }

    #[test]
    fn stats_count_essence_by_altar() {
        let mut s = Stats::default();
        assert_eq!(s.observe(1000, Region::AirAltar, 100), 0);
        assert_eq!(s.observe(1125, Region::AirAltar, 110), 25, "25 air: 125 xp");
        assert_eq!(s.observe(1320, Region::BodyAltar, 120), 26, "26 body: 195 xp");
        assert_eq!(s.ess, 51);
        assert_eq!(s.observe(1545, Region::NatureAltar, 130), 25, "25 nature: 225 xp");
        s.ess = 51;
        let (total, _, _) = s.rates(100 + 3600);
        assert!((total - 545.0).abs() < 1.0, "{total}");
        assert!(hours_to(0, 20, 4470.0) > 0.99 && hours_to(0, 20, 4470.0) < 1.01);
    }
}
