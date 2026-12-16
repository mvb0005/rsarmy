//! Supplies (docs/COMBAT.md "Supplies", docs/toolkit/10-group-combat.md phases 1-2; user 2026-11-18: "just get a v1 of
//! this going and we can adjust it with lessons learned"). One armour book for any ware (a weapon and every combat
//! armour slot), one Buyer, one handout desk. Fresh accounts never walk to shops.
//!
//! **The book.** A fighter's think (`fighter_tick`) computes, per combat slot (`gear::COMBAT_SLOTS`), the best wearable its
//! stats allow that we can source now (`gear::best_for`: smithable from the bars the Smiths can get, or a shop) and, if
//! that beats everything it carries, wears or banks, orders it. The order says how it is filled:
//! - **Smith route** (armour; any ware a Smith can make): a Smith claims it (`make_next`: the oldest order it can make
//!   from the bars it holds or banks) and smiths it at the Varrock west anvils. The Smith never leaves its loop to deliver
//!   (user 2026-11-22: "keep the smiths in place and use couriers instead"): it hands the wares to the armour courier
//!   stationed beside the anvils (`ware_desk`, ToOwner, owner = `station_courier`), and the courier carries them to the
//!   Steels (batching, Varrock/Lumbridge/Falador teleports from its rune kit) with `deliver_plan`/`deliver_serve`.
//!   No courier at the anvils: the Smith keeps smithing and holds the wares.
//! - **Shop route** (a ware only a shop supplies, like Zeke's mithril scimitar): the Buyer buys it (content `owned_shop`
//!   npcs and their stock from gear.json), with a lower ware that is still an upgrade standing in while it is sold out.
//! - **The Buyer** (`Job::Buyer`, control `"buyer": "<name>"`, like the mule) holds both, and runs the handout desk
//!   (`supply_out:<name>`, `desk::Flow::ToPartner`, wherever the deliverer stands). Its coins come from the treasury (`fleet::want_coins`).
//! - **Delivery** (user 2026-11-18, "Buyer delivers"): Steels quest almost all the time, and their 5-minute rests kept
//!   ending before a walk to Al Kharid did. So a deliverer (the Buyer with its shop buys, an armour courier with the Smiths' wares) walks to an
//!   orderer whose wares it holds and trades them there. An orderer in a quest pocket is not delivered to (`deliverable`).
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
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::army::{Job, Member, Routes, Shared};
use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
use crate::exec::{Action, Cond, Exec};
use crate::ids::COINS;
use crate::net::Out;
use crate::webwalk::render::Goal;
use crate::world::{Region, World};

use crate::gear::{self, Gear, Sources, Stats};

/// the Buyer's spot: east of the Al Kharid bank booths (booths at x 3268, z 3164-3169)
pub const HUB: (i32, i32) = (3270, 3167);
/// the booth beside it (pack/loc.pack 2213 bankbooth, m51_49.jm2)
pub const BOOTH: (u16, i32, i32) = (crate::ids::LOC_BANK_BOOTH, 3268, 3167);
/// The handout desk of one deliverer (the Buyer or a Smith), where it stands: each has its own, so deliveries run side by
/// side. The name is interned (a desk's state is keyed by a `&'static str`).
pub fn give_desk(deliverer: &str, at: (i32, i32)) -> DeskSpec {
    static NAMES: LazyLock<Mutex<HashMap<String, &'static str>>> = LazyLock::new(Default::default);
    let name = *NAMES.lock().entry(deliverer.to_string()).or_insert_with(|| Box::leak(format!("supply_out:{deliverer}").into_boxed_str()));
    DeskSpec { level: 0, name, flow: Flow::ToPartner, at, radius: SERVE + 3, timeout: Duration::from_secs(12), requeue: Requeue::Always }
}
/// an order not refreshed for this long is dropped (its orderer went questing, logged out, or got the item elsewhere)
/// (30 min: a Steel orders during a 5-minute rest between quests and collects at a later one; 2 min dropped every order
/// before the Buyer was back, 2026-11-18)
const STALE: Duration = Duration::from_secs(30 * 60);
/// coins the Buyer asks the treasury for: the base cost times this, per item (the shop's price rises as its stock
/// drains, up to 5.1x cost with default shop params); doubled for a ware after a "not enough coins" refusal
const COIN_FACTOR: u32 = 2;

/// how an order is filled: a Smith makes it from bars, the Buyer buys it, or the orderer buys it itself behind the Champions'
/// Guild's quest-point door (`guild_plan`; the Buyer has no quests)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Route { Smith, Shop, Guild }
/// an order: the ware wanted in a slot (the best the orderer can wear that we can source), the score of the best piece
/// it owns there, when it was first placed and last refreshed, and the stats it was computed from
#[derive(Clone)]
struct Order { slot: &'static str, obj: u16, route: Route, owned: i32, stats: Stats, placed: Instant, prog: Instant, at: Instant }
fn mark_key(name: &str, o: &Order) -> String { format!("{name}|{}|{}", o.slot, o.obj) }
fn unix_now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
/// an Instant `then` (unix secs) ago from `now`
fn ago(then: u64, now: Instant) -> Instant { now.checked_sub(Duration::from_secs(unix_now().saturating_sub(then))).unwrap_or(now) }
fn unix_of(t: Instant) -> u64 { unix_now().saturating_sub(t.elapsed().as_secs()) }
const MARK_KEEP: u64 = 1800;
const MARKS_FILE: &str = ".tui/supply-orders.json";
fn load_marks() -> HashMap<String, (u64, u64, u64)> { std::fs::read_to_string(MARKS_FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn save_marks(m: &HashMap<String, (u64, u64, u64)>) { if cfg!(test) { return; } if let Ok(t) = serde_json::to_string(m) { let _ = std::fs::write(MARKS_FILE, t); } }
fn score_of(o: u16) -> i32 { gear::get(o).map(gear::score).unwrap_or(0) }
fn name_of(o: u16) -> &'static str { gear::get(o).map(|g| g.name.as_str()).unwrap_or("?") }
/// The ware (of those `has`) that satisfies an order, best first: wearable now, in the slot, better than what the orderer
/// owns. With the target sold out (mithril: one per 40 min) a lower one that's still an upgrade goes out instead (the
/// unarmed Cy Steel waited on mithril behind 9 others, 2026-11-18); the orderer keeps its order. A better one than the
/// target fills it too: the order is recomputed from the bars on hand, so one the last mithril bars were smithed from
/// drops to steel while the finished mithril piece is still on its way (2026-11-22).
fn acceptable(o: &Order, has: &dyn Fn(u16) -> bool) -> Option<u16> {
    gear::ranked(&o.stats, o.slot, &|g| has(g.obj) && gear::score(g) > o.owned).first().map(|g| g.obj)
}
/// what the Buyer hands this orderer from what it holds: one ware per open order
fn gives(orders: &[Order], has: &dyn Fn(u16) -> bool) -> Vec<u16> {
    let mut v: Vec<u16> = orders.iter().filter_map(|o| acceptable(o, has)).collect(); v.dedup(); v
}
/// the wares a shop sells that would fill a Shop-route order, best first (the Buyer's shopping list for it)
fn shop_options(o: &Order) -> Vec<&'static Gear> {
    let top = score_of(o.obj);
    gear::ranked(&o.stats, o.slot, &|g| g.shops.iter().any(gear::Shop::open) && weapon_ok(g) && gear::score(g) > o.owned && gear::score(g) <= top)
}
/// a right-hand weapon the combat style code knows how to fight with (duel::WEAPONS); every other slot is free
fn weapon_ok(g: &Gear) -> bool { g.slot != "righthand" || crate::duel::WEAPONS.contains(&g.obj) }
/// the shop to buy `g` at: the one nearest the hub (ground floor, ungated: never the Champions' Guild)
fn shop_of(g: &'static Gear) -> Option<&'static gear::Shop> { g.shops.iter().filter(|s| s.open()).min_by_key(|s| (s.at[0] - HUB.0).abs().max((s.at[1] - HUB.1).abs())) }
/// a Smith's claim on the book: `n` of `obj` to make (and deliver), from `since`
#[derive(Clone, Debug)]
struct Claim { obj: u16, n: u32, made: u32, since: Instant }
/// a claim not completed within this is dropped (its Smith went off or no orderer was ever deliverable)
const CLAIM_MAX: Duration = Duration::from_secs(25 * 60);
/// most pieces one Smith claims at a time (it carries them to the orderers)
const CLAIM_CAP: u32 = 6;
#[derive(Clone, Debug)]
struct Delivery { to: String, obj: u16, since: Instant, goal: (i32, i32), serving: Option<Instant>, at_meet: bool }
/// a delivery that hasn't traded within this is given up, and that orderer skipped for SKIP_FOR
const DELIVER_MAX: Duration = Duration::from_secs(8 * 60);
/// standing beside the orderer this long without the trade landing: give up (Flint stood 25 min beside Ula, 2026-11-18)
const SERVE_MAX: Duration = Duration::from_secs(3 * 60);
/// White Wolf Mountain's line: a trip across it is refused as exposed without the boat fares (Flint at Ardougne, 2026-11-21;
/// Smiths to the Steels at the gnome course, 2026-11-22), so a deliverer serves only the Steels on its own side
const WEST_OF: i32 = 2850;
const SKIP_FOR: Duration = Duration::from_secs(15 * 60);
/// the Buyer serves from this close; the orderer holds still once the Buyer is this close
const SERVE: i32 = 5;
const NEAR: i32 = 12;
#[derive(Default)]
struct Book {
    /// when an order's ware last came nearer (a Smith made one, the Buyer held more): obj → when
    progress: HashMap<u16, Instant>,
    /// order marks that outlive a hot reload (this book is rebuilt empty by the re-exec): "orderer|slot|obj" → (placed, progress, last on the book) unix secs; a withdrawn order's mark waits MARK_KEEP (a reload's first poll has no bars: every order is withdrawn, then placed again)
    marks: HashMap<String, (u64, u64, u64)>,
    marks_loaded: bool,
    orders: HashMap<String, Vec<Order>>,
    /// Smiths' claims on Smith-route orders
    claims: HashMap<String, Claim>,
    /// when each orderer's orders were last recomputed (the think runs every tick; the answer changes by the minute)
    calc: HashMap<String, Instant>,
    /// what the Buyer holds, by obj (its think refreshes it; the Smiths' claims count it as covered)
    buyer_inv: HashMap<u16, u32>,
    /// what each armour courier holds, by obj, and when its think said so (counted as covered like the Buyer's)
    courier_inv: HashMap<String, (Instant, HashMap<u16, u32>)>,
    /// a ware the shop ran out of: skip it until then
    sold_out: HashMap<u16, Instant>,
    /// the Buyer's last shop visit: (ware, held before, target, when, msg seq at the start)
    trip: Option<(u16, u32, u32, Instant, u64)>,
    /// wares whose price beat our coins once: ask the treasury for more next time
    dear: HashSet<u16>,
    /// orderers a deliverer holds the item for and can be delivered to now: orderer → the deliverers (Buyer, Smiths)
    ready: HashMap<String, HashSet<String>>,
    /// handed out (for the status line)
    given: u64,
    /// the deliveries under way, by deliverer
    delivers: HashMap<String, Delivery>,
    /// when each deliverer last stood within SERVE of its target, ready to trade (stale after 3 s)
    near: HashMap<String, Instant>,
    /// orderers we gave up delivering to for a while (unreachable, never stood still)
    skip: HashMap<String, Instant>,
    /// a deliverer's Live.fails at its last unsafe-path skip (each failure counts once)
    unsafe_seen: HashMap<String, u64>,
    /// the tool each gatherer has on order (the best its skill level allows, faster than what it holds): name → obj
    tools: HashMap<String, u16>,
    /// the Steels' own buys at the Champions' Guild (`guild_plan`)
    guild: Guild,
    log: Vec<String>,
}
/// Lock order: `Shared` before `BOOK` (the desk's load_for and the status writer run under `Shared`). Never lock `Shared`
/// while holding `BOOK`: scope every BOOK guard before a call that can lock `sh`.
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);

fn ev(l: String) { BOOK.lock().log.push(l); }

/// orderers holding still for their delivery
static HOLDING: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const HOLD_GRACE: Duration = Duration::from_secs(20);
/// A deliverer is delivering to us and stands close: hold still for the trade, questing or not (army::plan returns an
/// empty plan; the session's combat tick is skipped). The deliverer's SERVE_MAX bounds it: it gives up and walks off.
/// (A 60 s cap here that never reset left Ula standing beside Flint for 25 min without asking, 2026-11-18.)
pub fn hold_for_pickup(name: &str, _w: &World) -> bool {
    let to_us = { let b = BOOK.lock(); b.delivers.iter().find(|(_, d)| d.to == name).map(|(f, _)| b.near.get(f).is_some_and(|t| t.elapsed() < Duration::from_secs(3))) };
    // sticky for HOLD_GRACE after the deliverer was last beside us: a one-think gap let the quest plan a step, and pausing it
    // again closed the trade window that was just opening ("Other player declined trade", Gus, Fen, 2026-11-19)
    let mut h = HOLDING.lock();
    if to_us == Some(true) { h.insert(name.to_string(), Instant::now()); }
    let held = to_us.is_some() && h.get(name).is_some_and(|t| t.elapsed() < HOLD_GRACE);
    if !held { h.remove(name); }
    held
}
// ---------------------------------------------------------------- tools: the gatherers' axes and pickaxes
// (user 2026-11-22: all 104 Woodcutters chopped with a bronze axe, 0.35x a rune axe; the Diggers' pickaxes were mixed.)
// A gatherer asks the book what its best tool is (`gear::best_tool`: the fastest tier its Woodcutting/Mining level uses that a
// shop stocks now, or a Smith makes from the bars we hold), the book logs the order, and the gatherer buys it itself: a tool
// is bought once per tier, and the swarm-wood pod has no Buyer or courier to deliver (desks don't cross pods). The shops are
// the two the fleet walks to: Bob's Brilliant Axes (Lumbridge: bronze, iron, steel axes) and Nurmof's pickaxes (Dwarven Mine).
// Equip on receipt where the Attack requirement allows; the lower tiers go to the bank (`stale_tools`).
/// shop npcs a gatherer walks to for a tool
const TOOL_SHOPS: [u16; 2] = [crate::ids::NPC_BOB, 594];
/// the skill a gatherer job's tool serves, and its stat id
pub fn tool_skill(job: Job) -> Option<(&'static str, u8)> {
    match job { Job::Woodcutter => Some(("woodcutting", crate::fleet::STAT_WOODCUTTING)), Job::Digger => Some(("mining", crate::ids::STAT_MINING)), _ => None }
}
/// a tool bought from a shop: the ware, the shop (npc, spot, stock slot) and the coins to carry (the price at full stock + ~15%)
pub struct ToolBuy { pub obj: u16, pub npc: u16, pub at: (i32, i32), pub slot: usize, pub price: u32 }
fn tool_tier(o: u16) -> Option<u8> { gear::get(o).and_then(|g| g.tool.as_ref()).map(|t| t.tier) }
/// the fastest tool of `skill` carried or worn
fn held_tier(w: &World, skill: &str) -> Option<u8> {
    w.inv.slots.iter().flatten().chain(w.worn.slots.iter().flatten())
        .filter_map(|(o, _)| gear::get(*o).and_then(|g| g.tool.as_ref()).filter(|t| t.skill == skill).map(|t| t.tier)).max()
}
/// What `name` (a gatherer) should buy now: the best tool its skill level can use that beats what it holds and that a shop stocks,
/// registered on the book. None: nothing better to get. A tier that is sold out is still the answer (the caller works on and
/// asks again later): falling back to iron would cost a second trip for the steel.
/// A tier no shop stocks goes to the Smiths (a Smith-route tool order is not wired: no gatherer takes deliveries yet).
pub fn tool_buy(name: &str, job: Job, w: &World) -> Option<ToolBuy> { tool_buy_within(name, job, w, None, &|_, _| false) }

/// Coins a treasury keeps back for kits and fares when a pickaxe is bought from it.
pub const TREASURY_RESERVE: u32 = 5_000;
/// A bot already holding an adamant (or better) pickaxe asks for the next tier only when its purse covers this many times the price.
pub const RICH_FACTOR: u32 = 2;
/// Can a purse of `purse` coins (own coins + what the treasury can spare above its reserve) pay `price` for a pickaxe of `tier`
/// given the best tier held (`held`) and the adamant tier `rich_from`? A holder of adamant or better needs RICH_FACTOR x the price:
/// the 2nd-tier upgrade (adamant -> rune: 36,805 gp for 1 swing tick) is only worth it when the treasury is flush (>= 73,610 + reserve).
pub fn pickaxe_affordable(purse: u32, price: u32, held: Option<u8>, rich_from: u8) -> bool {
    let need = if held.is_some_and(|h| h >= rich_from) { price.saturating_mul(RICH_FACTOR) } else { price };
    purse >= need
}

/// `tool_buy` with a budget: `purse` is the coins that can pay for it now (None: no limit, the best tier the level allows is the
/// order). With a purse the order falls back rune -> adamant -> mithril -> ... to the best tier that is affordable
/// (`pickaxe_affordable`), beats what is held and is not `sold_out(npc, obj)`; none fits: None (the order is cleared).
pub fn tool_buy_within(name: &str, job: Job, w: &World, purse: Option<u32>, sold_out: &dyn Fn(u16, u16) -> bool) -> Option<ToolBuy> {
    let (skill, stat) = tool_skill(job)?;
    if w.stats.get(&stat).is_none() { return None; } // the login burst: stats not in yet
    let src = Sources { shops: true, ..Default::default() };
    let held = held_tier(w, skill);
    let rich_from = gear::all().find(|g| g.key == "adamant_pickaxe").and_then(|g| g.tool.as_ref().map(|t| t.tier)).unwrap_or(u8::MAX);
    let ok = |g: &gear::Gear| {
        let Some(sh) = g.shops.iter().filter(|s| TOOL_SHOPS.contains(&s.npc)).min_by_key(|s| s.slot) else { return false };
        match purse { None => true, Some(p) => pickaxe_affordable(p, g.cost * 115 / 100 + 5, held, rich_from) && !sold_out(sh.npc, g.obj) }
    };
    let g = gear::best_tool(skill, w.level(stat), held, &src, &ok);
    let mut b = BOOK.lock();
    let Some(g) = g else {
        if let Some(o) = b.tools.remove(name) { b.log.push(format!("{name}: SUPPLY order filled: {} (tool)", name_of(o))); b.given += 1; }
        return None;
    };
    let sh = g.shops.iter().filter(|s| TOOL_SHOPS.contains(&s.npc)).min_by_key(|s| s.slot)?;
    if b.tools.insert(name.to_string(), g.obj) != Some(g.obj) {
        b.log.push(format!("{name}: SUPPLY order: {} (tool, {skill} {}; {} buys it at npc {})", g.name, w.level(stat), name, sh.npc));
    }
    Some(ToolBuy { obj: g.obj, npc: sh.npc, at: (sh.at[0], sh.at[1]), slot: sh.slot, price: g.cost * 115 / 100 + 5 })
}
/// The tool to wield: the fastest of the job's tool in the pack that its Attack allows and that beats the one worn
pub fn tool_wield(job: Job, w: &World) -> Option<u16> {
    let (skill, _) = tool_skill(job)?;
    let att = level(w, 0);
    let worn = worn_at(w, "righthand").and_then(tool_tier).map_or(-1, i32::from);
    w.inv.slots.iter().flatten().filter_map(|(o, _)| gear::get(*o).filter(|g| g.tool.as_ref().is_some_and(|t| t.skill == skill && i32::from(t.tier) > worn && att >= g.req.attack)))
        .max_by_key(|g| g.tool.as_ref().map(|t| t.tier)).map(|g| g.obj)
}
/// The job's tools in the pack that a faster one (carried or worn) makes junk: bank them, don't carry two (or drop the lot on a death)
pub fn stale_tools(job: Job, w: &World) -> Vec<u16> {
    let Some((skill, _)) = tool_skill(job) else { return vec![] };
    let Some(best) = held_tier(w, skill) else { return vec![] };
    w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| gear::get(*o).and_then(|g| g.tool.as_ref()).is_some_and(|t| t.skill == skill && t.tier < best)).collect()
}

/// SUPPLY lines since the last call (the control poll puts them in the army events)
pub fn events() -> Vec<String> { std::mem::take(&mut BOOK.lock().log) }

/// a combat piece the book trades in (the Buyer holds these; everything else is junk to it)
pub(crate) fn is_book_ware(o: u16) -> bool { gear::get(o).is_some_and(|g| gear::COMBAT_SLOTS.contains(&g.slot.as_str())) }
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
pub(crate) fn stats_of(w: &World) -> Stats { Stats { attack: level(w, 0), defence: level(w, 1), strength: level(w, 2), ranged: level(w, 4), magic: level(w, 6), quests: vec![] } }
/// the best score among the pieces of `slot` we carry, wear or bank (None: nothing; -1 bank not seen is read as nothing).
/// A weapon the fight code doesn't use (Silverlight, a wolfbane dagger from the quests: all 20 Steels bank both, score 85+) is
/// not "owned": counting it kept every weapon order at None while 14 Steels wielded nothing (2026-11-25).
fn owned_score(w: &World, slot: &str) -> Option<i32> {
    let bank = if w.bank_seen { Some(&w.bank) } else { None };
    w.inv.slots.iter().flatten().chain(w.worn.slots.iter().flatten()).chain(bank.into_iter().flat_map(|b| b.slots.iter().flatten()))
        .filter_map(|(o, _)| gear::get(*o).filter(|g| g.slot == slot && !g.also.iter().any(|a| a == "lefthand") && weapon_ok(g)).map(gear::score)).max()
}
/// worn slot of a wearpos
fn worn_at(w: &World, slot: &str) -> Option<u16> { gear::worn_index(slot).and_then(|i| w.worn.slots.get(i).copied().flatten()).map(|(o, _)| o) }

/// what the Smiths can make bars of now, as the book's sources (fleet::smith_capacity); the shops the Buyer visits
fn book_sources(s: &Shared) -> Sources {
    let (stock, smithing) = crate::fleet::smith_capacity(s);
    Sources { bars: stock.iter().map(|(b, _)| *b).collect(), stock, smithing, shops: true, weapons: crate::duel::WEAPONS.to_vec(), qp: 0, guild_left: guild_left() }
}
/// The order for one slot: the best wearable we can source that beats what is owned, and how it is filled. Armour comes from
/// the Smiths whenever any smithable piece exists (they make it from bars we hold; the shops stock a few per hour); a weapon
/// from whichever source gives the higher score (Zeke's mithril scimitar beats an iron one the Smiths could make).
fn order_for(stats: &Stats, slot: &'static str, owned: Option<i32>, src: &Sources) -> Option<(u16, Route)> {
    let smith = gear::best_for(stats, slot, &Sources { shops: false, ..src.clone() });
    let shop = gear::best_for(stats, slot, &Sources { bars: vec![], shops: true, ..src.clone() });
    let pick = match (smith, shop) {
        (Some(a), Some(b)) if slot == "righthand" && gear::score(b) > gear::score(a) => Some((b, Route::Shop)),
        (Some(a), _) => Some((a, Route::Smith)),
        (None, Some(b)) => Some((b, Route::Shop)),
        (None, None) => None,
    };
    // the Champions' Guild (the orderer's own buy, guild_plan): only when it beats both (a tie goes to the Smiths: no coins)
    let guild = gear::ranked(stats, slot, &|g| src.guild_shop(g).is_some() && (g.slot != "righthand" || src.weapons.is_empty() || src.weapons.contains(&g.obj))).into_iter().next();
    let pick = match (pick, guild) {
        (Some(p), Some(g)) if gear::score(g) > gear::score(p.0) => (g, Route::Guild),
        (None, Some(g)) => (g, Route::Guild),
        (Some(p), _) => p,
        (None, None) => return None,
    };
    (gear::score(pick.0) > owned.unwrap_or(0)).then_some((pick.0.obj, pick.1))
}

/// the Buyer is handing us our order right now (the session skips our combat tick)
pub fn picking(name: &str) -> bool { HOLDING.lock().contains_key(name) }
/// An orderer a deliverer may walk to now: on the surface and outside every quest pocket and box (web walking can't enter
/// those: "no safe path", Eli in a dungeon, 2026-11-19). Otherwise the deliverer holds the item and moves on.
pub fn deliverable(w: &World) -> bool {
    w.pos().is_some_and(|(_, z, l)| l == 0 && z < 6400) && !crate::quest::boxes::in_any_box(w)
}
/// a step we may drop for the trade (the quester re-plans from stage and inventory); dialogues, banks, shops finish first
pub(crate) fn interruptible(exec: &Exec) -> bool { !exec.busy() || ["travel", "walk", "wait"].iter().any(|p| exec.label().starts_with(p)) }

/// Equip on receipt, every combat slot: a piece we carry that beats what that slot holds. The right hand follows the
/// quest rules (a quest's own weapon stays); another slot is replaced outside a quest (a quest in progress gets only its
/// empty slots filled: it wears its own gasmask, gown and helm, and undoing that is the loop "Wear planned 13 times").
/// Returns the (obj, inventory slot) to wear.
pub(crate) fn equip_pick(w: &World, stats: &Stats, on_quest: bool, quest_weapon: bool) -> Option<(u16, usize)> {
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

/// A wearable the fighter BANKED that beats what it wears in a combat slot, none carried (so `equip_pick` has nothing): the
/// plan fetches it. The book counts banked pieces as owned (no duplicate order), but only the pack is ever wielded: 8 of 9 sampled
/// Steels banked a mithril scimitar while 14 of 20 wielded nothing (2026-11-25; no order was placed because it was "owned").
/// Quest roles are left alone (they wield their own).
pub fn bank_fetch(w: &World) -> Option<u16> {
    if !w.bank_seen || w.free_slots() == 0 || w.stats.get(&3).is_none_or(|x| x.0 == 0) { return None; }
    let stats = stats_of(w);
    if equip_pick(w, &stats, false, false).is_some() { return None; }
    for slot in gear::COMBAT_SLOTS {
        let worn_score = worn_at(w, slot).and_then(gear::get).filter(|g| g.slot == slot).map(gear::score).unwrap_or(0);
        let best = w.bank.slots.iter().flatten().filter_map(|(o, _)| gear::get(*o))
            .filter(|g| g.slot == slot && !g.also.iter().any(|a| a == "lefthand") && stats.can_wear(g) && weapon_ok(g) && gear::score(g) > worn_score)
            .max_by_key(|g| gear::score(g));
        if let Some(g) = best { return Some(g.obj); }
    }
    None
}

// ---------------------------------------------------------------- kits for the combat-shift pilots (farm.rs "combat shifts")
// (user 2026-11-28: "when bots take shifts killing cows they don't kit with combat gear. They should.") A pilot (a Fisher or Digger
// that takes combat shifts) orders on the same book as the Steels, through `fighter_tick` in `Orderer::Pilot` mode: per combat slot,
// the best house stock piece (stock::STOCK: steel at Defence/Attack 5, mithril at 20, adamant at 30) its levels allow that a Smith
// banks or can make (`kit_choice`), Smith route only. A Smith fills it from its bank first (make_next), hands it to the courier at the
// anvils, and the courier delivers it (deliver_plan) while the pilot fights in its pen (`receive`). The pilot wears it there, banks it
// after the shift, and takes it out again at the next shift's bank (`bank_kit`). A higher tier is a new order for that slot; the old
// piece is banked with the rest after the shift.
// The queue: at most KIT_ORDERERS pilots hold orders at once, those whose window opens soonest (an open window first), so 127 pilots
// never flood the Smiths and three couriers.
/// pilots with kit orders on the book at once
pub const KIT_ORDERERS: usize = 6;
/// a waiting pilot orders its kit only this close to its next window (seconds): the Smiths make a piece in minutes
pub const KIT_AHEAD: u64 = 3600;
/// a pilot's want not refreshed for this long leaves the queue (logged out, off shift jobs)
const KIT_FRESH: Duration = Duration::from_secs(60);
/// Who keeps orders on the book
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orderer {
    /// a Steel (questing: keeps its orders, places none without its bank, leaves the quest's own weapon and armour on)
    Steel { questing: bool },
    /// a combat-shift pilot: `rank` = its place in the kit queue (farm::kit_rank: on shift first, then an open window, then by the
    /// next window's start), `receive` = on its shift in its pen (the only place a courier delivers to it: at work its pack is full
    /// of catch, and off shift it wears nothing)
    Pilot { rank: u64, receive: bool },
}
/// a kit rank's tier (farm::kit_rank = tier x KIT_TIER + seconds): 0 on shift, 1 in its window, 2 waiting for a window
pub const KIT_TIER: u64 = 1_000_000;
/// pilots wanting a kit piece: name → (its kit rank, last think)
static KIT_Q: LazyLock<Mutex<HashMap<String, (u64, Instant)>>> = LazyLock::new(Default::default);
/// the pilots admitted at the last change (the change is logged)
static KIT_IN: LazyLock<Mutex<Vec<String>>> = LazyLock::new(Default::default);
/// The kit piece for `slot`, pure: the best stock piece `stats` can wear there (the weapon one the fight code uses) that `avail` says
/// a Smith can hand on (banked or smithable now). None: no stock piece fits (Defence 1-4: nothing steel or better).
pub fn kit_choice(stats: &Stats, slot: &str, avail: &dyn Fn(&Gear) -> bool) -> Option<&'static Gear> {
    gear::ranked(stats, slot, &|g| crate::stock::is_piece(g.obj) && weapon_ok(g) && avail(g)).into_iter().next()
}
/// The kit queue, pure: of the pilots wanting a piece (name, kit rank), the `cap` lowest ranks (on shift with the most time left,
/// then in a window, then the soonest next window); ties by name
pub fn kit_admit(q: &[(String, u64)], cap: usize) -> Vec<String> {
    // (a window over KIT_AHEAD away is not admitted: its wares rode the three couriers' packs for hours, room 0, and every anvil
    // Smith stood "handover blocked": six pilots with windows 161-834 min off held all 17 open orders, 2026-12-12)
    let mut v: Vec<&(String, u64)> = q.iter().filter(|(_, r)| *r < 2 * KIT_TIER + KIT_AHEAD).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    v.into_iter().take(cap).map(|(n, _)| n.clone()).collect()
}
/// A pilot's think: it wants a piece (or not), at kit rank `next`. True: it is admitted (its orders go on the book).
fn kit_gate(name: &str, wants: bool, next: u64) -> bool {
    let (admitted, waiting) = {
        let mut q = KIT_Q.lock();
        if wants { q.insert(name.to_string(), (next, Instant::now())); } else { q.remove(name); }
        q.retain(|_, (_, t)| t.elapsed() < KIT_FRESH);
        let list: Vec<(String, u64)> = q.iter().map(|(n, (s, _))| (n.clone(), *s)).collect();
        (kit_admit(&list, KIT_ORDERERS), list.len())
    };
    let line = {
        let mut cur = KIT_IN.lock();
        if *cur == admitted { None } else {
            *cur = admitted.clone();
            let q = KIT_Q.lock();
            Some(format!("SUPPLY kit queue: {} of {waiting} waiting pilots ordering: {}", admitted.len(),
                admitted.iter().map(|n| format!("{n} ({})", kit_rank_text(q.get(n).map_or(0, |e| e.0)))).collect::<Vec<_>>().join(", ")))
        }
    };
    if let Some(l) = line { ev(l); }
    admitted.iter().any(|n| n == name)
}
/// a kit rank, said: "on shift, 95 min left" / "in its window, 40 min left" / "window in 130 min"
fn kit_rank_text(r: u64) -> String {
    let (tier, secs) = (r / KIT_TIER, r % KIT_TIER);
    let left = |e: u64| crate::farm::SHIFT_SECS.saturating_sub(e) / 60;
    match tier { 0 => format!("on shift, {} min left", left(secs)), 1 => format!("in its window, {} min left", left(secs)), _ => format!("window in {} min", secs / 60) }
}
/// status: the queue
fn kit_status() -> serde_json::Value {
    let q = KIT_Q.lock().clone();
    let admitted = KIT_IN.lock().clone();
    serde_json::json!({ "cap": KIT_ORDERERS, "waiting": q.len(), "ordering": admitted.iter().map(|n| serde_json::json!({ "name": n, "rank": q.get(n).map(|e| kit_rank_text(e.0)) })).collect::<Vec<_>>() })
}
/// The shift's bank visit, pure on the snapshot: the best banked piece per combat slot that beats what is worn and carried there,
/// all withdrawn in the one bank visit (the last shift's kit, a delivered upgrade). Empty: the bank not seen, or nothing better.
pub fn bank_kit(w: &World) -> Vec<u16> {
    if !w.bank_seen || w.stats.get(&3).is_none_or(|x| x.0 == 0) { return vec![]; }
    let stats = stats_of(w);
    let held_score = |slot: &str| w.inv.slots.iter().flatten().chain(w.worn.slots.iter().flatten()).filter_map(|(o, _)| gear::get(*o).filter(|g| g.slot == slot && stats.can_wear(g) && weapon_ok(g))).map(gear::score).max().unwrap_or(0);
    let mut v = vec![];
    for slot in gear::COMBAT_SLOTS {
        let have = held_score(slot);
        let best = w.bank.slots.iter().flatten().filter_map(|(o, _)| gear::get(*o))
            .filter(|g| g.slot == slot && !g.also.iter().any(|a| a == "lefthand") && stats.can_wear(g) && weapon_ok(g) && gear::score(g) > have)
            .max_by_key(|g| gear::score(g));
        if let Some(g) = best { v.push(g.obj); }
    }
    v.truncate(w.free_slots());
    v
}
/// Every piece in the pack that beats what its slot holds, one per slot (the shift wears them all at once in its pen)
pub fn equip_all(w: &World) -> Vec<u16> {
    let stats = stats_of(w);
    gear::COMBAT_SLOTS.iter().filter_map(|slot| {
        let worn = worn_at(w, slot).and_then(gear::get).filter(|g| g.slot == *slot).map(gear::score).unwrap_or(0);
        w.inv.slots.iter().flatten().filter_map(|(o, _)| gear::get(*o))
            .filter(|g| g.slot == *slot && !g.also.iter().any(|a| a == "lefthand") && stats.can_wear(g) && weapon_ok(g) && gear::score(g) > worn)
            .max_by_key(|g| gear::score(g)).map(|g| g.obj)
    }).collect()
}

/// The orderer's think (session loop, every Steel; fleet::think, every combat-shift pilot): keep its orders on the book (placed
/// in combat mode; a questing Steel only keeps what it has; a pilot only while in the kit queue), take a delivery, and (a Steel)
/// wear what it holds. A pilot wears its kit in its pen (farm.rs fight_plan), never at work.
pub fn fighter_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, mode: Orderer) {
    let questing = mode == Orderer::Steel { questing: true };
    let pilot = match mode { Orderer::Pilot { rank, receive } => Some((rank, receive)), Orderer::Steel { .. } => None };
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
    if !trading && !exec.in_dialog() && pilot.is_none() {
        if let Some((o, slot)) = equip_pick(w, &stats, questing || crate::quest::role::current(name).is_some(), quest_weapon) {
            if WIELD.lock().get(name).is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                out.wield_slot(o, slot); WIELD.lock().insert(name.to_string(), Instant::now());
            }
        }
    }
    // the deliverers: the Buyer and the Smiths, with what each holds and where it stands
    let (dels, src, smith_banked) = {
        let s = sh.lock();
        // (a pilot's kit: the stock pieces the anvil Smiths bank, which make_next hands on first)
        let mut smith_banked: HashMap<u16, u32> = HashMap::new();
        if pilot.is_some() {
            for m in s.roster.iter().filter(|m| m.job == Job::Smith && !m.retired && m.anvil == Some(true)) {
                for (o, n) in s.fleet.stock_seen.get(&m.name).into_iter().flatten() { *smith_banked.entry(*o).or_default() += *n; }
            }
        }
        let b = buyer(&s);
        // (the deliverers: the Buyer and the armour couriers; the Smiths hand their wares to a courier at the anvils)
        let dels: Vec<(String, Vec<u16>, Option<(i32, i32, u8)>)> = s.roster.iter().filter(|m| !m.retired && ((m.job == Job::Carrier && !crate::courier::loot::is_runner(m)) || Some(&m.name) == b.as_ref()))
            .filter_map(|m| s.live.get(&m.name).filter(|l| l.online).map(|l| (m.name.clone(), l.inv.iter().filter(|(_, n)| *n > 0).map(|(o, _)| *o).collect(), l.pos))).collect();
        (dels, Sources { qp: qp_of(w), ..book_sources(&s) }, smith_banked)
    };
    // the orders: recomputed every few seconds (what we own and what the Smiths can make change by the minute)
    let now = Instant::now();
    let due = BOOK.lock().calc.get(name).is_none_or(|t| now.duration_since(*t) > Duration::from_secs(4));
    if due {
        let mut want: Vec<Order> = vec![];
        for slot in gear::COMBAT_SLOTS {
            let owned = owned_score(w, slot);
            let pick = match pilot {
                // a pilot: house stock only, from a Smith (banked or smithable now), never the shops or the guild
                Some(_) => kit_choice(&stats, slot, &|g| src.smithable(g) || smith_banked.get(&g.obj).is_some_and(|n| *n > 0))
                    .filter(|g| gear::score(g) > owned.unwrap_or(0)).map(|g| (g.obj, Route::Smith)),
                None => order_for(&stats, slot, owned, &src),
            };
            if let Some((obj, route)) = pick {
                want.push(Order { slot, obj, route, owned: owned.unwrap_or(0), stats: stats.clone(), placed: now, prog: now, at: now });
            }
        }
        // a pilot: only with its bank seen (owned_score reads an unseen bank as nothing: every slot would order again), and only while
        // the kit queue admits it (KIT_ORDERERS at once, the soonest windows first)
        let mut queued_out = false;
        if let Some((next, _)) = pilot {
            if !w.bank_seen { want.clear(); }
            if !kit_gate(name, !want.is_empty(), next) && !want.is_empty() { want.clear(); queued_out = true; }
        }
        let mut b = BOOK.lock();
        b.calc.insert(name.to_string(), now);
        if !b.marks_loaded { b.marks_loaded = true; b.marks = load_marks(); }
        let had = b.orders.remove(name).unwrap_or_default();
        // a questing Steel keeps its orders (refreshing them) but places none, unless it knows its bank
        if had.is_empty() && questing && !w.bank_seen { want.clear(); }
        let mut log = vec![];
        for o in want.iter_mut() {
            match had.iter().find(|h| h.slot == o.slot && h.obj == o.obj) {
                Some(h) => { o.placed = h.placed; o.prog = h.prog; }
                None if b.marks.contains_key(&mark_key(name, o)) => { let (p, g, _) = b.marks[&mark_key(name, o)]; o.placed = ago(p, now); o.prog = ago(g, now); }
                None => log.push(format!("{name}: SUPPLY order{}: {} ({}, Attack {} Defence {}; {})", if pilot.is_some() { " (shift kit)" } else { "" }, name_of(o.obj), o.slot, stats.attack, stats.defence, match o.route { Route::Smith => "a Smith makes it", Route::Shop => "the Buyer buys it", Route::Guild => "it buys it at the Champions' Guild" })),
            }
        }
        for h in had.iter().filter(|h| !want.iter().any(|o| o.slot == h.slot)) {
            // filled = the Steel owns (wears, carries or banks) the ware ordered or a better one for the slot; else the order is
            // withdrawn (no bars for it any more, a better source, a quest)
            if owned_score(w, h.slot).is_some_and(|x| x >= score_of(h.obj)) {
                log.push(format!("{name}: SUPPLY order filled: {} ({})", name_of(h.obj), h.slot));
                b.given += 1;
            } else if queued_out { log.push(format!("{name}: SUPPLY order withdrawn: {} ({}): out of the kit queue (sooner windows first)", name_of(h.obj), h.slot)); }
            else { log.push(format!("{name}: SUPPLY order withdrawn: {} ({}): not makeable or buyable now", name_of(h.obj), h.slot)); }
        }
        for o in want.iter_mut() { if let Some(t) = b.progress.get(&o.obj) { if *t > o.prog { o.prog = *t; } } }
        if want.is_empty() { b.ready.remove(name); }
        // the marks follow the book: this orderer's, rewritten (a withdrawn or filled order loses its mark)
        let pre = format!("{name}|");
        let strip = |m: &HashMap<String, (u64, u64, u64)>| m.iter().map(|(k, v)| (k.clone(), (v.0, v.1))).collect::<HashMap<_, _>>();
        let before = strip(&b.marks);
        let u = unix_now();
        // a filled order loses its mark; a withdrawn one keeps it for MARK_KEEP
        let filled: Vec<String> = had.iter().filter(|h| !want.iter().any(|o| o.slot == h.slot) && owned_score(w, h.slot).is_some_and(|x| x >= score_of(h.obj))).map(|h| mark_key(name, h)).collect();
        b.marks.retain(|k, m| !(k.starts_with(&pre) && (u.saturating_sub(m.2) > MARK_KEEP || filled.contains(k))));
        for o in &want { b.marks.insert(mark_key(name, o), (unix_of(o.placed), unix_of(o.prog), u)); }
        if strip(&b.marks) != before { save_marks(&b.marks); }
        if !want.is_empty() { b.orders.insert(name.to_string(), want); }
        b.log.extend(log);
    }
    // what the deliverers can hand us now (in the trade window our items have left the deliverer's inventory (Live): read the
    // window then, or we stop accepting and the window sits until the 20 s watchdog (Bo, Ivo, Ada, Ula, 2026-11-19))
    let room = w.free_slots();
    // (a pilot takes deliveries only on its shift, in its pen)
    let avail = deliverable(w) && pilot.is_none_or(|(_, receive)| receive);
    let (give, orders, from) = {
        let mut b = BOOK.lock();
        let Some(orders) = b.orders.get(name).cloned() else { drop(b); window_accept(name, w, out, sh, ctl, &dels); return };
        let from = b.delivers.iter().find(|(_, d)| d.to == name).map(|(f, _)| f.clone());
        let mut able: HashSet<String> = HashSet::new();
        let mut give: Vec<u16> = vec![];
        for (dn, held, _) in &dels {
            let ours = from.as_deref() == Some(dn.as_str());
            let g = gives(&orders, &|obj| held.contains(&obj) || (trading && ours && w.trade_other.count(obj) > 0));
            if !g.is_empty() { able.insert(dn.clone()); }
            if ours { give = g; }
        }
        give.truncate(room.max(if trading { 28 } else { 0 }));
        if !able.is_empty() && avail && (room >= 1 || trading) { b.ready.insert(name.to_string(), able); } else { b.ready.remove(name); }
        (give, orders, from)
    };
    stuck_note(name, w, sh, || format!("orderer: give {give:?}, room {room}, from {from:?}, orders {}, exec {}", orders.len(), exec.describe()));
    // the delivery: the deliverer stands within NEAR (same floor), its turn is ours
    let Some(from) = from else { window_accept(name, w, out, sh, ctl, &dels); return };
    let fpos = dels.iter().find(|d| d.0 == from).and_then(|d| d.2);
    let close = fpos.zip(w.pos()).is_some_and(|((bx, bz, bl), (x0, z0, l0))| bl == l0 && (bx - x0).abs().max((bz - z0).abs()) <= NEAR);
    if give.is_empty() { window_accept(name, w, out, sh, ctl, &dels); return; }
    if !((room >= 1) && close && hold_for_pickup(name, w)) && !trading { return; }
    let Some((bx, bz, _)) = fpos else { return };
    // never within 3 s of a trade window (the gap between its two screens reads as "not trading")
    let near_window = trading || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    if !near_window && exec.busy() {
        if !interruptible(exec) { return; } // a dialogue, bank or shop step finishes first
        exec.set(vec![]); // (no close_modal: it closed trade windows as they opened)
        ev(format!("{name}: SUPPLY pausing ({}) for {from}'s delivery", if questing { "quest" } else if pilot.is_some() { "shift" } else { "combat" }));
    }
    reached(name);
    crate::desk::partner_tick(name, &from, &give_desk(&from, (bx, bz)), &give.iter().map(|o| (*o, 1)).collect(), w, out, sh, ctl);
}
/// A deliverer's window is open but our book no longer lists the ware (order filled or withdrawn, the delivery entry gone):
/// accept what it offers instead of idling to the 20 s watchdog, which booked "closed without the load ... partner 'thinking'"
/// (Wren Chandl / Lux Steel, 2026-11-24).
fn window_accept(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, dels: &[(String, Vec<u16>, Option<(i32, i32, u8)>)]) {
    if !crate::army::in_trade(w) { return; }
    let Some(p) = crate::desk::window_partner(w) else { return };
    let Some(d) = dels.iter().find(|d| d.0.eq_ignore_ascii_case(&p)) else { return };
    let load: Vec<(u16, u32)> = items(&w.trade_other);
    if load.is_empty() { return; }
    let at = d.2.map(|(x, z, _)| (x, z)).or_else(|| w.pos().map(|(x, z, _)| (x, z))).unwrap_or(HUB);
    reached(name);
    crate::desk::partner_tick(name, &d.0, &give_desk(&d.0, at), &load, w, out, sh, ctl);
}
/// a deliverer's last frame in a trade window
static LAST_WINDOW: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
static WIELD: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

/// diagnostics for a supply trade window that sits open (5 in a row closed by the 20 s watchdog with both sides idle,
/// 2026-11-19): when the window opened, whether we logged it, and when our desk tick last ran
static STUCK: LazyLock<Mutex<HashMap<String, (Instant, bool)>>> = LazyLock::new(Default::default);
static REACHED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
fn reached(name: &str) { REACHED.lock().insert(name.to_string(), Instant::now()); }
fn items(i: &rs_proto::inv::Inv) -> Vec<(u16, u32)> { i.slots.iter().flatten().copied().collect() }
pub(crate) fn stuck_note(name: &str, w: &World, sh: &Arc<Mutex<Shared>>, extra: impl FnOnce() -> String) {
    if !crate::army::in_trade(w) { STUCK.lock().remove(name); return; }
    let due = {
        let mut m = STUCK.lock();
        let e = m.entry(name.to_string()).or_insert((Instant::now(), false));
        let due = !e.1 && e.0.elapsed() > Duration::from_secs(6);
        if due { e.1 = true; }
        due
    };
    if !due { return; }
    let desk = { let s = sh.lock(); s.desks.iter().filter(|(k, _)| k.starts_with("supply_out:")).map(|(k, d)| format!("{k}: current {:?} load {:?} queue {}", d.current, d.load, d.queue.len())).collect::<Vec<_>>().join("; ") };
    let r = REACHED.lock().get(name).map(|t| t.elapsed().as_millis());
    ev(format!("{name}: SUPPLY trade open 6 s: main_if {:?} with {:?}, mine {:?}, other {:?}, desk {desk}, desk tick {r:?} ms ago, {}",
        w.main_if, w.texts.get(&3417), items(&w.trade_mine), items(&w.trade_other), extra()));
}

/// what a deliverer's desk hands one orderer: the wares the deliverer holds for it, one per open order
fn load_for(s: &Shared, deliverer: &str, partner: &str) -> Option<Load> {
    let l = s.live.get(deliverer)?;
    let has = |obj: u16| l.inv.iter().any(|(o, n)| *o == obj && *n > 0);
    let objs = BOOK.lock().orders.get(partner).map(|o| gives(o, &has))?;
    (!objs.is_empty()).then(|| objs.into_iter().map(|o| (o, 1)).collect())
}

// ---------------------------------------------------------------- the Smiths' side of the book
/// A Smith's next job from the book: `withdraw` of `gear` out of its own bank, then `left` more to make, `held` already in its pack
pub struct Make { pub gear: &'static Gear, pub left: u32, pub held: u32, pub withdraw: u32 }
/// The Smith's book job: the claim it holds, else a new one: the oldest Smith-route order whose ware it banks (`banked(obj)`: the stock
/// pieces the xp lead keeps, 8,690 steel platebodies on 2026-11-28) or can make from the bars it holds or banks (`bars(obj)`: the caller
/// caps them at what the toll reserve leaves, toll.rs), minus what the Buyer holds and other Smiths have claimed. It claims every open
/// order for that ware (up to CLAIM_CAP, its banked pieces and its bars); banked pieces go first, so a kit costs no bars while the bank has
/// it. `held(obj)` counts its pack. None: nothing for the book (stock pieces). A claim whose products were all handed over is closed here.
pub fn make_next(smith: &str, level: u8, held: &dyn Fn(u16) -> u32, banked: &dyn Fn(u16) -> u32, bars: &dyn Fn(u16) -> u32) -> Option<Make> {
    let mut b = BOOK.lock();
    b.claims.retain(|_, c| c.since.elapsed() < CLAIM_MAX);
    let open_n = b.claims.get(smith).map(|c| c.obj).map(|o| ware_demand_orders(&b, o, Instant::now()));
    let bk = &mut *b;
    let mut made_up = None;
    if let Some(c) = bk.claims.get_mut(smith) {
        let h = held(c.obj);
        // (fewer in the pack than were made: the rest were delivered, and the claim shrinks with them; more: made at the anvil or
        // withdrawn from the bank, armour_flow "made" either way)
        if h < c.made { c.n = c.n.saturating_sub(c.made - h); c.made = h; } else { crate::armour_flow::bump("made", (h - c.made) as u64); if h > c.made { made_up = Some(c.obj); } c.made = h; }
        if let Some(o) = made_up { bk.progress.insert(o, Instant::now()); }
        if c.n == 0 { bk.claims.remove(smith); }
        else if let Some(g) = gear::get(c.obj) {
            let need = c.n.saturating_sub(h);
            let withdraw = need.min(banked(c.obj));
            let can = g.smith.as_ref().filter(|sm| sm.level <= level).and_then(|sm| sm.bar.map(|bar| bars(bar) / sm.bars.max(1))).unwrap_or(0);
            let left = (need - withdraw).min(can);
            if left == 0 && withdraw == 0 { c.n = h.min(open_n.unwrap_or(h).max(1)); if h == 0 { bk.claims.remove(smith); return None; } }
            return Some(Make { gear: g, left, held: h, withdraw });
        }
    }
    let now = Instant::now();
    // after a hot reload the claims are gone but the pack still holds the wares: a ware held that fills an open Smith-route
    // order is claimed again as made, whatever the bars (the Smith then delivers it, not wanders on with an orphan)
    let reclaim = b.orders.values().flatten().filter(|o| o.route == Route::Smith && now.duration_since(o.at) < STALE).find_map(|o| acceptable(o, &|x| held(x) > 0));
    if let Some(obj) = reclaim {
        let h = held(obj);
        let n = h.min(ware_demand(&b, smith, obj, now).max(1));
        b.claims.insert(smith.to_string(), Claim { obj, n, made: h, since: now });
        b.log.push(format!("{smith}: SUPPLY smith re-claims {h} {} it holds for the book", name_of(obj)));
        return Some(Make { gear: gear::get(obj)?, left: 0, held: h, withdraw: 0 });
    }
    let mut open: Vec<(Instant, u16)> = vec![];
    for o in b.orders.values().flatten().filter(|o| o.route == Route::Smith && now.duration_since(o.at) < STALE) { open.push((o.placed, o.obj)); }
    open.sort();
    for (_, obj) in open {
        let Some(g) = gear::get(obj) else { continue };
        let Some(sm) = g.smith.as_ref().filter(|sm| sm.col > 0) else { continue };
        let per = sm.bars.max(1);
        // (a banked piece is handed on whatever the Smith's level: no anvil needed)
        let bank_n = banked(obj);
        let can = if sm.level <= level { sm.bar.map(|bar| bars(bar) / per).unwrap_or(0) } else { 0 };
        if can == 0 && bank_n == 0 { continue; }
        let demand = b.orders.values().flatten().filter(|o| o.route == Route::Smith && o.obj == obj && now.duration_since(o.at) < STALE).count() as u32;
        let covered = b.buyer_inv.get(&obj).copied().unwrap_or(0) + b.courier_inv.values().filter(|(t, _)| t.elapsed() < Duration::from_secs(90)).map(|(_, m)| m.get(&obj).copied().unwrap_or(0)).sum::<u32>() + b.claims.values().filter(|c| c.obj == obj).map(|c| c.n).sum::<u32>();
        if demand <= covered { continue; }
        // (wares already in the pack, from before a reload, count toward the claim)
        let h = held(obj);
        let n = (demand - covered).min(CLAIM_CAP).min(can + bank_n + h).max(h);
        let withdraw = (n - h).min(bank_n);
        b.claims.insert(smith.to_string(), Claim { obj, n, made: h, since: now });
        let from = if withdraw > 0 { format!(", {withdraw} from its bank") } else { String::new() };
        b.log.push(format!("{smith}: SUPPLY smith claims {n} {} for the book ({demand} ordered, {covered} covered, {} bars each{from})", g.name, per));
        return Some(Make { gear: g, left: n - h - withdraw, held: h, withdraw });
    }
    None
}
// ---------------------------------------------------------------- bars to the anvils
/// bars the open Smith-route orders would take (a role split input, fleet.rs assign_smith_roles)
pub fn bars_wanted() -> u32 {
    let b = BOOK.lock();
    b.orders.values().flatten().filter(|o| o.route == Route::Smith && o.at.elapsed() < STALE).filter_map(|o| gear::get(o.obj)?.smith.as_ref().map(|sm| sm.bars)).sum()
}
/// The bar the anvils need next: the bar of the oldest open Smith-route order a Smith of `level` can make (what the courier
/// ferries from the furnace), and its cost per piece. None: no such order (the anvils smith iron for xp).
/// every bar the open Smith orders need, oldest order first (one entry per bar). The oldest order alone was a steel kiteshield: every
/// anvil Smith had steel, "no anvil Smith is short", and the mithril orders behind it got no bar run for 70 min (2026-11-24)
pub fn book_bars(level: u8) -> Vec<(u16, u32)> {
    let b = BOOK.lock();
    let mut open: Vec<(Instant, u16)> = b.orders.values().flatten().filter(|o| o.route == Route::Smith && o.at.elapsed() < STALE).map(|o| (o.placed, o.obj)).collect();
    open.sort();
    let mut v: Vec<(u16, u32)> = vec![];
    for (_, obj) in open {
        let Some(sm) = gear::get(obj).and_then(|g| g.smith.as_ref()) else { continue };
        if sm.level <= level && sm.col > 0 { if let Some(bar) = sm.bar { if !v.iter().any(|(x, _)| *x == bar) { v.push((bar, sm.bars)); } } }
    }
    v
}
/// the bar desk at the anvils (ToPartner, owner = the stationed courier): the bars the courier ferried, to an anvil Smith
/// with none
pub fn anvil_bar_desk() -> DeskSpec {
    DeskSpec { level: 0, name: "bar_anvil", flow: Flow::ToPartner, at: STATION, radius: 12, timeout: Duration::from_secs(12), requeue: Requeue::Always }
}
/// the most notes one anvil Smith takes from a run (the rest go to the next Smith short of bars); ANVIL_BUF is what it keeps ahead
pub const BAR_GIVE: u32 = 60;
/// what the courier hands an anvil Smith: its noted bars (one slot: the Smith needs a free one or a stack of that note), at most
/// BAR_GIVE; all of them (offer-all) when that is what it holds. Unnoted bars left from before the noted carry go the same way,
/// as many as the Smith's pack has room for.
pub fn anvil_bar_load(s: &Shared, _: &DeskSpec, partner: &str) -> Option<Load> {
    let owner = station_courier(s)?;
    let c = s.live.get(&owner)?;
    let p = s.live.get(partner)?;
    let count = |inv: &[(u16, u32)], o: u16| inv.iter().filter(|(x, _)| *x == o).map(|(_, n)| *n).sum::<u32>();
    let used = p.inv.iter().filter(|(_, n)| *n > 0).count();
    let objs = crate::fleet::BARS.iter().flat_map(|b| [crate::fleet::bar_cert(*b), *b]);
    // (only bars the Smith's level can use: adamant bars handed to a 67 sat in its bank, slice 4)
    let lvl = crate::fleet::smith_level(s, partner);
    let (obj, have) = objs.map(|o| (o, count(&c.inv, o))).map(|(o, n)| (o, crate::fleet::bar_type(o).map_or(n, |b| crate::fleet::iron_share(s, partner, b, n)))).filter(|(o, n)| *n > 0 && crate::fleet::bar_type(*o).is_some_and(|b| crate::fleet::smiths_bar(lvl, b)
        // (only a bar it wants: Zed Cooper queued for adamant and was handed 60 steel notes, the 88s' banks hold 5.6k steel while the xp lead waited, 2026-12-13)
        && crate::fleet::bars_all_of(s, partner, b) < crate::fleet::anvil_buf_for(s, partner, b)))
        .max_by_key(|(o, n)| (crate::fleet::bar_type(*o) != Some(*o), *n))?;
    let noted = crate::fleet::bar_type(obj) != Some(obj);
    let room = if noted { if used < 28 || count(&p.inv, obj) > 0 { u32::MAX } else { 0 } } else { 28usize.saturating_sub(used).saturating_sub(2) as u32 };
    let n = have.min(room).min(if noted { BAR_GIVE } else { 20 });
    if n == 0 { return None; }
    // (0 offers all it holds: only when the share is all of it, not after the lead's reserve was taken off)
    Some(vec![(obj, if n == count(&c.inv, obj) { 0 } else { n })])
}

// ---------------------------------------------------------------- Smith → courier handover
/// where the armour courier stands: between the Varrock west anvils (3188, 3421-3426) and the bank (3186, 3436)
pub const STATION: (i32, i32) = (3188, 3430);
/// the handover desk (ToOwner): the Smiths hand the finished book wares to the courier stationed here
pub fn ware_desk() -> DeskSpec {
    DeskSpec { level: 0, name: "ware_in", flow: Flow::ToOwner, at: STATION, radius: 12, timeout: Duration::from_secs(15), requeue: Requeue::IfHolding }
}
/// the courier's slots used before it takes no more wares at the anvils (a rune kit, food and coins ride in the rest)
pub const COURIER_FULL: usize = 20;
/// The wares of `objs` that fill an open order now, plus the one a claim holds: what a Smith keeps in its pack through the
/// bank steps (never deposited: the iron xp products are combat gear too, so "any combat piece" would keep them all)
pub fn keep_wares(smith: &str, objs: &[u16], held: &dyn Fn(u16) -> u32) -> Vec<u16> {
    let b = BOOK.lock();
    let now = Instant::now();
    let mut v: Vec<u16> = b.orders.values().flatten().filter_map(|o| acceptable(o, &|x| objs.contains(&x))).collect();
    if let Some(c) = b.claims.get(smith) { if objs.contains(&c.obj) { v.push(c.obj); } }
    v.sort(); v.dedup();
    // not more than the open orders (and its claim) can use: a Smith holding 21 kiteshields for a few orders banks them (a pack
    // full of wares left no room for hammer and bars: a bank step that changed nothing, the 2026-11-22 livelock)
    v.retain(|&obj| held(obj) <= ware_demand(&b, smith, obj, now).max(1));
    v
}
/// how many of `obj` the open Smith-route orders (and the Smith's own claim) can still use
fn ware_demand(b: &Book, smith: &str, obj: u16, now: Instant) -> u32 {
    ware_demand_orders(b, obj, now).max(b.claims.get(smith).filter(|c| c.obj == obj).map_or(0, |c| c.n))
}
fn ware_demand_orders(b: &Book, obj: u16, now: Instant) -> u32 {
    b.orders.values().flatten().filter(|o| o.route == Route::Smith && now.duration_since(o.at) < STALE && acceptable(o, &|x| x == obj) == Some(obj)).count() as u32
}
/// The wares of `held` (obj → count) that fill open orders, one per order (the same order-by-order count the Buyer's shopping
/// does), at most `room` pieces: what a Smith hands the courier. A Smith that made 27 platelegs for a few orders keeps the rest
/// (a pack of pieces is a slot each, and the courier's pack held fewer: every handover with such a Smith closed without the load).
pub fn wanted_counts(held: &HashMap<u16, u32>, room: usize) -> Load {
    let b = BOOK.lock();
    let mut left = held.clone();
    let mut got: HashMap<u16, u32> = HashMap::new();
    let mut names: Vec<&String> = b.orders.keys().collect(); names.sort();
    'o: for n in names {
        for o in &b.orders[n] {
            if got.values().sum::<u32>() as usize >= room { break 'o; }
            if let Some(x) = acceptable(o, &|obj| left.get(&obj).is_some_and(|c| *c > 0)) { *left.get_mut(&x).unwrap() -= 1; *got.entry(x).or_default() += 1; }
        }
    }
    let mut v: Load = got.into_iter().collect(); v.sort(); v
}
/// free slots of the courier at the anvils (28 less its pack)
/// (less COURIER_RESERVE: its food, rune kit and bars ride in the rest: a courier filled to the last slot by the Smiths could not buy
/// its runes, "no inventory space", 2026-11-22)
fn courier_room(s: &Shared, courier: &str) -> usize { 28usize.saturating_sub(COURIER_RESERVE + s.live.get(courier).map_or(28, |l| l.inv.iter().filter(|(_, c)| *c > 0).count())) }
const COURIER_RESERVE: usize = 7;
/// the wares of `objs` that fill an open order (a Smith's keep list)
pub fn wanted_wares(objs: &[u16]) -> Vec<u16> {
    let b = BOOK.lock();
    let mut v: Vec<u16> = b.orders.values().flatten().filter_map(|o| acceptable(o, &|x| objs.contains(&x))).collect();
    v.sort(); v.dedup(); v
}
fn held_objs(w: &World) -> Vec<u16> { w.inv.slots.iter().flatten().map(|(o, _)| *o).collect() }
/// the wares a Smith's pack holds for the book (in a trade window, its offer counts)
pub fn smith_wares(w: &World) -> Vec<u16> {
    let mut o = held_objs(w); if crate::army::in_trade(w) { o.extend(w.trade_mine.slots.iter().flatten().map(|(x, _)| *x)); } wanted_wares(&o)
}
/// How many book wares a courier holds, by obj; refreshes what the book counts as covered (`make_next`)
pub fn report_held(name: &str, w: &World) -> u32 {
    let held: HashMap<u16, u32> = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).fold(HashMap::new(), |mut m, (o, n)| { *m.entry(*o).or_default() += *n; m });
    let n = held.values().sum();
    BOOK.lock().courier_inv.insert(name.to_string(), (Instant::now(), held));
    n
}
/// the armour couriers: the online Carriers but the iron shipper (courier.rs)
pub fn couriers(s: &Shared) -> Vec<String> {
    let ship = crate::courier::shipper(s);
    let mut v: Vec<String> = s.roster.iter().filter(|m| m.job == Job::Carrier && !m.retired && !crate::courier::special(m) && ship.as_deref() != Some(m.name.as_str()) && s.live.get(&m.name).is_some_and(|l| l.online)).map(|m| m.name.clone()).collect();
    v.sort(); v
}
/// the courier that takes wares at the anvils now: stationed there (on the ground floor, in the desk's reach) with room;
/// the first by name. None: the Smiths keep smithing and hold their wares.
pub fn station_courier(s: &Shared) -> Option<String> {
    let spec = ware_desk();
    let here = |n: &String| s.live.get(n).is_some_and(|l| l.pos.is_some_and(|(x, z, lv)| lv == 0 && (x - spec.at.0).abs().max((z - spec.at.1).abs()) <= spec.radius));
    let bars = |n: &String| s.live.get(n).map_or(0, |l| l.inv.iter().filter(|(o, _)| crate::fleet::bar_type(*o).is_some()).map(|(_, c)| *c).sum::<u32>());
    let at: Vec<String> = couriers(s).into_iter().filter(|n| here(n)).collect();
    // a turn in progress keeps its owner: the offered stack is out of its pack while it sits in the window, and a courier with
    // "no bars" lost the desk to the next by name mid-trade
    for k in ["bar_anvil", "ware_in"] {
        if let Some(o) = s.desks.get(k).filter(|d| d.current.is_some()).and_then(|d| d.owner.as_ref()) { if at.contains(o) { return Some(o.clone()); } }
    }
    // a courier back with bars an anvil Smith here would take owns the desk (it hands them out first)
    let wanted = |n: &String| bars(n) > 0 && s.live.get(n).is_some_and(|l| crate::fleet::station_wants_bars(s, &|b| l.inv.iter().any(|(o, c)| *c > 0 && crate::fleet::bar_type(*o) == Some(b))));
    if let Some(n) = at.iter().find(|n| wanted(n)) { return Some(n.clone()); }
    // else the one with the most room for wares (ties: first by name). Bars nobody wants never own it: all three couriers held
    // ~300 steel notes, the first by name had 0 room, and every handover was empty (handed 0 for 25 min, 2026-11-24)
    at.iter().map(|n| (courier_room(s, n), n)).filter(|(r, _)| *r > 0).max_by_key(|(r, n)| (*r, std::cmp::Reverse(*n))).map(|(_, n)| n.clone())
}
/// the desk's load: the wares the Smith holds for open orders (as many as the courier has room for)
pub fn ware_load(s: &Shared, _: &DeskSpec, partner: &str) -> Option<Load> {
    let l = s.live.get(partner)?;
    let mut held: HashMap<u16, u32> = HashMap::new();
    for (o, n) in l.inv.iter().filter(|(_, n)| *n > 0) { *held.entry(*o).or_default() += *n; }
    let owner = station_courier(s)?;
    let v = wanted_counts(&held, courier_room(s, &owner));
    (!v.is_empty()).then_some(v)
}
/// a Smith waiting this long at the desk without a trade lets go for HAND_REST (no courier answering, a failed window)
const HAND_WAIT: Duration = Duration::from_secs(150);
const HAND_REST: Duration = Duration::from_secs(300);
static HAND: LazyLock<Mutex<HashMap<String, (Instant, usize)>>> = LazyLock::new(Default::default);
/// A Smith holding wares at the anvils with a courier stationed there: (the courier, the load to hand over). The think runs
/// the desk (`partner_tick`) instead of the plan while this is Some.
pub fn handover(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<(String, Load)> {
    let spec = ware_desk();
    let objs = smith_wares(w);
    if objs.is_empty() { HAND.lock().remove(name); return None; }
    if !w.pos().is_some_and(|(x, z, l)| l == 0 && (x - spec.at.0).abs().max((z - spec.at.1).abs()) <= spec.radius) { return None; }
    // (Shared before any module static: never lock Shared with one held)
    // (a silent None here hid the 2026-11-24 stall: say why a Smith holding wares at the desk hands nothing, every 2 min)
    let blocked = |why: String| {
        static NOTE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
        let mut nt = NOTE.lock();
        if nt.get(name).is_none_or(|t| t.elapsed() > Duration::from_secs(120)) { nt.insert(name.to_string(), Instant::now()); drop(nt); ev(format!("{name}: SUPPLY handover blocked: {} wares held, {why}", objs.len())); }
    };
    let (owner, room) = { let s = sh.lock(); match station_courier(&s) { Some(o) => { let r = courier_room(&s, &o); (Some(o), r) } None => (None, 0) } };
    let Some(owner) = owner else { blocked("no station courier (none here with room or bars a Smith wants)".into()); return None };
    let mut held: HashMap<u16, u32> = HashMap::new();
    // (trade_mine keeps the last offer after the window closes: counted outside a trade it was a phantom ware)
    let offered = if crate::army::in_trade(w) { w.trade_mine.slots.iter().flatten().copied().collect::<Vec<_>>() } else { vec![] };
    for (o, n) in w.inv.slots.iter().flatten().chain(offered.iter()) { *held.entry(*o).or_default() += *n; }
    let load = wanted_counts(&held, room);
    if load.is_empty() { blocked(format!("owner {owner} has room {room}")); return None; }
    let n = load.len();
    let mut h = HAND.lock();
    let e = h.entry(name.to_string()).or_insert((Instant::now(), n));
    if e.1 != n { *e = (Instant::now(), n); }
    if e.0.elapsed() > HAND_WAIT + HAND_REST { *e = (Instant::now(), n); }
    if e.0.elapsed() > HAND_WAIT {
        static NOTE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
        let mut nt = NOTE.lock();
        if nt.get(name).is_none_or(|t| t.elapsed() > Duration::from_secs(120)) { nt.insert(name.to_string(), Instant::now()); drop(nt); ev(format!("{name}: SUPPLY handover resting: waited {} s at the desk with {n} wares for {owner}, no trade", e.0.elapsed().as_secs())); }
        return None;
    }
    Some((owner, load))
}
/// The Smith's claimed ware (the anvil menu click reads its position)
pub fn making(smith: &str) -> Option<&'static Gear> { BOOK.lock().claims.get(smith).and_then(|c| gear::get(c.obj)) }
/// The Buyer's think (session loop): serve the desk when anyone's in line, else plan the next buy.
/// tripwire: the Buyer's ladder wares (inventory + its trade offer) and the desk's completed trades at the last think
static TRIP_WIRE: Mutex<Option<(u32, u64)>> = Mutex::new(None);
fn tripwire(name: &str, w: &World, exec: &Exec, sh: &Arc<Mutex<Shared>>) {
    // (not around a trade window: an offered item shows in both inventory and offer for a frame, a false alarm)
    if crate::army::in_trade(w) { *TRIP_WIRE.lock() = None; return; }
    let held: u32 = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).map(|(_, n)| *n).sum();
    let done = sh.lock().desks.get(give_desk(name, HUB).name).map(|d| d.done).unwrap_or(0);
    let mut t = TRIP_WIRE.lock();
    if let Some((h0, d0)) = *t {
        // fewer wares, and no handout completed since: lost (two mithril scimitars vanished, 2026-11-18/19)
        if held < h0 && done == d0 && !w.recent.iter().rev().take(4).any(|(_, m)| m.contains("Accepted trade")) {
            let msgs: Vec<&str> = w.recent.iter().rev().take(6).map(|(_, m)| m.as_str()).collect();
            ev(format!("{name}: SUPPLY LOST a ware ({h0} → {held}) without a handout: exec {}, main_if {:?}, at {:?}, last msgs {:?}", exec.describe(), w.main_if, w.pos(), msgs));
        }
    }
    *t = Some((held, done));
}

/// A random event's pocket (Old Man's maze, mime stage): no job plan there, the event handler plans.
pub(crate) fn in_event_region(w: &World) -> bool { matches!(w.region(), Region::Maze | Region::MimeStage) }

pub fn buyer_tick(name: &str, m: &Member, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, coin: &mut DeskCtl) {
    // travel within web walking's danger caps: the RC army's "fast" mode (session default for non-fleet jobs) ignores
    // them, and Flint died 4 times chasing Steels (Catherby, 2847,3476), dropping two mithril scimitars and ~30k coins
    exec.fast = false;
    tripwire(name, w, exec, sh);
    { let mut b = BOOK.lock(); let prev = std::mem::take(&mut b.buyer_inv); let now = Instant::now(); b.buyer_inv = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).fold(HashMap::new(), |mut m, (o, n)| { *m.entry(*o).or_default() += *n; m });
        let up: Vec<u16> = b.buyer_inv.iter().filter(|(o, n)| **n > prev.get(*o).copied().unwrap_or(0)).map(|(o, _)| *o).collect();
        for o in up { b.progress.insert(o, now); } }
    stuck_note(name, w, sh, || { let b = BOOK.lock(); format!("buyer: deliver {:?}, exec {}", b.delivers.get(name).map(|d| (&d.to, d.obj, d.serving.map(|t| t.elapsed().as_secs()))), exec.describe()) });
    // coins: on the treasury's book (fleet.coin_need, set by want_coins) and at its spot → the coin_out desk's partner
    let cout = crate::fleet::coin_out_desk();
    let (target, treasurer) = { let s = sh.lock(); (s.fleet.coin_need.get(name).copied(), crate::fleet::treasurer(&s)) };
    if let Some(target) = target {
        let in_coin_trade = crate::army::in_trade(w) && coin.seen().is_some();
        if w.inv.count(COINS) >= target && !crate::army::in_trade(w) {
            sh.lock().fleet.coin_need.remove(name);
            crate::desk::leave(sh, &cout, name);
            ev(format!("{name}: SUPPLY coins from the treasury: holding {}", w.inv.count(COINS)));
        } else if let Some(t) = treasurer {
            let at_spot = w.region() == Region::Surface && w.dist(cout.at.0, cout.at.1) <= cout.radius;
            if at_spot && (!exec.busy() || in_coin_trade) { crate::desk::partner_tick(name, &t, &cout, &vec![(COINS, 0)], w, out, sh, coin); return; }
        }
    } else if crate::desk::in_line(sh, &cout, name) && !crate::army::in_trade(w) { crate::desk::leave(sh, &cout, name); }
    // a delivery (a shop buy for an orderer) under way, or its trade
    if deliver_serve(name, w, out, exec, sh, ctl) { return; }
    if exec.busy() || trading_now(name, w, ctl) { return; }
    if in_event_region(w) { return; } // the maze / mime stage belongs to EventCtl: a hub trip from there has no path (Flint relog loop, 2026-11-24)
    if let Some(v) = buyer_plan(m, w, &exec.routes, sh) { if !v.is_empty() { exec.set(v); } }
}

/// a trade window up, or just closed (3 s after any trade window, ours or not: a declined window closes a tick before the
/// offered ware comes back, and that one think read "nothing left to give", dropped the delivery and walked to Zeke's for
/// another, 5 min, 2026-11-19)
fn trading_now(name: &str, w: &World, ctl: &DeskCtl) -> bool {
    if crate::army::in_trade(w) { LAST_WINDOW.lock().insert(name.to_string(), Instant::now()); }
    let after_window = LAST_WINDOW.lock().get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    crate::army::in_trade(w) || after_window || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3))
}

/// who `name` is delivering to now
pub fn delivering_to(name: &str) -> Option<String> { BOOK.lock().delivers.get(name).map(|d| d.to.clone()) }

/// Is `name` giving a delivery right now: a delivery to a target within SERVE, or its trade window? (the session skips its
/// own plan for that, and `deliver_serve` runs the trade)
pub fn giving(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> bool {
    let Some(to) = BOOK.lock().delivers.get(name).map(|d| d.to.clone()) else { return false };
    if crate::army::in_trade(w) { return true; }
    let (Some((x, z, l)), Some((tx, tz, tl))) = (w.pos(), sh.lock().live.get(&to).filter(|l| l.online).and_then(|l| l.pos)) else { return false };
    tl == l && (tx - x).abs().max((tz - z).abs()) <= SERVE
}

/// The deliverer's side of a delivery (the Buyer's think and a Smith's): the trade in progress, or standing beside the
/// orderer to serve it, or giving up on it. True when it took this think.
pub fn deliver_serve(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) -> bool {
    let trading = trading_now(name, w, ctl);
    // (a window that sits open 6 s with nothing offered: what the deliverer holds, and where its exec and offer stand)
    stuck_note(name, w, sh, || format!("deliverer: holds {:?}, offered {:?}, exec {}, ctl seen {:?} ms", items(&w.inv), items(&w.trade_mine), exec.describe(), ctl.seen().map(|t| t.elapsed().as_millis())));
    // a delivery under way: where its orderer is now
    // nothing left to give this orderer (it's ours no more, or the order changed): drop the delivery
    let d = {
        let mut b = BOOK.lock();
        // (what we hold counts our open offer: in the trade the ware sits there, and the frame between the two trade screens
        // read "nothing to give", dropped the delivery, and the confirm screen waited out the 20 s watchdog with nobody
        // accepting on our side: Ada, Ula, 2026-11-19)
        let ok = b.delivers.get(name).is_some_and(|d| b.orders.get(&d.to).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) + if crate::army::in_trade(w) { w.trade_mine.count(obj) } else { 0 } > 0).is_empty()));
        if !ok && !trading { b.delivers.remove(name); }
        b.delivers.get(name).cloned()
    };
    let run = |x: i32, z: i32, w: &World, out: &mut Out, ctl: &mut DeskCtl| {
        BOOK.lock().near.insert(name.to_string(), Instant::now());
        reached(name);
        crate::desk::owner_tick(name, &[&give_desk(name, (x, z))], w, out, sh, ctl, &|s: &Shared, _: &DeskSpec, p: &str| load_for(s, name, p));
    };
    // our supply trade under way (the desk saw its window lately): the desk runs it to the end, delivery or not
    if trading && ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
        if let Some((x, z, _)) = w.pos() { run(x, z, w, out, ctl); return true; }
    }
    if let (Some(d), Some((x, z, lv))) = (d, w.pos()) {
        let tpos = sh.lock().live.get(&d.to).filter(|l| l.online).and_then(|l| l.pos);
        match tpos {
            Some((tx, tz, tl)) if tl == lv && (tx - x).abs().max((tz - z).abs()) <= SERVE => {
                // overdue (beside them SERVE_MAX, or DELIVER_MAX in all): give up, skip them a while, walk on
                let serving = { let mut b = BOOK.lock(); b.delivers.get_mut(name).map(|d| *d.serving.get_or_insert_with(Instant::now)).unwrap_or_else(Instant::now) };
                if !trading && (serving.elapsed() > SERVE_MAX || d.since.elapsed() > DELIVER_MAX) {
                    { let mut b = BOOK.lock(); b.delivers.remove(name); b.skip.insert(d.to.clone(), Instant::now() + SKIP_FOR); }
                    ev(format!("{name}: SUPPLY gave up delivering to {} (beside them {} s, {} s in all); skipping them {} min", d.to, serving.elapsed().as_secs(), d.since.elapsed().as_secs(), SKIP_FOR.as_secs() / 60));
                    crate::desk::leave(sh, &give_desk(name, (x, z)), &d.to);
                    return true;
                }
                // close: stop walking, serve from here
                if exec.busy() && !trading && exec.label().starts_with("travel") { exec.set(vec![]); }
                if !exec.busy() || trading { run(x, z, w, out, ctl); return true; }
            }
            // the orderer walked on: re-aim the trip (a travel's goal is fixed when it starts)
            Some((tx, tz, _)) if exec.busy() && !trading && exec.label().starts_with("travel") && { let g = deliver_goal(tx, tz); (g.0 - d.goal.0).abs().max((g.1 - d.goal.1).abs()) > 10 } => { exec.set(vec![]); }
            _ => {}
        }
    }
    false
}

/// The Buyer's next step. Some(empty) = stand (at the desk).
fn buyer_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let now = Instant::now();
    // stranded west of White Wolf Mountain without the two boat fares: every trip east is refused as exposed (332 > 330 for Flint at
    // Ardougne with 30 coins, all trips failed and relogged for hours, 2026-11-21). Earn the fares first, as the fleet's workers do.
    if w.region() == Region::Surface && w.pos().is_some_and(|p| p.0 < 2850) && w.inv.count(COINS) < 2 * crate::fleet::BOAT_FARE + 10 {
        if let Some(v) = crate::fleet::earn_fare(w, rt) { sh.lock().live.entry(m.name.clone()).or_default().state = "earning the boat fare".into(); return Some(v); }
    }
    // what the book wants that we don't hold, per ware (cheapest first: more fighters are unlocked by a cheap one)
    let (need, trip) = {
        let mut b = BOOK.lock();
        b.orders.retain(|_, v| { v.retain(|o| now.duration_since(o.at) < STALE); !v.is_empty() });
        let live: HashSet<String> = b.orders.keys().cloned().collect();
        b.ready.retain(|n, _| live.contains(n));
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
        // (Smith-route orders are the Smiths': they deliver what they make themselves)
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
        let coming = b.ready.iter().filter(|(_, f)| f.contains(&m.name)).any(|(n, _)| b.orders.get(n).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) > 0).is_empty()));
        (if coming { vec![] } else { need }, b.dear.clone())
    };
    // deliveries first: the orderer nearest to us whose item we hold, on the ground floor of the surface
    if let Some(v) = deliver_plan(&m.name, w, sh) { return Some(v); }
    let Some(&(x, n)) = need.first() else {
        // nothing to buy: stand at the desk (spend the treasury's coins on nothing)
        sh.lock().fleet.coin_need.remove(&m.name);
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
    sh.lock().fleet.coin_need.remove(&m.name);
    if w.region() != Region::Surface || w.dist(shop.at[0], shop.at[1]) > 4 { return Some(vec![Action::Travel(Goal::near(0, shop.at[0], shop.at[1], 3))]); }
    let target = w.inv.count(x.obj) + n;
    BOOK.lock().trip = Some((x.obj, w.inv.count(x.obj), target, Instant::now(), w.msg_seq));
    ev(format!("{}: SUPPLY buying {n} {} at the shop at {},{} (holding {} coins)", m.name, x.name, shop.at[0], shop.at[1], w.inv.count(COINS)));
    Some(vec![Action::Shop { npc: shop.npc, sell: vec![], buy: Some((x.obj, shop.slot)), until: Cond::AtLeast(x.obj, target), timeout: 25 }])
}

/// Where a courier walks for an orderer at (x, z): the orderer itself, except at the Wilderness hobgoblin camp (z >= 3740), where the
/// hobgoblins (npc 122) mauled the courier at the pen and it fled deeper (Mira Tanner to 3057,3771, no teleports, adamant med helms
/// for Cy and Pip undelivered 59 min, 2026-11-25). It waits at the loot runner's meet spot south of the mine, which the Steels pass
/// on every loot trip.
fn deliver_goal(x: i32, z: i32) -> (i32, i32) { if z >= 3740 && (3060..=3115).contains(&x) { crate::courier::loot::PENS[1].3 } else { (x, z) } }

/// The meet spot a courier is waiting at for orderer `name` (a Steel deep in the Wilderness pen, deliver_goal): the courier stands
/// within SERVE of it (Delivery.at_meet), so the Steel walks there (farm.rs fighter_plan). Fen Steel
/// never left the pen and the courier gave up after 480 s, 2026-11-25.
pub fn courier_waiting(name: &str, w: &World) -> Option<(i32, i32)> {
    let (x, z, _) = w.pos()?;
    let goal = BOOK.lock().delivers.values().find(|d| d.to == name && d.at_meet).map(|d| d.goal)?;
    ((goal.0 - x).abs().max((goal.1 - z).abs()) > 3).then_some(goal)
}

/// The next delivery step of a deliverer (the Buyer, a Smith): Some(walk to the orderer) / Some(empty: there, serving);
/// None = nothing to deliver (no orderer it holds a ware for is deliverable now: it keeps the ware and moves on).
pub fn deliver_plan(name: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let now = Instant::now();
    let me = w.pos()?;
    let live: HashMap<String, (i32, i32, u8)> = { let s = sh.lock(); s.live.iter().filter(|(_, l)| l.online).filter_map(|(n, l)| l.pos.map(|p| (n.clone(), p))).collect() };
    // read under Shared BEFORE taking BOOK: Shared then BOOK is the order (status() runs under Shared). Locking Shared with BOOK held
    // deadlocked the whole army against the status writer (all 4 workers parked, rcarmy.json stale 15 min, 2026-11-19 16:33)
    let unsafe_now = { let s = sh.lock(); s.live.get(name).map(|l| (l.fails, l.last_error.contains("no safe path"))) };
    let mut b = BOOK.lock();
    b.skip.retain(|_, t| now < *t);
    // the current one: still wanted, still ours to give, not overdue
    if let Some(d) = b.delivers.get(name).cloned() {
        let ok = b.ready.get(&d.to).is_some_and(|f| f.contains(name)) && b.orders.get(&d.to).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) > 0).is_empty());
        if !ok {
            let rdy = b.ready.get(&d.to).is_some_and(|f| f.contains(name));
            let open = b.orders.get(&d.to).is_some_and(|o| !gives(o, &|obj| w.inv.count(obj) > 0).is_empty());
            let at = live.get(&d.to).copied();
            b.log.push(format!("{name}: SUPPLY delivery to {} dropped after {} s: ready-for-us {rdy}, order we can fill {open}, they are at {at:?}, we are at {me:?}", d.to, now.duration_since(d.since).as_secs()));
            b.delivers.remove(name);
        }
        else if now.duration_since(d.since) > DELIVER_MAX {
            b.delivers.remove(name); b.skip.insert(d.to.clone(), now + SKIP_FOR);
            b.log.push(format!("{name}: SUPPLY gave up delivering to {} after {} s; skipping them {} min", d.to, DELIVER_MAX.as_secs(), SKIP_FOR.as_secs() / 60));
        }
    }
    // the last trip to them failed as unsafe (Live.last_error, set by the session on an exec failure): skip them a while
    if let (Some(d), Some((fails, true))) = (b.delivers.get(name).cloned(), unsafe_now) {
        if b.unsafe_seen.get(name) != Some(&fails) {
            b.unsafe_seen.insert(name.to_string(), fails);
            b.delivers.remove(name); b.skip.insert(d.to.clone(), now + SKIP_FOR);
            b.log.push(format!("{name}: SUPPLY no safe path to {}; skipping them {} min", d.to, SKIP_FOR.as_secs() / 60));
        }
    }
    if !b.delivers.contains_key(name) {
        let mut cands: Vec<(i32, String, u16)> = b.ready.iter().filter(|(n, f)| f.contains(name) && !b.skip.contains_key(*n) && !b.delivers.iter().any(|(o, d)| o != name && &d.to == *n))
            .filter_map(|(n, _)| { let o = b.orders.get(n)?; let p = live.get(n)?; let g = *gives(o, &|obj| w.inv.count(obj) > 0).first()?; (p.2 == 0 && p.1 < 6400 && (p.0 < WEST_OF) == (me.0 < WEST_OF)).then(|| ((p.0 - me.0).abs().max((p.1 - me.1).abs()), n.clone(), g)) })
            .collect();
        cands.sort();
        let (_, to, obj) = cands.into_iter().next()?;
        let p = live.get(&to)?;
        b.log.push(format!("{name}: SUPPLY delivering {} to {to} at {},{} ({} tiles)", name_of(obj), p.0, p.1, (p.0 - me.0).abs().max((p.1 - me.1).abs())));
        b.delivers.insert(name.to_string(), Delivery { to, obj, since: now, goal: (p.0, p.1), serving: None, at_meet: false });
    }
    let d = b.delivers.get_mut(name)?;
    let (tx, tz, tl) = *live.get(&d.to)?;
    // they went upstairs or underground (a quest dungeon): try someone else, them again in 5 min (Flint retried Eli in a
    // dungeon at 3038,9581 for minutes: "no safe path", 2026-11-19)
    if tl != 0 || tz >= 6400 {
        let to = d.to.clone();
        b.delivers.remove(name); b.skip.insert(to.clone(), now + Duration::from_secs(300));
        b.log.push(format!("{name}: SUPPLY {to} left the surface ({tx},{tz} level {tl}); skipping them 5 min"));
        return Some(vec![]);
    }
    if tl == me.2 && (tx - me.0).abs().max((tz - me.1).abs()) <= SERVE { return Some(vec![]); }
    let (gx, gz) = deliver_goal(tx, tz);
    d.goal = (gx, gz);
    d.at_meet = (gx, gz) != (tx, tz) && tl == me.2 && (gx - me.0).abs().max((gz - me.1).abs()) <= SERVE;
    Some(vec![Action::Travel(Goal::near(0, gx, gz, 2))])
}

/// A courier's wares split by the book: (how many fill an open order, the objs no open order wants). The dead ones (iron pieces made
/// for orders that went to steel and mithril since) filled the pack: held > 0 forever, so the bar run never started and the pack had
/// no room for the Smiths (live 2026-11-22: Tia Turner 9 and Wren Chandl 8 dead wares, ware_in 0 for 30 min).
pub fn ware_split(w: &World) -> (u32, Vec<u16>) {
    let held: HashMap<u16, u32> = w.inv.slots.iter().flatten().filter(|(o, _)| is_book_ware(*o)).fold(HashMap::new(), |mut m, (o, n)| { *m.entry(*o).or_default() += *n; m });
    let want: HashMap<u16, u32> = wanted_counts(&held, 28).into_iter().collect();
    let mut dead: Vec<u16> = held.keys().filter(|o| !want.contains_key(o)).copied().collect(); dead.sort();
    (want.values().sum(), dead)
}
// ---------------------------------------------------------------- the Champions' Guild: a Steel's own rune buys
// (user 2026-11-25, "yes build it": rune gear for the 20 Steels from the Treasurer's coins.) Scavvo's rune store and Valaine's
// shop are upstairs in the guild, behind a door that wants 32 quest points both ways (champions_guild.rs2); the Buyer has none,
// so a Steel with the points buys its own Guild-route order (`order_for`): coins from the Treasurer (rcarmy's coin_out partner
// block, `guild_coins`), up the guild stairs, buy one, wear it (`equip_pick`), bank the piece it replaced. Prices at full stock
// (shop.rs2 calc_shop_value): Scavvo sells at cost (rune sword 20,800, chainbody 50,000, platelegs/plateskirt 64,000), Valaine at
// 1.3x (adamant platebody 16,640). Stock 1 each, one back at every `tick % restock == 0` (10,000-15,000 ticks: 1.7-2.5 h), so
// one Steel claims a ware at a time, and a visit that buys it or finds it gone leaves it alone for GUILD_RETRY.
// Deaths: the engine keeps the 3 priciest items by cost (death.rs2, never skulled), and the guild sells a Steel at most 3 pieces
// (weapon, body, legs; never both legs pieces: the second doesn't beat the first): a death anywhere, the Wilderness pen too,
// keeps them. So rune is worn everywhere.
/// most coins the guild buys may spend in all (this pass; the ledger survives restarts)
pub const GUILD_CAP: u32 = 3_000_000;
/// the quest points varp (%qp, transmitted)
const QP_VARP: u16 = 101;
/// a ware bought or found sold out is left for this long (the restock phase is the server's tick count, unknown to us)
const GUILD_RETRY: Duration = Duration::from_secs(20 * 60);
/// a Steel's claim on a ware (one buyer at a time: stock 1) lapses after this
const GUILD_CLAIM: Duration = Duration::from_secs(20 * 60);
/// the treasury refused us: no guild buy for this long (3 min: every reload's first thinks read the Treasurer "offline")
const GUILD_REFUSED: Duration = Duration::from_secs(3 * 60);
/// coins carried over the price (the rest rides along to the pen)
const GUILD_MARGIN: u32 = 100;
/// more coins than this with no guild buy open (a sold-out visit's 50-64k) go to the bank: carried to the Wilderness pen they
/// are the first thing a death drops (bank non-essentials). The next buy withdraws them before asking the Treasurer.
const GUILD_COIN_KEEP: u32 = 15_000;
/// outside the guild's door (3191,3363, north wall)
pub const GUILD_OUT: (i32, i32) = (3191, 3366);
const LEDGER: &str = ".tui/rune-buys.json";
#[derive(Default)]
struct Guild {
    /// ware → (the Steel buying it, since)
    claims: HashMap<u16, (String, Instant)>,
    /// Steel → its shop step: (ware, msg seq, price, the piece it replaces)
    trip: HashMap<String, (u16, u64, u32, Option<u16>)>,
    /// Steel → coins it collects at the treasury
    coins: HashMap<String, u32>,
    refused: HashMap<String, Instant>,
    /// Steel → (the replaced piece, since): banked after the buy
    bank_old: HashMap<String, (u16, Instant)>,
    visits: u64, misses: u64,
}
/// a guild buy (the ledger, `.tui/rune-buys.json`): who, the ware, the price, epoch s
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct GuildBuy { who: String, item: String, obj: u16, price: u32, at: u64 }
static GUILD_LEDGER: LazyLock<Mutex<Vec<GuildBuy>>> = LazyLock::new(|| {
    Mutex::new(if cfg!(test) { vec![] } else { std::fs::read_to_string(LEDGER).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() })
});
fn guild_spent() -> u32 { GUILD_LEDGER.lock().iter().map(|b| b.price).sum() }
/// ware → not before (epoch s): bought or found sold out. In `.tui/rune-next.json`: kept in memory, every hot reload (other agents
/// deploy every ~10 min) sent a Steel up for a piece bought or found gone minutes before (Ada, Lux, Pip, 2026-11-25)
const NEXT_FILE: &str = ".tui/rune-next.json";
static GUILD_NEXT: LazyLock<Mutex<HashMap<u16, u64>>> = LazyLock::new(|| {
    Mutex::new(if cfg!(test) { HashMap::new() } else { std::fs::read_to_string(NEXT_FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() })
});
fn guild_next_set(obj: u16, at: u64) {
    let mut n = GUILD_NEXT.lock();
    n.insert(obj, at);
    if !cfg!(test) { if let Ok(j) = serde_json::to_string(&*n) { let tmp = format!("{NEXT_FILE}.tmp"); if std::fs::write(&tmp, j).is_ok() { let _ = std::fs::rename(&tmp, NEXT_FILE); } } }
}
fn guild_open(obj: u16) -> bool { GUILD_NEXT.lock().get(&obj).is_none_or(|t| crate::army::epoch() >= *t) }
/// coins left under GUILD_CAP (the book's Sources: a dearer guild ware is not ordered)
fn guild_left() -> u32 { GUILD_CAP.saturating_sub(guild_spent()) }
fn guild_record(b: GuildBuy) {
    let mut l = GUILD_LEDGER.lock();
    l.push(b);
    if !cfg!(test) { if let Ok(j) = serde_json::to_string(&*l) { let tmp = format!("{LEDGER}.tmp"); if std::fs::write(&tmp, j).is_ok() { let _ = std::fs::rename(&tmp, LEDGER); } } }
}
/// a fighter's quest points (%qp)
pub(crate) fn qp_of(w: &World) -> u32 { w.varps.get(&QP_VARP).copied().unwrap_or(0).max(0) as u32 }
/// upstairs in the Champions' Guild (Scavvo 3191,3351, Valaine 3193,3361; the stairs land at 3188,3354): recovery leaves a
/// Steel here to its guild plan
pub fn in_guild(w: &World) -> bool { w.pos().is_some_and(|(x, z, l)| l == 1 && (3184..=3200).contains(&x) && (3346..=3363).contains(&z)) }
/// coins this Steel collects at the treasury for its guild buy (rcarmy's coin_out partner block)
pub fn guild_coins(name: &str) -> Option<u32> { BOOK.lock().guild.coins.get(name).copied() }
pub fn guild_coins_done(name: &str) { BOOK.lock().guild.coins.remove(name); }
/// the treasury can't pay: drop the claim, no guild buy for GUILD_REFUSED
pub fn guild_coins_refused(name: &str, why: &str) {
    let mut b = BOOK.lock();
    b.guild.coins.remove(name);
    b.guild.refused.insert(name.to_string(), Instant::now());
    b.guild.claims.retain(|_, (n, _)| n != name);
    b.log.push(format!("{name}: RUNE no coins from the treasury ({why}); no guild buy for {} min", GUILD_REFUSED.as_secs() / 60));
}
fn holds(w: &World, o: u16) -> bool { w.inv.count(o) > 0 || w.worn.slots.iter().flatten().any(|(x, _)| *x == o) }

/// A Steel's guild step (farm::fighter_plan, before its pen): None = nothing to do here. In order: settle the last shop
/// step (bought: "RUNE buy" and the ledger; empty-handed: the ware sold out, left for GUILD_RETRY), bank the piece a buy
/// replaced, then its next Guild-route order: coins from the treasury, up to the shop, buy. Nothing left and upstairs: out.
pub fn guild_plan(name: &str, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    if w.stats.get(&3).is_none_or(|x| x.0 == 0) { return None; }
    if crate::quest::role::active(name) || crate::quest::role::current(name).is_some() { return None; }
    let now = Instant::now();
    let mut b = BOOK.lock();
    let g = &mut b.guild;
    g.claims.retain(|_, (_, t)| now.duration_since(*t) < GUILD_CLAIM);
    let mut log: Vec<String> = vec![];
    // the shop step ended (the plan runs on an idle exec)
    if let Some((obj, seq, price, old)) = g.trip.remove(name) {
        g.claims.remove(&obj);
        guild_next_set(obj, crate::army::epoch() + GUILD_RETRY.as_secs());
        if holds(w, obj) {
            log.push(format!("{name}: RUNE buy {} {price} for {name} (spent {} of {GUILD_CAP})", name_of(obj), guild_spent() + price));
            guild_record(GuildBuy { who: name.to_string(), item: name_of(obj).to_string(), obj, price, at: crate::army::epoch() });
            if let Some(o) = old { g.bank_old.insert(name.to_string(), (o, now)); }
        } else {
            g.misses += 1;
            let why = if w.msg_since(seq, "run out of stock") { "sold out" } else if w.msg_since(seq, "enough coins") { "sold out (an empty slot prices over our coins)" } else { "not bought" };
            log.push(format!("{name}: RUNE miss {}: {why}; next try in {} min", name_of(obj), GUILD_RETRY.as_secs() / 60));
        }
    }
    // the piece the buy replaced: to the bank once it is off (equip_pick swaps it into the pack)
    if let Some((o, since)) = g.bank_old.get(name).copied() {
        let in_pack = w.inv.count(o) > 0;
        // (still worn: equip_pick hasn't swapped it yet; gone from pack and body: banked)
        if now.duration_since(since) > Duration::from_secs(15 * 60) || (!in_pack && !worn_has(w, o)) { g.bank_old.remove(name); }
        else if in_pack && !in_guild(w) {
            b.log.extend(log);
            drop(b);
            return match crate::fleet::nearest_bank(rt, w)? { Ok(booth) => Some(vec![Action::BankOps { booth, ops: vec![crate::exec::BankOp::DepositAll(o)], timeout: 45 }]), Err(trip) => Some(trip) };
        }
    }
    let g = &mut b.guild;
    let refused = g.refused.get(name).is_some_and(|t| now.duration_since(*t) < GUILD_REFUSED);
    let committed: u32 = g.claims.iter().filter(|(_, (n, _))| n != name).filter_map(|(o, _)| gear::get(*o)).filter_map(|x| x.shops.iter().find(|s| s.qp > 0)).map(|s| s.price).sum();
    let qp = qp_of(w);
    let left = GUILD_CAP.saturating_sub(guild_spent() + committed);
    let open = |o: u16, g: &Guild| guild_open(o) && g.claims.get(&o).is_none_or(|(n, _)| n == name);
    // the next ware: this Steel's Guild-route orders (weapon first), the target or a lower guild ware that is still an upgrade
    let pick = if refused { None } else {
        b.orders.get(name).into_iter().flatten().filter(|o| o.route == Route::Guild).find_map(|o| {
            let top = score_of(o.obj);
            gear::ranked(&o.stats, o.slot, &|x| weapon_ok(x) && gear::score(x) > o.owned && gear::score(x) <= top && x.shops.iter().any(|s| s.qp > 0 && s.qp <= qp && s.price <= left))
                .into_iter().find(|x| open(x.obj, &b.guild)).and_then(|x| Some((x, x.shops.iter().find(|s| s.qp > 0)?, o.slot)))
        })
    };
    let g = &mut b.guild;
    let Some((ware, shop, slot)) = pick else {
        g.coins.remove(name);
        b.log.extend(log);
        drop(b);
        if in_guild(w) { return Some(vec![Action::Travel(Goal::near(0, GUILD_OUT.0, GUILD_OUT.1, 2))]); }
        if w.inv.count(COINS) > GUILD_COIN_KEEP && w.region() == Region::Surface {
            return match crate::fleet::nearest_bank(rt, w)? { Ok(booth) => Some(vec![Action::BankOps { booth, ops: vec![crate::exec::BankOp::DepositAll(COINS)], timeout: 45 }]), Err(trip) => Some(trip) };
        }
        return None;
    };
    if g.claims.insert(ware.obj, (name.to_string(), g.claims.get(&ware.obj).map_or(now, |c| c.1))).is_none() {
        log.push(format!("{name}: RUNE claims {} ({} coins at npc {}; QP {qp}, spent {} of {GUILD_CAP})", ware.name, shop.price, shop.npc, guild_spent()));
    }
    let need = shop.price + GUILD_MARGIN;
    let banked = if w.bank_seen { w.bank.count(COINS) } else { 0 };
    let plan = if w.inv.count(COINS) < need && w.inv.count(COINS) + banked >= need && w.region() == Region::Surface {
        // our own banked coins first (a sold-out visit's, GUILD_COIN_KEEP): all of them out (withdraw-all is done once any are held)
        g.coins.remove(name);
        b.log.extend(log);
        drop(b);
        return match crate::fleet::nearest_bank(rt, w)? {
            Ok(booth) => Some(vec![Action::BankOps { booth, ops: vec![crate::exec::BankOp::DepositAll(COINS), crate::exec::BankOp::Withdraw { obj: COINS, got: COINS, noted: false, min: 0 }], timeout: 45 }]),
            Err(trip) => Some(trip),
        };
    } else if w.inv.count(COINS) < need {
        // coins: on the Treasurer's book (rcarmy pays us at the coin_out desk), at its spot
        g.coins.insert(name.to_string(), need);
        let spot = crate::fleet::treasury_spot().unwrap_or(HUB);
        let cout = crate::fleet::coin_out_desk();
        // (anywhere in the desk's reach stands: its turn walks us to the Treasurer, and a Travel back to the spot from there kept
        // the exec busy through every 12 s turn, "coin_out: Tam Steel timed out" ×N, 2026-11-25)
        if w.region() == Region::Surface && w.dist(cout.at.0, cout.at.1) <= cout.radius { vec![] } else { vec![Action::Travel(Goal::near(0, spot.0, spot.1, 3))] }
    } else {
        g.coins.remove(name);
        let here = w.pos().is_some_and(|(x, z, l)| l == shop.level && (x - shop.at[0]).abs().max((z - shop.at[1]).abs()) <= 4);
        if !here { vec![Action::Travel(Goal::near(shop.level, shop.at[0], shop.at[1], 2))] } else {
            g.visits += 1;
            g.trip.insert(name.to_string(), (ware.obj, w.msg_seq, shop.price, worn_at(w, slot)));
            log.push(format!("{name}: RUNE buying {} at npc {} ({} coins held)", ware.name, shop.npc, w.inv.count(COINS)));
            vec![Action::Shop { npc: shop.npc, sell: vec![], buy: Some((ware.obj, shop.slot)), until: Cond::Has(ware.obj), timeout: 30 }]
        }
    };
    b.log.extend(log);
    Some(plan)
}
fn worn_has(w: &World, o: u16) -> bool { w.worn.slots.iter().flatten().any(|(x, _)| *x == o) }
fn guild_status(b: &Book) -> serde_json::Value {
    let l = GUILD_LEDGER.lock();
    let mut by: std::collections::BTreeMap<String, u32> = Default::default();
    for x in l.iter() { *by.entry(x.item.clone()).or_default() += 1; }
    serde_json::json!({ "spent": l.iter().map(|x| x.price).sum::<u32>(), "cap": GUILD_CAP, "bought": by, "buys": l.iter().rev().take(30).map(|x| serde_json::json!({"who": x.who, "item": x.item, "price": x.price, "at": x.at})).collect::<Vec<_>>(),
        "visits": b.guild.visits, "misses": b.guild.misses,
        "claims": b.guild.claims.iter().map(|(o, (n, t))| serde_json::json!({ "item": name_of(*o), "by": n, "for_s": t.elapsed().as_secs() })).collect::<Vec<_>>(),
        "next": GUILD_NEXT.lock().iter().filter(|(_, t)| crate::army::epoch() < **t).map(|(o, t)| (name_of(*o).to_string(), serde_json::json!(t - crate::army::epoch()))).collect::<serde_json::Map<_, _>>(),
        "coins": b.guild.coins.iter().map(|(n, c)| serde_json::json!({ "by": n, "coins": c })).collect::<Vec<_>>() })
}

/// orders filled so far (the armour_flow `equipped` link)
pub fn given_total() -> u64 { BOOK.lock().given as u64 }
/// status JSON (army status → `supply`)
pub fn status(s: &Shared) -> serde_json::Value {
    let b = BOOK.lock();
    let mut orders: Vec<_> = b.orders.iter().flat_map(|(n, v)| v.iter().map(move |o| (n, o))).map(|(n, o)| serde_json::json!({ "by": n, "slot": o.slot, "item": name_of(o.obj), "route": format!("{:?}", o.route), "age_s": o.placed.elapsed().as_secs(), "progress_age_s": o.prog.elapsed().as_secs(), "ready": b.ready.contains_key(n) })).collect();
    orders.sort_by(|a, b| (a["by"].as_str(), a["slot"].as_str()).cmp(&(b["by"].as_str(), b["slot"].as_str())));
    let held: Vec<_> = buyer(s).and_then(|n| s.live.get(&n).map(|l| l.inv.iter().filter(|(o, n)| *n > 0 && is_book_ware(*o)).map(|(o, n)| serde_json::json!({ "item": name_of(*o), "n": n })).collect())).unwrap_or_default();
    let deliver: Vec<_> = b.delivers.iter().map(|(f, d)| serde_json::json!({ "by": f, "to": d.to, "item": name_of(d.obj), "for_s": d.since.elapsed().as_secs() })).collect();
    let claims: Vec<_> = b.claims.iter().map(|(n, c)| serde_json::json!({ "smith": n, "item": name_of(c.obj), "n": c.n, "made": c.made, "for_s": c.since.elapsed().as_secs() })).collect();
    let tools: Vec<_> = b.tools.iter().map(|(n, o)| serde_json::json!({ "by": n, "item": name_of(*o) })).collect();
    serde_json::json!({ "buyer": buyer(s), "guild": guild_status(&b), "kit": kit_status(), "orders": orders, "tools": tools, "claims": claims, "held": held, "given": b.given, "deliver": deliver, "skip": b.skip.keys().collect::<Vec<_>>(),
        "sold_out": b.sold_out.iter().filter(|(_, t)| Instant::now() < **t).map(|(o, t)| serde_json::json!({ "item": name_of(*o), "for_s": t.duration_since(Instant::now()).as_secs() })).collect::<Vec<_>>(),
        "desks": s.desks.keys().filter(|k| k.starts_with("supply_out:")).map(|k| (k.to_string(), crate::desk::status(s, &DeskSpec { name: *k, ..give_desk("", HUB) }))).collect::<serde_json::Map<_, _>>() })
}

#[cfg(test)]
mod tests {
    #[test]
    fn buyer_plans_nothing_in_the_maze() {
        let mut w = World::default();
        w.me.pos = Some((2895, 4566, 0));
        assert!(super::in_event_region(&w));
        w.me.pos = Some((3270, 3167, 0));
        assert!(!super::in_event_region(&w));
    }

    use super::*;
    /// the book is a module static: tests that touch it run one at a time
    pub(super) static SERIAL: Mutex<()> = Mutex::new(());
    #[test]
    fn lock_probe_sees_a_held_book() {
        // (other tests hold the book in parallel, fleet.rs's without SERIAL: seen free at least once in a second, not on the first look)
        let free = (0..200).any(|_| { let mut v = vec![]; lock_probe(&mut v); let f = v.iter().any(|(n, h)| n.ends_with("::BOOK") && !h); if !f { std::thread::sleep(Duration::from_millis(5)); } f });
        assert!(free, "free: not held");
        let _g = BOOK.lock();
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
    fn iron_only() -> Sources { Sources { bars: vec![IRON_BAR], stock: vec![], smithing: 70, shops: true, weapons: crate::duel::WEAPONS.to_vec(), ..Default::default() } }
    fn stats(att: u8, def: u8) -> Stats { Stats { attack: att, strength: att, defence: def, ranged: 1, magic: 1, quests: vec![] } }
    fn order(obj: u16, route: Route, owned: i32, st: &Stats) -> Order { Order { slot: gear::get(obj).map(|g| if g.slot == "righthand" { "righthand" } else { "torso" }).unwrap(), obj, route, owned, stats: st.clone(), placed: Instant::now(), prog: Instant::now(), at: Instant::now() } }

    // ------------------------------------------------ shift kits (2026-11-28)
    fn key_of(g: Option<&'static Gear>) -> Option<&'static str> { g.map(|g| g.key.as_str()) }
    #[test]
    fn a_pilot_kit_is_the_best_stock_piece_its_levels_wear() {
        let all = |_: &Gear| true;
        // Defence 1-4: no stock piece fits (steel needs 5); Attack 4: no stock weapon
        assert_eq!(key_of(kit_choice(&stats(4, 4), "torso", &all)), None);
        assert_eq!(key_of(kit_choice(&stats(4, 4), "righthand", &all)), None);
        // the live pilots, 2026-11-28: att/def 14-19 → the steel kit
        let s = stats(16, 16);
        assert_eq!(key_of(kit_choice(&s, "torso", &all)), Some("steel_platebody"));
        assert_eq!(key_of(kit_choice(&s, "legs", &all)), Some("steel_platelegs"));
        assert_eq!(key_of(kit_choice(&s, "hat", &all)), Some("steel_full_helm"));
        assert_eq!(key_of(kit_choice(&s, "lefthand", &all)), Some("steel_kiteshield"));
        assert_eq!(key_of(kit_choice(&s, "righthand", &all)), Some("steel_scimitar"));
        // Defence 20 / Attack 20: mithril; 30: adamant (the body too, when a Smith can hand one on)
        assert_eq!(key_of(kit_choice(&stats(20, 20), "torso", &all)), Some("mithril_platebody"));
        assert_eq!(key_of(kit_choice(&stats(20, 20), "righthand", &all)), Some("mithril_scimitar"));
        assert_eq!(key_of(kit_choice(&stats(30, 30), "torso", &all)), Some("adamant_platebody"));
        assert_eq!(key_of(kit_choice(&stats(30, 30), "righthand", &all)), Some("adamant_scimitar"));
        // Attack 40, Defence 5: the weapon follows Attack, the armour Defence
        assert_eq!(key_of(kit_choice(&stats(40, 5), "righthand", &all)), Some("adamant_scimitar"));
        assert_eq!(key_of(kit_choice(&stats(40, 5), "torso", &all)), Some("steel_platebody"));
        // no adamant platebody to be had (0 banked, the Smiths at 75 < 88): the mithril one
        let no_addy_body = |g: &Gear| g.key != "adamant_platebody";
        assert_eq!(key_of(kit_choice(&stats(30, 30), "torso", &no_addy_body)), Some("mithril_platebody"));
        // the adamant med helm is stock too, but the full helm beats it
        assert_eq!(key_of(kit_choice(&stats(30, 30), "hat", &all)), Some("adamant_full_helm"));
        // only house stock: never a shop's or the guild's piece (rune at 40)
        assert!(kit_choice(&stats(60, 60), "torso", &all).is_some_and(|g| crate::stock::is_piece(g.obj)));
    }

    #[test]
    fn the_kit_queue_takes_the_soonest_windows_first() {
        let q: Vec<(String, u64)> = vec![("Cy".into(), 5000), ("Al".into(), 900), ("Bo".into(), 900), ("Di".into(), 100), ("Ed".into(), 7000)];
        assert_eq!(kit_admit(&q, 3), vec!["Di", "Al", "Bo"], "an open window (start in the past) first; ties by name");
        assert_eq!(kit_admit(&q, 10).len(), 5);
        assert!(kit_admit(&[], 6).is_empty());
        let far: Vec<(String, u64)> = vec![("Near".into(), 2 * KIT_TIER + 1800), ("Far".into(), 2 * KIT_TIER + 9000), ("On".into(), 50)];
        assert_eq!(kit_admit(&far, 6), vec!["On", "Near"], "a window hours away orders nothing yet");
        // through the gate: KIT_ORDERERS at once; a filled pilot (wants nothing) frees its place for the next
        let _t = SERIAL.lock();
        KIT_Q.lock().clear();
        let names: Vec<String> = (0..KIT_ORDERERS + 3).map(|i| format!("KitQ {i:02}")).collect();
        for (i, n) in names.iter().enumerate() { kit_gate(n, true, 1_000 + i as u64 * 60); }
        let admitted: Vec<bool> = names.iter().enumerate().map(|(i, n)| kit_gate(n, true, 1_000 + i as u64 * 60)).collect();
        assert_eq!(admitted.iter().filter(|a| **a).count(), KIT_ORDERERS);
        assert!(admitted[0] && !admitted[KIT_ORDERERS], "the soonest {KIT_ORDERERS} order");
        assert!(!kit_gate(&names[0], false, 1_000), "kitted: out of the queue");
        assert!(kit_gate(&names[KIT_ORDERERS], true, 1_000 + KIT_ORDERERS as u64 * 60), "the next one moves up");
        KIT_Q.lock().clear();
    }

    #[test]
    fn a_smith_hands_on_banked_pieces_before_it_smiths() {
        let _t = SERIAL.lock();
        let st = stats(16, 16);
        let body = gear::all().find(|g| g.key == "steel_platebody").unwrap().obj;
        {
            let mut b = BOOK.lock();
            *b = Book::default();
            for n in ["P1", "P2", "P3"] { b.orders.insert(n.into(), vec![order(body, Route::Smith, 0, &st)]); }
        }
        let none = |_: u16| 0u32;
        // 2 banked, bars for more: both banked ones out first, the third smithed
        let m = make_next("XP", 75, &none, &|o| if o == body { 2 } else { 0 }, &|_| 100).expect("a claim");
        assert_eq!((m.gear.obj, m.withdraw, m.left, m.held), (body, 2, 1, 0));
        // withdrawn (2 in the pack, the bank empty): the third is smithed, nothing more to withdraw
        let m = make_next("XP", 75, &|o| if o == body { 2 } else { 0 }, &none, &|_| 100).expect("claim holds");
        assert_eq!((m.withdraw, m.left, m.held), (0, 1, 2));
        // no bars at all (the toll reserve took them): the bank alone fills the claim; a Smith below the metal still hands it on
        *BOOK.lock() = Book::default();
        BOOK.lock().orders.insert("P1".into(), vec![order(body, Route::Smith, 0, &st)]);
        let m = make_next("Low", 20, &none, &|o| if o == body { 5 } else { 0 }, &none).expect("from the bank");
        assert_eq!((m.withdraw, m.left), (1, 0));
        // nothing banked, no bars: nothing
        *BOOK.lock() = Book::default();
        BOOK.lock().orders.insert("P1".into(), vec![order(body, Route::Smith, 0, &st)]);
        assert!(make_next("XP", 75, &none, &none, &none).is_none());
        *BOOK.lock() = Book::default();
    }

    #[test]
    fn the_shift_bank_visit_takes_the_whole_kit_and_the_pen_wears_it() {
        let (body, mbody, legs, scim) = (1119u16, 1121u16, 1069u16, 1325u16);
        let mut w = World::default();
        w.worn.slots = vec![None; 14]; w.inv.slots = vec![None; 28];
        w.stats.insert(3, (2000, 18)); w.stats.insert(0, (crate::world::xp_for_level(16), 16)); w.stats.insert(1, (crate::world::xp_for_level(16), 16));
        w.bank.slots = vec![Some((body, 1)), Some((mbody, 1)), Some((legs, 1)), Some((scim, 1))];
        assert!(bank_kit(&w).is_empty(), "the bank not seen yet");
        w.bank_seen = true;
        let mut k = bank_kit(&w); k.sort();
        assert_eq!(k, vec![legs, body, scim], "one per slot it can wear (no mithril at Defence 16)");
        // a Digger's worn steel pickaxe (score 16) is no weapon next to the steel scimitar (43): still taken
        w.worn.slots[3] = Some((1269, 1));
        assert!(bank_kit(&w).contains(&scim));
        w.worn.slots[3] = None;
        // in the pack (delivered or withdrawn): all of it worn at once
        w.inv.slots[0] = Some((body, 1)); w.inv.slots[1] = Some((legs, 1)); w.inv.slots[2] = Some((scim, 1)); w.inv.slots[3] = Some((1061, 1));
        let mut e = equip_all(&w); e.sort();
        assert_eq!(e, vec![legs, body, scim]);
        assert!(bank_kit(&w).is_empty(), "carried: nothing more from the bank");
        w.worn.slots[4] = Some((body, 1));
        assert!(!equip_all(&w).contains(&body), "worn already");
    }

    #[test]
    fn a_pilot_orders_its_kit_only_in_the_queue_and_takes_it_only_in_its_pen() {
        let _t = SERIAL.lock();
        crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json")).unwrap();
        *BOOK.lock() = Book::default();
        KIT_Q.lock().clear();
        let mut s = Shared::default();
        s.roster = vec![Member { name: "Xp Smith".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) }];
        s.fleet.stock_seen.insert("Xp Smith".into(), crate::stock::STOCK.iter().filter(|(o, _, _)| gear::get(*o).is_some_and(|g| g.key.starts_with("steel"))).map(|(o, _, _)| (*o, 50)).collect());
        let sh = Arc::new(Mutex::new(s));
        let mut w = World::default();
        w.worn.slots = vec![None; 14]; w.inv.slots = vec![None; 28];
        for st in [0u8, 1, 2] { w.stats.insert(st, (crate::world::xp_for_level(16), 16)); }
        w.stats.insert(3, (crate::world::xp_for_level(18), 18));
        let mut out = Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
        let mut exec = Exec::new(Arc::new(Default::default()), Arc::new(Default::default()));
        let mut ctl = DeskCtl::default();
        let pilot = |receive| Orderer::Pilot { rank: 1_000, receive };
        // the bank not seen: no orders (an unseen bank reads as owning nothing)
        fighter_tick("Kit Pilot", &w, &mut out, &mut exec, &sh, &mut ctl, pilot(false));
        assert!(BOOK.lock().orders.get("Kit Pilot").is_none());
        w.bank_seen = true;
        BOOK.lock().calc.clear();
        fighter_tick("Kit Pilot", &w, &mut out, &mut exec, &sh, &mut ctl, pilot(false));
        let mut got: Vec<&str> = BOOK.lock().orders.get("Kit Pilot").map(|v| v.iter().map(|o| { assert_eq!(o.route, Route::Smith); name_of(o.obj) }).collect()).unwrap_or_default();
        got.sort();
        assert_eq!(got, vec!["Steel full helm", "Steel kiteshield", "Steel platebody", "Steel platelegs", "Steel scimitar"]);
        assert!(!BOOK.lock().ready.contains_key("Kit Pilot"), "off its pen: not ready for a delivery");
        // the body banked already: no order for it
        w.bank.slots = vec![Some((1119, 1))];
        BOOK.lock().calc.clear();
        fighter_tick("Kit Pilot", &w, &mut out, &mut exec, &sh, &mut ctl, pilot(false));
        assert_eq!(BOOK.lock().orders.get("Kit Pilot").map(|v| v.len()), Some(4));
        assert!(equip_pick(&w, &stats_of(&w), false, false).is_none() && w.worn.slots.iter().all(|x| x.is_none()), "a pilot never wears at work");
        *BOOK.lock() = Book::default();
        KIT_Q.lock().clear();
    }

    #[test]
    fn a_banked_scimitar_is_fetched_and_quest_junk_is_not_a_weapon() {
        // 2026-11-25: Steels banked a mithril scimitar and wielded nothing; "owned" suppressed the order and nothing fetched it
        let (mith, silverlight, wolfbane) = (1329u16, 2402u16, 2952u16);
        let mut w = World::default();
        w.worn.slots = vec![None; 14]; w.inv.slots = vec![None; 28]; w.bank_seen = true;
        w.stats.insert(3, (1154, 40)); w.stats.insert(0, (273742, 50)); w.stats.insert(2, (273742, 50)); // attack/strength 50ish
        w.bank.slots = vec![Some((silverlight, 1)), Some((wolfbane, 1)), Some((mith, 1)), Some((1325, 1))];
        assert_eq!(bank_fetch(&w), Some(mith), "the best ladder weapon, not Silverlight (a quest weapon) or the dagger");
        // it is in the pack now: equip_pick wields it, no more fetch
        w.bank.slots[2] = None; w.inv.slots[0] = Some((mith, 1));
        assert!(bank_fetch(&w).is_none());
        // wielded: the banked steel scimitar is no better
        w.inv.slots[0] = None; w.worn.slots[3] = Some((mith, 1));
        assert!(bank_fetch(&w).is_none());
        // quest junk in the bank doesn't count as owned: a Steel with only those still gets the order
        w.worn.slots[3] = None; w.bank.slots = vec![Some((silverlight, 1)), Some((wolfbane, 1))];
        let own = owned_score(&w, "righthand");
        assert!(own.is_none(), "{own:?}");
        let src = iron_only();
        assert_eq!(order_for(&stats_of(&w), "righthand", own, &src).map(|x| x.0), Some(mith));
    }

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

    /// slice 4: a Steel at Attack 30+ holding a mithril scimitar orders the adamant scimitar from a Smith once one holds 2 adamant bars
    /// (Smithing 75); with none, or only a 74 among the Smiths, no order (the mithril one stays)
    #[test]
    fn the_adamant_scimitar_is_ordered_from_the_smiths() {
        let (st, addy) = (stats(48, 33), crate::fleet::ADAMANT_BAR);
        let mith = Some(gear::score(gear::get(1329).unwrap()));
        let src = |smithing, n| Sources { bars: vec![IRON_BAR, addy], stock: vec![(IRON_BAR, 50), (addy, n)], smithing, shops: true, weapons: crate::duel::WEAPONS.to_vec(), ..Default::default() };
        assert_eq!(order_for(&st, "righthand", mith, &src(75, 2)), Some((1331, Route::Smith)));
        assert_eq!(order_for(&st, "righthand", mith, &src(75, 1)), None, "1 bar: not makeable");
        assert_eq!(order_for(&st, "righthand", mith, &src(74, 9)), None);
        assert_eq!(order_for(&stats(29, 33), "righthand", None, &src(75, 9)).map(|x| x.0), Some(1329), "Attack 29: mithril from the shop");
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
        let _t = SERIAL.lock();
        let st = stats(40, 30);
        let body = gear::all().find(|g| g.key == "iron_platebody").unwrap().obj;
        let helm = gear::all().find(|g| g.key == "iron_full_helm").unwrap().obj;
        {
            let mut b = BOOK.lock();
            b.orders.clear(); b.claims.clear(); b.buyer_inv.clear();
            let old = Instant::now() - Duration::from_secs(120);
            b.orders.insert("A".into(), vec![Order { placed: old, ..order(body, Route::Smith, 0, &st) }]);
            b.orders.insert("B".into(), vec![order(helm, Route::Smith, 0, &st), Order { slot: "righthand", ..order(1329, Route::Shop, 0, &st) }]);
            b.orders.insert("C".into(), vec![order(body, Route::Smith, 0, &st)]);
        }
        let none = |_: u16| 0u32;
        // not enough bars for a body (5): the helm (2 bars) instead
        let m = make_next("S1", 70, &none, &|_| 0, &|b| if b == IRON_BAR { 4 } else { 0 }).expect("a helm");
        assert_eq!((m.gear.obj, m.left), (helm, 1));
        BOOK.lock().claims.clear();
        // plenty: the oldest order's ware (the body, for A and C), both claimed
        let m = make_next("S1", 70, &none, &|_| 0, &|_| 100).expect("bodies");
        assert_eq!((m.gear.obj, m.left), (body, 2));
        // a second Smith sees both bodies claimed and takes the helm
        let m2 = make_next("S2", 70, &none, &|_| 0, &|_| 100).expect("the helm");
        assert_eq!(m2.gear.obj, helm);
        // a Smith too low for the metal gets nothing
        BOOK.lock().claims.clear();
        assert!(make_next("S3", 20, &none, &|_| 0, &|_| 100).is_none());
        // made both and handed them over (pack empty again): the claim closes
        let _ = make_next("S1", 70, &none, &|_| 0, &|_| 100);
        let m = make_next("S1", 70, &|o| if o == body { 2 } else { 0 }, &|_| 0, &|_| 100).expect("claim holds");
        assert_eq!((m.left, m.held), (0, 2));
        assert!(make_next("S1", 70, &none, &|_| 0, &|_| 0).is_none());
        assert!(BOOK.lock().claims.is_empty());
    }

    fn body_and_stats() -> (u16, Stats) {
        (gear::all().find(|g| g.key == "iron_platebody").unwrap().obj, Stats { attack: 40, strength: 40, defence: 30, ranged: 1, magic: 1, quests: vec![] })
    }

    #[test]
    fn a_reload_reclaims_the_wares_a_smith_still_holds() {
        let _t = SERIAL.lock();
        let (body, st) = body_and_stats();
        {
            let mut b = BOOK.lock();
            *b = Book::default(); // (a reload: no claims, no bars at hand)
            b.orders.insert("A".into(), vec![order(body, Route::Smith, 0, &st)]);
            b.orders.insert("C".into(), vec![order(body, Route::Smith, 0, &st)]);
        }
        let m = make_next("S1", 70, &|o| if o == body { 2 } else { 0 }, &|_| 0, &|_| 0).expect("re-claimed");
        assert_eq!((m.gear.obj, m.left, m.held), (body, 0, 2));
        {
            let b = BOOK.lock();
            let c = &b.claims["S1"];
            assert_eq!((c.obj, c.n, c.made), (body, 2, 2));
        }
        // one delivered (one left in the pack): the claim shrinks and the Smith doesn't go and make a replacement
        let m = make_next("S1", 70, &|o| if o == body { 1 } else { 0 }, &|_| 0, &|_| 100).expect("claim holds");
        assert_eq!((m.left, m.held), (0, 1));
        // the other delivered too: closed
        let _ = make_next("S1", 70, &|_| 0, &|_| 0, &|_| 0);
        assert!(BOOK.lock().claims.is_empty());
        // 21 held for two orders: the claim caps at the demand and the surplus is not kept (the Smith banks it)
        {
            let mut b = BOOK.lock();
            *b = Book::default();
            b.orders.insert("A".into(), vec![order(body, Route::Smith, 0, &st)]);
            b.orders.insert("C".into(), vec![order(body, Route::Smith, 0, &st)]);
        }
        let m = make_next("S1", 70, &|o| if o == body { 21 } else { 0 }, &|_| 0, &|_| 0).expect("re-claimed");
        assert_eq!((m.left, m.held), (0, 21));
        assert_eq!(BOOK.lock().claims["S1"].n, 2);
        let _ = make_next("S1", 70, &|o| if o == body { 21 } else { 0 }, &|_| 0, &|_| 0);
        assert_eq!(BOOK.lock().claims["S1"].n, 2);
        assert!(keep_wares("S1", &[body], &|_| 21).is_empty());
        assert_eq!(keep_wares("S1", &[body], &|_| 2), vec![body]);
        // a ware nobody ordered is not claimed
        BOOK.lock().orders.clear();
        assert!(make_next("S1", 70, &|o| if o == body { 2 } else { 0 }, &|_| 0, &|_| 0).is_none());
    }

    #[test]
    fn a_smith_delivers_to_the_steel_that_ordered_it() {
        let _t = SERIAL.lock();
        let (body, st) = body_and_stats();
        let sh = Arc::new(Mutex::new(Shared::default()));
        {
            let mut s = sh.lock();
            for (n, p) in [("S1", (3000, 3000, 0u8)), ("A", (3030, 3010, 0)), ("B", (3005, 3000, 0)), ("C", (3040, 3000, 1)), ("W", (2484, 3430, 0))] {
                let l = s.live.entry(n.to_string()).or_default(); l.online = true; l.pos = Some(p);
            }
            let mut b = BOOK.lock();
            *b = Book::default();
            for n in ["A", "B", "C"] { b.orders.insert(n.into(), vec![order(body, Route::Smith, 0, &st)]); }
            // B stands near but is in a quest pocket (not deliverable: no `ready`); C is upstairs; A is the one
            for n in ["A", "C", "W"] { b.ready.insert(n.into(), ["S1".to_string()].into()); }
        }
        let mut w = World::default();
        w.me.pos = Some((3000, 3000, 0));
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((body, 1));
        // another deliverer already walking to A: A is left to it (one deliverer per Steel at a time)
        BOOK.lock().delivers.insert("S2".into(), Delivery { to: "A".into(), obj: body, since: Instant::now(), goal: (0, 0), serving: None, at_meet: false });
        assert!(deliver_plan("S1", &w, &sh).is_none(), "A is taken, C is upstairs");
        BOOK.lock().delivers.remove("S2");
        let v = deliver_plan("S1", &w, &sh).expect("a walk");
        assert_eq!(v.len(), 1, "travel to the Steel: {v:?}");
        assert_eq!(delivering_to("S1").as_deref(), Some("A"), "A, not the nearer B (no ware wanted by a pocketed Steel) or C (upstairs)");
        // beside them: stand and serve
        w.me.pos = Some((3028, 3010, 0));
        assert!(deliver_plan("S1", &w, &sh).is_some_and(|v| v.is_empty()));
        assert!(giving("S1", &w, &sh));
        // no ware left (it was handed over): the delivery closes and there is nothing to plan
        w.inv.slots[0] = None;
        assert!(deliver_plan("S1", &w, &sh).is_none());
        // A turns unavailable: nothing to deliver to
        BOOK.lock().ready.clear();
        w.inv.slots[0] = Some((body, 1));
        assert!(deliver_plan("S1", &w, &sh).is_none());
    }

    #[test]
    fn mithril_made_from_the_last_bars_still_fills_the_orders() {
        let _t = SERIAL.lock();
        let key = |k: &str| gear::all().find(|g| g.key == k).unwrap().obj;
        let st = Stats { attack: 40, strength: 40, defence: 40, ranged: 1, magic: 1, quests: vec![] };
        // five mithril bars on hand: a mithril body is makeable now; with two nothing mithril is, and steel is ordered instead
        let src = |n: u32| Sources { bars: vec![2351, 2353, 2359], stock: vec![(2351, 50), (2353, 50), (2359, n)], smithing: 70, shops: false, weapons: vec![], ..Default::default() };
        assert_eq!(order_for(&st, "torso", None, &src(5)).map(|x| x.0), Some(key("mithril_platebody")));
        assert_eq!(order_for(&st, "torso", None, &src(2)).map(|x| x.0), Some(key("steel_platebody")));
        // the Smith used the last bars: the order recomputes to steel, and the finished mithril body still fills it
        let steel_order = order(key("steel_platebody"), Route::Smith, 0, &st);
        assert_eq!(acceptable(&steel_order, &|x| x == key("mithril_platebody")), Some(key("mithril_platebody")));
        // a Steel that cannot wear mithril (Defence 10) is not handed one
        let low = Stats { defence: 10, ..st.clone() };
        assert_eq!(acceptable(&order(key("steel_platebody"), Route::Smith, 0, &low), &|x| x == key("mithril_platebody")), None);
        // wares at a courier count as covered: no second Smith makes the body
        {
            let mut b = BOOK.lock();
            b.orders.clear(); b.claims.clear(); b.buyer_inv.clear(); b.courier_inv.clear();
            b.orders.insert("A".into(), vec![order(key("iron_platebody"), Route::Smith, 0, &st)]);
            b.courier_inv.insert("C".into(), (Instant::now(), HashMap::from([(key("iron_platebody"), 1)])));
        }
        assert!(make_next("S1", 70, &|_| 0, &|_| 0, &|_| 100).is_none(), "the courier holds it already");
        BOOK.lock().courier_inv.clear();
    }

    #[test]
    fn only_wares_that_fill_an_order_are_handed_over_or_kept() {
        let _t = SERIAL.lock();
        let key = |k: &str| gear::all().find(|g| g.key == k).unwrap().obj;
        let st = Stats { attack: 40, strength: 40, defence: 30, ranged: 1, magic: 1, quests: vec![] };
        {
            let mut b = BOOK.lock();
            b.orders.clear(); b.claims.clear();
            b.orders.insert("A".into(), vec![order(key("iron_platebody"), Route::Smith, 0, &st)]);
        }
        // the body fills A's order; the helm is an xp product no one ordered
        assert_eq!(wanted_wares(&[key("iron_platebody"), key("iron_full_helm"), 2347]), vec![key("iron_platebody")]);
        assert_eq!(keep_wares("S1", &[key("iron_platebody"), key("iron_full_helm")], &|_| 1), vec![key("iron_platebody")]);
        BOOK.lock().orders.clear();
    }

    /// live 2026-11-24: the oldest open order was a steel kiteshield, every anvil Smith had steel, and the mithril orders behind it got no bar run.
    #[test]
    fn the_book_lists_every_bar_its_orders_need() {
        let _t = SERIAL.lock();
        let st = Stats { attack: 40, strength: 40, defence: 40, ranged: 1, magic: 1, quests: vec![] };
        let mith = gear::all().find(|g| g.key == "mithril_platebody").unwrap().obj;
        let steel = gear::all().find(|g| g.key == "steel_kiteshield").unwrap().obj;
        {
            let mut b = BOOK.lock();
            *b = Book::default();
            b.orders.insert("Ada Steel".into(), vec![order(steel, Route::Smith, 0, &st), order(mith, Route::Smith, 0, &st)]);
        }
        let bars = book_bars(72);
        assert_eq!(bars.len(), 2, "steel and mithril: {bars:?}");
        assert_eq!(book_bars(55).len(), 1, "a level-55 Smith can only make the steel");
        BOOK.lock().orders.clear();
    }

    /// live 2026-11-24 (handed 0 for 25 min): three couriers at the anvils, each with ~300 steel notes no Smith wanted; the first by
    /// name (Mira Tanner, 21 slots) owned the desks with 0 room, so every Smith's handover was empty. Bars own the desk only while an
    /// anvil Smith there would take them; otherwise the courier with the most room takes the wares.
    #[test]
    fn the_station_courier_is_the_one_with_room_unless_a_smith_wants_its_bars() {
        let _t = SERIAL.lock();
        use crate::army::Live;
        use crate::fleet::{bar_cert, STEEL_BAR};
        let body = gear::all().find(|g| g.key == "mithril_platebody").unwrap().obj;
        let mith = gear::all().find(|g| g.key == "mithril_platebody").unwrap().smith.as_ref().unwrap().bar.unwrap();
        let st = Stats { attack: 40, strength: 40, defence: 40, ranged: 1, magic: 1, quests: vec![] };
        {
            let mut b = BOOK.lock();
            *b = Book::default();
            for n in ["Ada Steel", "Bo Steel", "Eli Steel", "Fen Steel", "Gus Steel", "Ivo Steel", "Kit Steel"] { b.orders.insert(n.into(), vec![order(body, Route::Smith, 0, &st)]); }
        }
        let mut s = Shared::default();
        s.fleet.stock.insert(crate::fleet::CERT_IRON, crate::courier::IRON_WANT); // no iron shipper
        let (sx, sz) = STATION;
        for (n, slots) in [("Mira Tanner", 21usize), ("Tia Turner", 19), ("Wren Chandl", 13)] {
            s.roster.push(Member { name: n.into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
            let mut inv = vec![(bar_cert(STEEL_BAR), 280)];
            inv.extend((1..slots).map(|i| (1000 + i as u16, 1)));
            s.live.insert(n.into(), Live { online: true, pos: Some((sx + 3, sz - 2, 0)), inv, ..Default::default() });
        }
        s.roster.push(Member { name: "Zed Cooper".into(), job: Job::Smith, stage: 0, retired: false, site: None, anvil: Some(true) });
        let mut inv = vec![(body, 1); 6]; inv.push((crate::fleet::HAMMER, 1)); inv.extend(vec![(mith, 1); 9]);
        s.live.insert("Zed Cooper".into(), Live { online: true, pos: Some((3183, 3425, 0)), inv, ..Default::default() });
        s.fleet.bar_bank.insert("Zed Cooper".into(), [(STEEL_BAR, 300), (mith, 0)].into_iter().collect());
        assert_eq!(station_courier(&s).as_deref(), Some("Wren Chandl"), "steel nobody wants: the most room (28-7-13 = 8)");
        assert_eq!(ware_load(&s, &ware_desk(), "Zed Cooper"), Some(vec![(body, 6)]), "all six bodies fit Wren's room");
        // a Smith short of steel: the bar courier first by name hands its notes first
        s.fleet.bar_bank.insert("Zed Cooper".into(), [(STEEL_BAR, 0)].into_iter().collect());
        assert_eq!(station_courier(&s).as_deref(), Some("Mira Tanner"));
        // its bank unseen: it would not queue for bars (fleet::anvil_wants_bars), so the bars don't own the desk
        s.fleet.bar_bank.clear();
        assert_eq!(station_courier(&s).as_deref(), Some("Wren Chandl"));
        // no room anywhere and no bars wanted: no owner (the Smiths log "handover blocked")
        for n in ["Tia Turner", "Wren Chandl"] { s.live.get_mut(n).unwrap().inv.extend((0..8).map(|i| (1100 + i, 1))); }
        assert_eq!(station_courier(&s), None);
        BOOK.lock().orders.clear();
    }
    // ---- the Champions' Guild (guild_plan)
    const RUNE_SWORD: u16 = 1289; const MITH_SCIM: u16 = 1329;
    fn guild_src(qp: u32, left: u32) -> Sources { Sources { qp, guild_left: left, ..iron_only() } }
    #[test]
    fn guild_weapon_at_attack_39_vs_40_and_armour_by_defence() {
        let mith = Some(score_of(MITH_SCIM));
        // Attack 39: the mithril scimitar it holds is the best it can wield; Attack 40: the rune sword, bought at the guild
        assert!(order_for(&stats(39, 39), "righthand", mith, &guild_src(61, GUILD_CAP)).is_none());
        assert_eq!(order_for(&stats(40, 39), "righthand", mith, &guild_src(61, GUILD_CAP)), Some((RUNE_SWORD, Route::Guild)));
        // under 32 quest points the door stays shut: no guild order
        assert!(order_for(&stats(40, 39), "righthand", mith, &guild_src(31, GUILD_CAP)).is_none());
        // body: Defence 40 rune chainbody, 30-39 Valaine's adamant platebody, under 30 nothing from the guild (iron from a Smith)
        let mbody = Some(gear::score(gear::all().find(|g| g.key == "mithril_platebody").unwrap()));
        assert_eq!(order_for(&stats(40, 40), "torso", mbody, &guild_src(61, GUILD_CAP)).map(|x| name_of(x.0)), Some("Rune chainbody"));
        assert_eq!(order_for(&stats(40, 39), "torso", mbody, &guild_src(61, GUILD_CAP)).map(|x| (name_of(x.0), x.1)), Some(("Adamant platebody", Route::Guild)));
        assert!(order_for(&stats(40, 29), "torso", mbody, &guild_src(61, GUILD_CAP)).is_none());
        // legs at Defence 40: a rune pair; owning one, the other is no upgrade (a 4th pricey item would be lost on a death)
        let legs = order_for(&stats(40, 40), "legs", None, &guild_src(61, GUILD_CAP)).unwrap();
        assert_eq!(legs.1, Route::Guild);
        assert!(order_for(&stats(40, 40), "legs", Some(score_of(legs.0)), &guild_src(61, GUILD_CAP)).is_none());
        // nothing the guild sells beats mithril on the head or in the left hand
        let mhelm = Some(gear::score(gear::all().find(|g| g.key == "mithril_full_helm").unwrap()));
        assert!(order_for(&stats(40, 40), "hat", mhelm, &guild_src(61, GUILD_CAP)).is_none_or(|x| x.1 != Route::Guild));
        assert!(order_for(&stats(40, 40), "lefthand", None, &guild_src(61, GUILD_CAP)).is_none_or(|x| x.1 != Route::Guild));
        // the Buyer never shops upstairs in the guild
        assert!(gear::get(RUNE_SWORD).unwrap().shops.iter().all(|s| !s.open()) && shop_of(gear::get(RUNE_SWORD).unwrap()).is_none());
    }
    fn guild_world(coins: u32) -> World {
        let mut w = World::default();
        w.me.pos = Some((3191, 3351, 1));
        w.inv.slots = vec![None; 28]; w.worn.slots = vec![None; 14];
        if coins > 0 { w.inv.slots[0] = Some((COINS, coins)); }
        w.worn.slots[3] = Some((MITH_SCIM, 1));
        w.stats.insert(3, (1154, 10)); w.stats.insert(0, (40_000, 40)); w.stats.insert(2, (40_000, 40));
        w.varps.insert(QP_VARP, 61);
        w
    }
    fn guild_order(name: &str) {
        let st = stats(40, 1);
        BOOK.lock().orders.insert(name.to_string(), vec![order(RUNE_SWORD, Route::Guild, score_of(MITH_SCIM), &st)]);
    }
    fn guild_reset() { let mut b = BOOK.lock(); b.guild = Guild::default(); b.orders.clear(); drop(b); GUILD_LEDGER.lock().clear(); GUILD_NEXT.lock().clear(); }
    #[test]
    fn a_guild_buyer_that_finds_0_stock_leaves_and_retries_later() {
        let _t = SERIAL.lock();
        guild_reset();
        let rt = Routes::default();
        guild_order("Ira Steel"); guild_order("Jo Steel");
        let mut w = guild_world(30_000);
        let p = guild_plan("Ira Steel", &w, &rt).unwrap();
        assert!(matches!(p.as_slice(), [Action::Shop { npc: 537, buy: Some((RUNE_SWORD, 5)), .. }]), "{p:?}");
        // one buyer per ware: Jo waits while Ira holds the claim
        let jo = guild_world(30_000);
        assert!(guild_plan("Jo Steel", &jo, &rt).unwrap().iter().all(|a| !matches!(a, Action::Shop { .. })), "Jo doesn't buy Ira's ware");
        // the shop was empty: Ira walks out, the ware is left alone for GUILD_RETRY
        w.msg_seq += 1; w.recent.push_back((w.msg_seq, "The shop has run out of stock.".into()));
        let p = guild_plan("Ira Steel", &w, &rt).unwrap();
        assert!(matches!(p.as_slice(), [Action::Travel(_)]), "out of the guild, not camping: {p:?}");
        assert_eq!(BOOK.lock().guild.misses, 1);
        assert!(guild_plan("Jo Steel", &jo, &rt).is_some_and(|v| v.iter().all(|a| !matches!(a, Action::Shop { .. }))), "nobody buys it before the retry");
        assert!(events().iter().any(|l| l.contains("RUNE miss Rune sword: sold out")));
        // retry time: Jo buys it, and the ledger books the price
        GUILD_NEXT.lock().insert(RUNE_SWORD, 0);
        let mut jo = jo;
        assert!(matches!(guild_plan("Jo Steel", &jo, &rt).unwrap().as_slice(), [Action::Shop { .. }]));
        jo.inv.slots[1] = Some((RUNE_SWORD, 1));
        guild_plan("Jo Steel", &jo, &rt);
        assert_eq!(guild_spent(), 20_800);
        assert!(events().iter().any(|l| l.contains("RUNE buy Rune sword 20800 for Jo Steel")));
        // worn now, the scimitar in the pack: banked (outside the guild, at the nearest bank)
        jo.worn.slots[3] = Some((RUNE_SWORD, 1)); jo.inv.slots[1] = Some((MITH_SCIM, 1));
        assert!(BOOK.lock().guild.bank_old.contains_key("Jo Steel"));
        // a hot reload forgets the book; the retry mark is on disk, so nobody walks up for it
        BOOK.lock().guild = Guild::default();
        assert!(guild_plan("Ira Steel", &guild_world(30_000), &rt).is_some_and(|v| v.iter().all(|a| !matches!(a, Action::Shop { .. }))));
        guild_reset();
    }
    #[test]
    fn the_guild_spend_cap() {
        let _t = SERIAL.lock();
        guild_reset();
        let rt = Routes::default();
        GUILD_LEDGER.lock().push(GuildBuy { who: "X".into(), item: "Rune chainbody".into(), obj: 1113, price: GUILD_CAP - 30_000, at: 0 });
        assert_eq!(guild_left(), 30_000);
        let mith = Some(score_of(MITH_SCIM));
        // the book still orders a 20,800 sword under the 30,000 left, not once the cap is closer
        assert_eq!(order_for(&stats(40, 1), "righthand", mith, &guild_src(61, guild_left())).map(|x| x.0), Some(RUNE_SWORD));
        assert!(order_for(&stats(40, 1), "righthand", mith, &guild_src(61, 20_000)).is_none());
        // another Steel's claim counts against the cap: with a 16,640 adamant platebody claimed, a 20,800 sword no longer fits
        BOOK.lock().guild.claims.insert(1123, ("Kay Steel".into(), Instant::now()));
        guild_order("Lee Steel");
        assert!(guild_plan("Lee Steel", &guild_world(30_000), &rt).is_some_and(|v| v.iter().all(|a| !matches!(a, Action::Shop { .. }))));
        BOOK.lock().guild.claims.clear();
        assert!(matches!(guild_plan("Lee Steel", &guild_world(30_000), &rt).unwrap().as_slice(), [Action::Shop { .. }]));
        // short of coins: on the treasurer's book, off to the treasury
        guild_reset();
        guild_order("Lee Steel");
        let p = guild_plan("Lee Steel", &guild_world(500), &rt).unwrap();
        assert!(matches!(p.as_slice(), [Action::Travel(_)]), "{p:?}");
        assert_eq!(guild_coins("Lee Steel"), Some(20_800 + GUILD_MARGIN));
        // in the coin desk's reach (its turn walks us beside the Treasurer, off the spot): stand, never a Travel back
        let mut at = guild_world(500);
        let c = crate::fleet::coin_out_desk().at;
        at.me.pos = Some((c.0 + 9, c.1 - 9, 0));
        assert!(guild_plan("Lee Steel", &at, &rt).unwrap().is_empty());
        // its own banked coins come first (a sold-out visit banked them), at the nearest bank
        let bk = crate::fleet::BANKS[0];
        let mut rich = guild_world(500);
        rich.me.pos = Some((bk.1, bk.2, 0)); rich.bank_seen = true; rich.bank.slots = vec![Some((COINS, 64_000))];
        let p = guild_plan("Lee Steel", &rich, &rt).unwrap();
        assert!(matches!(p.as_slice(), [Action::BankOps { ops, .. }] if matches!(ops.as_slice(), [crate::exec::BankOp::DepositAll(COINS), crate::exec::BankOp::Withdraw { obj: COINS, .. }])), "{p:?}");
        // nothing open to buy and 64k carried: banked, not taken to the pen
        guild_reset();
        let mut left = guild_world(64_100);
        left.me.pos = Some((bk.1, bk.2, 0));
        let p = guild_plan("Nobody Steel", &left, &rt).unwrap();
        assert!(matches!(p.as_slice(), [Action::BankOps { ops, .. }] if matches!(ops.as_slice(), [crate::exec::BankOp::DepositAll(COINS)])), "{p:?}");
        left.inv.slots[0] = Some((COINS, 9_000));
        assert!(guild_plan("Nobody Steel", &left, &rt).is_none(), "loot coins under GUILD_COIN_KEEP stay");
        guild_reset();
    }
}

/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, BOOK);
    crate::held!(v, HOLDING);
    crate::held!(v, GUILD_LEDGER);
    crate::held!(v, GUILD_NEXT);
}

#[cfg(test)]
mod tool_tests {

    use super::*;
    fn key(k: &str) -> u16 { gear::all().find(|g| g.key == k).unwrap().obj }
    fn gatherer(stat: u8, lvl: u8, attack_xp: u32, inv: &[u16], worn: &[u16]) -> World {
        let mut w = World::default();
        w.stats.insert(stat, (0, lvl)); w.stats.insert(0, (attack_xp, 1));
        w.inv.slots = vec![None; 28]; w.worn.slots = vec![None; 14];
        for (i, o) in inv.iter().enumerate() { w.inv.slots[i] = Some((*o, 1)); }
        for o in worn { w.worn.slots[3] = Some((*o, 1)); }
        w
    }
    #[test]
    fn a_woodcutter_orders_the_steel_axe_bobs_shop_stocks() {
        // a name no other test uses: fleet.rs and stock.rs drive "Wes Hewer" through tool_buy into the shared BOOK.tools, which flipped this one's order
        let _t = super::tests::SERIAL.lock(); // the book-resetting tests (and their log drain) must not interleave
        let w = gatherer(crate::fleet::STAT_WOODCUTTING, 60, 0, &[key("bronze_axe")], &[]);
        let b = tool_buy("Axe Orderer", Job::Woodcutter, &w).unwrap();
        // mithril and better need a Smith (no shop sells them): the shop tier is steel
        assert_eq!((b.obj, b.npc, b.slot), (key("steel_axe"), crate::ids::NPC_BOB, 3));
        assert!(b.price > 200 && b.price < 300);
        // a level-1 woodcutter can't use steel (Woodcutting 6)
        let low = gatherer(crate::fleet::STAT_WOODCUTTING, 3, 0, &[key("bronze_axe")], &[]);
        assert_eq!(tool_buy("Low Cutter", Job::Woodcutter, &low).unwrap().obj, key("iron_axe"));
        // holding it (or wearing it): nothing better to buy, and the order is filled
        let has = gatherer(crate::fleet::STAT_WOODCUTTING, 60, 0, &[], &[key("steel_axe")]);
        assert!(tool_buy("Axe Orderer", Job::Woodcutter, &has).is_none());
        assert!(events().iter().any(|l| l.contains("Axe Orderer: SUPPLY order filled: Steel axe (tool)")));
    }
    #[test]
    fn a_digger_orders_the_best_pickaxe_nurmof_stocks() {
        let w = gatherer(crate::ids::STAT_MINING, 70, 0, &[key("steel_pickaxe")], &[]);
        let b = tool_buy("Dig Ger", Job::Digger, &w).unwrap();
        assert_eq!((b.obj, b.npc, b.slot), (key("rune_pickaxe"), 594, 5));
        let mid = gatherer(crate::ids::STAT_MINING, 25, 0, &[key("bronze_pickaxe")], &[]);
        assert_eq!(tool_buy("Dig Ger", Job::Digger, &mid).unwrap().obj, key("mithril_pickaxe"));
    }
    #[test]
    fn a_digger_buys_the_best_pickaxe_the_purse_pays() {
        let none = |_: u16, _: u16| false;
        let bronze = gatherer(crate::ids::STAT_MINING, 70, 0, &[key("bronze_pickaxe")], &[]);
        let pick = |name: &str, w: &World, purse: u32, out: &dyn Fn(u16, u16) -> bool| tool_buy_within(name, Job::Digger, w, Some(purse), out).map(|b| b.obj);
        assert_eq!(pick("Purse A", &bronze, 45_000, &none), Some(key("rune_pickaxe")), "flush: the top tier");
        assert_eq!(pick("Purse B", &bronze, 20_000, &none), Some(key("adamant_pickaxe")), "rune is out of reach: adamant");
        assert_eq!(pick("Purse C", &bronze, 2_000, &none), Some(key("mithril_pickaxe")), "adamant (3.7k) is too: mithril");
        let poor = pick("Purse D", &bronze, 500, &none).map(|o| gear::get(o).unwrap().tool.as_ref().unwrap().tier);
        assert!(poor.is_some_and(|t| t < gear::get(key("mithril_pickaxe")).unwrap().tool.as_ref().unwrap().tier), "500 gp: a cheaper tier, not mithril");
        assert_eq!(pick("Purse D0", &bronze, 5, &none), None, "nothing affordable");
        let adamant_out = |_: u16, o: u16| o == key("adamant_pickaxe");
        assert_eq!(pick("Purse E", &bronze, 20_000, &adamant_out), Some(key("mithril_pickaxe")), "adamant sold out: mithril now");
        // never the same tier again, and a holder of a better one is left alone
        let mith = gatherer(crate::ids::STAT_MINING, 70, 0, &[key("mithril_pickaxe")], &[]);
        assert_eq!(pick("Purse F", &mith, 2_000, &none), None);
        assert_eq!(pick("Purse G", &mith, 20_000, &none), Some(key("adamant_pickaxe")));
        // an adamant holder wants rune only when the purse is well over its price (2x), not at the bare price
        let adam = gatherer(crate::ids::STAT_MINING, 70, 0, &[], &[key("adamant_pickaxe")]);
        assert_eq!(pick("Purse H", &adam, 45_000, &none), None);
        assert_eq!(pick("Purse I", &adam, 90_000, &none), Some(key("rune_pickaxe")));
        // no purse: the old behaviour, the best tier the level allows
        assert_eq!(tool_buy("Purse J", Job::Digger, &bronze).unwrap().obj, key("rune_pickaxe"));
    }
    #[test]
    fn the_rich_rule_doubles_the_price_from_adamant_up() {
        assert!(pickaxe_affordable(3_700, 3_700, Some(1), 4), "a bronze holder pays the bare price");
        assert!(!pickaxe_affordable(42_000, 42_300, Some(4), 4));
        assert!(!pickaxe_affordable(84_000, 42_300, Some(4), 4), "adamant holder: 2 x 42,300 = 84,600");
        assert!(pickaxe_affordable(84_600, 42_300, Some(4), 4));
    }
    #[test]
    fn wield_what_the_attack_allows_and_bank_the_rest() {
        // Attack 1 (0 xp): iron, not steel; the bronze one goes to the bank once a faster tool is carried
        let w = gatherer(crate::ids::STAT_MINING, 70, 0, &[key("bronze_pickaxe"), key("iron_pickaxe"), key("steel_pickaxe")], &[]);
        assert_eq!(tool_wield(Job::Digger, &w), Some(key("iron_pickaxe")));
        assert_eq!(stale_tools(Job::Digger, &w).len(), 2, "bronze and iron are junk next to steel");
        let worn = gatherer(crate::ids::STAT_MINING, 70, 0, &[key("bronze_pickaxe")], &[key("iron_pickaxe")]);
        assert_eq!(tool_wield(Job::Digger, &worn), None, "the worn one is already the best wieldable");
        assert_eq!(stale_tools(Job::Digger, &worn), vec![key("bronze_pickaxe")]);
        assert!(stale_tools(Job::Woodcutter, &worn).is_empty(), "an axe job doesn't judge pickaxes");
    }
}
