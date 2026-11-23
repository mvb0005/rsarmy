//! Supplies (docs/COMBAT.md "Supplies", docs/toolkit/10-group-combat.md phases 1-2; user 2026-11-18: "just get a v1 of
//! this going and we can adjust it with lessons learned"). One armour book for any ware (a weapon and every combat
//! armour slot), one Buyer, one handout desk. Fresh accounts never walk to shops.
//!
//! **The book.** A fighter's think (`fighter_tick`) computes, per combat slot (`gear::COMBAT_SLOTS`), the best wearable its
//! stats allow that we can source now (`gear::best_for`: smithable from the bars the Smiths can get, or a shop) and, if
//! that beats everything it carries, wears or banks, orders it. The order says how it is filled:
//! - **Smith route** (armour; any ware a Smith can make): a Smith claims it (`make_next`: the oldest order it can make
//!   from the bars it holds or banks) and hands the product to the Buyer at the `supply_in` desk (`desk::Flow::ToOwner`).
//! - **Shop route** (a ware only a shop supplies, like Zeke's mithril scimitar): the Buyer buys it (content `owned_shop`
//!   npcs and their stock from gear.json), with a lower ware that is still an upgrade standing in while it is sold out.
//! - **The Buyer** (`Job::Buyer`, control `"buyer": "<name>"`, like the mule) holds both, and runs the handout desk
//!   (`supply_out`, `desk::Flow::ToPartner`) at the Al Kharid bank. Its coins come from the treasury (`fleet::want_coins`).
//! - **Delivery** (user 2026-11-18, "Buyer delivers"): Steels quest almost all the time, and their 5-minute rests kept
//!   ending before a walk to Al Kharid did. So the Buyer walks to an orderer whose wares it holds and trades them there.
//!   The orderer pauses only for the trade: an interruptible step (travel, walk, wait) is dropped, and a dialogue, bank or
//!   shop step finishes first. The quester re-plans from its stage and inventory afterwards.
//! - **Equip on receipt**, every slot: a worn slot is replaced by something better only outside a quest (a quest wears its
//!   own gasmask, gown, prod); a quest in progress gets only empty slots filled.
//!
//! Shop facts (content `shop.rs2`, engine `World.ts` restock): a shop restocks one item per `stockrate` ticks while below
//! base stock (Zeke: bronze 5 per 100 ticks, iron 3/200, steel 2/600, mithril 1/4000, one every 40 min). An empty shop
//! slot is skipped for its restock time after a buy that came up short.
//!
//! State: the book is a module static, refreshed by every orderer's think and expiring after `STALE`. A hot reload
//! loses nothing that isn't re-registered within seconds. The desks live in `Shared.desks`, like every desk.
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

use crate::gear::{self, Gear, Sources, Stats};

/// the handout desk: the Buyer stands east of the Al Kharid bank booths (booths at x 3268, z 3164-3169)
pub const HUB: (i32, i32) = (3270, 3167);
/// the booth beside it (pack/loc.pack 2213 bankbooth, m51_49.jm2)
pub const BOOTH: (u16, i32, i32) = (crate::ids::LOC_BANK_BOOTH, 3268, 3167);
pub fn desk() -> DeskSpec {
    DeskSpec { level: 0, name: "supply_out", flow: Flow::ToPartner, at: HUB, radius: 10, timeout: Duration::from_secs(12), requeue: Requeue::Always }
}
/// the Smiths' hand-in: the Buyer at the hub takes the book wares a Smith made
pub fn supply_in_desk() -> DeskSpec {
    DeskSpec { level: 0, name: "supply_in", flow: Flow::ToOwner, at: HUB, radius: 10, timeout: Duration::from_secs(12), requeue: Requeue::IfHolding }
}
/// an order not refreshed for this long is dropped (its orderer went questing, logged out, or got the item elsewhere)
/// (30 min: a Steel orders during a 5-minute rest between quests and collects at a later one; 2 min dropped every order
/// before the Buyer was back, 2026-11-18)
const STALE: Duration = Duration::from_secs(30 * 60);
/// coins the Buyer asks the treasury for: the base cost times this, per item (the shop's price rises as its stock
/// drains, up to 5.1x cost with default shop params); doubled for a ware after a "not enough coins" refusal
const COIN_FACTOR: u32 = 2;

/// how an order is filled: a Smith makes it from bars, or the Buyer buys it
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Route { Smith, Shop }
/// an order: the ware wanted in a slot (the best the orderer can wear that we can source), the score of the best piece
/// it owns there, when it was first placed and last refreshed, and the stats it was computed from
#[derive(Clone)]
struct Order { slot: &'static str, obj: u16, route: Route, owned: i32, stats: Stats, placed: Instant, at: Instant }
fn score_of(o: u16) -> i32 { gear::get(o).map(gear::score).unwrap_or(0) }
fn name_of(o: u16) -> &'static str { gear::get(o).map(|g| g.name.as_str()).unwrap_or("?") }
/// The ware (of those `has`) that satisfies an order, best first: wearable now, in the slot, better than what the orderer
/// owns, no better than its target. With the target sold out (mithril: one per 40 min) a lower one that's still an upgrade
/// goes out instead (the unarmed Cy Steel waited on mithril behind 9 others, 2026-11-18); the orderer keeps its order.
fn acceptable(o: &Order, has: &dyn Fn(u16) -> bool) -> Option<u16> {
    let top = score_of(o.obj);
    gear::ranked(&o.stats, o.slot, &|g| has(g.obj) && gear::score(g) > o.owned && gear::score(g) <= top).first().map(|g| g.obj)
}
/// what the Buyer hands this orderer from what it holds: one ware per open order
fn gives(orders: &[Order], has: &dyn Fn(u16) -> bool) -> Vec<u16> {
    let mut v: Vec<u16> = orders.iter().filter_map(|o| acceptable(o, has)).collect(); v.dedup(); v
}
/// the wares a shop sells that would fill a Shop-route order, best first (the Buyer's shopping list for it)
fn shop_options(o: &Order) -> Vec<&'static Gear> {
    let top = score_of(o.obj);
    gear::ranked(&o.stats, o.slot, &|g| !g.shops.is_empty() && weapon_ok(g) && gear::score(g) > o.owned && gear::score(g) <= top)
}
/// a right-hand weapon the combat style code knows how to fight with (duel::WEAPONS); every other slot is free
fn weapon_ok(g: &Gear) -> bool { g.slot != "righthand" || crate::duel::WEAPONS.contains(&g.obj) }
/// the shop to buy `g` at: the one nearest the hub
fn shop_of(g: &'static Gear) -> Option<&'static gear::Shop> { g.shops.iter().min_by_key(|s| (s.at[0] - HUB.0).abs().max((s.at[1] - HUB.1).abs())) }
/// a Smith's claim on the book: `n` of `obj` to make (and hand to the Buyer), from `since`
#[derive(Clone, Debug)]
struct Claim { obj: u16, n: u32, made: u32, since: Instant }
/// a claim not completed within this is dropped (its Smith went off or the Buyer never came)
const CLAIM_MAX: Duration = Duration::from_secs(25 * 60);
/// most pieces one Smith claims at a time (it carries them to the hub)
const CLAIM_CAP: u32 = 6;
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
    orders: HashMap<String, Vec<Order>>,
    /// Smiths' claims on Smith-route orders
    claims: HashMap<String, Claim>,
    /// when each orderer's orders were last recomputed (the think runs every tick; the answer changes by the minute)
    calc: HashMap<String, Instant>,
    /// what the Buyer holds, by obj (its think refreshes it; the Smiths' claims count it as covered)
    buyer_inv: HashMap<u16, u32>,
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

/// a combat piece the book trades in (the Buyer holds these; everything else is junk to it)
fn is_book_ware(o: u16) -> bool { gear::get(o).is_some_and(|g| gear::COMBAT_SLOTS.contains(&g.slot.as_str())) }
/// the Buyer (resolved from the roster each think)
pub fn buyer(s: &Shared) -> Option<String> { s.roster.iter().find(|m| m.job == Job::Buyer && !m.retired).map(|m| m.name.clone()) }

/// The weapons a quest wields itself (off the ladder): supply leaves them in the right hand while that quest runs.
const QUEST_WEAPONS: &[(&str, u16)] = &[("demon", crate::quest::demon::SILVERLIGHT), ("sheepherder", crate::quest::sheepherder::PROD)];

/// The current quest's own weapon is in the right hand (worn slot 3).
fn wields_quest_weapon(quest: Option<&str>, w: &World) -> bool {
    let Some(q) = quest else { return false };
    w.worn.slots.get(3).copied().flatten().is_some_and(|(o, _)| !crate::duel::WEAPONS.contains(&o) && QUEST_WEAPONS.contains(&(q, o)))
}

fn level(w: &World, stat: u8) -> u8 { w.stats.get(&stat).map(|x| crate::duel::base_level(x.0)).unwrap_or(1) }
/// the fighter's levels for gear.json's wear requirements (stat ids: attack 0, defence 1, strength 2, ranged 4, magic 6).
/// Quests are left empty: every gated piece (rune body: Dragon Slayer) also needs a source we don't have yet.
fn stats_of(w: &World) -> Stats { Stats { attack: level(w, 0), defence: level(w, 1), strength: level(w, 2), ranged: level(w, 4), magic: level(w, 6), quests: vec![] } }
/// the best score among the pieces of `slot` we carry, wear or bank (None: nothing; -1 bank not seen is read as nothing)
fn owned_score(w: &World, slot: &str) -> Option<i32> {
    let bank = if w.bank_seen { Some(&w.bank) } else { None };
    w.inv.slots.iter().flatten().chain(w.worn.slots.iter().flatten()).chain(bank.into_iter().flat_map(|b| b.slots.iter().flatten()))
        .filter_map(|(o, _)| gear::get(*o).filter(|g| g.slot == slot && !g.also.iter().any(|a| a == "lefthand")).map(gear::score)).max()
}
/// worn slot of a wearpos
fn worn_at(w: &World, slot: &str) -> Option<u16> { gear::worn_index(slot).and_then(|i| w.worn.slots.get(i).copied().flatten()).map(|(o, _)| o) }

/// what the Smiths can make bars of now, as the book's sources (fleet::smith_capacity); the shops the Buyer visits
fn book_sources(s: &Shared) -> Sources {
    let (bars, smithing) = crate::fleet::smith_capacity(s);
    Sources { bars, smithing, shops: true, weapons: crate::duel::WEAPONS.to_vec() }
}
/// The order for one slot: the best wearable we can source that beats what is owned, and how it is filled. Armour comes from
/// the Smiths whenever any smithable piece exists (they make it from bars we hold; the shops stock a few per hour); a weapon
/// from whichever source gives the higher score (Zeke's mithril scimitar beats an iron one the Smiths could make).
fn order_for(stats: &Stats, slot: &'static str, owned: Option<i32>, src: &Sources) -> Option<(u16, Route)> {
    let smith = gear::best_for(stats, slot, &Sources { shops: false, ..src.clone() });
    let shop = gear::best_for(stats, slot, &Sources { bars: vec![], shops: true, ..src.clone() });
    let pick = match (smith, shop) {
        (Some(a), Some(b)) if slot == "righthand" && gear::score(b) > gear::score(a) => (b, Route::Shop),
        (Some(a), _) => (a, Route::Smith),
        (None, Some(b)) => (b, Route::Shop),
        (None, None) => return None,
    };
    (gear::score(pick.0) > owned.unwrap_or(0)).then_some((pick.0.obj, pick.1))
}

/// the Buyer is handing us our order right now (the session skips our combat tick)
pub fn picking(name: &str) -> bool { HOLDING.lock().unwrap().contains_key(name) }
/// the delivery desk: wherever the Buyer stands
fn desk_at(at: (i32, i32)) -> DeskSpec { DeskSpec { at, radius: SERVE + 3, ..desk() } }
/// a step we may drop for the trade (the quester re-plans from stage and inventory); dialogues, banks, shops finish first
pub(crate) fn interruptible(exec: &Exec) -> bool { !exec.busy() || ["travel", "walk", "wait"].iter().any(|p| exec.label().starts_with(p)) }

/// Equip on receipt, every combat slot: a piece we carry that beats what that slot holds. The right hand follows the
/// quest rules (a quest's own weapon stays); another slot is replaced outside a quest (a quest in progress gets only its
/// empty slots filled: it wears its own gasmask, gown and helm, and undoing that is the loop "Wear planned 13 times").
/// Returns the (obj, inventory slot) to wear.
fn equip_pick(w: &World, stats: &Stats, on_quest: bool, quest_weapon: bool) -> Option<(u16, usize)> {
    for slot in gear::COMBAT_SLOTS {
        if slot == "righthand" && quest_weapon { continue; }
        let worn = worn_at(w, slot);
        if on_quest && worn.is_some() && slot != "righthand" { continue; }
        let worn_score = worn.and_then(gear::get).filter(|g| g.slot == slot).map(gear::score).unwrap_or(0);
        let best = w.inv.slots.iter().enumerate().filter_map(|(i, x)| { let (o, _) = (*x)?; Some((i, gear::get(o)?)) })
            .filter(|(_, g)| g.slot == slot && !g.also.iter().any(|a| a == "lefthand") && stats.can_wear(g) && weapon_ok(g) && gear::score(g) > worn_score)
            .max_by_key(|(_, g)| gear::score(g));
        if let Some((i, g)) = best { return Some((g.obj, i)); }
    }
    None
}

/// The orderer's think (session loop, every Steel): keep its orders on the book (placed in combat mode; a questing Steel
/// only keeps what it has), take a delivery, and wear what it holds.
pub fn fighter_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, questing: bool) {
    let trading = crate::army::in_trade(w);
    // stats not in yet (just logged in): everything reads level 1, and Tam and Ula ordered iron scimitars at "Attack 1"
    // between their real mithril orders (2026-11-18)
    if w.stats.get(&3).is_none_or(|x| x.0 == 0) { return; } // hitpoints xp: 1,154 from the start, 0 = not sent yet
    let stats = stats_of(w);
    // a questing Steel wielding a weapon off the ladder wields it for the quest (Silverlight for Delrith): leave it. The
    // ladder doesn't rank Silverlight, so "beats what we wear" swapped the scimitar straight back and the quest planned
    // its Wear again: "loop: Wear 2402 planned 13 times" for Ada, Wyn, Zed, Ivo (2026-11-19). Right hand = worn slot 3.
    // Sheep Herder's prod too: "loop: Wear { obj: 278 } planned 13 times", Ned Steel, stage 4 (2026-11-21)
    let quest_weapon = questing && wields_quest_weapon(crate::quest::role::current(name), w);
    // Waterfall takes weapons off for Glarial's tomb and Baxtorian's dungeon: re-wielding the best scimitar undid the
    // quest's Unwield ("loop: Unwield 1329 planned 13 times", Sol Steel, who then died in the dungeon, 2026-11-19)
    // only while the quest's step is that Unwield: after the tomb the scimitar comes back on for the fire giants
    let quest_weapon = quest_weapon || (questing && crate::quest::role::unwielding(name, w));
    if !trading && !exec.in_dialog() {
        if let Some((o, slot)) = equip_pick(w, &stats, questing || crate::quest::role::current(name).is_some(), quest_weapon) {
            if WIELD.lock().unwrap().get(name).is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                out.wield_slot(o, slot); WIELD.lock().unwrap().insert(name.to_string(), Instant::now());
            }
        }
    }
    let (buyer, bheld, bpos, src) = {
        let s = sh.lock().unwrap();
        let b = buyer(&s);
        let l = b.as_ref().and_then(|b| s.live.get(b)).filter(|l| l.online);
        let held: Vec<u16> = l.map(|l| l.inv.iter().filter(|(_, n)| *n > 0).map(|(o, _)| *o).collect()).unwrap_or_default();
        (b, held, l.and_then(|l| l.pos), book_sources(&s))
    };
    // the orders: recomputed every few seconds (what we own and what the Smiths can make change by the minute)
    let now = Instant::now();
    let due = BOOK.lock().unwrap().calc.get(name).is_none_or(|t| now.duration_since(*t) > Duration::from_secs(4));
    if due {
        let mut want: Vec<Order> = vec![];
        for slot in gear::COMBAT_SLOTS {
            let owned = owned_score(w, slot);
            if let Some((obj, route)) = order_for(&stats, slot, owned, &src) {
                want.push(Order { slot, obj, route, owned: owned.unwrap_or(0), stats: stats.clone(), placed: now, at: now });
            }
        }
        let mut b = BOOK.lock().unwrap();
        b.calc.insert(name.to_string(), now);
        let had = b.orders.remove(name).unwrap_or_default();
        // a questing Steel keeps its orders (refreshing them) but places none, unless it knows its bank
        if had.is_empty() && questing && !w.bank_seen { want.clear(); }
        let mut log = vec![];
        for o in want.iter_mut() {
            match had.iter().find(|h| h.slot == o.slot && h.obj == o.obj) {
                Some(h) => o.placed = h.placed,
                None => log.push(format!("{name}: SUPPLY order: {} ({}, Attack {} Defence {}; {})", name_of(o.obj), o.slot, stats.attack, stats.defence, if o.route == Route::Smith { "a Smith makes it" } else { "the Buyer buys it" })),
            }
        }
        for h in had.iter().filter(|h| !want.iter().any(|o| o.slot == h.slot)) {
            log.push(format!("{name}: SUPPLY order filled: {} ({})", name_of(h.obj), h.slot));
            b.given += 1;
        }
        if want.is_empty() { b.ready.remove(name); } else { b.orders.insert(name.to_string(), want); }
        b.log.extend(log);
    }
    // what the Buyer can hand us now (in the trade window our items have left the Buyer's inventory (Live): read the window
    // then, or we stop accepting and the window sits until the 20 s watchdog (Bo, Ivo, Ada, Ula, 2026-11-19))
    let room = w.free_slots();
    let (give, orders) = {
        let mut b = BOOK.lock().unwrap();
        let Some(orders) = b.orders.get(name).cloned() else { return };
        let mut give = gives(&orders, &|obj| bheld.contains(&obj) || (trading && w.trade_other.count(obj) > 0));
        give.truncate(room.max(if trading { 28 } else { 0 }));
        if !give.is_empty() && (room >= 1 || trading) { b.ready.insert(name.to_string()); } else { b.ready.remove(name); }
        (give, orders)
    };
    stuck_note(name, w, sh, || format!("orderer: give {give:?}, room {room}, buyer holds {bheld:?}, orders {}, exec {}", orders.len(), exec.describe()));
    // the delivery: the Buyer stands within NEAR (same floor), its turn is ours
    let Some(buyer) = buyer else { return };
    let close = bpos.zip(w.pos()).is_some_and(|((bx, bz, bl), (x0, z0, l0))| bl == l0 && (bx - x0).abs().max((bz - z0).abs()) <= NEAR);
    if give.is_empty() { return; }
    if !((room >= 1) && close && hold_for_pickup(name, w)) && !trading { return; }
    let Some((bx, bz, _)) = bpos else { return };
    // never within 3 s of a trade window (the gap between its two screens reads as "not trading")
    let near_window = trading || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    if !near_window && exec.busy() {
        if !interruptible(exec) { return; } // a dialogue, bank or shop step finishes first
        exec.set(vec![]); // (no close_modal: it closed trade windows as they opened)
        ev(format!("{name}: SUPPLY pausing ({}) for the Buyer's delivery", if questing { "quest" } else { "combat" }));
    }
    reached(name);
    crate::desk::partner_tick(name, &buyer, &desk_at((bx, bz)), &give.iter().map(|o| (*o, 1)).collect(), w, out, sh, ctl);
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

/// what the desks hand or take: at `supply_out` the wares the Buyer holds for this orderer; at `supply_in` what a Smith made
fn load_for(s: &Shared, spec: &DeskSpec, partner: &str) -> Option<Load> {
    if spec.name == "supply_in" {
        // (the claim alone: once the Smith's offer is in the window the wares have left its Live inventory, and a load that
        // needs them there closed every open window as "no line of ours holds"; the desk checks the pack at the pick)
        let c = BOOK.lock().unwrap().claims.get(partner).cloned()?;
        return Some(vec![(c.obj, 0)]);
    }
    let l = s.live.get(&buyer(s)?)?;
    let has = |obj: u16| l.inv.iter().any(|(o, n)| *o == obj && *n > 0);
    let objs = BOOK.lock().unwrap().orders.get(partner).map(|o| gives(o, &has))?;
    (!objs.is_empty()).then(|| objs.into_iter().map(|o| (o, 1)).collect())
}

// ---------------------------------------------------------------- the Smiths' side of the book
/// A Smith's next job from the book: `left` more of `gear` to make, `held` already made (in its pack)
pub struct Make { pub gear: &'static Gear, pub left: u32, pub held: u32 }
/// The Smith's book job: the claim it holds, else a new one: the oldest Smith-route order whose ware it can make from the
/// bars it holds or banks (`bars(obj)`), minus what the Buyer holds and other Smiths have claimed. It claims every open
/// order for that ware (up to CLAIM_CAP and its bars). `held(obj)` counts its pack. None: nothing for the book (xp items).
/// A claim whose products were all handed over is closed here (the pack no longer holds them).
pub fn make_next(smith: &str, level: u8, held: &dyn Fn(u16) -> u32, bars: &dyn Fn(u16) -> u32) -> Option<Make> {
    let mut b = BOOK.lock().unwrap();
    b.claims.retain(|_, c| c.since.elapsed() < CLAIM_MAX);
    if let Some(c) = b.claims.get_mut(smith) {
        let h = held(c.obj);
        c.made = c.made.max(h);
        if h == 0 && c.made > 0 { b.claims.remove(smith); }
        else if let Some(g) = gear::get(c.obj) {
            let sm = g.smith.as_ref()?;
            let can = sm.bar.map(|bar| bars(bar) / sm.bars.max(1)).unwrap_or(0);
            let left = c.n.saturating_sub(h).min(can);
            if left == 0 { c.n = h; if h == 0 { b.claims.remove(smith); return None; } }
            return Some(Make { gear: g, left, held: h });
        }
    }
    let now = Instant::now();
    let mut open: Vec<(Instant, u16)> = vec![];
    for o in b.orders.values().flatten().filter(|o| o.route == Route::Smith && now.duration_since(o.at) < STALE) { open.push((o.placed, o.obj)); }
    open.sort();
    for (_, obj) in open {
        let Some(g) = gear::get(obj) else { continue };
        let Some(sm) = g.smith.as_ref().filter(|sm| sm.level <= level && sm.col > 0) else { continue };
        let per = sm.bars.max(1);
        let can = sm.bar.map(|bar| bars(bar) / per).unwrap_or(0);
        if can == 0 { continue; }
        let demand = b.orders.values().flatten().filter(|o| o.route == Route::Smith && o.obj == obj && now.duration_since(o.at) < STALE).count() as u32;
        let covered = b.buyer_inv.get(&obj).copied().unwrap_or(0) + b.claims.values().filter(|c| c.obj == obj).map(|c| c.n).sum::<u32>();
        if demand <= covered { continue; }
        // (wares already in the pack, from before a reload, count toward the claim)
        let h = held(obj);
        let n = (demand - covered).min(CLAIM_CAP).min(can + h).max(h);
        b.claims.insert(smith.to_string(), Claim { obj, n, made: h, since: now });
        b.log.push(format!("{smith}: SUPPLY smith claims {n} {} for the book ({demand} ordered, {covered} covered, {} bars each)", g.name, per));
        return Some(Make { gear: g, left: n - h, held: h });
    }
    None
}
/// The Smith's claimed ware (the anvil menu click reads its position)
pub fn making(smith: &str) -> Option<&'static Gear> { BOOK.lock().unwrap().claims.get(smith).and_then(|c| gear::get(c.obj)) }
/// What a Smith offers at `supply_in`: its claimed ware, when its pack (or its open offer) holds one
pub fn smith_offer(smith: &str, w: &World) -> Load {
    BOOK.lock().unwrap().claims.get(smith).filter(|c| w.inv.count(c.obj) + w.trade_mine.count(c.obj) > 0).map(|c| vec![(c.obj, 0)]).unwrap_or_default()
}

/// The Buyer's think (session loop): serve the desk when anyone's in line, else plan the next buy.
/// tripwire: the Buyer's ladder wares (inventory + its trade offer) and the desk's completed trades at the last think
static TRIP_WIRE: Mutex<Option<(u32, u64)>> = Mutex::new(None);
fn tripwire(name: &str, w: &World, exec: &Exec, sh: &Arc<Mutex<Shared>>) {
    // (not around a trade window: an offered item shows in both inventory and offer for a frame, a false alarm)
    if crate::army::in_trade(w) { *TRIP_WIRE.lock().unwrap() = None; return; }
    let held: u32 = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).map(|(_, n)| *n).sum();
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

/// diagnostics: the hand-in desk has a line but no one is picked (every 20 s): why the pick would skip each one
fn hub_note(name: &str, w: &World, sh: &Arc<Mutex<Shared>>, trading: bool) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let (q, cur, why) = {
        let s = sh.lock().unwrap();
        let Some(d) = s.desks.get("supply_in") else { return };
        if d.queue.is_empty() || d.current.is_some() { return; }
        let spec = supply_in_desk();
        let why: Vec<String> = d.queue.iter().map(|n| { let l = s.live.get(n); format!("{n}: load {:?}, holds {:?}, near {:?}", load_for(&s, &spec, n), l.map(|l| l.inv.iter().filter(|(_, c)| *c > 0).count()), l.map(|l| l.pos)) }).collect();
        (d.queue.len(), d.current.clone(), why)
    };
    let mut last = LAST.lock().unwrap();
    if last.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) { return; }
    *last = Some(Instant::now());
    ev(format!("{name}: SUPPLY hub line {q}, current {cur:?}, trading {trading}, in_trade {}: {}", crate::army::in_trade(w), why.join("; ")));
}

pub fn buyer_tick(name: &str, m: &Member, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, coin: &mut DeskCtl) {
    // travel within web walking's danger caps: the RC army's "fast" mode (session default for non-fleet jobs) ignores
    // them, and Flint died 4 times chasing Steels (Catherby, 2847,3476), dropping two mithril scimitars and ~30k coins
    exec.fast = false;
    tripwire(name, w, exec, sh);
    { let mut b = BOOK.lock().unwrap(); b.buyer_inv = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).fold(HashMap::new(), |mut m, (o, n)| { *m.entry(*o).or_default() += *n; m }); }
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
        let ok = b.deliver.as_ref().is_some_and(|d| b.orders.get(&d.to).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) + w.trade_mine.count(obj) > 0).is_empty()));
        if !ok && !trading { b.deliver = None; }
        b.deliver.clone()
    };
    // our supply trade under way (the desk saw its window lately): the desk runs it to the end, delivery or not
    if trading && ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        if let Some((x, z, _)) = w.pos() {
            BUYER_NEAR_MS.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
            reached(name);
            crate::desk::owner_tick(name, &[&desk_at((x, z)), &supply_in_desk()], w, out, sh, ctl, &load_for);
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
                    crate::desk::owner_tick(name, &[&desk_at((x, z)), &supply_in_desk()], w, out, sh, ctl, &load_for);
                    return;
                }
            }
            // the orderer walked on: re-aim the trip (a travel's goal is fixed when it starts)
            Some((tx, tz, _)) if exec.busy() && !trading && exec.label().starts_with("travel") && (tx - d.goal.0).abs().max((tz - d.goal.1).abs()) > 10 => { exec.set(vec![]); }
            _ => {}
        }
    }
    // idle at the hub: the Smiths' hand-in desk (the book wares they made)
    // (also while a window is open: the first frame of a Smith's trade has no `seen` yet, and waiting for one stalled it)
    if !exec.busy() && w.region() == Region::Surface && w.dist(HUB.0, HUB.1) <= 3 {
        crate::desk::owner_tick(name, &[&supply_in_desk()], w, out, sh, ctl, &load_for);
        hub_note(name, w, sh, trading);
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
        b.orders.retain(|_, v| { v.retain(|o| now.duration_since(o.at) < STALE); !v.is_empty() });
        let live: HashSet<String> = b.orders.keys().cloned().collect();
        b.ready.retain(|n| live.contains(n));
        // the last shop visit came up short: that ware is sold out until its restock
        if let Some((obj, before, target, at, seq)) = b.trip.take() {
            let have = w.inv.count(obj);
            if have < target && now.duration_since(at) < Duration::from_secs(600) {
                if let Some(x) = gear::get(obj) {
                    let wait = Duration::from_millis(shop_of(x).map(|s| s.restock).unwrap_or(0) as u64 * 600);
                    b.sold_out.insert(obj, now + wait);
                    let l = format!("{}: SUPPLY {} short at the shop ({} → {have}, wanted {target}); next try in {} s", m.name, x.name, before, wait.as_secs());
                    b.log.push(l);
                }
                if w.msg_since(seq, "You don't have enough coins") { b.dear.insert(obj); }
            }
        }
        // each Shop-route order is covered by a ware we hold (best first), else it needs the best ware in stock that satisfies it
        // (Smith-route orders are the Smiths': their wares come in at the supply_in desk)
        let open = |obj: u16| b.sold_out.get(&obj).is_none_or(|t| now >= *t);
        let mut have: HashMap<u16, u32> = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).fold(HashMap::new(), |mut m, (o, n)| { *m.entry(*o).or_default() += *n; m });
        let mut per: HashMap<u16, u32> = HashMap::new();
        let mut names: Vec<&String> = b.orders.keys().collect(); names.sort();
        for n in names {
            for o in &b.orders[n] {
                if let Some(x) = acceptable(o, &|obj| have.get(&obj).is_some_and(|c| *c > 0)) { *have.get_mut(&x).unwrap() -= 1; continue; }
                if o.route != Route::Shop { continue; }
                if let Some(x) = shop_options(o).into_iter().find(|x| open(x.obj)) { *per.entry(x.obj).or_default() += 1; }
            }
        }
        let mut need: Vec<(&'static Gear, u32)> = per.iter().filter_map(|(o, n)| gear::get(*o).map(|g| (g, *n))).collect();
        need.sort_by_key(|(g, _)| (g.cost, g.obj));
        // serve before shopping: someone whose wares we hold is on the way (Flint left for Zeke's as Sol arrived)
        let coming = b.ready.iter().any(|n| b.orders.get(n).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) > 0).is_empty()));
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
    // room first: bank everything but coins and the book's wares at the Al Kharid bank (a Buyer drafted from the
    // RC miners arrives with a pickaxe and essence)
    let junk: Vec<u16> = { let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| *o != COINS && !is_book_ware(*o)).collect(); v.sort(); v.dedup(); v };
    if !junk.is_empty() && w.free_slots() < 8 {
        if w.region() != Region::Surface || w.dist(HUB.0, HUB.1) > 3 { return Some(vec![Action::Travel(Goal::near(0, HUB.0, HUB.1, 2))]); }
        return Some(vec![Action::BankOps { booth: BOOTH, ops: junk.into_iter().map(crate::exec::BankOp::DepositAll).collect(), timeout: 45 }]);
    }
    // the inventory: one slot per ware, and the coin stack
    // and no more than the shop's base stock per trip (coins for 17 mithril scimitars when Zeke holds 1, 2026-11-18)
    let Some(shop) = shop_of(x) else { return Some(vec![]) };
    let n = n.min(w.free_slots().saturating_sub(1) as u32).min(shop.stock);
    if n == 0 { return Some(vec![]); }
    let factor = if trip.contains(&x.obj) { COIN_FACTOR * 3 } else { COIN_FACTOR };
    let budget = x.cost * factor * n + 50;
    if w.inv.count(COINS) < budget {
        // None: the treasury can't pay now (or we gave up waiting there lately): stand at the desk
        return crate::fleet::want_coins(m, w, rt, sh, budget).or(Some(vec![]));
    }
    sh.lock().unwrap().fleet.coin_need.remove(&m.name);
    if w.region() != Region::Surface || w.dist(shop.at[0], shop.at[1]) > 4 { return Some(vec![Action::Travel(Goal::near(0, shop.at[0], shop.at[1], 3))]); }
    let target = w.inv.count(x.obj) + n;
    BOOK.lock().unwrap().trip = Some((x.obj, w.inv.count(x.obj), target, Instant::now(), w.msg_seq));
    ev(format!("{}: SUPPLY buying {n} {} at the shop at {},{} (holding {} coins)", m.name, x.name, shop.at[0], shop.at[1], w.inv.count(COINS)));
    Some(vec![Action::Shop { npc: shop.npc, sell: vec![], buy: Some((x.obj, shop.slot)), until: Cond::AtLeast(x.obj, target), timeout: 25 }])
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
        let ok = b.ready.contains(&d.to) && b.orders.get(&d.to).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) > 0).is_empty());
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
            .filter_map(|n| { let o = b.orders.get(n)?; let p = live.get(n)?; let g = *gives(o, &|obj| w.inv.count(obj) > 0).first()?; (p.2 == 0 && p.1 < 6400).then(|| ((p.0 - me.0).abs().max((p.1 - me.1).abs()), n.clone(), g)) })
            .collect();
        cands.sort();
        let (_, to, obj) = cands.into_iter().next()?;
        let p = live.get(&to)?;
        b.log.push(format!("{}: SUPPLY delivering {} to {to} at {},{} ({} tiles)", m.name, name_of(obj), p.0, p.1, (p.0 - me.0).abs().max((p.1 - me.1).abs())));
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
    let mut orders: Vec<_> = b.orders.iter().flat_map(|(n, v)| v.iter().map(move |o| (n, o))).map(|(n, o)| serde_json::json!({ "by": n, "slot": o.slot, "item": name_of(o.obj), "route": format!("{:?}", o.route), "age_s": o.placed.elapsed().as_secs(), "ready": b.ready.contains(n) })).collect();
    orders.sort_by(|a, b| (a["by"].as_str(), a["slot"].as_str()).cmp(&(b["by"].as_str(), b["slot"].as_str())));
    let held: Vec<_> = buyer(s).and_then(|n| s.live.get(&n).map(|l| l.inv.iter().filter(|(o, n)| *n > 0 && is_book_ware(*o)).map(|(o, n)| serde_json::json!({ "item": name_of(*o), "n": n })).collect())).unwrap_or_default();
    let deliver = b.deliver.as_ref().map(|d| serde_json::json!({ "to": d.to, "item": name_of(d.obj), "for_s": d.since.elapsed().as_secs() }));
    let claims: Vec<_> = b.claims.iter().map(|(n, c)| serde_json::json!({ "smith": n, "item": name_of(c.obj), "n": c.n, "made": c.made, "for_s": c.since.elapsed().as_secs() })).collect();
    serde_json::json!({ "buyer": buyer(s), "orders": orders, "claims": claims, "held": held, "given": b.given, "deliver": deliver, "skip": b.skip.keys().collect::<Vec<_>>(),
        "sold_out": b.sold_out.iter().filter(|(_, t)| Instant::now() < **t).map(|(o, t)| serde_json::json!({ "item": name_of(*o), "for_s": t.duration_since(Instant::now()).as_secs() })).collect::<Vec<_>>(),
        "desk": crate::desk::status(s, &desk()), "desk_in": crate::desk::status(s, &supply_in_desk()) })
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

    const IRON_BAR: u16 = 2351;
    fn iron_only() -> Sources { Sources { bars: vec![IRON_BAR], smithing: 70, shops: true, weapons: crate::duel::WEAPONS.to_vec() } }
    fn stats(att: u8, def: u8) -> Stats { Stats { attack: att, strength: att, defence: def, ranged: 1, magic: 1, quests: vec![] } }
    fn order(obj: u16, route: Route, owned: i32, st: &Stats) -> Order { Order { slot: gear::get(obj).map(|g| if g.slot == "righthand" { "righthand" } else { "torso" }).unwrap(), obj, route, owned, stats: st.clone(), placed: Instant::now(), at: Instant::now() } }

    #[test]
    fn armour_comes_from_the_smiths_the_weapon_from_the_better_source() {
        let st = stats(40, 30);
        // iron bars only: iron armour from a Smith in every armour slot; the weapon is Zeke's mithril scimitar (shop beats iron)
        for slot in ["hat", "torso", "legs", "lefthand"] {
            let (obj, route) = order_for(&st, slot, None, &iron_only()).unwrap_or_else(|| panic!("{slot}"));
            assert_eq!(route, Route::Smith, "{slot}: {}", name_of(obj));
            assert!(name_of(obj).starts_with("Iron"), "{slot}: {}", name_of(obj));
        }
        let (obj, route) = order_for(&st, "righthand", None, &iron_only()).unwrap();
        assert_eq!((obj, route), (1329, Route::Shop));
        // unarmed Attack 1: the shop's best is iron/bronze; owning it already: no order
        assert_eq!(order_for(&stats(1, 1), "righthand", None, &iron_only()).map(|x| x.0), Some(1323));
        assert!(order_for(&stats(1, 1), "righthand", Some(gear::score(gear::get(1323).unwrap())), &iron_only()).is_none());
        // holding an iron body: nothing better from iron bars
        let iron_body = gear::all().find(|g| g.key == "iron_platebody").unwrap();
        assert!(order_for(&st, "torso", Some(gear::score(iron_body)), &iron_only()).is_none());
    }

    #[test]
    fn a_sold_out_tier_is_filled_by_a_lower_upgrade() {
        let st = stats(23, 1);
        // an unarmed mithril order takes steel (or iron) meanwhile; a steel owner only takes mithril
        let o = order(1329, Route::Shop, 0, &st);
        assert_eq!(acceptable(&o, &|x| x == 1325 || x == 1323), Some(1325));
        assert_eq!(acceptable(&o, &|x| x == 1329 || x == 1325), Some(1329));
        let o = order(1329, Route::Shop, gear::score(gear::get(1325).unwrap()), &st);
        assert_eq!(acceptable(&o, &|x| x == 1325 || x == 1323), None);
        // never above the wearer's tier: Attack 5-19 can't wield mithril
        let o = order(1325, Route::Shop, 0, &stats(5, 1));
        assert_eq!(acceptable(&o, &|x| x == 1329), None);
        // every weapon the shop route may buy is one duel.rs fights with
        assert!(gear::all().filter(|g| g.slot == "righthand" && !g.shops.is_empty() && weapon_ok(g)).all(|g| crate::duel::WEAPONS.contains(&g.obj)));
    }

    #[test]
    fn equip_on_receipt_fills_every_slot_but_leaves_a_quest_garment() {
        let st = stats(40, 30);
        let key = |k: &str| gear::all().find(|g| g.key == k).unwrap().obj;
        let mut w = World::default();
        w.worn.slots = vec![None; 14]; w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((key("iron_platebody"), 1)); w.inv.slots[1] = Some((key("iron_full_helm"), 1)); w.inv.slots[2] = Some((key("iron_platelegs"), 1));
        // all slots empty: wear the pieces (right hand first, then hat, body, legs)
        let mut worn = vec![];
        for _ in 0..3 {
            let (o, i) = equip_pick(&w, &st, false, false).expect("a piece to wear");
            worn.push(gear::get(o).unwrap().slot.clone());
            w.worn.slots[gear::worn_index(&gear::get(o).unwrap().slot).unwrap()] = Some((o, 1)); w.inv.slots[i] = None;
        }
        worn.sort(); assert_eq!(worn, ["hat", "legs", "torso"]);
        assert!(equip_pick(&w, &st, false, false).is_none());
        // a quest garment (the gasmask) on the head: kept; a quest in progress never swaps a worn slot; better iron → steel only between quests
        w.worn.slots[0] = Some((crate::quest::sheepherder::PROD, 1));
        w.inv.slots[3] = Some((key("iron_full_helm"), 1));
        assert!(equip_pick(&w, &st, true, false).is_none(), "on a quest: the hat slot holds its garment");
        assert_eq!(equip_pick(&w, &st, false, false).map(|x| x.0), Some(key("iron_full_helm")), "between quests: the helm replaces a foreign hat");
        // the quest's weapon in hand stays
        w.worn.slots[0] = None; w.inv.slots[3] = Some((1329, 1)); w.worn.slots[3] = Some((crate::quest::sheepherder::PROD, 1));
        assert!(equip_pick(&w, &st, true, true).is_none());
    }

    #[test]
    fn a_smith_claims_the_oldest_order_it_can_make() {
        let st = stats(40, 30);
        let body = gear::all().find(|g| g.key == "iron_platebody").unwrap().obj;
        let helm = gear::all().find(|g| g.key == "iron_full_helm").unwrap().obj;
        {
            let mut b = BOOK.lock().unwrap();
            b.orders.clear(); b.claims.clear(); b.buyer_inv.clear();
            let old = Instant::now() - Duration::from_secs(120);
            b.orders.insert("A".into(), vec![Order { placed: old, ..order(body, Route::Smith, 0, &st) }]);
            b.orders.insert("B".into(), vec![order(helm, Route::Smith, 0, &st), Order { slot: "righthand", ..order(1329, Route::Shop, 0, &st) }]);
            b.orders.insert("C".into(), vec![order(body, Route::Smith, 0, &st)]);
        }
        let none = |_: u16| 0u32;
        // not enough bars for a body (5): the helm (2 bars) instead
        let m = make_next("S1", 70, &none, &|b| if b == IRON_BAR { 4 } else { 0 }).expect("a helm");
        assert_eq!((m.gear.obj, m.left), (helm, 1));
        BOOK.lock().unwrap().claims.clear();
        // plenty: the oldest order's ware (the body, for A and C), both claimed
        let m = make_next("S1", 70, &none, &|_| 100).expect("bodies");
        assert_eq!((m.gear.obj, m.left), (body, 2));
        // a second Smith sees both bodies claimed and takes the helm
        let m2 = make_next("S2", 70, &none, &|_| 100).expect("the helm");
        assert_eq!(m2.gear.obj, helm);
        // a Smith too low for the metal gets nothing
        BOOK.lock().unwrap().claims.clear();
        assert!(make_next("S3", 20, &none, &|_| 100).is_none());
        // made both and handed them over (pack empty again): the claim closes
        let _ = make_next("S1", 70, &none, &|_| 100);
        let m = make_next("S1", 70, &|o| if o == body { 2 } else { 0 }, &|_| 100).expect("claim holds");
        assert_eq!((m.left, m.held), (0, 2));
        assert!(make_next("S1", 70, &none, &|_| 0).is_none());
        assert!(BOOK.lock().unwrap().claims.is_empty());
    }
}

/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, BOOK);
    crate::held!(v, HOLDING);
}
