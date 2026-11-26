//! Crafter 2 (user 2026-11-26, docs/toolkit/12-second-crafter.md): a second runecrafter that levels on its own, so it can
//! later craft nature runes at Karamja (Runecraft 44) with its own ferries. Stage 1 here: levelling.
//!
//! Control `"crafter2": "<name>"` makes that RC account `Job::Crafter2` (like the mule). It never trades Runelord, never
//! holds his desk and takes no ferry: it banks, crafts and banks the runes itself, one load at a time.
//! - **Tier**: the best altar it holds a talisman for (pack or bank) and the level allows: air (1), body (20).
//!   At 20 without a body talisman it keeps crafting air and asks for a ferry's spare (`wants_body`: the army's
//!   spare-talisman hand-over at the body ruins, `army::talisman_return_tick`).
//! - **Essence**: its own bank. Empty, it walks to the ferries' bank (Edgeville) and holds the miners' desk for one
//!   trade; the courier there deals it CHUNK notes (`army::runner_trade`), which it banks on the spot (deposit un-notes
//!   them) and withdraws 26 at a time at the tier's bank (bank-to-bank, user rule).
//! - **Safety** (rune-training-safety): one load at a time, runes banked every trip; it flees attackers like every gather
//!   job (`Job::flees_attackers`) and portals out of an altar when hurt or poisoned; it carries one food. The RC group holds
//!   no food, so the first one is a banana from Wydin's (Port Sarim, ~90 tiles from the air ruins). A buy that fails
//!   (Wydin stocks 3) waives the food for 30 min rather than stall.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::army::{self, Desk, Routes, Shared, TradeCtl};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::site::{self, Site};
use crate::world::{Region, World};

/// notes one desk trade deals crafter 2: 300 loads, about Runecraft 1 → 44 (7.7k essence) in one go
pub const CHUNK: u32 = 8100;
/// the courier's notes: crafter 2 takes the desk only while the courier holds more than this (the ferries' own chunks first)
pub const COURIER_KEEPS: u32 = 20_000;
/// levels (runecraft.dbrow `level`); xp per essence ×10 (its `experience` column)
pub const BODY_LEVEL: u8 = 20;
const AIR_XP10: u32 = 50;
const BODY_XP10: u32 = 75;
/// food: one piece; Wydin's (Port Sarim food store, op3 Trade): bananas are [wydinstore] stock5 (slot 4; port_sarim.inv)
pub const FOOD_HELD: u32 = 1;
const WYDIN_AT: (i32, i32) = (3014, 3204);
const WYDIN_BANANA_SLOT: usize = 4;
const FOOD_WAIVER: Duration = Duration::from_secs(1800);
/// CRAFTER2 status line period
const STATUS_EVERY: Duration = Duration::from_secs(300);

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

/// last think (epoch ms) at which crafter 2 was level 20+ without a body talisman (pack or bank): a ferry's spare goes to it
static WANTS_BODY_MS: AtomicU64 = AtomicU64::new(0);
pub fn wants_body() -> bool { now_ms().saturating_sub(WANTS_BODY_MS.load(Ordering::Relaxed)) < 10_000 }
/// the last food buy we planned: one try per FOOD_WAIVER
static FOOD_TRY: Mutex<Option<Instant>> = Mutex::new(None);

/// what the account holds of `obj`, pack or (last seen) bank
fn held(w: &World, obj: u16) -> bool { w.has(obj) || (w.bank_seen && w.bank.count(obj) > 0) }

/// The altar to craft at: body from level 20 with a body talisman held, else air.
pub fn tier(level: u8, w: &World) -> &'static Site {
    if level >= BODY_LEVEL && held(w, BODY_TALISMAN) { &site::BODY } else { &site::AIR }
}

fn xp10(s: &Site) -> u32 { if std::ptr::eq(s, &site::BODY) { BODY_XP10 } else { AIR_XP10 } }

fn food_count(w: &World) -> u32 { crate::quest::survive::food_count(w) }
fn bank_food(w: &World) -> Option<u16> { crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.bank_seen && w.bank.count(*o) > 0) }

/// web walking (or the route graph) to a tile
fn go(w: &World, rt: &Routes, dest: (i32, i32), r: i32, what: &str) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, dest, r, what) { return v; }
    crate::nav::plan(rt, w, dest, r).unwrap_or_else(|| vec![Action::WalkNear(dest.0, dest.1, r)])
}

/// The planner. Empty = stand (at the ferries' bank the session's tick works the desk).
pub fn plan(w: &World, rt: &Routes) -> Vec<Action> {
    let level = w.base_level(STAT_RUNECRAFT);
    let t = tier(level, w);
    let region = w.region();
    if army::in_trade(w) { return vec![]; }
    // in an altar: craft what we carry if we may, then out by its portal
    if let Some(here) = site::of_region(region) {
        let may = std::ptr::eq(here, &site::AIR) || level >= BODY_LEVEL;
        if w.inv.count(ESSENCE) > 0 && may && !w.in_danger() {
            return vec![Action::OpLoc { op: 1, id: here.altar.0, x: here.altar.1, z: here.altar.2, until: Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }];
        }
        return vec![site::exit_altar(w)];
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if region != Region::Surface { return vec![]; }
    let ess = w.inv.count(ESSENCE);
    let food = food_count(w);
    let waived = FOOD_TRY.lock().unwrap().is_some_and(|t| t.elapsed() < FOOD_WAIVER);
    let food_ok = food >= FOOD_HELD || waived;
    // a full load (26 with talisman + food, 27 without food) and the talisman: to the altar
    if army::full_load(w) && w.has(t.talisman) && food_ok {
        if let Some(v) = army::travel_to(w, rt, t.crafter_spot, 10, "the altar") { return v; }
        let mut v = go(w, rt, t.outside, 2, "the ruins");
        v.push(Action::UseOnLoc { id: t.ruins.0, x: t.ruins.1, z: t.ruins.2, obj: t.talisman, until: Cond::Region(t.region), timeout: 40 });
        return v;
    }
    let ferry_bank = site::site().bank;
    // notes: bank them where we stand if it's a bank (the ferries' one, after the desk trade), else at the tier's bank
    let (bank, booth) = if w.has(ESSENCE_NOTE) && w.dist(ferry_bank.0, ferry_bank.1) <= 6 { (ferry_bank, site::site().booth) } else { (t.bank, t.booth) };
    // out of essence (bank seen empty, nothing carried): fetch notes at the ferries' bank (the tick holds the desk there)
    if ess == 0 && !w.has(ESSENCE_NOTE) && w.bank_lacks(ESSENCE) {
        return if w.dist(ferry_bank.0, ferry_bank.1) <= 3 { vec![] } else { let mut v = go(w, rt, ferry_bank, 1, "the ferry bank"); v.push(Action::WalkNear(ferry_bank.0, ferry_bank.1, 1)); v };
    }
    // no food carried and none banked: buy one (coins come out of the bank on the visit before)
    if !food_ok && w.bank_seen && bank_food(w).is_none() && !w.has(ESSENCE_NOTE) {
        if w.inv.count(COINS) >= 5 && w.free_slots() >= 1 {
            *FOOD_TRY.lock().unwrap() = Some(Instant::now());
            let mut v = go(w, rt, WYDIN_AT, 2, "Wydin's food store");
            v.push(Action::Shop { npc: NPC_WYDIN, sell: vec![], buy: Some((BANANA, WYDIN_BANANA_SLOT)), until: Cond::Has(BANANA), timeout: 60 });
            return v;
        }
        if w.bank.count(COINS) < 5 { *FOOD_TRY.lock().unwrap() = Some(Instant::now()); return vec![]; } // no coins: the waiver
    }
    if w.dist(bank.0, bank.1) > 3 { let mut v = go(w, rt, bank, 1, "the bank"); v.push(Action::WalkNear(bank.0, bank.1, 1)); return v; }
    vec![Action::BankOps { booth, ops: bank_ops(w, t, food_ok), timeout: 45 }]
}

/// One bank visit: everything but the load, the tier's talisman and one food goes in; talisman, food and essence come out.
pub fn bank_ops(w: &World, t: &Site, food_ok: bool) -> Vec<BankOp> {
    let food_id = crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.has(*o));
    let mut ops: Vec<BankOp> = vec![];
    for (o, n) in w.inv.slots.iter().flatten() {
        let keep = *o == ESSENCE || *o == t.talisman || (Some(*o) == food_id && *n <= FOOD_HELD);
        if !keep && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    if !w.has(t.talisman) { ops.push(BankOp::WithdrawOne(t.talisman)); }
    if food_id.is_none() {
        if let Some(f) = bank_food(w) { ops.push(BankOp::WithdrawOne(f)); }
        // no food anywhere: the coins for Wydin's
        // no food anywhere: the coins for Wydin's, and no essence yet (a full pack can't take the banana: the shop sat
        // open for 30 s, 2026-11-26)
        else if !food_ok {
            if w.inv.count(COINS) < 5 { ops.push(BankOp::WithdrawN { obj: COINS, n: 20 }); }
            if w.free_slots() == 0 { ops.push(BankOp::DepositAll(ESSENCE)); }
            return ops;
        }
    }
    ops.push(BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 });
    ops
}

/// What the CRAFTER2 line reports, kept in `.tui/crafter2.json` across hot reloads.
#[derive(Default, Serialize, Deserialize)]
pub struct Stats { pub name: String, pub start_xp: u32, pub start_epoch: u64, pub xp: u32, pub ess: u64,
    #[serde(skip)] pub samples: std::collections::VecDeque<(u64, u32)>, #[serde(skip)] pub logged: Option<Instant> }
const STATS_PATH: &str = ".tui/crafter2.json";
static STATS: Mutex<Option<Stats>> = Mutex::new(None);

impl Stats {
    /// a new xp reading in `region`; returns the essence crafted since the last one
    pub fn observe(&mut self, xp: u32, region: Region, now: u64) -> u32 {
        if self.start_epoch == 0 { self.start_xp = xp; self.start_epoch = now; self.xp = xp; }
        let mut n = 0;
        if xp > self.xp {
            let per = site::of_region(region).map(xp10).unwrap_or(AIR_XP10);
            n = ((xp - self.xp) * 10 + per / 2) / per;
            self.ess += n as u64;
        }
        self.xp = xp;
        if self.samples.back().is_none_or(|(t, _)| now >= t + 30) { self.samples.push_back((now, xp)); }
        while self.samples.front().is_some_and(|(t, _)| now > t + 3600) { self.samples.pop_front(); }
        n
    }
    /// xp/h since the start, and over the samples kept (≤ 60 min of this process)
    pub fn rates(&self, now: u64) -> (f64, f64) {
        let total = if now > self.start_epoch + 60 { (self.xp - self.start_xp) as f64 * 3600.0 / (now - self.start_epoch) as f64 } else { 0.0 };
        let window = self.samples.front().filter(|(t, _)| now > t + 60).map(|(t, x)| (self.xp - x) as f64 * 3600.0 / (now - t) as f64).unwrap_or(0.0);
        (total, window)
    }
}

/// Hours from `xp` to Runecraft `to` at `xph`.
pub fn hours_to(xp: u32, to: u8, xph: f64) -> f64 {
    let need = crate::world::xp_for_level(to).saturating_sub(xp) as f64;
    if xph > 0.0 { need / xph } else { f64::INFINITY }
}

/// Crafter 2's role loop, every think: stats, the ask for a body talisman, and the miners' desk at the ferries' bank
/// while its bank is empty. `tc` is its desk (owner side), `tr` the talisman hand-over (army's Desk::Return).
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, tr: &mut TradeCtl) {
    let xp = w.xp(STAT_RUNECRAFT);
    let level = w.base_level(STAT_RUNECRAFT);
    let now = army::epoch();
    if xp > 0 {
        let line = {
            let mut g = STATS.lock().unwrap();
            let st = g.get_or_insert_with(|| {
                let s: Stats = std::fs::read_to_string(STATS_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                if s.name == name { s } else { Stats { name: name.into(), ..Default::default() } }
            });
            if st.observe(xp, w.region(), now) > 0 { if let Ok(j) = serde_json::to_string(&*st) { let _ = std::fs::write(STATS_PATH, j); } }
            if st.logged.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
                st.logged = Some(Instant::now());
                let (total, window) = st.rates(now);
                let rate = if window > 0.0 { window } else { total };
                let stock = if w.bank_seen { w.bank.count(ESSENCE).to_string() } else { "?".into() };
                Some(format!("CRAFTER2 {name}: Runecraft {level} ({xp} xp, +{} since {}m ago), {:.0} xp/h ({:.0} over the run), essence used {}, tier {}, bank essence {stock}, {:.1} h to 20, {:.1} h to 44 at this rate",
                    xp - st.start_xp, now.saturating_sub(st.start_epoch) / 60, rate, total, st.ess, tier(level, w).name, hours_to(xp, 20, rate), hours_to(xp, 44, rate)))
            } else { None }
        };
        if let Some(l) = line { sh.lock().unwrap().event(l); }
    }
    // level 20 without a body talisman: a ferry's spare comes to the body ruins (army::spare_talisman_taker picks us)
    if level >= BODY_LEVEL && !held(w, BODY_TALISMAN) && w.bank_seen { WANTS_BODY_MS.store(now_ms(), Ordering::Relaxed); }
    if army::talisman_return_tick(name, w, out, exec, sh, tr) { return; }
    // the miners' desk at the ferries' bank: ours while our bank is empty and the courier there is flush; one trade, then
    // released (the notes are banked by the planner)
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
    if !mine && need && s.bank_owner.is_none() {
        let flush = s.fal_courier.as_ref().and_then(|c| s.live.get(c)).is_some_and(|l| l.online
            && l.inv.iter().filter(|(o, _)| *o == ESSENCE_NOTE).map(|(_, n)| *n).sum::<u32>() > COURIER_KEEPS
            && l.pos.is_some_and(|(x, z, _)| (x - b.0).abs().max((z - b.1).abs()) <= 4));
        if flush { s.bank_owner = Some(name.into()); s.event(format!("{name}: CRAFTER2 bank empty; holding the miners' desk for {CHUNK} notes")); }
    }
    let mine = s.bank_owner.as_deref() == Some(name);
    drop(s);
    if mine && (need || army::in_trade(w)) { army::desk_tick_pub(w, out, sh, tc, Desk::Bank); }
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
    /// the loaded trip: one web walk to the altar (with map data), or the route to the ruins + the talisman on them
    fn to_altar(v: &[Action]) -> bool { matches!(v.last(), Some(Action::UseOnLoc { .. }) | Some(Action::Travel(_))) }
    fn fill(w: &mut World, obj: u16, n: usize) { let mut k = 0; for s in w.inv.slots.iter_mut() { if s.is_none() && k < n { *s = Some((obj, 1)); k += 1; } } }

    /// air until 20 *and* a body talisman held (pack or bank); level alone never picks body
    #[test]
    fn tier_needs_level_and_talisman() {
        let mut w = world(0);
        assert!(std::ptr::eq(tier(1, &w), &site::AIR));
        assert!(std::ptr::eq(tier(25, &w), &site::AIR), "no body talisman: air");
        w.bank_seen = true; w.bank.slots = vec![Some((BODY_TALISMAN, 1))];
        assert!(std::ptr::eq(tier(19, &w), &site::AIR), "talisman but level 19: air");
        assert!(std::ptr::eq(tier(20, &w), &site::BODY));
        w.bank.slots = vec![]; w.inv.slots[0] = Some((BODY_TALISMAN, 1));
        assert!(std::ptr::eq(tier(44, &w), &site::BODY), "in the pack counts too");
    }

    /// in the Air Altar with essence (while the army's site is body) we craft, never exit; empty, out by the portal;
    /// in the body altar below 20, out
    #[test]
    fn crafts_in_its_own_altar() {
        let rt = Routes::new();
        let mut w = world(0);
        w.me.pos = Some((2842, 4833, 0));
        fill(&mut w, ESSENCE, 26);
        let v = plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.altar.0), "{v:?}");
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((AIR_RUNE, 26));
        let v = plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0), "{v:?}");
        let mut w = world(0);
        w.me.pos = Some((2523, 4833, 0)); fill(&mut w, ESSENCE, 26);
        let v = plan(&w, &rt);
        assert!(matches!(v.as_slice(), [Action::OpLoc { id, .. }] if *id == site::BODY.portal.0), "level 1 in the body altar: {v:?}");
    }

    /// at the bank: runes and junk go in, the talisman and essence come out; a full load with talisman + food heads out
    #[test]
    fn bank_visit_then_trip() {
        let rt = Routes::new();
        let mut w = world(0);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 500)), Some((AIR_TALISMAN, 1)), Some((BANANA, 1))];
        w.inv.slots[0] = Some((AIR_RUNE, 26)); w.inv.slots[1] = Some((ESSENCE_NOTE, 5)); w.inv.slots[2] = Some((BRONZE_PICKAXE, 1));
        let v = plan(&w, &rt);
        let Some(Action::BankOps { ops, .. }) = v.first() else { panic!("{v:?}") };
        assert_eq!(ops, &vec![BankOp::DepositAll(AIR_RUNE), BankOp::DepositAll(ESSENCE_NOTE), BankOp::DepositAll(BRONZE_PICKAXE),
            BankOp::WithdrawOne(AIR_TALISMAN), BankOp::WithdrawOne(BANANA), BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 }]);
        // loaded: talisman, banana, 26 essence → the trip (no map data in tests: the route to the ruins + the ruins)
        let mut w = world(0);
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); w.inv.slots[1] = Some((BANANA, 1)); fill(&mut w, ESSENCE, 26);
        let v = plan(&w, &rt);
        assert!(to_altar(&v), "{v:?}");
    }

    /// no food carried or banked: coins come out at the bank, then the walk to Wydin's
    #[test]
    fn buys_food_first() {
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
        assert!(matches!(v.last(), Some(Action::Shop { npc, buy: Some((BANANA, _)), .. }) if *npc == NPC_WYDIN), "{v:?}");
        // the try starts the waiver: a failed buy doesn't stall the crafting
        fill(&mut w, ESSENCE, 26);
        let v = plan(&w, &rt);
        assert!(to_altar(&v), "waived: {v:?}");
        *FOOD_TRY.lock().unwrap() = None;
    }

    /// bank seen empty, nothing carried: to the ferries' bank (the desk), standing still once there
    #[test]
    fn empty_bank_goes_for_notes() {
        let rt = Routes::new();
        let mut w = world(0);
        w.me.pos = Some((3253, 3420, 0)); // Varrock east: away from either site's bank (the army's site is global)
        w.bank_seen = true; w.bank.slots = vec![Some((BANANA, 3))];
        w.inv.slots[0] = Some((AIR_TALISMAN, 1)); w.inv.slots[1] = Some((BANANA, 1));
        let v = plan(&w, &rt);
        assert!(v.iter().any(|a| matches!(a, Action::WalkNear(x, z, _) if (*x, *z) == site::site().bank)), "{v:?}");
        let b = site::site().bank;
        w.me.pos = Some((b.0, b.1, 0));
        assert!(plan(&w, &rt).is_empty());
        // the notes landed: banked right there
        w.inv.slots[2] = Some((ESSENCE_NOTE, CHUNK));
        let v = plan(&w, &rt);
        assert!(matches!(v.first(), Some(Action::BankOps { booth, ops, .. }) if *booth == site::site().booth && ops.contains(&BankOp::DepositAll(ESSENCE_NOTE))), "{v:?}");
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
        assert_eq!(s.observe(1130, Region::AirAltar, 110), 26, "26 air: 130 xp");
        assert_eq!(s.observe(1325, Region::BodyAltar, 120), 26, "26 body: 195 xp");
        assert_eq!(s.ess, 52);
        let (total, _) = s.rates(100 + 3600);
        assert!((total - 325.0).abs() < 1.0, "{total}");
        assert!(hours_to(0, 20, 4470.0) > 0.99 && hours_to(0, 20, 4470.0) < 1.01);
    }
}
