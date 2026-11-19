//! Supplies v1 (docs/COMBAT.md "Supplies"; user 2026-11-18: "just get a v1 of this going and we can adjust it with
//! lessons learned"). One demand book, one Buyer, one handout desk. Fresh accounts never walk to shops.
//!
//! **v1 scope: the combat family's weapon ladder.** A Steel in its combat mode (not questing) orders the best scimitar
//! its Attack can wield (content levelrequire: steel 5, mithril 20) that beats every weapon it carries or wears.
//! - **The Buyer** (`Job::Buyer`, control `"buyer": "<name>"`, like the mule) buys what the book wants at Zeke's in
//!   Al Kharid (content alkharid.inv `scimitarshop`: bronze, iron, steel, mithril). Its coins come from the treasury
//!   (`fleet::want_coins`). It holds what it bought at the Al Kharid bank, where it runs the handout desk
//!   (`supply_out`, `desk::Flow::ToPartner`).
//! - **The orderer** walks to the desk only once its item is in the Buyer's hands, takes it, and `duel.rs` wields the
//!   best weapon it carries.
//!
//! Shop facts (content `shop.rs2`, engine `World.ts` restock): Zeke restocks one item per `stockrate` ticks while below
//! base stock: bronze 5 per 100 ticks, iron 3/200, steel 2/600, mithril 1/4000 (one every 40 min). An empty shop
//! slot is skipped for its restock time after a buy that came up short.
//!
//! State: the book is a module static, refreshed by every orderer's think and expiring after `STALE`. A hot reload
//! loses nothing that isn't re-registered within seconds. The desk lives in `Shared.desks`, like every desk.
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::army::{Job, Member, Routes, Shared};
use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
use crate::exec::{Action, Cond, Exec};
use crate::ids::COINS;
use crate::net::Out;
use crate::webwalk::render::Goal;
use crate::world::{Region, World};

/// one item a shop sells: its shop slot, base cost (obj config), Attack to wield it, restock ticks per item
#[derive(Clone, Copy, Debug)]
pub struct Ware { pub obj: u16, pub name: &'static str, pub slot: usize, pub cost: u32, pub att: u8, pub restock: u32 }

/// Zeke, Al Kharid (pack/npc.pack 541, spawn 3288,3190)
pub const ZEKE: u16 = 541;
pub const ZEKE_AT: (i32, i32) = (3288, 3190);
/// Zeke's scimitars, worst first (alkharid.inv scimitarshop; costs skill_combat/configs/melee/scimitars.obj)
pub const LADDER: [Ware; 4] = [
    Ware { obj: 1321, name: "bronze scimitar", slot: 0, cost: 32, att: 1, restock: 100 },
    Ware { obj: 1323, name: "iron scimitar", slot: 1, cost: 112, att: 1, restock: 200 },
    Ware { obj: 1325, name: "steel scimitar", slot: 2, cost: 400, att: 5, restock: 600 },
    Ware { obj: 1329, name: "mithril scimitar", slot: 3, cost: 1040, att: 20, restock: 4000 },
];
pub fn ware(obj: u16) -> Option<&'static Ware> { LADDER.iter().find(|w| w.obj == obj) }

/// the handout desk: the Buyer stands east of the Al Kharid bank booths (booths at x 3268, z 3164-3169)
pub const HUB: (i32, i32) = (3270, 3167);
/// the booth beside it (pack/loc.pack 2213 bankbooth, m51_49.jm2)
pub const BOOTH: (u16, i32, i32) = (crate::ids::LOC_BANK_BOOTH, 3268, 3167);
pub fn desk() -> DeskSpec {
    DeskSpec { name: "supply_out", flow: Flow::ToPartner, at: HUB, radius: 10, timeout: Duration::from_secs(12), requeue: Requeue::Always }
}
/// an order not refreshed for this long is dropped (its orderer went questing, logged out, or got the item elsewhere)
/// (30 min: a Steel orders during a 5-minute rest between quests and collects at a later one; 2 min dropped every order
/// before the Buyer was back, 2026-11-18)
const STALE: Duration = Duration::from_secs(30 * 60);
/// coins the Buyer asks the treasury for: the base cost times this, per item (the shop's price rises as its stock
/// drains, up to 5.1x cost with default shop params); doubled for a ware after a "not enough coins" refusal
const COIN_FACTOR: u32 = 2;

struct Order { obj: u16, at: Instant }
#[derive(Default)]
struct Book {
    orders: HashMap<String, Order>,
    /// a ware the shop ran out of: skip it until then
    sold_out: HashMap<u16, Instant>,
    /// the Buyer's last shop visit: (ware, held before, target, when, msg seq at the start)
    trip: Option<(u16, u32, u32, Instant, u64)>,
    /// wares whose price beat our coins once: ask the treasury for more next time
    dear: HashSet<u16>,
    /// orderers whose item the Buyer holds (they walk to the desk)
    ready: HashSet<String>,
    /// handed out (for the status line)
    given: u64,
    log: Vec<String>,
}
/// Lock order: `Shared` before `BOOK` (the desk's load_for and the status writer run under `Shared`). Never lock `Shared`
/// while holding `BOOK`: scope every BOOK guard before a call that can lock `sh`.
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);

fn ev(l: String) { BOOK.lock().unwrap().log.push(l); }

fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
/// last think (epoch ms) the Buyer stood at its desk, idle or trading (stale after 3 s)
static BUYER_HERE_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn buyer_here() -> bool { now_ms().saturating_sub(BUYER_HERE_MS.load(std::sync::atomic::Ordering::Relaxed)) < 3000 }
/// when an orderer started holding at the desk for its item (cap HOLD)
static HOLDING: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const HOLD: Duration = Duration::from_secs(90);
/// A Steel at the desk whose item is in the Buyer's hands, the Buyer standing there: finish the trade even if its quest
/// resumed (army::plan stands it still; the session runs fighter_tick). At most HOLD per visit. (Sol Steel walked 256
/// ticks to the desk, arrived as its 5-minute rest ended and left with nothing, 2026-11-18.)
pub fn hold_for_pickup(name: &str, w: &World) -> bool {
    let here = picking(name) && buyer_here() && w.region() == Region::Surface && w.dist(HUB.0, HUB.1) <= desk().radius;
    let mut h = HOLDING.lock().unwrap();
    if !here { h.remove(name); return false; }
    h.entry(name.to_string()).or_insert_with(Instant::now).elapsed() < HOLD
}
/// SUPPLY lines since the last call (the control poll puts them in the army events)
pub fn events() -> Vec<String> { std::mem::take(&mut BOOK.lock().unwrap().log) }

/// the Buyer (resolved from the roster each think)
pub fn buyer(s: &Shared) -> Option<String> { s.roster.iter().find(|m| m.job == Job::Buyer && !m.retired).map(|m| m.name.clone()) }

fn weapon_rank(o: u16) -> Option<usize> { crate::duel::WEAPONS.iter().position(|&x| x == o) }
/// best (lowest) weapon rank we carry or wear
fn best_carried(w: &World) -> Option<usize> {
    w.inv.slots.iter().flatten().chain(w.worn.slots.iter().flatten()).filter_map(|(o, _)| weapon_rank(*o)).min()
}
fn level(w: &World, stat: u8) -> u8 { w.stats.get(&stat).map(|x| crate::duel::base_level(x.0)).unwrap_or(1) }

/// The scimitar this fighter should order now: the best its Attack wields that beats what it carries. None = none.
pub fn upgrade_for(att: u8, carried: Option<usize>) -> Option<&'static Ware> {
    let best = LADDER.iter().rev().find(|x| x.att <= att)?;
    let r = weapon_rank(best.obj)?;
    if carried.is_some_and(|c| c <= r) { None } else { Some(best) }
}

/// this fighter has an order in the Buyer's hands and is on its way (the session skips its combat tick)
pub fn picking(name: &str) -> bool { BOOK.lock().unwrap().ready.contains(name) }

/// The orderer's planner hook (army::plan, Duelist in combat mode): walk to the desk when our item is ready; stand there.
pub fn pickup_plan(name: &str, w: &World) -> Option<Vec<Action>> {
    if !picking(name) { return None; }
    if w.region() == Region::Surface && w.dist(HUB.0, HUB.1) <= desk().radius - 4 { return Some(vec![]); }
    Some(vec![Action::Travel(Goal::near(0, HUB.0, HUB.1, 3))])
}

/// The orderer's think (session loop, a Steel in combat mode): keep its order on the book, and take it at the desk.
pub fn fighter_tick(name: &str, w: &World, out: &mut Out, exec: &Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let spec = desk();
    let trading = crate::army::in_trade(w);
    // stats not in yet (just logged in): everything reads level 1, and Tam and Ula ordered iron scimitars at "Attack 1"
    // between their real mithril orders (2026-11-18)
    if w.stats.get(&3).is_none_or(|x| x.0 == 0) { return; } // hitpoints xp: 1,154 from the start, 0 = not sent yet
    let want = upgrade_for(level(w, 0), best_carried(w));
    // no free slot: keep the order, but don't collect it yet
    let room = w.free_slots() >= 1 || trading;
    let (buyer, held) = {
        let s = sh.lock().unwrap();
        let b = buyer(&s);
        let held = match (&b, want) { (Some(b), Some(x)) => s.live.get(b).map(|l| l.online && l.inv.iter().any(|(o, n)| *o == x.obj && *n > 0)).unwrap_or(false), _ => false };
        (b, held)
    };
    let Some(x) = want else {
        let filled = { let mut b = BOOK.lock().unwrap(); let f = b.orders.remove(name).is_some(); if f { b.ready.remove(name); b.given += 1; } f };
        if filled { ev(format!("{name}: SUPPLY order filled (carrying the best weapon for Attack {})", level(w, 0))); }
        if !trading { crate::desk::leave(sh, &spec, name); }
        return;
    };
    let new = {
        let mut b = BOOK.lock().unwrap();
        let new = b.orders.get(name).is_none_or(|o| o.obj != x.obj);
        b.orders.insert(name.to_string(), Order { obj: x.obj, at: Instant::now() });
        if held && room { b.ready.insert(name.to_string()); } else { b.ready.remove(name); }
        new
    };
    if new { ev(format!("{name}: SUPPLY order: {} (Attack {})", x.name, level(w, 0))); }
    let Some(buyer) = buyer else { return };
    if (!held || !room) && !trading { crate::desk::leave(sh, &spec, name); return; }
    let at_desk = w.region() == Region::Surface && w.dist(spec.at.0, spec.at.1) <= spec.radius;
    if at_desk && (!exec.busy() || trading) { crate::desk::partner_tick(name, &buyer, &spec, &vec![(x.obj, 1)], w, out, sh, ctl); }
}

/// what the desk hands this partner: its order, when the Buyer holds one
fn load_for(s: &Shared, _spec: &DeskSpec, partner: &str) -> Option<Load> {
    let obj = BOOK.lock().unwrap().orders.get(partner).map(|o| o.obj)?;
    let b = buyer(s)?;
    s.live.get(&b)?.inv.iter().any(|(o, n)| *o == obj && *n > 0).then(|| vec![(obj, 1)])
}

/// The Buyer's think (session loop): serve the desk when anyone's in line, else plan the next buy.
pub fn buyer_tick(name: &str, m: &Member, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, coin: &mut DeskCtl) {
    // coins: on the treasury's book (fleet.coin_need, set by want_coins) and at its spot → the coin_out desk's partner
    let cout = crate::fleet::coin_out_desk();
    let (target, treasurer) = { let s = sh.lock().unwrap(); (s.fleet.coin_need.get(name).copied(), crate::fleet::treasurer(&s)) };
    if let Some(target) = target {
        let in_coin_trade = crate::army::in_trade(w) && coin.seen().is_some();
        if w.inv.count(COINS) >= target && !crate::army::in_trade(w) {
            sh.lock().unwrap().fleet.coin_need.remove(name);
            crate::desk::leave(sh, &cout, name);
            ev(format!("{name}: SUPPLY coins from the treasury: holding {}", w.inv.count(COINS)));
        } else if let Some(t) = treasurer {
            let at_spot = w.region() == Region::Surface && w.dist(cout.at.0, cout.at.1) <= cout.radius;
            if at_spot && (!exec.busy() || in_coin_trade) { crate::desk::partner_tick(name, &t, &cout, &vec![(COINS, 0)], w, out, sh, coin); return; }
        }
    } else if crate::desk::in_line(sh, &cout, name) && !crate::army::in_trade(w) { crate::desk::leave(sh, &cout, name); }
    let spec = desk();
    let at_desk = w.region() == Region::Surface && w.dist(spec.at.0, spec.at.1) <= spec.radius;
    let trading = crate::army::in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    if at_desk && (!exec.busy() || trading) { BUYER_HERE_MS.store(now_ms(), std::sync::atomic::Ordering::Relaxed); }
    if at_desk && !exec.busy() && (trading || crate::desk::has_work(sh, &spec)) {
        crate::desk::owner_tick(name, &[&spec], w, out, sh, ctl, &load_for);
        return;
    }
    if exec.busy() || trading { return; }
    if let Some(v) = buyer_plan(m, w, &exec.routes, sh) { if !v.is_empty() { exec.set(v); } }
}

/// The Buyer's next step. Some(empty) = stand (at the desk).
fn buyer_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let now = Instant::now();
    // what the book wants that we don't hold, per ware (cheapest first: more fighters are unlocked by a cheap one)
    let (need, trip) = {
        let mut b = BOOK.lock().unwrap();
        b.orders.retain(|_, o| now.duration_since(o.at) < STALE);
        let live: HashSet<String> = b.orders.keys().cloned().collect();
        b.ready.retain(|n| live.contains(n));
        // the last shop visit came up short: that ware is sold out until its restock
        if let Some((obj, before, target, at, seq)) = b.trip.take() {
            let have = w.inv.count(obj);
            if have < target && now.duration_since(at) < Duration::from_secs(600) {
                if let Some(x) = ware(obj) {
                    let wait = Duration::from_millis(x.restock as u64 * 600);
                    b.sold_out.insert(obj, now + wait);
                    let l = format!("{}: SUPPLY {} short at Zeke's ({} → {have}, wanted {target}); next try in {} s", m.name, x.name, before, wait.as_secs());
                    b.log.push(l);
                }
                if w.msg_since(seq, "You don't have enough coins") { b.dear.insert(obj); }
            }
        }
        let mut per: HashMap<u16, u32> = HashMap::new();
        for o in b.orders.values() { *per.entry(o.obj).or_default() += 1; }
        let need: Vec<(Ware, u32)> = LADDER.iter().filter_map(|x| {
            let n = per.get(&x.obj).copied().unwrap_or(0).saturating_sub(w.inv.count(x.obj));
            (n > 0 && b.sold_out.get(&x.obj).is_none_or(|t| now >= *t)).then_some((*x, n))
        }).collect();
        // serve before shopping: someone whose item we hold is on the way (Flint left for Zeke's as Sol arrived)
        let coming = b.ready.iter().any(|n| b.orders.get(n).is_some_and(|o| w.inv.count(o.obj) > 0));
        (if coming { vec![] } else { need }, b.dear.clone())
    };
    let Some(&(x, n)) = need.first() else {
        // nothing to buy: stand at the desk (spend the treasury's coins on nothing)
        sh.lock().unwrap().fleet.coin_need.remove(&m.name);
        if w.region() == Region::Surface && w.dist(HUB.0, HUB.1) <= 3 { return Some(vec![]); }
        return Some(vec![Action::Travel(Goal::near(0, HUB.0, HUB.1, 2))]);
    };
    // room first: bank everything but coins and the ladder's wares at the Al Kharid bank (a Buyer drafted from the
    // RC miners arrives with a pickaxe and essence)
    let junk: Vec<u16> = { let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != COINS && ware(*o).is_none()).collect(); v.sort(); v.dedup(); v };
    if !junk.is_empty() && w.free_slots() < 8 {
        if w.region() != Region::Surface || w.dist(HUB.0, HUB.1) > 3 { return Some(vec![Action::Travel(Goal::near(0, HUB.0, HUB.1, 2))]); }
        return Some(vec![Action::BankOps { booth: BOOTH, ops: junk.into_iter().map(crate::exec::BankOp::DepositAll).collect(), timeout: 45 }]);
    }
    // the inventory: one slot per scimitar, and the coin stack
    let n = n.min(w.free_slots().saturating_sub(1) as u32);
    if n == 0 { return Some(vec![]); }
    let factor = if trip.contains(&x.obj) { COIN_FACTOR * 3 } else { COIN_FACTOR };
    let budget = x.cost * factor * n + 50;
    if w.inv.count(COINS) < budget {
        // None: the treasury can't pay now (or we gave up waiting there lately): stand at the desk
        return crate::fleet::want_coins(m, w, rt, sh, budget).or(Some(vec![]));
    }
    sh.lock().unwrap().fleet.coin_need.remove(&m.name);
    if w.region() != Region::Surface || w.dist(ZEKE_AT.0, ZEKE_AT.1) > 4 { return Some(vec![Action::Travel(Goal::near(0, ZEKE_AT.0, ZEKE_AT.1, 3))]); }
    let target = w.inv.count(x.obj) + n;
    BOOK.lock().unwrap().trip = Some((x.obj, w.inv.count(x.obj), target, Instant::now(), w.msg_seq));
    ev(format!("{}: SUPPLY buying {n} {} at Zeke's (holding {} coins)", m.name, x.name, w.inv.count(COINS)));
    Some(vec![Action::Shop { npc: ZEKE, sell: vec![], buy: Some((x.obj, x.slot)), until: Cond::AtLeast(x.obj, target), timeout: 25 }])
}

/// status JSON (army status → `supply`)
pub fn status(s: &Shared) -> serde_json::Value {
    let b = BOOK.lock().unwrap();
    let mut orders: Vec<_> = b.orders.iter().map(|(n, o)| serde_json::json!({ "by": n, "item": ware(o.obj).map(|x| x.name).unwrap_or("?"), "ready": b.ready.contains(n) })).collect();
    orders.sort_by(|a, b| a["by"].as_str().cmp(&b["by"].as_str()));
    let held: Vec<_> = buyer(s).and_then(|n| s.live.get(&n).map(|l| LADDER.iter().filter_map(|x| { let c: u32 = l.inv.iter().filter(|(o, _)| *o == x.obj).map(|(_, n)| *n).sum(); (c > 0).then(|| serde_json::json!({ "item": x.name, "n": c })) }).collect())).unwrap_or_default();
    serde_json::json!({ "buyer": buyer(s), "orders": orders, "held": held, "given": b.given,
        "sold_out": b.sold_out.iter().filter(|(_, t)| Instant::now() < **t).map(|(o, t)| serde_json::json!({ "item": ware(*o).map(|x| x.name), "for_s": t.duration_since(Instant::now()).as_secs() })).collect::<Vec<_>>(),
        "desk": crate::desk::status(s, &desk()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ladder_picks_the_best_wieldable_upgrade() {
        let r = |o: u16| weapon_rank(o);
        // fresh (bronze sword): Attack 1 → iron scimitar; Attack 5 → steel; Attack 20 → mithril
        assert_eq!(upgrade_for(1, r(crate::duel::BRONZE_SWORD)).map(|x| x.obj), Some(1323));
        assert_eq!(upgrade_for(5, r(crate::duel::BRONZE_SWORD)).map(|x| x.obj), Some(1325));
        assert_eq!(upgrade_for(23, r(1325)).map(|x| x.obj), Some(1329));
        // already holding the best for our level, or better: nothing
        assert_eq!(upgrade_for(19, r(1325)).map(|x| x.obj), None);
        assert_eq!(upgrade_for(40, r(1329)).map(|x| x.obj), None);
        // unarmed: order one
        assert_eq!(upgrade_for(3, None).map(|x| x.obj), Some(1323));
        // every ladder ware is a duel weapon (duel.rs wields it)
        assert!(LADDER.iter().all(|x| r(x.obj).is_some()));
    }
}
