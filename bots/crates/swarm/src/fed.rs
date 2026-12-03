//! The fed stretch line (iteration 12, 2026-12-02): the strong crafter (Quartz, Runecraft 89) crafts the Ninth Altar's owed fire, water
//! and earth runes **fed by crafter 2's Feeders** instead of solo. Solo it carried 27 essence a ~106-tick trip (~1.5k essence/h,
//! measured 105/h on its first trip); on the air line the same Feeders delivered ~7.4k essence/h.
//!
//! - **Where the trade is**: outside the ruins, on the tile the exit portal lands on (`Site::outside`). A Feeder holds no talisman for these
//!   altars (none exist for 14 accounts), so it never goes in: the nature line's Ferry pattern. The owner takes the load there
//!   (swarm::desk, to-owner, radius `R`), enters with its own talisman, crafts the 25 (instant: one altar op), takes the portal out onto
//!   the desk tile and takes the next load. A cycle is one trade (~8 ticks) + the walk in/out of the ruins, so ~25 essence a ~20 ticks.
//! - **Feeders**: bank at the altar's bank (water: Falador east, whose walk is risk 32; Draynor's is 122), a load of `LOAD` essence, the walk
//!   to the desk tile, give, back. A Feeder with an empty bank uses the miners' desk for courier notes (crafter2.rs for_notes), as on the air line.
//! - **Safety** (rune-training-safety): the desk tiles have no hostile spawn within 12 tiles (danger.json); the owner carries its rune stack
//!   and banks it at `bank_at` (one load of 25 is at risk in the pack, a death drops the stack, so the stack stays small enough to lose);
//!   the water line carries food (`food_want`, tick-eaten by crafter2::eat_tick); EventCtl flees attackers; no one enters danger at hp <= 6.
//! - **When**: rcarmy.rs sets it from the deal (control `fed`, default on): the strong crafter works an open order's site, holds the
//!   talisman, and at least `MIN_FEEDERS` Feeders are online. Otherwise the solo line (altar.rs) and the air line (crafter2.rs) run as before.
use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use parking_lot::Mutex;

use crate::army::{self, Routes, Shared};
use crate::desk::{DeskCtl, DeskSpec, Flow, Requeue};
use crate::exec::{Action, BankOp, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::site::{self, Site};
use crate::world::{Region, World};

/// essence a Feeder gives per trade (the owner holds its talisman and its rune stack: 25 fit, a 26th would not with a food)
pub const LOAD: u32 = 25;
/// fewer Feeders online than this: the owner crafts solo (altar.rs)
pub const MIN_FEEDERS: usize = 3;
/// the desk's radius: a Feeder within it is served, the walk there stops inside it (the nature landing's rule)
pub const R: i32 = 4;

/// the strong crafter and the site its fed line runs on, set by the deal (rcarmy.rs)
static FED: LazyLock<Mutex<Option<(String, &'static Site)>>> = LazyLock::new(Default::default);
/// the crafters whose last desk tick found no partner mid-trade: the planner takes a load in only then (a crafter that left with the load
/// before the desk booked it read as a failed trade, crafter2.rs 2026-11-26)
static BOOKED: LazyLock<Mutex<BTreeSet<String>>> = LazyLock::new(Default::default);

/// set (or clear) the fed line; the event line when it changed
pub fn set(v: Option<(String, &'static Site)>) -> Option<String> { set_in(&mut FED.lock(), v) }
/// `set` on any slot (the tests never touch the process-wide one: crafter2's feeder tests read it)
pub fn set_in(g: &mut Option<(String, &'static Site)>, v: Option<(String, &'static Site)>) -> Option<String> {
    let same = match (&*g, &v) { (None, None) => true, (Some((a, s)), Some((b, t))) => a == b && std::ptr::eq(*s, *t), _ => false };
    if same { return None; }
    let line = match &v { Some((n, s)) => format!("fed stretch line: {n} crafts {} fed by the Feeders", s.name), None => "fed stretch line: off (the solo and air lines run)".to_string() };
    *g = v;
    Some(line)
}
pub fn get() -> Option<(String, &'static Site)> { FED.lock().clone() }
/// the site `name` crafts fed now
pub fn site_for(name: &str) -> Option<&'static Site> { FED.lock().as_ref().filter(|(n, _)| n == name).map(|(_, s)| *s) }

pub static DESK_FIRE: DeskSpec = DeskSpec { name: "stretch_fire", flow: Flow::ToOwner, at: (3310, 3252), level: 0, radius: R, timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };
pub static DESK_EARTH: DeskSpec = DeskSpec { name: "stretch_earth", flow: Flow::ToOwner, at: (3303, 3477), level: 0, radius: R, timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };
pub static DESK_WATER: DeskSpec = DeskSpec { name: "stretch_water", flow: Flow::ToOwner, at: (3182, 3162), level: 0, radius: R, timeout: Duration::from_secs(12), requeue: Requeue::IfHolding };
/// the desk on a site's outside tile
pub fn desk(s: &Site) -> &'static DeskSpec { match s.name { "fire" => &DESK_FIRE, "earth" => &DESK_EARTH, _ => &DESK_WATER } }

/// the bank the line uses. Water: Falador east (Draynor is 70 ticks but risk 122 for a 10-hp bot, Falador's 144 ticks is risk 32)
pub fn bank(s: &Site) -> ((i32, i32), (u16, i32, i32)) { if s.name == "water" { (site::AIR.bank, site::AIR.booth) } else { (s.bank, s.booth) } }
/// the owner banks its rune stack at this many (a death drops it)
pub fn bank_at(s: &Site) -> u32 { match s.name { "earth" => 2500, "water" => 5000, _ => 6000 } }
/// food a line member carries: only where the walk is exposed (water, risk 32 from Falador, 120 from Draynor)
pub fn food_want(s: &Site, owner: bool) -> u32 { if s.name == "water" { if owner { 1 } else { 2 } } else { 0 } }

fn is_food(o: u16) -> bool { crate::quest::survive::FOOD.iter().any(|(f, _)| *f == o) }
fn food_count(w: &World) -> u32 { crate::quest::survive::food_count(w) }
fn bank_food(w: &World) -> Option<u16> { crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.bank_seen && w.bank.count(*o) > 0) }
/// a bank visit's food: up to `want` of what the pack holds (if banked), else the best banked
fn food_ops(w: &World, want: u32, ops: &mut Vec<BankOp>) {
    let held = food_count(w);
    if want == 0 || held >= want { return; }
    let have = crate::quest::survive::FOOD.iter().map(|(o, _)| *o).find(|o| w.has(*o) && w.bank.count(*o) > 0);
    let Some(f) = have.or_else(|| bank_food(w)) else { return };
    ops.push(BankOp::WithdrawN { obj: f, n: w.inv.count(f) + want - held });
}

// ---------------------------------------------------------------- the owner (Quartz, Job::Altar)
/// the owner needs nothing from its bank: the talisman held, the rune stack under `bank_at`, the bank seen, the water line's food, nothing else
/// in the pack. Planner and tick agree on it: the tick runs the desk (and cancels a walk) only then, or a bank trip planned from the desk tile
/// (where the exit portal lands) was cancelled on the next think.
pub fn ready(w: &World, s: &Site) -> bool {
    let junk = junk(w, s);
    let food_short = food_want(s, true) > 0 && food_count(w) < food_want(s, true) && bank_food(w).is_some();
    // (another site's runes in the pack, the last line's: banked first, so the row they pay is delivered, not carried to the next bank visit)
    let foreign = site::RUNES.iter().any(|r| *r != s.rune && w.has(*r));
    w.has(s.talisman) && !junk && !foreign && w.inv.count(s.rune) < bank_at(s) && w.bank_seen && !food_short
}
/// the next line's talisman rides along (2026-12-03): the owner keeps ONE other altar talisman in its pack when the line needs no food
/// (fire, earth: tal + spare + rune stack + `LOAD` = 28), so the switch to the next altar has no hand-over gap. The steward hands it over
/// (steward.py `spare_moves`, status `altars` `spare`). Any further one is junk and goes in the bank.
pub fn spare(w: &World, s: &Site) -> Option<u16> {
    if food_want(s, true) > 0 { return None; }
    [site::WATER.talisman, site::EARTH.talisman, site::FIRE.talisman].into_iter().find(|t| *t != s.talisman && w.has(*t))
}
fn junk(w: &World, s: &Site) -> bool {
    let sp = spare(w, s);
    w.inv.slots.iter().flatten().any(|(o, _)| !(*o == ESSENCE || *o == s.talisman || Some(*o) == sp || site::RUNES.contains(o) || is_food(*o)))
}
/// the owner's planner. Empty = stand at the desk (the tick runs it) or wait for the desk to book the load.
pub fn owner_plan(name: &str, w: &World, rt: &Routes, s: &'static Site) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    if let Some(here) = site::of_region(w.region()) {
        let ours = std::ptr::eq(here, s);
        return if ours && w.inv.count(ESSENCE) > 0 && !w.in_danger() { vec![crate::altar::craft(here)] } else { vec![site::exit_altar(w)] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let ess = w.inv.count(ESSENCE);
    let junk = junk(w, s);
    if ess > 0 && w.has(s.talisman) && !junk {
        // a load in the pack: in (once the desk booked it); the stack banks at the next empty pack
        return if BOOKED.lock().contains(name) { crate::altar::to_altar(w, rt, s, 2) } else { vec![] };
    }
    let (b, booth) = bank(s);
    if !ready(w, s) || ess > 0 {
        if w.dist(b.0, b.1) > 3 { return crate::altar::to_bank(w, rt, b); }
        return vec![Action::BankOps { booth, ops: owner_bank_ops(w, s), timeout: 45 }];
    }
    let o = s.outside;
    if w.dist(o.0, o.1) > 1 { let mut v = crate::altar::go(w, rt, o, 1, "the stretch altar's desk"); v.push(Action::WalkNear(o.0, o.1, 1)); return v; }
    vec![]
}

/// the owner's bank visit: the runes and everything else in (the talisman, and the water line's food, stay), the talisman out if it isn't held
pub fn owner_bank_ops(w: &World, s: &Site) -> Vec<BankOp> {
    let mut ops: Vec<BankOp> = vec![];
    let keep_food = food_want(s, true) > 0;
    for (o, _) in w.inv.slots.iter().flatten() {
        let keep = *o == s.talisman || Some(*o) == spare(w, s) || (keep_food && is_food(*o) && food_count(w) <= food_want(s, true));
        if !keep && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    if !w.has(s.talisman) { ops.push(BankOp::WithdrawOne(s.talisman)); }
    food_ops(w, food_want(s, true), &mut ops);
    ops
}

/// the owner's role loop, every think: the desk on the outside tile, and the booked flag the planner reads
pub fn owner_tick(name: &str, s: &'static Site, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, dc: &mut DeskCtl) {
    let spec = desk(s);
    let booked = crate::desk::current(sh, spec).is_none();
    { let mut b = BOOKED.lock(); if booked { b.insert(name.to_string()); } else { b.remove(name); } }
    if w.region() != Region::Surface || w.dist(s.outside.0, s.outside.1) > R || !ready(w, s) { return; }
    let ess = w.inv.count(ESSENCE);
    // empty-handed: no walk may run when a window opens (a step while the Feeder's window is open declines it), and the desk picks the next
    // partner. Holding a load the desk still runs, to book the trade that brought it (crafter2.rs: success is read off the owner's pack),
    // but picks nobody: the planner takes the booked load in
    if ess == 0 {
        if exec.traveling() && !army::in_trade(w) { exec.set(vec![]); }
        if exec.busy() && !army::in_trade(w) { return; }
    }
    crate::desk::owner_tick(name, &[spec], w, out, sh, dc, &|_: &Shared, _: &DeskSpec, _: &str| if ess == 0 { Some(vec![(ESSENCE, LOAD)]) } else { None });
}

// ---------------------------------------------------------------- the Feeders
/// a Feeder's planner: its bank → LOAD essence → the desk tile → back. A bank without essence: the courier's notes (crafter2.rs).
pub fn feeder_plan(w: &World, rt: &Routes, s: &'static Site) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    if site::of_region(w.region()).is_some() { return vec![site::exit_altar(w)]; }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let ess = w.inv.count(ESSENCE);
    let junk = w.inv.slots.iter().flatten().any(|(o, _)| !(*o == ESSENCE || *o == AIR_TALISMAN || is_food(*o)));
    let o = s.outside;
    let food_ok = food_count(w) >= food_want(s, false);
    if ess >= LOAD && !junk && food_ok {
        return if w.dist(o.0, o.1) > R { crate::altar::go(w, rt, o, 2, "the stretch altar's desk") } else { vec![] };
    }
    if ess == 0 && !junk && w.bank_lacks(ESSENCE) && !w.has(ESSENCE_NOTE) { return crate::crafter2::for_notes(w, rt); }
    let notes_bank = site::site().bank;
    let (b, booth) = if w.has(ESSENCE_NOTE) && w.dist(notes_bank.0, notes_bank.1) <= 6 { (notes_bank, site::site().booth) } else { bank(s) };
    if w.dist(b.0, b.1) > 3 { return crate::altar::to_bank(w, rt, b); }
    // the water walk is exposed: a Feeder with no food in its pack or its bank waits here for a food hand-over (crafter2.rs's rule) and is not sent
    if food_want(s, false) > 0 && food_count(w) == 0 && w.bank_seen && bank_food(w).is_none() { return vec![Action::Wait { until: crate::exec::Cond::Msg("never"), timeout: 30 }]; }
    vec![Action::BankOps { booth, ops: feeder_bank_ops(w, s), timeout: 45 }]
}

pub fn feeder_bank_ops(w: &World, s: &Site) -> Vec<BankOp> {
    let mut ops: Vec<BankOp> = vec![];
    let keep_food = food_want(s, false) > 0;
    for (o, _) in w.inv.slots.iter().flatten() {
        let keep = *o == ESSENCE || *o == AIR_TALISMAN || (keep_food && is_food(*o) && food_count(w) <= food_want(s, false));
        if !keep && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    if (1..LOAD).contains(&w.inv.count(ESSENCE)) { ops.push(BankOp::DepositAll(ESSENCE)); }
    food_ops(w, food_want(s, false), &mut ops);
    ops.push(BankOp::WithdrawN { obj: ESSENCE, n: LOAD });
    ops
}

/// a Feeder's role loop: give its load at the owner's desk; the miners' desk for notes (the air line's rule) otherwise
pub fn feeder_tick(name: &str, owner: &str, s: &'static Site, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, dc: &mut DeskCtl) -> bool {
    let ess = w.inv.count(ESSENCE);
    let o = s.outside;
    let near = w.region() == Region::Surface && w.dist(o.0, o.1) <= R;
    // the walk there stops inside the radius: any step while the owner's window is open declines it
    if near && ess >= LOAD && exec.traveling() && !army::in_trade(w) { exec.set(vec![]); }
    if near && (ess >= LOAD || army::in_trade(w)) && (!exec.busy() || army::in_trade(w)) {
        crate::desk::partner_tick(name, owner, desk(s), &vec![(ESSENCE, LOAD)], w, out, sh, dc);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(x: i32, z: i32) -> World { let mut w = World::default(); w.inv.slots = vec![None; 28]; w.me.pos = Some((x, z, 0)); w }
    fn fill(w: &mut World, obj: u16, n: usize) { let mut k = 0; for s in w.inv.slots.iter_mut() { if s.is_none() && k < n { *s = Some((obj, 1)); k += 1; } } }
    fn rt() -> Routes { Routes::default() }

    #[test]
    fn the_desks_sit_on_the_outside_tiles() {
        for s in [&site::FIRE, &site::EARTH, &site::WATER] {
            assert_eq!(desk(s).at, s.outside, "{}", s.name);
            assert_eq!(at(s.outside.0, s.outside.1).region(), Region::Surface);
        }
        assert_eq!(bank(&site::WATER).0, site::AIR.bank, "water banks at Falador east");
        assert_eq!(bank(&site::FIRE).0, site::FIRE.bank);
    }

    #[test]
    fn the_set_reports_only_changes() {
        let mut g = None;
        assert!(set_in(&mut g, Some(("Q".into(), &site::FIRE))).is_some());
        assert!(set_in(&mut g, Some(("Q".into(), &site::FIRE))).is_none());
        assert!(set_in(&mut g, Some(("Q".into(), &site::WATER))).is_some());
        assert!(set_in(&mut g, None).is_some());
        assert!(set_in(&mut g, None).is_none());
    }

    #[test]
    fn the_owner_stands_at_the_desk_takes_the_load_in_and_banks() {
        let s = &site::FIRE;
        let mut w = at(s.outside.0, s.outside.1);
        w.bank_seen = true;
        w.inv.slots[0] = Some((s.talisman, 1));
        // empty pack at the desk: stand
        assert!(owner_plan("Q", &w, &rt(), s).is_empty());
        // a load booked: in the temple
        fill(&mut w, ESSENCE, 25);
        BOOKED.lock().insert("Q".into());
        assert!(!owner_plan("Q", &w, &rt(), s).is_empty(), "booked load: to the altar");
        // a load the desk has not booked yet: wait
        BOOKED.lock().remove("Q");
        assert!(owner_plan("Q", &w, &rt(), s).is_empty(), "not booked: the planner waits");
        // in the temple with essence: craft; without: out
        let mut t = at(s.crafter_spot.0, s.crafter_spot.1);
        t.inv.slots[0] = Some((s.talisman, 1)); fill(&mut t, ESSENCE, 25);
        assert!(matches!(owner_plan("Q", &t, &rt(), s).as_slice(), [Action::OpLoc { id, .. }] if *id == s.altar.0));
        let mut t2 = at(s.crafter_spot.0, s.crafter_spot.1); t2.inv.slots[0] = Some((s.talisman, 1));
        assert!(matches!(owner_plan("Q", &t2, &rt(), s).as_slice(), [Action::OpLoc { id, .. }] if *id == s.portal.0));
        // a full rune stack: the bank, runes in, talisman kept
        let mut b = at(s.bank.0, s.bank.1);
        b.bank_seen = true; b.inv.slots[0] = Some((s.talisman, 1)); b.inv.slots[1] = Some((s.rune, bank_at(s)));
        let v = owner_plan("Q", &b, &rt(), s);
        assert!(matches!(v.first(), Some(Action::BankOps { ops, .. }) if ops.contains(&BankOp::DepositAll(s.rune)) && !ops.contains(&BankOp::DepositAll(s.talisman))), "{v:?}");
        // a full stack at the desk tile (where the portal lands): the bank trip stays planned and the tick leaves the walk alone
        let mut f = at(s.outside.0, s.outside.1);
        f.bank_seen = true; f.inv.slots[0] = Some((s.talisman, 1)); f.inv.slots[1] = Some((s.rune, bank_at(s)));
        assert!(!ready(&f, s));
        assert!(!owner_plan("Q", &f, &rt(), s).is_empty(), "stack full: walk to the bank from the desk tile");
        f.inv.slots[1] = Some((s.rune, 100));
        assert!(ready(&f, s) && owner_plan("Q", &f, &rt(), s).is_empty());
        // no talisman: the bank takes it out
        let mut n = at(s.bank.0, s.bank.1); n.bank_seen = true;
        assert!(matches!(owner_plan("Q", &n, &rt(), s).first(), Some(Action::BankOps { ops, .. }) if ops.contains(&BankOp::WithdrawOne(s.talisman))));
    }

    /// the next line's talisman rides in the pack (fire/earth: no food); the water line and a second spare go to the bank
    #[test]
    fn the_owner_carries_one_spare_talisman_where_there_is_no_food() {
        let f = &site::FIRE;
        let mut w = at(f.bank.0, f.bank.1);
        w.bank_seen = true;
        w.inv.slots[0] = Some((f.talisman, 1)); w.inv.slots[1] = Some((site::WATER.talisman, 1));
        assert_eq!(spare(&w, f), Some(site::WATER.talisman));
        assert!(ready(&w, f), "the spare is not junk");
        let ops = owner_bank_ops(&w, f);
        assert!(!ops.contains(&BankOp::DepositAll(site::WATER.talisman)), "{ops:?}");
        // a second spare: junk, banked
        w.inv.slots[2] = Some((site::EARTH.talisman, 1));
        assert!(!ready(&w, f));
        assert!(owner_bank_ops(&w, f).contains(&BankOp::DepositAll(site::EARTH.talisman)) && !owner_bank_ops(&w, f).contains(&BankOp::DepositAll(site::WATER.talisman)));
        // the water line: no room (food), the fire talisman is junk
        let ws = &site::WATER;
        let mut v = at(site::AIR.bank.0, site::AIR.bank.1);
        v.bank_seen = true; v.inv.slots[0] = Some((ws.talisman, 1)); v.inv.slots[1] = Some((f.talisman, 1));
        assert_eq!(spare(&v, ws), None);
        assert!(owner_bank_ops(&v, ws).contains(&BankOp::DepositAll(f.talisman)));
    }

    #[test]
    fn a_feeder_banks_a_load_walks_to_the_desk_and_waits_there() {
        let s = &site::FIRE;
        let mut w = at(s.bank.0, s.bank.1);
        w.bank_seen = true; w.bank.slots = vec![Some((ESSENCE, 5000))];
        w.inv.slots[0] = Some((AIR_TALISMAN, 1));
        let v = feeder_plan(&w, &rt(), s);
        assert!(matches!(v.first(), Some(Action::BankOps { ops, .. }) if ops.contains(&BankOp::WithdrawN { obj: ESSENCE, n: LOAD }) && !ops.contains(&BankOp::DepositAll(AIR_TALISMAN))), "{v:?}");
        fill(&mut w, ESSENCE, 25);
        assert!(!feeder_plan(&w, &rt(), s).is_empty(), "loaded: to the desk");
        let mut d = at(s.outside.0 + 2, s.outside.1); fill(&mut d, ESSENCE, 25);
        assert!(feeder_plan(&d, &rt(), s).is_empty(), "at the desk with a load: the tick trades");
        // a feeder left in the air temple walks out
        let a = at(site::AIR.crafter_spot.0, site::AIR.crafter_spot.1);
        assert!(matches!(feeder_plan(&a, &rt(), s).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0));
        // water: banked food rides along
        let ws = &site::WATER;
        let mut wb = at(site::AIR.bank.0, site::AIR.bank.1);
        wb.bank_seen = true; wb.bank.slots = vec![Some((ESSENCE, 5000)), Some((crate::quest::survive::FOOD[0].0, 90))];
        assert!(matches!(feeder_plan(&wb, &rt(), ws).first(), Some(Action::BankOps { ops, .. }) if ops.iter().any(|o| matches!(o, BankOp::WithdrawN { obj, .. } if is_food(*obj)))));
    }
}
