//! Supplies v1 (docs/COMBAT.md "Supplies"; user 2026-11-18: "just get a v1 of this going and we can adjust it with
//! lessons learned"). One demand book, one Buyer, one handout desk. Fresh accounts never walk to shops.
//!
//! **v1 scope: the combat family's weapon ladder.** A Steel in its combat mode (not questing) orders the best scimitar
//! its Attack can wield (content levelrequire: steel 5, mithril 20) that beats every weapon it carries or wears.
//! - **The Buyer** (`Job::Buyer`, control `"buyer": "<name>"`, like the mule) buys what the book wants at Zeke's in
//!   Al Kharid (content alkharid.inv `scimitarshop`: bronze, iron, steel, mithril). Its coins come from the treasury
//!   (`fleet::want_coins`). It holds what it bought at the Al Kharid bank, where it runs the handout desk
//!   (`supply_out`, `desk::Flow::ToPartner`).
//! - **Delivery** (user 2026-11-18, "Buyer delivers"): Steels quest almost all the time, and their 5-minute rests kept
//!   ending before a walk to Al Kharid did. So the Buyer walks to an orderer whose item it holds and trades it there.
//!   The orderer pauses only for the trade: an interruptible step (travel, walk, wait) is dropped, and a dialogue, bank or
//!   shop step finishes first. The quester re-plans from its stage and inventory afterwards. The orderer wields the
//!   scimitar on receipt.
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
pub struct Ware { pub obj: u16, pub name: &'static str, pub slot: usize, pub cost: u32, pub att: u8, pub restock: u32, pub stock: u32 }

/// Zeke, Al Kharid (pack/npc.pack 541, spawn 3288,3190)
pub const ZEKE: u16 = 541;
pub const ZEKE_AT: (i32, i32) = (3288, 3190);
/// Zeke's scimitars, worst first (alkharid.inv scimitarshop; costs skill_combat/configs/melee/scimitars.obj)
pub const LADDER: [Ware; 4] = [
    Ware { obj: 1321, name: "bronze scimitar", slot: 0, cost: 32, att: 1, restock: 100, stock: 5 },
    Ware { obj: 1323, name: "iron scimitar", slot: 1, cost: 112, att: 1, restock: 200, stock: 3 },
    Ware { obj: 1325, name: "steel scimitar", slot: 2, cost: 400, att: 5, restock: 600, stock: 2 },
    Ware { obj: 1329, name: "mithril scimitar", slot: 3, cost: 1040, att: 20, restock: 4000, stock: 1 },
];
pub fn ware(obj: u16) -> Option<&'static Ware> { LADDER.iter().find(|w| w.obj == obj) }

/// the handout desk: the Buyer stands east of the Al Kharid bank booths (booths at x 3268, z 3164-3169)
pub const HUB: (i32, i32) = (3270, 3167);
/// the booth beside it (pack/loc.pack 2213 bankbooth, m51_49.jm2)
pub const BOOTH: (u16, i32, i32) = (crate::ids::LOC_BANK_BOOTH, 3268, 3167);
pub fn desk() -> DeskSpec {
    DeskSpec { level: 0, name: "supply_out", flow: Flow::ToPartner, at: HUB, radius: 10, timeout: Duration::from_secs(12), requeue: Requeue::Always }
}
/// an order not refreshed for this long is dropped (its orderer went questing, logged out, or got the item elsewhere)
/// (30 min: a Steel orders during a 5-minute rest between quests and collects at a later one; 2 min dropped every order
/// before the Buyer was back, 2026-11-18)
const STALE: Duration = Duration::from_secs(30 * 60);
/// coins the Buyer asks the treasury for: the base cost times this, per item (the shop's price rises as its stock
/// drains, up to 5.1x cost with default shop params); doubled for a ware after a "not enough coins" refusal
const COIN_FACTOR: u32 = 2;

/// an order: the tier wanted (best its Attack wields), the rank of the best weapon it owns, last refresh
struct Order { obj: u16, owned: Option<usize>, at: Instant }
/// The wares that satisfy an order now, best first: better than what it owns, no better than its tier. With the tier
/// sold out (mithril: one per 40 min) a lower one that's still an upgrade goes out instead (the unarmed Cy Steel waited
/// on mithril behind 9 others, 2026-11-18); the orderer keeps its order for the tier.
fn acceptable(o: &Order) -> impl Iterator<Item = &'static Ware> + '_ {
    let top = weapon_rank(o.obj);
    LADDER.iter().rev().filter(move |x| weapon_rank(x.obj).is_some_and(|r| top.is_some_and(|t| r >= t) && o.owned.is_none_or(|ow| r < ow)))
}
/// what the Buyer hands this order from what it holds
fn gives(o: &Order, has: impl Fn(u16) -> bool) -> Option<u16> { acceptable(o).find(|x| has(x.obj)).map(|x| x.obj) }
#[derive(Clone, Debug)]
struct Delivery { to: String, obj: u16, since: Instant, goal: (i32, i32), serving: Option<Instant> }
/// a delivery that hasn't traded within this is given up, and that orderer skipped for SKIP_FOR
const DELIVER_MAX: Duration = Duration::from_secs(8 * 60);
/// standing beside the orderer this long without the trade landing: give up (Flint stood 25 min beside Ula, 2026-11-18)
const SERVE_MAX: Duration = Duration::from_secs(3 * 60);
const SKIP_FOR: Duration = Duration::from_secs(15 * 60);
/// the Buyer serves from this close; the orderer holds still once the Buyer is this close
const SERVE: i32 = 5;
const NEAR: i32 = 12;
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
    /// the delivery under way
    deliver: Option<Delivery>,
    /// orderers we gave up delivering to for a while (unreachable, never stood still)
    skip: HashMap<String, Instant>,
    /// the Buyer's Live.fails at the last unsafe-path skip (each failure counts once)
    unsafe_seen: u64,
    log: Vec<String>,
}
/// Lock order: `Shared` before `BOOK` (the desk's load_for and the status writer run under `Shared`). Never lock `Shared`
/// while holding `BOOK`: scope every BOOK guard before a call that can lock `sh`.
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);

fn ev(l: String) { BOOK.lock().unwrap().log.push(l); }

fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
/// last think (epoch ms) the Buyer stood within SERVE of its delivery target, ready to trade (stale after 3 s)
static BUYER_NEAR_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn buyer_near() -> bool { now_ms().saturating_sub(BUYER_NEAR_MS.load(std::sync::atomic::Ordering::Relaxed)) < 3000 }
/// orderers holding still for their delivery
static HOLDING: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const HOLD_GRACE: Duration = Duration::from_secs(20);
/// The Buyer is delivering to us and stands close: hold still for the trade, questing or not (army::plan returns an
/// empty plan; the session's combat tick is skipped). The Buyer's SERVE_MAX bounds it: it gives up and walks off.
/// (A 60 s cap here that never reset left Ula standing beside Flint for 25 min without asking, 2026-11-18.)
pub fn hold_for_pickup(name: &str, _w: &World) -> bool {
    let to_us = BOOK.lock().unwrap().deliver.as_ref().is_some_and(|d| d.to == name);
    // sticky for HOLD_GRACE after the Buyer was last beside us: a one-think gap let the quest plan a step, and pausing it
    // again closed the trade window that was just opening ("Other player declined trade", Gus, Fen, 2026-11-19)
    let mut h = HOLDING.lock().unwrap();
    if to_us && buyer_near() { h.insert(name.to_string(), Instant::now()); }
    let held = to_us && h.get(name).is_some_and(|t| t.elapsed() < HOLD_GRACE);
    if !held { h.remove(name); }
    held
}
/// SUPPLY lines since the last call (the control poll puts them in the army events)
pub fn events() -> Vec<String> { std::mem::take(&mut BOOK.lock().unwrap().log) }

/// the Buyer (resolved from the roster each think)
pub fn buyer(s: &Shared) -> Option<String> { s.roster.iter().find(|m| m.job == Job::Buyer && !m.retired).map(|m| m.name.clone()) }

/// The weapons a quest wields itself (off the ladder): supply leaves them in the right hand while that quest runs.
const QUEST_WEAPONS: &[(&str, u16)] = &[("demon", crate::quest::demon::SILVERLIGHT), ("sheepherder", crate::quest::sheepherder::PROD)];

/// The current quest's own weapon is in the right hand (worn slot 3).
fn wields_quest_weapon(quest: Option<&str>, w: &World) -> bool {
    let Some(q) = quest else { return false };
    w.worn.slots.get(3).copied().flatten().is_some_and(|(o, _)| weapon_rank(o).is_none() && QUEST_WEAPONS.contains(&(q, o)))
}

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

/// the Buyer is handing us our order right now (the session skips our combat tick)
pub fn picking(name: &str) -> bool { HOLDING.lock().unwrap().contains_key(name) }
/// the delivery desk: wherever the Buyer stands
fn desk_at(at: (i32, i32)) -> DeskSpec { DeskSpec { at, radius: SERVE + 3, ..desk() } }
/// a step we may drop for the trade (the quester re-plans from stage and inventory); dialogues, banks, shops finish first
pub(crate) fn interruptible(exec: &Exec) -> bool { !exec.busy() || ["travel", "walk", "wait"].iter().any(|p| exec.label().starts_with(p)) }

/// The orderer's think (session loop, every Steel): keep its order on the book (placed in combat mode; a questing Steel
/// only keeps one it has), take a delivery, and wield the scimitar.
pub fn fighter_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, questing: bool) {
    let trading = crate::army::in_trade(w);
    // stats not in yet (just logged in): everything reads level 1, and Tam and Ula ordered iron scimitars at "Attack 1"
    // between their real mithril orders (2026-11-18)
    if w.stats.get(&3).is_none_or(|x| x.0 == 0) { return; } // hitpoints xp: 1,154 from the start, 0 = not sent yet
    let att = level(w, 0);
    // wield a ladder scimitar we carry that beats what we wear (a delivery, or one a quest banked and gave back)
    let worn = w.worn.slots.iter().flatten().filter_map(|(o, _)| weapon_rank(*o)).min();
    // a questing Steel wielding a weapon off the ladder wields it for the quest (Silverlight for Delrith): leave it. The
    // ladder doesn't rank Silverlight, so "beats what we wear" swapped the scimitar straight back and the quest planned
    // its Wear again: "loop: Wear 2402 planned 13 times" for Ada, Wyn, Zed, Ivo (2026-11-19). Right hand = worn slot 3.
    // Sheep Herder's prod too: "loop: Wear { obj: 278 } planned 13 times", Ned Steel, stage 4 (2026-11-21)
    let quest_weapon = questing && wields_quest_weapon(crate::quest::role::current(name), w);
    // Waterfall takes weapons off for Glarial's tomb and Baxtorian's dungeon: re-wielding the best scimitar undid the
    // quest's Unwield ("loop: Unwield 1329 planned 13 times", Sol Steel, who then died in the dungeon, 2026-11-19)
    // only while the quest's step is that Unwield: after the tomb the scimitar comes back on for the fire giants
    let quest_weapon = quest_weapon || (questing && crate::quest::role::unwielding(name, w));
    if !trading && !exec.in_dialog() && !quest_weapon {
        if let Some((o, slot)) = LADDER.iter().rev().filter(|x| x.att <= att).find_map(|x| w.inv.first_slot(x.obj).map(|sl| (x.obj, sl))) {
            if worn.is_none_or(|r| weapon_rank(o).is_some_and(|ro| ro < r)) && WIELD.lock().unwrap().get(name).is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                out.wield_slot(o, slot); WIELD.lock().unwrap().insert(name.to_string(), Instant::now());
            }
        }
    }
    // what we own: carried, worn, and banked (a quest banks weapons; a relogged session hasn't seen its bank yet)
    let banked = if w.bank_seen { crate::duel::WEAPONS.iter().filter(|o| w.bank.count(**o) > 0).filter_map(|o| weapon_rank(*o)).min() } else { None };
    let owned = [best_carried(w), banked].into_iter().flatten().min();
    let want = upgrade_for(att, owned);
    let (buyer, bheld, bpos) = {
        let s = sh.lock().unwrap();
        let b = buyer(&s);
        let l = b.as_ref().and_then(|b| s.live.get(b)).filter(|l| l.online);
        let held: Vec<u16> = l.map(|l| l.inv.iter().filter(|(_, n)| *n > 0).map(|(o, _)| *o).collect()).unwrap_or_default();
        (b, held, l.and_then(|l| l.pos))
    };
    let Some(x) = want else {
        let filled = { let mut b = BOOK.lock().unwrap(); let f = b.orders.remove(name).is_some(); if f { b.ready.remove(name); b.given += 1; } f };
        if filled { ev(format!("{name}: SUPPLY order filled (owns the best weapon for Attack {att})")); }
        return;
    };
    let room = w.free_slots() >= 1 || trading;
    let (new, give) = {
        let mut b = BOOK.lock().unwrap();
        let had = b.orders.get(name).map(|o| o.obj);
        // a questing Steel keeps an order (refreshing it) but places none, unless it knows its bank
        if had.is_none() && questing && !w.bank_seen { return; }
        let o = Order { obj: x.obj, owned, at: Instant::now() };
        // in the trade window our item has left the Buyer's inventory (Live): read the window then, or we stop accepting
        // and the window sits until the 20 s watchdog (Bo, Ivo, Ada, Ula: every trade closed without the load, 2026-11-19)
        let give = gives(&o, |obj| bheld.contains(&obj) || (trading && w.trade_other.count(obj) > 0));
        b.orders.insert(name.to_string(), o);
        if give.is_some() && room { b.ready.insert(name.to_string()); } else { b.ready.remove(name); }
        (had != Some(x.obj), give)
    };
    if new { ev(format!("{name}: SUPPLY order: {} (Attack {att})", x.name)); }
    stuck_note(name, w, sh, || format!("orderer: give {give:?}, room {room}, buyer holds {bheld:?}, exec {}", exec.describe()));
    // the delivery: the Buyer stands within NEAR (same floor), its turn is ours
    let Some(buyer) = buyer else { return };
    let close = bpos.zip(w.pos()).is_some_and(|((bx, bz, bl), (x0, z0, l0))| bl == l0 && (bx - x0).abs().max((bz - z0).abs()) <= NEAR);
    let Some(give) = give else { return };
    if !(room && close && hold_for_pickup(name, w)) && !trading { return; }
    let Some((bx, bz, _)) = bpos else { return };
    // never within 3 s of a trade window (the gap between its two screens reads as "not trading")
    let near_window = trading || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    if !near_window && exec.busy() {
        if !interruptible(exec) { return; } // a dialogue, bank or shop step finishes first
        exec.set(vec![]); // (no close_modal: it closed trade windows as they opened)
        ev(format!("{name}: SUPPLY pausing ({}) for the Buyer's delivery", if questing { "quest" } else { "combat" }));
    }
    reached(name);
    crate::desk::partner_tick(name, &buyer, &desk_at((bx, bz)), &vec![(give, 1)], w, out, sh, ctl);
}
/// the Buyer's last frame in a trade window
static LAST_WINDOW: Mutex<Option<Instant>> = Mutex::new(None);
static WIELD: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

/// diagnostics for a supply trade window that sits open (5 in a row closed by the 20 s watchdog with both sides idle,
/// 2026-11-19): when the window opened, whether we logged it, and when our desk tick last ran
static STUCK: LazyLock<Mutex<HashMap<String, (Instant, bool)>>> = LazyLock::new(Default::default);
static REACHED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
fn reached(name: &str) { REACHED.lock().unwrap().insert(name.to_string(), Instant::now()); }
fn items(i: &rs_proto::inv::Inv) -> Vec<(u16, u32)> { i.slots.iter().flatten().copied().collect() }
fn stuck_note(name: &str, w: &World, sh: &Arc<Mutex<Shared>>, extra: impl FnOnce() -> String) {
    if !crate::army::in_trade(w) { STUCK.lock().unwrap().remove(name); return; }
    let due = {
        let mut m = STUCK.lock().unwrap();
        let e = m.entry(name.to_string()).or_insert((Instant::now(), false));
        let due = !e.1 && e.0.elapsed() > Duration::from_secs(6);
        if due { e.1 = true; }
        due
    };
    if !due { return; }
    let desk = { let s = sh.lock().unwrap(); s.desks.get("supply_out").map(|d| format!("current {:?} load {:?} queue {}", d.current, d.load, d.queue.len())).unwrap_or_default() };
    let r = REACHED.lock().unwrap().get(name).map(|t| t.elapsed().as_millis());
    ev(format!("{name}: SUPPLY trade open 6 s: main_if {:?} with {:?}, mine {:?}, other {:?}, desk {desk}, desk tick {r:?} ms ago, {}",
        w.main_if, w.texts.get(&3417), items(&w.trade_mine), items(&w.trade_other), extra()));
}

/// what the desk hands this partner: its order, when the Buyer holds one
fn load_for(s: &Shared, _spec: &DeskSpec, partner: &str) -> Option<Load> {
    let l = s.live.get(&buyer(s)?)?;
    let has = |obj: u16| l.inv.iter().any(|(o, n)| *o == obj && *n > 0);
    let obj = BOOK.lock().unwrap().orders.get(partner).and_then(|o| gives(o, has))?;
    Some(vec![(obj, 1)])
}

/// The Buyer's think (session loop): serve the desk when anyone's in line, else plan the next buy.
/// tripwire: the Buyer's ladder wares (inventory + its trade offer) and the desk's completed trades at the last think
static TRIP_WIRE: Mutex<Option<(u32, u64)>> = Mutex::new(None);
fn tripwire(name: &str, w: &World, exec: &Exec, sh: &Arc<Mutex<Shared>>) {
    // (not around a trade window: an offered item shows in both inventory and offer for a frame, a false alarm)
    if crate::army::in_trade(w) { *TRIP_WIRE.lock().unwrap() = None; return; }
    let held: u32 = LADDER.iter().map(|x| w.inv.count(x.obj)).sum();
    let done = sh.lock().unwrap().desks.get("supply_out").map(|d| d.done).unwrap_or(0);
    let mut t = TRIP_WIRE.lock().unwrap();
    if let Some((h0, d0)) = *t {
        // fewer wares, and no handout completed since: lost (two mithril scimitars vanished, 2026-11-18/19)
        if held < h0 && done == d0 && !w.recent.iter().rev().take(4).any(|(_, m)| m.contains("Accepted trade")) {
            let msgs: Vec<&str> = w.recent.iter().rev().take(6).map(|(_, m)| m.as_str()).collect();
            ev(format!("{name}: SUPPLY LOST a ware ({h0} → {held}) without a handout: exec {}, main_if {:?}, at {:?}, last msgs {:?}", exec.describe(), w.main_if, w.pos(), msgs));
        }
    }
    *t = Some((held, done));
}

pub fn buyer_tick(name: &str, m: &Member, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, coin: &mut DeskCtl) {
    // travel within web walking's danger caps: the RC army's "fast" mode (session default for non-fleet jobs) ignores
    // them, and Flint died 4 times chasing Steels (Catherby, 2847,3476), dropping two mithril scimitars and ~30k coins
    exec.fast = false;
    tripwire(name, w, exec, sh);
    stuck_note(name, w, sh, || { let b = BOOK.lock().unwrap(); format!("buyer: deliver {:?}, exec {}", b.deliver.as_ref().map(|d| (&d.to, d.obj, d.serving.map(|t| t.elapsed().as_secs()))), exec.describe()) });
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
    // (3 s after any trade window, ours or not: a declined window closes a tick before the offered ware comes back, and
    // that one think read "nothing left to give", dropped the delivery and walked to Zeke's for another, 5 min, 2026-11-19)
    if crate::army::in_trade(w) { *LAST_WINDOW.lock().unwrap() = Some(Instant::now()); }
    let after_window = LAST_WINDOW.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let trading = crate::army::in_trade(w) || after_window || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    // a delivery under way: where its orderer is now
    // nothing left to give this orderer (it's ours no more, or the order changed): drop the delivery
    let d = {
        let mut b = BOOK.lock().unwrap();
        // (what we hold counts our open offer: in the trade the ware sits there, and the frame between the two trade screens
        // read "nothing to give", dropped the delivery, and the confirm screen waited out the 20 s watchdog with nobody
        // accepting on our side: Ada, Ula, 2026-11-19)
        let ok = b.deliver.as_ref().is_some_and(|d| b.orders.get(&d.to).is_some_and(|o| gives(o, |obj| w.inv.count(obj) + w.trade_mine.count(obj) > 0).is_some()));
        if !ok && !trading { b.deliver = None; }
        b.deliver.clone()
    };
    // our supply trade under way (the desk saw its window lately): the desk runs it to the end, delivery or not
    if trading && ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        if let Some((x, z, _)) = w.pos() {
            BUYER_NEAR_MS.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
            reached(name);
            crate::desk::owner_tick(name, &[&desk_at((x, z))], w, out, sh, ctl, &load_for);
            return;
        }
    }
    if let (Some(d), Some((x, z, lv))) = (d, w.pos()) {
        let tpos = sh.lock().unwrap().live.get(&d.to).filter(|l| l.online).and_then(|l| l.pos);
        match tpos {
            Some((tx, tz, tl)) if tl == lv && (tx - x).abs().max((tz - z).abs()) <= SERVE => {
                // overdue (beside them SERVE_MAX, or DELIVER_MAX in all): give up, skip them a while, walk on
                let serving = { let mut b = BOOK.lock().unwrap(); b.deliver.as_mut().map(|d| *d.serving.get_or_insert_with(Instant::now)).unwrap_or_else(Instant::now) };
                if !trading && (serving.elapsed() > SERVE_MAX || d.since.elapsed() > DELIVER_MAX) {
                    { let mut b = BOOK.lock().unwrap(); b.deliver = None; b.skip.insert(d.to.clone(), Instant::now() + SKIP_FOR); }
                    ev(format!("{name}: SUPPLY gave up delivering to {} (beside them {} s, {} s in all); skipping them {} min", d.to, serving.elapsed().as_secs(), d.since.elapsed().as_secs(), SKIP_FOR.as_secs() / 60));
                    crate::desk::leave(sh, &desk(), &d.to);
                    return;
                }
                // close: stop walking, serve from here
                if exec.busy() && !trading && exec.label().starts_with("travel") { exec.set(vec![]); }
                if !exec.busy() || trading {
                    BUYER_NEAR_MS.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
                    reached(name);
                    crate::desk::owner_tick(name, &[&desk_at((x, z))], w, out, sh, ctl, &load_for);
                    return;
                }
            }
            // the orderer walked on: re-aim the trip (a travel's goal is fixed when it starts)
            Some((tx, tz, _)) if exec.busy() && !trading && exec.label().starts_with("travel") && (tx - d.goal.0).abs().max((tz - d.goal.1).abs()) > 10 => { exec.set(vec![]); }
            _ => {}
        }
    }
    if exec.busy() || trading { return; }
    if let Some(v) = buyer_plan(m, w, &exec.routes, sh) { if !v.is_empty() { exec.set(v); } }
}

/// The Buyer's next step. Some(empty) = stand (at the desk).
fn buyer_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let now = Instant::now();
    // stranded west of White Wolf Mountain without the two boat fares: every trip east is refused as exposed (332 > 330 for Flint at
    // Ardougne with 30 coins, all trips failed and relogged for hours, 2026-11-21). Earn the fares first, as the fleet's workers do.
    if w.region() == Region::Surface && w.pos().is_some_and(|p| p.0 < 2850) && w.inv.count(COINS) < 2 * crate::fleet::BOAT_FARE + 10 {
        if let Some(v) = crate::fleet::earn_fare(w, rt) { sh.lock().unwrap().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into(); return Some(v); }
    }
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
        // each order is covered by a ware we hold (best first), else it needs the best ware in stock that satisfies it
        let open = |obj: u16| b.sold_out.get(&obj).is_none_or(|t| now >= *t);
        let mut have: HashMap<u16, u32> = LADDER.iter().map(|x| (x.obj, w.inv.count(x.obj))).collect();
        let mut per: HashMap<u16, u32> = HashMap::new();
        let mut names: Vec<&String> = b.orders.keys().collect(); names.sort();
        for n in names {
            let o = &b.orders[n];
            if let Some(x) = acceptable(o).find(|x| have.get(&x.obj).is_some_and(|c| *c > 0)) { *have.get_mut(&x.obj).unwrap() -= 1; continue; }
            if let Some(x) = acceptable(o).find(|x| open(x.obj)) { *per.entry(x.obj).or_default() += 1; }
        }
        let need: Vec<(Ware, u32)> = LADDER.iter().filter_map(|x| per.get(&x.obj).map(|n| (*x, *n))).collect();
        // serve before shopping: someone whose item we hold is on the way (Flint left for Zeke's as Sol arrived)
        let coming = b.ready.iter().any(|n| b.orders.get(n).is_some_and(|o| gives(o, |obj| w.inv.count(obj) > 0).is_some()));
        (if coming { vec![] } else { need }, b.dear.clone())
    };
    // deliveries first: the orderer nearest to us whose item we hold, on the ground floor of the surface
    if let Some(v) = deliver_plan(m, w, sh) { return Some(v); }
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
    // and no more than the shop's base stock per trip (coins for 17 mithril scimitars when Zeke holds 1, 2026-11-18)
    let n = n.min(w.free_slots().saturating_sub(1) as u32).min(x.stock);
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

/// The next delivery step: Some(walk to the orderer) / Some(empty: there, serving); None = nothing to deliver.
fn deliver_plan(m: &Member, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let now = Instant::now();
    let me = w.pos()?;
    let live: HashMap<String, (i32, i32, u8)> = { let s = sh.lock().unwrap(); s.live.iter().filter(|(_, l)| l.online).filter_map(|(n, l)| l.pos.map(|p| (n.clone(), p))).collect() };
    // read under Shared BEFORE taking BOOK: Shared then BOOK is the order (status() runs under Shared). Locking Shared with BOOK held
    // deadlocked the whole army against the status writer (all 4 workers parked, rcarmy.json stale 15 min, 2026-11-19 16:33)
    let unsafe_now = { let s = sh.lock().unwrap(); s.live.get(&m.name).map(|l| (l.fails, l.last_error.contains("no safe path"))) };
    let mut b = BOOK.lock().unwrap();
    b.skip.retain(|_, t| now < *t);
    // the current one: still wanted, still ours to give, not overdue
    if let Some(d) = b.deliver.clone() {
        let ok = b.ready.contains(&d.to) && b.orders.get(&d.to).is_some_and(|o| gives(o, |obj| w.inv.count(obj) > 0).is_some());
        if !ok { b.deliver = None; }
        else if now.duration_since(d.since) > DELIVER_MAX {
            b.deliver = None; b.skip.insert(d.to.clone(), now + SKIP_FOR);
            b.log.push(format!("{}: SUPPLY gave up delivering to {} after {} s; skipping them {} min", m.name, d.to, DELIVER_MAX.as_secs(), SKIP_FOR.as_secs() / 60));
        }
    }
    // the last trip to them failed as unsafe (Live.last_error, set by the session on an exec failure): skip them a while
    if let (Some(d), Some((fails, true))) = (b.deliver.clone(), unsafe_now) {
        if b.unsafe_seen != fails {
            b.unsafe_seen = fails;
            b.deliver = None; b.skip.insert(d.to.clone(), now + SKIP_FOR);
            b.log.push(format!("{}: SUPPLY no safe path to {}; skipping them {} min", m.name, d.to, SKIP_FOR.as_secs() / 60));
        }
    }
    if b.deliver.is_none() {
        let mut cands: Vec<(i32, String, u16)> = b.ready.iter().filter(|n| !b.skip.contains_key(*n))
            .filter_map(|n| { let o = b.orders.get(n)?; let p = live.get(n)?; let g = gives(o, |obj| w.inv.count(obj) > 0)?; (p.2 == 0 && p.1 < 6400).then(|| ((p.0 - me.0).abs().max((p.1 - me.1).abs()), n.clone(), g)) })
            .collect();
        cands.sort();
        let (_, to, obj) = cands.into_iter().next()?;
        let p = live.get(&to)?;
        b.log.push(format!("{}: SUPPLY delivering {} to {to} at {},{} ({} tiles)", m.name, ware(obj).map(|x| x.name).unwrap_or("?"), p.0, p.1, (p.0 - me.0).abs().max((p.1 - me.1).abs())));
        b.deliver = Some(Delivery { to, obj, since: now, goal: (p.0, p.1), serving: None });
    }
    let d = b.deliver.as_mut()?;
    let (tx, tz, tl) = *live.get(&d.to)?;
    // they went upstairs or underground (a quest dungeon): try someone else, them again in 5 min (Flint retried Eli in a
    // dungeon at 3038,9581 for minutes: "no safe path", 2026-11-19)
    if tl != 0 || tz >= 6400 {
        let to = d.to.clone();
        b.deliver = None; b.skip.insert(to.clone(), now + Duration::from_secs(300));
        b.log.push(format!("{}: SUPPLY {to} left the surface ({tx},{tz} level {tl}); skipping them 5 min", m.name));
        return Some(vec![]);
    }
    if tl == me.2 && (tx - me.0).abs().max((tz - me.1).abs()) <= SERVE { return Some(vec![]); }
    d.goal = (tx, tz);
    Some(vec![Action::Travel(Goal::near(0, tx, tz, 2))])
}

/// status JSON (army status → `supply`)
pub fn status(s: &Shared) -> serde_json::Value {
    let b = BOOK.lock().unwrap();
    let mut orders: Vec<_> = b.orders.iter().map(|(n, o)| serde_json::json!({ "by": n, "item": ware(o.obj).map(|x| x.name).unwrap_or("?"), "ready": b.ready.contains(n) })).collect();
    orders.sort_by(|a, b| a["by"].as_str().cmp(&b["by"].as_str()));
    let held: Vec<_> = buyer(s).and_then(|n| s.live.get(&n).map(|l| LADDER.iter().filter_map(|x| { let c: u32 = l.inv.iter().filter(|(o, _)| *o == x.obj).map(|(_, n)| *n).sum(); (c > 0).then(|| serde_json::json!({ "item": x.name, "n": c })) }).collect())).unwrap_or_default();
    let deliver = b.deliver.as_ref().map(|d| serde_json::json!({ "to": d.to, "item": ware(d.obj).map(|x| x.name), "for_s": d.since.elapsed().as_secs() }));
    serde_json::json!({ "buyer": buyer(s), "orders": orders, "held": held, "given": b.given, "deliver": deliver, "skip": b.skip.keys().collect::<Vec<_>>(),
        "sold_out": b.sold_out.iter().filter(|(_, t)| Instant::now() < **t).map(|(o, t)| serde_json::json!({ "item": ware(*o).map(|x| x.name), "for_s": t.duration_since(Instant::now()).as_secs() })).collect::<Vec<_>>(),
        "desk": crate::desk::status(s, &desk()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_probe_sees_a_held_book() {
        let mut v = vec![]; lock_probe(&mut v);
        assert!(v.iter().any(|(n, h)| n.ends_with("::BOOK") && !h), "free: not held");
        let _g = BOOK.lock().unwrap();
        let mut v = vec![]; lock_probe(&mut v);
        assert!(v.iter().any(|(n, h)| *n == "swarm::supply::BOOK" && *h), "held: {v:?}");
    }

    #[test]
    fn a_quest_weapon_in_hand_stays_there() {
        // Ned Steel, Sheep Herder stage 4: prod wielded, mithril scimitar back in the pack (2026-11-21)
        let mut w = World::default();
        w.worn.slots = vec![None; 14];
        w.worn.slots[3] = Some((crate::quest::sheepherder::PROD, 1));
        w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((1329, 1));
        assert!(wields_quest_weapon(Some("sheepherder"), &w));
        assert!(!wields_quest_weapon(Some("cook"), &w), "another quest: the prod isn't its weapon");
        assert!(!wields_quest_weapon(None, &w));
        w.worn.slots[3] = Some((crate::quest::demon::SILVERLIGHT, 1));
        assert!(wields_quest_weapon(Some("demon"), &w));
        assert!(!wields_quest_weapon(Some("sheepherder"), &w));
        w.worn.slots[3] = Some((1329, 1));
        assert!(!wields_quest_weapon(Some("sheepherder"), &w), "a ladder scimitar: supply manages it");
    }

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
        // fallback: an unarmed mithril order takes steel (or iron) meanwhile; a steel owner only takes mithril
        let o = Order { obj: 1329, owned: None, at: Instant::now() };
        assert_eq!(gives(&o, |x| x == 1325 || x == 1323), Some(1325));
        assert_eq!(gives(&o, |x| x == 1329 || x == 1325), Some(1329));
        let o = Order { obj: 1329, owned: r(1325), at: Instant::now() };
        assert_eq!(gives(&o, |x| x == 1325 || x == 1323), None);
        let o = Order { obj: 1325, owned: r(crate::duel::BRONZE_SWORD), at: Instant::now() };
        assert_eq!(gives(&o, |x| x == 1329), None); // never above the tier (Attack 5-19 can't wield mithril)
        // every ladder ware is a duel weapon (duel.rs wields it)
        assert!(LADDER.iter().all(|x| r(x.obj).is_some()));
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, BOOK);
    crate::held!(v, HOLDING);
}
