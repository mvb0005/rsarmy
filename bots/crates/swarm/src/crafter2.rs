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
//!   poisoned, flees attackers, and carries one food (a banana from Wydin's, Port Sarim; a failed buy waives it 30 min).
//!   With no Feeder online it crafts from its own bank, one load at a time.
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::army::{self, Job, Routes, Shared, TradeCtl};
use crate::desk::{DeskCtl, DeskSpec, Flow, Requeue};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::site::{self, Site};
use crate::world::{Region, World};

/// crafter 2's line runs at the Air Altar (until the nature stage, BACKLOG)
pub static LINE: &Site = &site::AIR;
/// notes one desk trade deals a Feeder (or a solo crafter 2): ~11 h of a Feeder's trips
pub const CHUNK: u32 = 8100;
/// the courier's notes: a Feeder takes the desk only while the courier holds more than this (Runelord's ferries' chunks first)
pub const COURIER_KEEPS: u32 = 20_000;
/// both couriers' notes together: below this no Feeder draws (the half of the 3.37M banked surplus kept for Runelord's line)
pub const STOCK_FLOOR: u32 = 1_700_000;
/// a Feeder's load: crafter 2 holds its talisman, a food and a rune stack, so 25 fit
pub const FEEDER_LOAD: u32 = 25;
/// essence per hour one Feeder delivers (a BankFerry's measured air round trip, ~2.2 min)
pub const FEEDER_ESS_H: f64 = 680.0;
/// crafter 2 banks its runes at this many (a death drops them)
pub const RUNE_BANK_AT: u32 = 5000;
/// the Feeders' marker on disk (save_roster writes a Feeder as a Miner with this site)
pub const FEEDER_SITE: &str = "feeder";
/// xp per essence ×10 (runecraft.dbrow `experience`)
const AIR_XP10: u32 = 50;
const BODY_XP10: u32 = 75;
/// food: one piece; Wydin's (Port Sarim food store, op3 Trade): bananas are [wydinstore] stock5 (slot 4; port_sarim.inv)
pub const FOOD_HELD: u32 = 1;
const WYDIN_AT: (i32, i32) = (3014, 3204);
const WYDIN_BANANA_SLOT: usize = 4;
const FOOD_WAIVER: Duration = Duration::from_secs(1800);
/// CRAFTER2 status line period
const STATUS_EVERY: Duration = Duration::from_secs(300);

/// the trade desk in the Air Altar: Feeders give, crafter 2 takes
pub static DESK: DeskSpec = DeskSpec { name: "crafter2", flow: Flow::ToOwner, at: (2842, 4833), level: 0, radius: 8,
    timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };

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
    (((mined_h - used_h).max(0.0) * share / FEEDER_ESS_H).round() as usize).min(max)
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

/// the status's `split`: where the essence goes, per hour
pub fn split_json(s: &Shared) -> serde_json::Value {
    let (mined, used) = flow_per_hour(s);
    let feeders = s.roster.iter().filter(|m| m.job == Job::Feeder && !m.retired).count();
    serde_json::json!({
        "share": SHARE_PCT.load(Ordering::Relaxed) as f64 / 100.0, "mined_h": mined.round(), "runelord_ess_h": used.round(),
        "surplus_h": (mined - used).round(), "crafter2_ess_h": C2_ESS_H.load(Ordering::Relaxed),
        "feeders": feeders, "feeders_online": FEEDERS_ONLINE.load(Ordering::Relaxed), "feeders_target": feeder_target(),
        "courier_notes": couriers_notes(s), "stock_floor": STOCK_FLOOR,
    })
}

/// the last food buy we planned: one try per FOOD_WAIVER
static FOOD_TRY: Mutex<Option<Instant>> = Mutex::new(None);

fn food_count(w: &World) -> u32 { crate::quest::survive::food_count(w) }
fn bank_food(w: &World) -> Option<u16> { crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.bank_seen && w.bank.count(*o) > 0) }
fn runes(w: &World) -> u32 { site::RUNES.iter().map(|r| w.inv.count(*r)).sum() }

/// web walking (or the route graph) to a tile
fn go(w: &World, rt: &Routes, dest: (i32, i32), r: i32, what: &str) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, dest, r, what) { return v; }
    crate::nav::plan(rt, w, dest, r).unwrap_or_else(|| vec![Action::WalkNear(dest.0, dest.1, r)])
}
fn to_bank(w: &World, rt: &Routes, bank: (i32, i32)) -> Vec<Action> { let mut v = go(w, rt, bank, 1, "the bank"); v.push(Action::WalkNear(bank.0, bank.1, 1)); v }
/// into the line's altar: one web walk with the talisman on the ruins, or the route + the ruins
fn to_altar(w: &World, rt: &Routes, r: i32) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, LINE.crafter_spot, r, "the altar") { return v; }
    let mut v = go(w, rt, LINE.outside, 2, "the ruins");
    v.push(Action::UseOnLoc { id: LINE.ruins.0, x: LINE.ruins.1, z: LINE.ruins.2, obj: LINE.talisman, until: Cond::Region(LINE.region), timeout: 40 });
    v
}
/// out of essence: to the ferries' bank (Edgeville), where the tick holds the miners' desk
fn for_notes(w: &World, rt: &Routes) -> Vec<Action> {
    let b = site::site().bank;
    if w.dist(b.0, b.1) <= 3 { vec![] } else { to_bank(w, rt, b) }
}
/// where to bank: the ferries' bank when standing at it with notes (after the desk trade), else the line's
fn bank_here(w: &World) -> ((i32, i32), (u16, i32, i32)) {
    let fb = site::site().bank;
    if w.has(ESSENCE_NOTE) && w.dist(fb.0, fb.1) <= 6 { (fb, site::site().booth) } else { (LINE.bank, LINE.booth) }
}

/// Crafter 2's planner. Empty = stand (the tick runs the desk and crafts what lands).
pub fn plan(w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    let solo = FEEDERS_ONLINE.load(Ordering::Relaxed) == 0;
    let stock = w.bank_seen && w.bank.count(ESSENCE) > 0;
    if let Some(here) = site::of_region(w.region()) {
        // essence in the line's altar: the tick crafts it once the desk has booked the trade (the planner runs the moment
        // the window closes: crafting here read every trade as failed, 2026-11-26)
        if std::ptr::eq(here, LINE) && w.inv.count(ESSENCE) > 0 && !w.in_danger() { return vec![]; }
        // only the talisman, the rune stack and one food: anything else (a random event's gift) takes a slot a load needs
        let food_id = crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.has(*o));
        if w.inv.slots.iter().flatten().any(|(o, _)| !(*o == ESSENCE || *o == LINE.talisman || site::RUNES.contains(o) || Some(*o) == food_id)) || food_count(w) > FOOD_HELD {
            let mut keep = vec![ESSENCE, LINE.talisman]; keep.extend(site::RUNES);
            if let Some(f) = food_id { if food_count(w) <= FOOD_HELD { keep.push(f); } }
            return vec![Action::Drop { keep }];
        }
        if !std::ptr::eq(here, LINE) || w.in_danger() || runes(w) >= RUNE_BANK_AT || (solo && stock) { return vec![site::exit_altar(w)]; }
        let s = LINE.crafter_spot;
        return if w.dist(s.0, s.1) > 0 { vec![Action::WalkTo(s.0, s.1)] } else { vec![] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let food_ok = food_count(w) >= FOOD_HELD || FOOD_TRY.lock().unwrap().is_some_and(|t| t.elapsed() < FOOD_WAIVER);
    let junk = w.inv.slots.iter().flatten().any(|(o, n)| !(*o == ESSENCE || *o == LINE.talisman || (food_count(w) > 0 && crate::quest::survive::FOOD.iter().any(|(f, _)| f == o) && *n <= FOOD_HELD)));
    let loaded = w.inv.count(ESSENCE) > 0 && w.free_slots() == 0;
    // the desk (fed) or a full load (solo): in, with the talisman and food
    if w.has(LINE.talisman) && food_ok && !junk && (!solo || loaded) { return to_altar(w, rt, 0); }
    // solo, nothing banked: notes from the courier
    if solo && !junk && w.inv.count(ESSENCE) == 0 && w.bank_lacks(ESSENCE) && w.has(LINE.talisman) && food_ok { return for_notes(w, rt); }
    // no food carried or banked: buy one (coins come out of the bank on the visit before; a free slot for it)
    if !food_ok && w.bank_seen && bank_food(w).is_none() && !w.has(ESSENCE_NOTE) {
        if w.inv.count(COINS) >= 5 && w.free_slots() >= 1 {
            *FOOD_TRY.lock().unwrap() = Some(Instant::now());
            let mut v = go(w, rt, WYDIN_AT, 2, "Wydin's food store");
            v.push(Action::Shop { npc: NPC_WYDIN, sell: vec![], buy: Some((BANANA, WYDIN_BANANA_SLOT)), until: Cond::Has(BANANA), timeout: 60 });
            return v;
        }
        if w.bank.count(COINS) < 5 { *FOOD_TRY.lock().unwrap() = Some(Instant::now()); return vec![]; } // no coins: the waiver
    }
    let (bank, booth) = bank_here(w);
    if w.dist(bank.0, bank.1) > 3 { return to_bank(w, rt, bank); }
    vec![Action::BankOps { booth, ops: bank_ops(w, food_ok, solo), timeout: 45 }]
}

/// Crafter 2's bank visit: everything but the essence, the talisman and one food goes in; the talisman and a food come
/// out, and (solo) a load of essence.
pub fn bank_ops(w: &World, food_ok: bool, solo: bool) -> Vec<BankOp> {
    let food_id = crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.has(*o));
    let mut ops: Vec<BankOp> = vec![];
    for (o, n) in w.inv.slots.iter().flatten() {
        let keep = *o == ESSENCE || *o == LINE.talisman || (Some(*o) == food_id && *n <= FOOD_HELD);
        if !keep && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    if !w.has(LINE.talisman) { ops.push(BankOp::WithdrawOne(LINE.talisman)); }
    if food_id.is_none() {
        if let Some(f) = bank_food(w) { ops.push(BankOp::WithdrawOne(f)); }
        // no food anywhere: the coins for Wydin's, and no essence yet (a full pack can't take the banana: the shop sat
        // open for 30 s, 2026-11-26)
        else if !food_ok {
            if w.inv.count(COINS) < 5 { ops.push(BankOp::WithdrawN { obj: COINS, n: 20 }); }
            if w.free_slots() == 0 { ops.push(BankOp::DepositAll(ESSENCE)); }
            return ops;
        }
    }
    if solo { ops.push(BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 }); }
    ops
}

/// A Feeder's planner: its bank (Falador east) → FEEDER_LOAD essence → the crafter-2 desk in the Air Altar → out.
pub fn feeder_plan(w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    let ess = w.inv.count(ESSENCE);
    if let Some(here) = site::of_region(w.region()) {
        // (a load is exactly FEEDER_LOAD, offered by count: what's left over goes back at the bank)
        return if std::ptr::eq(here, LINE) && ess >= FEEDER_LOAD { vec![] } else { vec![site::exit_altar(w)] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let junk: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != ESSENCE && *o != LINE.talisman).collect();
    if ess >= FEEDER_LOAD && w.has(LINE.talisman) && junk.is_empty() { return to_altar(w, rt, 4); }
    if junk.is_empty() && ess == 0 && w.bank_lacks(ESSENCE) && w.has(LINE.talisman) { return for_notes(w, rt); }
    let (bank, booth) = bank_here(w);
    if w.dist(bank.0, bank.1) > 3 { return to_bank(w, rt, bank); }
    vec![Action::BankOps { booth, ops: feeder_bank_ops(w), timeout: 45 }]
}

pub fn feeder_bank_ops(w: &World) -> Vec<BankOp> {
    let mut ops: Vec<BankOp> = vec![];
    for (o, _) in w.inv.slots.iter().flatten() {
        if *o != ESSENCE && *o != LINE.talisman && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    // a leftover under a load (the 2 a 27-essence trip keeps) goes back, then a full load comes out
    if (1..FEEDER_LOAD).contains(&w.inv.count(ESSENCE)) { ops.push(BankOp::DepositAll(ESSENCE)); }
    if !w.has(LINE.talisman) { ops.push(BankOp::WithdrawOne(LINE.talisman)); }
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
            let per = match site::of_region(region) { Some(s) if std::ptr::eq(s, &site::BODY) => BODY_XP10, _ => AIR_XP10 };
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
    let line = if xp > 0 {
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
        if let Some((t0, x0, ess, rate, total, ess_h)) = line {
            let stock = if w.bank_seen { w.bank.count(ESSENCE).to_string() } else { "?".into() };
            let feeders = s.roster.iter().filter(|m| m.job == Job::Feeder && !m.retired).count();
            let notes = couriers_notes(&s);
            s.event(format!("CRAFTER2 {name}: Runecraft {level} ({xp} xp, +{} in {}m), {rate:.0} xp/h ({total:.0} over the run), essence used {ess} ({ess_h:.0}/h), \
                feeders {online}/{feeders} (target {}), split: mined {mined:.0}/h, Runelord {used:.0}/h, crafter 2 {ess_h:.0}/h (share {share:.2}), couriers {} notes, \
                bank essence {stock}, {:.1} h to 20, {:.1} h to 44",
                xp - x0, now.saturating_sub(t0) / 60, feeder_target(), notes, hours_to(xp, 20, rate), hours_to(xp, 44, rate)));
        }
    }
    if let Some(here) = site::of_region(w.region()).filter(|h| std::ptr::eq(*h, LINE)) {
        // craft the moment a load lands (the planner waits 3 s after a trade window), once the desk has booked the trade:
        // it judges success by our essence count, and crafting first read every trade as failed ("closed without the
        // load", desk resets, 2026-11-26)
        let booked = crate::desk::current(sh, &DESK).is_none();
        if !army::in_trade(w) && w.inv.count(ESSENCE) > 0 && !exec.busy() && !w.in_danger() && booked {
            exec.set(vec![Action::OpLoc { op: 1, id: here.altar.0, x: here.altar.1, z: here.altar.2, until: Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }]);
            return;
        }
        if exec.busy() && !army::in_trade(w) { return; }
        // exactly FEEDER_LOAD a trade (offered by count): our talisman, runes and food leave room for that many, never 27
        crate::desk::owner_tick(name, &[&DESK], w, out, sh, dc, &|_: &Shared, _: &DeskSpec, _: &str| Some(vec![(ESSENCE, FEEDER_LOAD)]));
        return;
    }
    if FEEDERS_ONLINE.load(Ordering::Relaxed) == 0 { notes_desk_tick(name, w, out, exec, sh, tc); }
}

/// A Feeder's role loop: give its load at the crafter-2 desk; hold the miners' desk at Edgeville while its bank is empty.
pub fn feeder_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, dc: &mut DeskCtl) {
    if site::of_region(w.region()).is_some_and(|h| std::ptr::eq(h, LINE)) {
        let owner = { let s = sh.lock().unwrap(); s.roster.iter().find(|m| m.job == Job::Crafter2 && !m.retired).map(|m| m.name.clone()) };
        if let Some(owner) = owner { if w.inv.count(ESSENCE) >= FEEDER_LOAD || army::in_trade(w) { crate::desk::partner_tick(name, &owner, &DESK, &vec![(ESSENCE, FEEDER_LOAD)], w, out, sh, dc); } }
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

    /// on the surface: runes and junk banked (solo: a load comes out), then in with talisman + food
    #[test]
    fn crafter2_bank_and_trip() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
        let mut w = world(0);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((AIR_TALISMAN, 1)), Some((BANANA, 1))];
        w.inv.slots[0] = Some((AIR_RUNE, 26)); w.inv.slots[1] = Some((ESSENCE_NOTE, 5)); w.inv.slots[2] = Some((BRONZE_PICKAXE, 1));
        let v = plan(&w, &rt);
        let Some(Action::BankOps { ops, .. }) = v.first() else { panic!("{v:?}") };
        assert_eq!(ops, &vec![BankOp::DepositAll(AIR_RUNE), BankOp::DepositAll(ESSENCE_NOTE), BankOp::DepositAll(BRONZE_PICKAXE),
            BankOp::WithdrawOne(AIR_TALISMAN), BankOp::WithdrawOne(BANANA), BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 }]);
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); w.inv.slots[1] = Some((BANANA, 1)); fill(&mut w, ESSENCE, 26);
        assert!(to_altar_plan(&plan(&w, &rt)));
        // fed: in with nothing but talisman + food
        FEEDERS_ONLINE.store(2, Ordering::Relaxed);
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); w.inv.slots[1] = Some((BANANA, 1));
        assert!(to_altar_plan(&plan(&w, &rt)));
        FEEDERS_ONLINE.store(0, Ordering::Relaxed);
    }

    /// no food carried or banked: coins come out (no essence: room for the banana), then Wydin's; the try starts the waiver
    #[test]
    fn crafter2_buys_food_first() {
        let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let rt = Routes::new();
        *FOOD_TRY.lock().unwrap() = None;
        let mut w = world(0);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((COINS, 300))];
        w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        let v = plan(&w, &rt);
        let Some(Action::BankOps { ops, .. }) = v.first() else { panic!("{v:?}") };
        assert!(ops.contains(&BankOp::WithdrawN { obj: COINS, n: 20 }), "{ops:?}");
        assert!(!ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: ESSENCE, .. })), "room for the banana: {ops:?}");
        w.inv.slots[1] = Some((COINS, 20));
        let v = plan(&w, &rt);
        assert!(matches!(v.last(), Some(Action::Shop { npc, buy: Some((BANANA, 4)), .. }) if *npc == NPC_WYDIN), "{v:?}");
        *FOOD_TRY.lock().unwrap() = None;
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
        let v = feeder_plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::BankOps { ops, .. }] if *ops == vec![BankOp::DepositAll(BRONZE_PICKAXE), BankOp::DepositAll(COINS), BankOp::WithdrawN { obj: ESSENCE, n: FEEDER_LOAD }]), "{v:?}");
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); fill(&mut w, ESSENCE, FEEDER_LOAD as usize);
        assert!(to_altar_plan(&feeder_plan(&w, &rt)));
        w.me.pos = Some((2841, 4831, 0));
        assert!(feeder_plan(&w, &rt).is_empty(), "loaded in the altar: the desk");
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        assert!(matches!(feeder_plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0));
        // 27 in the altar: it stays and trades 25 by count; the 2 left over send it out, and back into the bank
        fill(&mut w, ESSENCE, 27);
        assert!(feeder_plan(&w, &rt).is_empty());
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((AIR_TALISMAN, 1)); fill(&mut w, ESSENCE, 2);
        assert!(matches!(feeder_plan(&w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0));
        w.me.pos = Some((3013, 3356, 0)); w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500))];
        assert!(matches!(feeder_plan(&w, &rt).first(), Some(Action::BankOps { ops, .. }) if ops.contains(&BankOp::DepositAll(ESSENCE))));
        // empty bank → the ferries' bank; the notes banked there
        let mut w = world(0);
        w.me.pos = Some((3253, 3420, 0));
        w.bank_seen = true; w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        assert!(feeder_plan(&w, &rt).iter().any(|a| matches!(a, Action::WalkNear(x, z, _) if (*x, *z) == site::site().bank)));
        let b = site::site().bank;
        w.me.pos = Some((b.0, b.1, 0));
        assert!(feeder_plan(&w, &rt).is_empty());
        w.inv.slots[1] = Some((ESSENCE_NOTE, CHUNK));
        assert!(matches!(feeder_plan(&w, &rt).first(), Some(Action::BankOps { booth, ops, .. }) if *booth == site::site().booth && ops.contains(&BankOp::DepositAll(ESSENCE_NOTE))));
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

    #[test]
    fn stats_count_essence_by_altar() {
        let mut s = Stats::default();
        assert_eq!(s.observe(1000, Region::AirAltar, 100), 0);
        assert_eq!(s.observe(1125, Region::AirAltar, 110), 25, "25 air: 125 xp");
        assert_eq!(s.observe(1320, Region::BodyAltar, 120), 26, "26 body: 195 xp");
        assert_eq!(s.ess, 51);
        let (total, _, _) = s.rates(100 + 3600);
        assert!((total - 320.0).abs() < 1.0, "{total}");
        assert!(hours_to(0, 20, 4470.0) > 0.99 && hours_to(0, 20, 4470.0) < 1.01);
    }
}
