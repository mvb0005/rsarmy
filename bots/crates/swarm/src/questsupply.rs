//! Quest supplies (user, 2026-11-26, seeing Ivo Steel fly-fish and cook trout for Death Plateau: "why is ivo steel cooking?
//! we should be trading him food if that's what he needs"). One path for any item a quest spec declares (`quest::needs`):
//! - **The Steel** (quest::role, ahead of the spec's step): walks to the producer's desk and asks in public chat
//!   (`wtb trout 10`, chatmarket.rs). The producer answers `<name> trade me` or `<name> no trout` (asked again every
//!   NO_WAIT), and a desk.rs trade moves the items. With no producer online, or nothing served within SUPPLY_WAIT, the
//!   Steel falls back to the spec's own gathering (death.rs `supplies`) until it holds the items.
//! - **Producers** are pinned by a roster tag on `Job::Carrier`, the way the lobster courier is. No fleet site has the tag,
//!   so nothing else deals them work (`courier::special`). Each works one station (single-station roles):
//!   - the **trout Fisher** (`trout_fish`): a Rimmington Fisher with Fishing ≥ FISH_MIN. It lures trout at Barbarian
//!     Village (npc 328 0_48_53_freshfish op1; spots from fishing_movement_barbarian_village_enum). Its fly rod comes from
//!     Gerrant's (its own coins, else the Treasurer). Its feathers come from the Steels' bank stock by the PM meet
//!     (chatmarket::want), with Gerrant's as the meet's own fallback; the meet banks them and the Fisher draws them at
//!     Edgeville. Salmon (Fishing 30) goes overboard. It takes a full pack (or HANDIN_LOW while the Cook runs low) to the
//!     Cook (`trout_in`, ToOwner).
//!   - the **trout Cook** (`trout_cook`): a Rimmington Cook (Cooking ~90, so no burns) at the long hall's fire beside the
//!     spots (loc 2732, 3078,3445). It cooks on the fire, drops burnt fish, and holds the cooked stock in its pack. Its desk
//!     `trout_out` (ToPartner) serves the Steels from that stock. The pack caps the stock: while the Cook is full, the Fisher
//!     waits beside it.
//! - the **bread Baker** (`bread_run`): a Rimmington Cook (Cooking level doesn't matter: it only shops). It buys bread at the
//!   Ardougne baker (Treasurer coins when short) and carries BREAD_CARRY, and stands beside the trout Cook with its own
//!   desk `bread_out` (ToPartner), so one walk to Barbarian Village fetches both of Death Plateau's needs. The baker's
//!   stock restocks 1 bread a minute, so a short stock is waited out at the counter, never fished for.
//! - Logs: `QSUPPLY` lines (drafts, answers, serves, hand-ins, a status line every STATUS_EVERY) and the Steel's `QUEST <id>
//!   supply` lines. Status: fleet → `quest_supply`.
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::army::{in_trade, Job, Member, Routes, Shared};
use crate::chatmarket::{self, Heard, OnNo};
use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::net::Out;
use crate::webwalk::render::Goal;
use crate::world::{Region, World};

/// the roster tags (Member.site) of the two producers
pub const FISH_TAG: &str = "trout_fish";
pub const COOK_TAG: &str = "trout_cook";
pub const BAKER_TAG: &str = "bread_run";

// objs (obj.pack)
pub const TROUT: u16 = 333;
pub const RAW_TROUT: u16 = 335;
pub const RAW_SALMON: u16 = 331;
pub const BURNT_FISH: u16 = 343;
pub const FLY_ROD: u16 = 309;
pub const FEATHER: u16 = chatmarket::FEATHER;
pub const BREAD: u16 = crate::quest::death::BREAD;
const COINS: u16 = crate::ids::COINS;

/// Barbarian Village's lure/bait spot (npc.pack 328=0_48_53_freshfish) and the tiles it moves between
pub const SPOT_NPC: u16 = 328;
pub const SPOTS: &[(i32, i32)] = &[(3110, 3434), (3110, 3433), (3110, 3432), (3104, 3425), (3104, 3424)];
/// the long hall's fire (m48_53 LOC 2732 at 6,53; its twin at 3079,3445) and the Cook's tile beside it (the desk spot)
pub const FIRE: (u16, i32, i32) = (2732, 3078, 3445);
pub const STAND: (i32, i32) = (3079, 3444);
/// both producers bank at Edgeville (fleet::BANKS "edgeville")
pub const BOOTH: (u16, i32, i32) = crate::fleet::BANKS[3];
/// Gerrant's fishingshop stock3 = fly fishing rod
const GERRANT_ROD_SLOT: usize = 2;
/// the Ardougne baker's stock1 = bread
const BAKER_BREAD_SLOT: usize = 0;
/// coins the Baker wants to buy a batch with, and under which it asks the Treasurer
const BREAD_COINS: u32 = 150;

pub const IN: &str = "trout_in";
pub const OUT: &str = "trout_out";
pub fn in_desk() -> DeskSpec { DeskSpec { name: IN, flow: Flow::ToOwner, at: STAND, level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::IfHolding } }
pub const BREAD_OUT: &str = "bread_out";
pub fn bread_desk() -> DeskSpec { DeskSpec { name: BREAD_OUT, flow: Flow::ToPartner, at: STAND, level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::Always } }
/// bread the Baker carries (a Steel takes 10), and the least it serves with
pub const BREAD_CARRY: u32 = 20;
pub const BREAD_SERVE: u32 = 10;
pub fn out_desk() -> DeskSpec { DeskSpec { name: OUT, flow: Flow::ToPartner, at: STAND, level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::Always } }

/// Fishing to lure trout, Cooking to cook it
pub const FISH_MIN: u8 = 20;
pub const COOK_MIN: u8 = 15;
/// one PM meet's feathers (the Steels hold ~220k between them)
pub const FEATHER_WANT: u32 = 300;
/// a Steel waits this long at the desk (from its first ask, or the desk's last progress) before it gathers the items itself
pub const SUPPLY_WAIT: Duration = Duration::from_secs(10 * 60);
/// a want not looked at for this long is a new one (the Steel rested or fought meanwhile): its wait starts over
const WANT_GAP: Duration = Duration::from_secs(120);
/// the Fisher's feather meet: at most one per this long (a meet that ended without feathers is not re-sent at once)
const FEATHER_EVERY: Duration = Duration::from_secs(10 * 60);
static FEATHER_ASKED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// fallen back: no desk for this item for this long (or until the need is gone)
const FELL_FOR: Duration = Duration::from_secs(2 * 3600);
/// the Cook said no: ask again this much later
const NO_WAIT: Duration = Duration::from_secs(60);
/// the Fisher hands in before a full pack once it holds this many and the Cook holds less than this
pub const HANDIN_LOW: u32 = 10;
pub const STATUS_EVERY: Duration = Duration::from_secs(300);
/// the Cook counts as online while its think ran this recently
const FRESH: Duration = Duration::from_secs(60);
/// a Steel falls back for "no producer" only when the Cook's think hasn't run for this long: a minute-long gap (a long
/// walk, a reload) sent Ned Steel back to fishing for 4 trout at once (2026-11-26)
const KNOWN: Duration = Duration::from_secs(15 * 60);

pub fn is_fisher(m: &Member) -> bool { m.job == Job::Carrier && m.site.as_deref() == Some(FISH_TAG) }
pub fn is_cook(m: &Member) -> bool { m.job == Job::Carrier && m.site.as_deref() == Some(COOK_TAG) }
pub fn is_baker(m: &Member) -> bool { m.job == Job::Carrier && m.site.as_deref() == Some(BAKER_TAG) }
pub fn is_producer(m: &Member) -> bool { is_fisher(m) || is_cook(m) || is_baker(m) }
/// a need for food from the food desks (courier.rs food), in pieces: the desk picks the kind (best heal first). The quest
/// role declares it for a stage's ration (survive::need), the farm for a food pen (farm.rs fighter_plan).
pub const FOOD: u16 = u16::MAX - 1;
/// an item some producer here makes
pub fn produces(obj: u16) -> bool { obj == TROUT || obj == BREAD || obj == FOOD }
/// fallen back to the own bank for food: no desk for this long (or until the need is gone)
const FOOD_FELL_FOR: Duration = Duration::from_secs(10 * 60);
/// a PM meet that ended without food: want again this much later
const MEET_AGAIN: Duration = Duration::from_secs(120);
fn held_of(w: &World, obj: u16) -> u32 { if obj == FOOD { crate::quest::survive::food_count(w) } else { w.inv.count(obj) } }

fn on_ground(w: &World) -> bool { w.region() == Region::Surface && w.pos().is_some_and(|p| p.2 == 0) }
/// standing at the desk (the Cook's tile, within the desk's radius)
pub fn at_desk(w: &World) -> bool { on_ground(w) && w.dist(STAND.0, STAND.1) <= 6 }
fn at_booth(w: &World) -> bool { on_ground(w) && w.dist(BOOTH.1, BOOTH.2) <= 4 }
fn banked(w: &World, o: u16) -> u32 { if w.bank_seen { w.bank.count(o) } else { 0 } }
fn kinds(w: &World) -> Vec<u16> { let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).collect(); v.sort(); v.dedup(); v }
/// what a producer banks (everything but `keep`)
fn junk(w: &World, keep: &[u16]) -> Vec<u16> { kinds(w).into_iter().filter(|o| !keep.contains(o)).collect() }
/// drop every `obj` (keep the rest)
fn drop_all(w: &World, obj: u16) -> Action { Action::Drop { keep: kinds(w).into_iter().filter(|o| *o != obj).collect() } }

// ---------------------------------------------------------------- shared state
#[derive(Default)]
struct Book {
    cook: Option<String>, fisher: Option<String>,
    /// the Cook's pack as last seen: cooked, raw, free slots, and when
    cooked: u32, raw: u32, free: u32, seen: Option<Instant>,
    /// Steel → the count it asked for
    wants: HashMap<String, u32>,
    /// desk trades booked (each desk's `done` as last seen); served Steels and trout, hand-ins and raw trout in
    done_out: u64, done_in: u64, served: u64, trout: u64, handins: u64, raw_in: u64,
    answers: u64, nos: u64, fell: u64,
    /// the bread Baker: its name, bread carried, when its think ran, the Steels' asks, trades booked, bread served
    baker: Option<String>, bread: u32, bseen: Option<Instant>, bwants: HashMap<String, u32>, bdone: u64, bserved: u64, bbread: u64, banswers: u64, bnos: u64,
    bline: Option<Instant>,
    line: Option<(Instant, u32, u64)>,
}
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);

/// a Steel's open want: the item, the count it must hold, since when, and when last looked at
#[derive(Clone, Copy, Debug)]
struct Want { obj: u16, target: u32, since: Instant, seen: Instant, progress: u64,
    /// FOOD: how this Steel gets it (a desk, a PM meet) and when it last asked for a meet
    route: Option<crate::courier::food::Route>, wanted: Option<Instant> }
static WANTS: LazyLock<Mutex<HashMap<String, Want>>> = LazyLock::new(Default::default);
/// Steel → (item, when it fell back to gathering it)
static FELL: LazyLock<Mutex<HashMap<String, (u16, Instant)>>> = LazyLock::new(Default::default);

/// the trout Cook, if its think ran lately
pub fn cook_online() -> Option<String> { let b = BOOK.lock().unwrap(); b.cook.clone().filter(|_| b.seen.is_some_and(|t| t.elapsed() < FRESH)) }
/// a counter that rises whenever the trout desk makes progress (raw trout handed in, the Cook's pack filling)
fn progress() -> u64 { let b = BOOK.lock().unwrap(); b.raw_in + (b.cooked + b.raw) as u64 }
/// the same for the bread desk (bread bought, a Steel served)
fn bread_progress() -> u64 { let b = BOOK.lock().unwrap(); b.bserved + b.bread as u64 }
/// the bread Baker, if its think ran lately
pub fn baker_online() -> Option<String> { let b = BOOK.lock().unwrap(); b.baker.clone().filter(|_| b.bseen.is_some_and(|t| t.elapsed() < FRESH)) }
/// there is a bread Baker at all (its think ran within KNOWN)
pub fn baker_known() -> Option<String> { let b = BOOK.lock().unwrap(); b.baker.clone().filter(|_| b.bseen.is_some_and(|t| t.elapsed() < KNOWN)) }
/// the producer of `obj` (trout: the Cook, bread: the Baker), online / known
fn owner_online(obj: u16) -> Option<String> { if obj == BREAD { baker_online() } else { cook_online() } }
fn owner_known(obj: u16) -> Option<String> { if obj == BREAD { baker_known() } else { cook_known() } }
/// the desk a Steel trades `obj` at
fn desk_of_item(obj: u16) -> DeskSpec { if obj == BREAD { bread_desk() } else { out_desk() } }
/// there is a trout Cook at all (its think ran within KNOWN)
pub fn cook_known() -> Option<String> { let b = BOOK.lock().unwrap(); b.cook.clone().filter(|_| b.seen.is_some_and(|t| t.elapsed() < KNOWN)) }
/// the item and the count this Steel is collecting at a producer's desk now
pub fn asking(name: &str) -> Option<(u16, u32)> { WANTS.lock().unwrap().get(name).map(|w| (w.obj, w.target)) }
/// a farm fighter may wait for the food desks (farm::pen_for): a desk courier is known and we haven't fallen back lately
pub fn food_desk_ok(name: &str) -> bool {
    crate::courier::food::known() && !FELL.lock().unwrap().get(name).is_some_and(|(o, t)| *o == FOOD && t.elapsed() < FOOD_FELL_FOR)
}
/// test hook: this Steel fell back from the food desks just now
#[cfg(test)]
pub fn test_fell(name: &str) { WANTS.lock().unwrap().remove(name); FELL.lock().unwrap().insert(name.to_string(), (FOOD, Instant::now())); }
/// A Steel's food route now (pure but for the desks' book): the desk at its nearest bank, a meet, or the nearest open desk.
fn food_route(w: &World, keep: Option<crate::courier::food::Route>) -> (crate::courier::food::Route, String) {
    use crate::courier::food::{self as f, Route};
    let open = f::open_desks();
    // (a desk still open keeps its Steels: no flapping to a meet halfway there)
    if let Some(Route::Desk(i)) = keep { if let Some(o) = open.iter().find(|o| o.i == i) { return (Route::Desk(i), format!("the {} food desk ({})", f::DESKS[i].label, o.courier)); } }
    let (x, z) = w.pos().map(|p| (p.0, p.1)).unwrap_or((0, 0));
    let bank = chatmarket::nearest_bank_to(x, z);
    let near: Vec<(usize, usize, i32)> = open.iter().map(|o| { let b = f::booth(o.i); (o.i, f::DESKS[o.i].bank, w.dist(b.1, b.2)) }).collect();
    let meet = f::meet_holder();
    let r = f::route(bank, &near, meet.is_some());
    let label = match r {
        Route::Desk(i) => format!("the {} food desk ({})", f::DESKS[i].label, open.iter().find(|o| o.i == i).map_or("?", |o| o.courier.as_str())),
        Route::Meet => format!("a PM meet at {} ({})", chatmarket::BANK_NAMES[bank], meet.map_or("?".into(), |m| m.0)),
        Route::None => "the food desks (none open)".into(),
    };
    (r, label)
}

// ---------------------------------------------------------------- pure decisions (unit tested)
/// Why a Steel stops waiting for a desk and gathers the items itself: no producer for a minute (a hot reload rebuilds the
/// book: the Cook's first think may trail the Steel's), or SUPPLY_WAIT gone by.
pub fn fallback(online: bool, waited: Duration) -> Option<&'static str> {
    if !online && waited > Duration::from_secs(60) { Some("no producer online") } else if waited > SUPPLY_WAIT { Some("nothing served in 10 min") } else { None }
}
/// The Cook's answer to a heard ask: None = not its business (a Steel's `wtb trout <n>` only); Some(true) = `trade me`,
/// Some(false) = `no trout` (it holds less than asked).
pub fn answer(steel: bool, buy: bool, item: u16, obj: u16, n: u32, stock: u32) -> Option<bool> {
    if !steel || !buy || obj != item || n == 0 { return None; }
    Some(stock >= n)
}
/// What a trade with a Steel moves: its ask of the cooked trout in the Cook's pack. None until the pack holds it.
pub fn serve_load(item: u16, cooked: u32, want: u32) -> Option<Load> { let n = want.max(1); (cooked >= n).then(|| vec![(item, n)]) }
/// The Fisher's hand-in: how many raw trout to give the Cook now. Some(n) when the pack is full, or it holds HANDIN_LOW while
/// the Cook holds less than that (cooked + raw); never more than the Cook has room for, None when it has none.
pub fn hand_in(raw: u32, free: usize, cook_free: u32, cook_stock: u32) -> Option<u32> {
    if raw == 0 || cook_free == 0 { return None; }
    (free == 0 || (raw >= HANDIN_LOW && cook_stock < HANDIN_LOW)).then(|| raw.min(cook_free))
}

// ---------------------------------------------------------------- the Steel's side
/// what the quest role does for a declared need
#[derive(Debug)]
pub enum Trip { /** free this many slots first (quest::Do::MakeRoom) */ Room(usize), /** these actions (empty: stand, the session asks and trades) */ Go(Vec<Action>) }

/// The quest role's supply step for quest `id` with `needs` (quest::needs: obj, count still lacking). None: nothing a producer
/// makes is lacking, or we fell back (the spec gathers). `log` gets the lines worth logging.
pub fn trip(name: &str, id: &str, needs: &[(u16, u32)], w: &World, log: &mut Vec<String>) -> Option<Trip> {
    let Some(&(obj, n)) = needs.iter().find(|(o, n)| *n > 0 && produces(*o)) else {
        WANTS.lock().unwrap().remove(name);
        FELL.lock().unwrap().remove(name);
        return None;
    };
    let food = obj == FOOD;
    if FELL.lock().unwrap().get(name).is_some_and(|(o, t)| *o == obj && t.elapsed() < if food { FOOD_FELL_FOR } else { FELL_FOR }) { return None; }
    let item = if food { "food" } else { chatmarket::item_name(obj).unwrap_or("?") };
    let tag = if id == "farm" { "FARM".to_string() } else { format!("QUEST {id}") };
    let now = Instant::now();
    let held = held_of(w, obj);
    let cook = owner_known(obj);
    let kept = WANTS.lock().unwrap().get(name).filter(|e| e.obj == obj).and_then(|e| e.route);
    let (route, label, known) = if food {
        let (r, l) = food_route(w, kept);
        (Some(r), l, crate::courier::food::known())
    } else { (None, format!("the {} desk at Barbarian Village ({})", if obj == BREAD { "bread" } else { "trout" }, cook.as_deref().unwrap_or(if obj == BREAD { "no Baker online" } else { "no Cook online" })), cook.is_some()) };
    let want = {
        let mut m = WANTS.lock().unwrap();
        let p = if food { crate::courier::food::progress() } else if obj == BREAD { bread_progress() } else { progress() };
        let new = !m.contains_key(name);
        let e = m.entry(name.to_string()).or_insert(Want { obj, target: held + n, since: now, seen: now, progress: p, route, wanted: None });
        let fresh = new || e.obj != obj || now.duration_since(e.seen) > WANT_GAP;
        if fresh { *e = Want { obj, target: held + n, since: now, seen: now, progress: p, route, wanted: None }; }
        // the producers moved (a hand-in, the stock grew, a desk served someone): the wait starts over, a desk filling up
        // isn't a silent one
        if p > e.progress { e.progress = p; e.since = now; }
        if !fresh && e.route != route { log.push(format!("{name}: {tag} supply: {item} now from {label}")); }
        e.seen = now; e.target = held + n; e.route = route;
        if fresh { log.push(format!("{name}: {tag} supply: {n} {item} from {label}")); }
        *e
    };
    if let Some(why) = fallback(known, now.duration_since(want.since)) {
        WANTS.lock().unwrap().remove(name);
        FELL.lock().unwrap().insert(name.to_string(), (obj, now));
        BOOK.lock().unwrap().fell += 1;
        if food { chatmarket::clear(name); }
        log.push(format!("{name}: {tag} supply: {why}; {}", if food { format!("the {n} food from its own bank ({})", crate::courier::food::desks_line()) } else { format!("gathering the {n} {item} itself") }));
        return None;
    }
    if w.free_slots() < n as usize { return Some(Trip::Room(n as usize)); }
    if let Some(r) = route {
        use crate::courier::food::Route;
        let close_journal = w.main_if == Some(crate::quest::role::QUEST_JOURNAL_IF) && !in_trade(w);
        return Some(Trip::Go(match r {
            Route::Desk(i) if !crate::courier::food::by_desk(i, w) => { let b = crate::courier::food::booth(i); vec![Action::Travel(Goal::near(0, b.1, b.2, 3))] }
            _ if close_journal => vec![Action::Dialog { choices: vec![], until: Cond::Lacks(u16::MAX), timeout: 5 }],
            // at the desk, or waiting on a meet (meet_tick owns the legs once agreed), or for a desk to open
            _ => vec![],
        }));
    }
    if at_desk(w) {
        // an open main interface (the quest journal) blocks the trade, as at the treasury
        if w.main_if == Some(crate::quest::role::QUEST_JOURNAL_IF) && !in_trade(w) { return Some(Trip::Go(vec![Action::Dialog { choices: vec![], until: Cond::Lacks(u16::MAX), timeout: 5 }])); }
        return Some(Trip::Go(vec![]));
    }
    Some(Trip::Go(vec![Action::Travel(Goal::near(0, STAND.0, STAND.1, 3))]))
}

/// Every think of a questing Steel (rcarmy): at the desk with an open want, ask the Cook (`wtb trout <n>`) and take the trade.
pub fn steel_tick(name: &str, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, exec_busy: bool) {
    let Some((obj, target)) = asking(name) else { return };
    if obj == FOOD { food_tick(name, target, w, out, sh, ctl, exec_busy); return; }
    let spec = desk_of_item(obj);
    let trading = in_trade(w);
    let held = w.inv.count(obj);
    if held >= target && !trading {
        WANTS.lock().unwrap().remove(name);
        chatmarket::clear(name);
        crate::desk::leave_paid(sh, &spec, name);
        sh.lock().unwrap().event(format!("{name}: QUEST supply: holding {held} {} from its desk", chatmarket::item_name(obj).unwrap_or("?")));
        return;
    }
    if !at_desk(w) && !trading { return; }
    let Some(owner) = owner_online(obj) else { return };
    if trading || !exec_busy {
        let go = chatmarket::asker_tick(name, &owner, spec.name, STAND, true, obj, target.saturating_sub(held), OnNo::Wait(NO_WAIT), w, out, sh);
        if trading || go { crate::desk::partner_tick(name, &owner, &spec, &vec![], w, out, sh, ctl); }
    }
}

/// One line per food withdraw from a Steel's own bank (at most one a minute per Steel), with the food desks' state.
pub fn log_bank_food(name: &str, tag: &str, gate: bool, obj: u16, n: u32, log: &mut dyn FnMut(String)) {
    static LAST: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    let mut m = LAST.lock().unwrap();
    if m.get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(60)) { return; }
    m.insert(name.to_string(), Instant::now());
    drop(m);
    let fell = FELL.lock().unwrap().get(name).is_some_and(|(o, t)| *o == FOOD && t.elapsed() < FOOD_FELL_FOR);
    let why = if gate { "the low-hp gate" } else if fell { "supply fallback" } else { "supply, not via the desks" };
    log(format!("{name}: {tag} FOOD from own bank: {obj} to {n} ({why}; desks: {})", crate::courier::food::desks_line()));
}

/// A Steel's food want (FOOD, `target` pieces): at its desk, ask the courier for the kind the desk serves (`wtb swordfish 8`)
/// and take the trade; on a meet route, PM the central courier (chatmarket::want), whose meet then owns the legs.
fn food_tick(name: &str, target: u32, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl, exec_busy: bool) {
    use crate::courier::food::{self as f, Route};
    let trading = in_trade(w);
    let held = crate::quest::survive::food_count(w);
    let Some(want) = WANTS.lock().unwrap().get(name).copied() else { return };
    if held >= target && !trading {
        WANTS.lock().unwrap().remove(name);
        chatmarket::clear(name);
        if let Some(Route::Desk(i)) = want.route { crate::desk::leave_paid(sh, &f::spec(i), name); }
        sh.lock().unwrap().event(format!("{name}: FOOD got: holding {held} food ({} min)", want.since.elapsed().as_secs() / 60));
        return;
    }
    let n = target.saturating_sub(held).clamp(1, f::STEEL_MAX);
    match want.route {
        Some(Route::Desk(i)) => {
            if !f::by_desk(i, w) && !trading { return; }
            let Some((owner, kind)) = f::server(i) else { return };
            let spec = f::spec(i);
            if trading || !exec_busy {
                let go = chatmarket::asker_tick(name, &owner, spec.name, spec.at, true, kind, n, OnNo::Wait(NO_WAIT), w, out, sh);
                if trading || go { crate::desk::partner_tick(name, &owner, &spec, &vec![], w, out, sh, ctl); }
            }
        }
        Some(Route::Meet) => {
            if chatmarket::wanting(name) || want.wanted.is_some_and(|t| t.elapsed() < MEET_AGAIN) { return; }
            let Some((courier, kind, _)) = f::meet_holder() else { return };
            chatmarket::want(name, kind, n);
            if let Some(e) = WANTS.lock().unwrap().get_mut(name) { e.wanted = Some(Instant::now()); }
            sh.lock().unwrap().event(format!("{name}: FOOD meet: {n} {} by PM from {courier}", chatmarket::item_name(kind).unwrap_or("?")));
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- the producers
/// One Rimmington Cook and one Rimmington Fisher become the trout producers, once each (fleet::think's draft).
pub fn draft(s: &mut Shared, moves: &mut usize) {
    let online = |s: &Shared, n: &str| s.live.get(n).is_some_and(|l| l.online);
    let lvl = |s: &Shared, n: &str, i: usize| s.fleet.stats.get(n).map_or(1, |x| x.0[i]);
    let coins = |s: &Shared, n: &str| s.live.get(n).map_or(0, |l| l.inv.iter().filter(|(o, _)| *o == COINS).map(|(_, c)| *c).sum::<u32>());
    let rimmington = |m: &Member| m.site.as_deref() == Some("fish_rimmington");
    if *moves < 4 && !s.roster.iter().any(|m| !m.retired && is_cook(m)) {
        // (never the Rimmington food desk's owner: the fleet's shrimps)
        let food = crate::fleet::cook_food_owner(s);
        let pick = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && rimmington(m) && online(s, &m.name) && lvl(s, &m.name, 3) >= COOK_MIN && food.as_deref() != Some(m.name.as_str()))
            .max_by_key(|m| (lvl(s, &m.name, 3), std::cmp::Reverse(m.name.clone()))).map(|m| (m.name.clone(), lvl(s, &m.name, 3)));
        if let Some((n, c)) = pick {
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n) { m.job = Job::Carrier; m.site = Some(COOK_TAG.into()); }
            s.event(format!("{n}: QSUPPLY Rimmington Cook → trout Cook (Cooking {c}): cooks at the Barbarian Village fire, serves the questing Steels"));
            s.save_roster();
            *moves += 1;
        }
    }
    if *moves < 4 && !s.roster.iter().any(|m| !m.retired && is_baker(m)) {
        // a Rimmington Cook that is neither the trout Cook nor the Rimmington food desk's owner (the fleet's shrimps)
        let food = crate::fleet::cook_food_owner(s);
        let pick = s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && rimmington(m) && online(s, &m.name) && food.as_deref() != Some(m.name.as_str()))
            .min_by_key(|m| (lvl(s, &m.name, 3), m.name.clone())).map(|m| m.name.clone());
        if let Some(n) = pick {
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n) { m.job = Job::Carrier; m.site = Some(BAKER_TAG.into()); }
            s.event(format!("{n}: QSUPPLY Rimmington Cook → bread Baker: buys bread at the Ardougne baker, serves the questing Steels at Barbarian Village"));
            s.save_roster();
            *moves += 1;
        }
    }
    if *moves < 4 && !s.roster.iter().any(|m| !m.retired && is_fisher(m)) {
        let pick = s.roster.iter().filter(|m| m.job == Job::Fisher && !m.retired && rimmington(m) && online(s, &m.name) && lvl(s, &m.name, 1) >= FISH_MIN && !crate::farm::on_shift(&m.name))
            .max_by_key(|m| (coins(s, &m.name), std::cmp::Reverse(m.name.clone()))).map(|m| (m.name.clone(), lvl(s, &m.name, 1), coins(s, &m.name)));
        if let Some((n, f, c)) = pick {
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n) { m.job = Job::Carrier; m.site = Some(FISH_TAG.into()); }
            s.event(format!("{n}: QSUPPLY Rimmington Fisher → trout Fisher (Fishing {f}, {c} coins): lures trout at Barbarian Village for the trout Cook"));
            s.save_roster();
            *moves += 1;
        }
    }
}

/// What a producer's think does at its station (fleet::think): None = its plan runs
#[derive(Debug)]
pub enum Mode { /** the Cook's desks */ Desk, /** the Baker's desk */ Bread, /** the Fisher gives the Cook `n` raw trout */ HandIn(u32), /** the Fisher's feather meet owns the exec */ Meet }

/// Every think of a producer: publish the Cook's stock, the status line, and say which desk work it does now.
pub fn think(name: &str, m: &Member, w: &World, sh: &Arc<Mutex<Shared>>, window_recent: bool) -> Option<Mode> {
    if is_cook(m) {
        let (cooked, raw) = (w.inv.count(TROUT), w.inv.count(RAW_TROUT));
        let work = crate::desk::has_work(sh, &out_desk()) || crate::desk::has_work(sh, &in_desk());
        let mut line = None;
        {
            let mut b = BOOK.lock().unwrap();
            b.cook = Some(name.to_string());
            if !window_recent { b.cooked = cooked; b.raw = raw; b.free = w.free_slots() as u32; }
            b.seen = Some(Instant::now());
            if b.line.is_none_or(|l| l.0.elapsed() >= STATUS_EVERY) {
                let prev = b.line;
                line = Some(format!("{name}: QSUPPLY trout desk: {cooked} cooked, {raw} raw, {} free ({}) · served {} Steels {} trout · {} hand-ins {} raw · {} answers {} no · {} fallbacks · Fisher {}",
                    w.free_slots(), prev.map_or("?".into(), |p| format!("{:+}", cooked as i64 - p.1 as i64)), b.served, b.trout, b.handins, b.raw_in, b.answers, b.nos, b.fell, b.fisher.as_deref().unwrap_or("none")));
                b.line = Some((Instant::now(), cooked, b.served));
            }
        }
        if let Some(l) = line { sh.lock().unwrap().event(l); }
        // the desks while idle at the fire (nothing raw to cook), or with someone waiting; cooking otherwise (the plan)
        return (at_desk(w) && w.dist(STAND.0, STAND.1) <= 2 && (window_recent || work || raw == 0)).then_some(Mode::Desk);
    }
    if is_baker(m) {
        let bread = w.inv.count(BREAD);
        let work = crate::desk::has_work(sh, &bread_desk());
        let mut line = None;
        {
            let mut b = BOOK.lock().unwrap();
            b.baker = Some(name.to_string());
            if !window_recent { b.bread = bread; }
            b.bseen = Some(Instant::now());
            if b.bline.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
                b.bline = Some(Instant::now());
                line = Some(format!("{name}: QSUPPLY bread desk: {bread} bread, {} free · served {} Steels {} bread · {} answers {} no", w.free_slots(), b.bserved, b.bbread, b.banswers, b.bnos));
            }
        }
        if let Some(l) = line { sh.lock().unwrap().event(l); }
        return (at_desk(w) && (window_recent || work || bread >= BREAD_SERVE)).then_some(Mode::Bread);
    }
    if !is_fisher(m) { return None; }
    BOOK.lock().unwrap().fisher = Some(name.to_string());
    if chatmarket::meeting(name) { return Some(Mode::Meet); }
    // (what sits in our offer is still ours: counted, or the hand-in ended the moment the whole catch was offered, and the
    // window sat unaccepted to the 20 s watchdog, Sol Potter → Mira Fletch ×3, 2026-11-26)
    let raw = w.inv.count(RAW_TROUT) + if in_trade(w) { w.trade_mine.count(RAW_TROUT) } else { 0 };
    let cook_ok = cook_online().is_some();
    let (cf, cs) = { let b = BOOK.lock().unwrap(); (b.free, b.cooked + b.raw) };
    if !at_desk(w) || !cook_ok || raw == 0 { return None; }
    if window_recent || crate::desk::in_line(sh, &in_desk(), name) { return Some(Mode::HandIn(raw.min(cf.max(1)))); }
    hand_in(raw, w.free_slots(), cf, cs).map(Mode::HandIn)
}

/// A producer's desk work this frame (fleet::think, at_desk).
pub fn tick(name: &str, mode: &Mode, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    match mode {
        Mode::Meet => {}
        Mode::HandIn(n) => {
            let Some(cook) = cook_online() else { return };
            crate::desk::partner_tick(name, &cook, &in_desk(), &vec![(RAW_TROUT, *n)], w, out, sh, ctl);
        }
        Mode::Desk => cook_desk(name, w, out, exec, sh, ctl),
        Mode::Bread => baker_desk(name, w, out, exec, sh, ctl),
    }
}

fn cook_desk(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let (spec_out, spec_in) = (out_desk(), in_desk());
    let cooked = w.inv.count(TROUT);
    chatmarket::owner_listen(name, 0, &[OUT], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
        let steel = s.roster.iter().any(|m| m.name == h.who && m.job == Job::Duelist && !m.retired);
        let yes = answer(steel, h.buy, TROUT, h.obj, h.n, cooked)?;
        let ask = chatmarket::render_ask(h.buy, h.item, h.n);
        let mut b = BOOK.lock().unwrap();
        if yes {
            crate::desk::enqueue(s, &out_desk(), h.who);
            b.wants.insert(h.who.to_string(), h.n);
            b.answers += 1;
            Some((chatmarket::render_trade(h.who), format!("{name}: QSUPPLY answer {} {ask}: trade me (stock {cooked})", h.who)))
        } else {
            b.nos += 1;
            Some((chatmarket::render_no(h.who, "trout"), format!("{name}: QSUPPLY answer {} {ask}: no trout (stock {cooked})", h.who)))
        }
    });
    // the trades booked since the last look, one line each (desk.rs's RATE line has the ticks)
    let booked = |desk: &str| { let s = sh.lock().unwrap(); s.desks.get(desk).map(|d| (d.done, d.rates.iter().cloned().collect::<Vec<_>>())).unwrap_or_default() };
    let ((done_o, rates_o), (done_i, rates_i)) = (booked(OUT), booked(IN));
    let lines: Vec<String> = {
        let mut b = BOOK.lock().unwrap();
        let mut v = vec![];
        let fresh = (done_o.saturating_sub(b.done_out) as usize).min(rates_o.len());
        b.done_out = b.done_out.max(done_o);
        for (p, items, ticks) in &rates_o[rates_o.len() - fresh..] { b.served += 1; b.trout += *items as u64; b.wants.remove(p); v.push(format!("{name}: QSUPPLY served {p} {items} trout in {ticks} ticks (stock {cooked})")); }
        let fresh = (done_i.saturating_sub(b.done_in) as usize).min(rates_i.len());
        b.done_in = b.done_in.max(done_i);
        for (p, items, ticks) in &rates_i[rates_i.len() - fresh..] { b.handins += 1; b.raw_in += *items as u64; v.push(format!("{name}: QSUPPLY hand-in from {p}: {items} raw trout in {ticks} ticks")); }
        v
    };
    if !lines.is_empty() { let mut s = sh.lock().unwrap(); for l in lines { s.event(l); } }
    let wants = BOOK.lock().unwrap().wants.clone();
    let load_for = move |_: &Shared, sp: &DeskSpec, p: &str| -> Option<Load> {
        if sp.name == IN { return Some(vec![(RAW_TROUT, 0)]); }
        serve_load(TROUT, cooked, wants.get(p).copied().unwrap_or(10))
    };
    if exec.busy() && !in_trade(w) { return; }
    crate::desk::owner_tick(name, &[&spec_out, &spec_in], w, out, sh, ctl, &load_for);
}

fn baker_desk(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let spec = bread_desk();
    let bread = w.inv.count(BREAD);
    chatmarket::owner_listen(name, 0, &[BREAD_OUT], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
        let steel = s.roster.iter().any(|m| m.name == h.who && m.job == Job::Duelist && !m.retired);
        let yes = answer(steel, h.buy, BREAD, h.obj, h.n, bread)?;
        let ask = chatmarket::render_ask(h.buy, h.item, h.n);
        let mut b = BOOK.lock().unwrap();
        if yes {
            crate::desk::enqueue(s, &bread_desk(), h.who);
            b.bwants.insert(h.who.to_string(), h.n);
            b.banswers += 1;
            Some((chatmarket::render_trade(h.who), format!("{name}: QSUPPLY answer {} {ask}: trade me (bread {bread})", h.who)))
        } else {
            b.bnos += 1;
            Some((chatmarket::render_no(h.who, "bread"), format!("{name}: QSUPPLY answer {} {ask}: no bread (bread {bread})", h.who)))
        }
    });
    let (done, rates) = { let s = sh.lock().unwrap(); s.desks.get(BREAD_OUT).map(|d| (d.done, d.rates.iter().cloned().collect::<Vec<_>>())).unwrap_or_default() };
    let lines: Vec<String> = {
        let mut b = BOOK.lock().unwrap();
        let fresh = (done.saturating_sub(b.bdone) as usize).min(rates.len());
        b.bdone = b.bdone.max(done);
        let mut v = vec![];
        for (p, items, ticks) in &rates[rates.len() - fresh..] { b.bserved += 1; b.bbread += *items as u64; b.bwants.remove(p); v.push(format!("{name}: QSUPPLY served {p} {items} bread in {ticks} ticks (bread {bread})")); }
        v
    };
    if !lines.is_empty() { let mut s = sh.lock().unwrap(); for l in lines { s.event(l); } }
    let wants = BOOK.lock().unwrap().bwants.clone();
    let load_for = move |_: &Shared, _: &DeskSpec, p: &str| -> Option<Load> { serve_load(BREAD, bread, wants.get(p).copied().unwrap_or(BREAD_SERVE)) };
    if exec.busy() && !in_trade(w) { return; }
    crate::desk::owner_tick(name, &[&spec], w, out, sh, ctl, &load_for);
}

/// A producer's plan (courier::plan, ahead of the generic courier). None: not a producer.
pub fn plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if is_cook(m) { return Some(cook_plan(m, w, sh)); }
    if is_fisher(m) { return Some(fisher_plan(m, w, rt, sh)); }
    if is_baker(m) { return Some(baker_plan(m, w, rt, sh)); }
    None
}

fn state(sh: &Arc<Mutex<Shared>>, name: &str, s: &str) { sh.lock().unwrap().live.entry(name.to_string()).or_default().state = s.into(); }

/// to the Edgeville booth and run `ops` there
fn bank(w: &World, ops: Vec<BankOp>) -> Vec<Action> {
    let mut v = vec![];
    if !at_booth(w) { v.push(Action::Travel(Goal::near(0, BOOTH.1, BOOTH.2, 3))); }
    v.push(Action::BankOps { booth: BOOTH, ops, timeout: 45 });
    v
}

fn cook_plan(m: &Member, w: &World, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    let junk = junk(w, &[TROUT, RAW_TROUT, BURNT_FISH]);
    if !junk.is_empty() { state(sh, &m.name, "trout Cook: banking non-essentials at Edgeville"); return bank(w, junk.into_iter().map(BankOp::DepositAll).collect()); }
    if w.has(BURNT_FISH) { return vec![drop_all(w, BURNT_FISH)]; }
    if !on_ground(w) || w.dist(STAND.0, STAND.1) > 2 { state(sh, &m.name, "trout Cook: to the Barbarian Village fire"); return vec![Action::Travel(Goal::near(0, STAND.0, STAND.1, 1))]; }
    let raw = w.inv.count(RAW_TROUT);
    if raw > 0 {
        state(sh, &m.name, "trout Cook: cooking");
        return vec![Action::UseOnLoc { id: FIRE.0, x: FIRE.1, z: FIRE.2, obj: RAW_TROUT, until: Cond::Lacks(RAW_TROUT), timeout: 30 + 5 * raw as u64 }];
    }
    vec![]
}

/// the Baker: bank non-essentials, shop at the Ardougne baker while it holds under BREAD_SERVE, then wait at the desk
fn baker_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    let name = m.name.as_str();
    let junk = junk(w, &[BREAD, COINS]);
    if !junk.is_empty() { state(sh, name, "bread Baker: banking non-essentials at Edgeville"); return bank(w, junk.into_iter().map(BankOp::DepositAll).collect()); }
    let bread = w.inv.count(BREAD);
    if bread < BREAD_SERVE {
        let coins = w.inv.count(COINS);
        if coins < BREAD_COINS {
            state(sh, name, "bread Baker: bread money from the Treasurer");
            if let Some(v) = crate::fleet::want_coins(m, w, rt, sh, BREAD_COINS * 2) { return v; }
            if coins < 10 { return vec![]; }
        }
        let at = crate::quest::death::AT_BAKER;
        if !on_ground(w) || w.dist(at.1, at.2) > 5 { state(sh, name, "bread Baker: to the Ardougne baker"); return vec![Action::Travel(Goal::near(0, at.1, at.2, 4))]; }
        if crate::quest::restocking(crate::quest::death::BAKER) { state(sh, name, "bread Baker: waiting for the baker's restock"); return vec![]; }
        state(sh, name, "bread Baker: buying bread");
        return vec![Action::Shop { npc: crate::quest::death::BAKER, sell: vec![], buy: Some((BREAD, BAKER_BREAD_SLOT)), until: Cond::AtLeast(BREAD, BREAD_CARRY), timeout: 90 }];
    }
    if !at_desk(w) { state(sh, name, "bread Baker: to the Barbarian Village desk"); return vec![Action::Travel(Goal::near(0, STAND.0, STAND.1, 3))]; }
    state(sh, name, "bread Baker: at the desk");
    vec![]
}

fn fisher_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Vec<Action> {
    let name = m.name.as_str();
    if chatmarket::meeting(name) { return vec![]; }
    if w.has(RAW_SALMON) { return vec![drop_all(w, RAW_SALMON)]; }
    // bank non-essentials, and draw the rod and feathers the bank holds (the meet banks its feathers wherever it met)
    let mut ops: Vec<BankOp> = junk(w, &[FLY_ROD, FEATHER, COINS, RAW_TROUT]).into_iter().map(BankOp::DepositAll).collect();
    if !w.has(FLY_ROD) && banked(w, FLY_ROD) > 0 { ops.push(BankOp::WithdrawOne(FLY_ROD)); }
    if !w.has(FEATHER) && banked(w, FEATHER) > 0 { ops.push(BankOp::Withdraw { obj: FEATHER, got: FEATHER, noted: false, min: 0 }); }
    if !ops.is_empty() || !w.bank_seen { state(sh, name, "trout Fisher: Edgeville bank"); return bank(w, ops); }
    if !w.has(FLY_ROD) {
        let coins = w.inv.count(COINS);
        if coins < 20 {
            state(sh, name, "trout Fisher: rod money from the Treasurer");
            return crate::fleet::want_coins(m, w, rt, sh, 50).unwrap_or_default();
        }
        state(sh, name, "trout Fisher: a fly rod at Gerrant's");
        let g = crate::fleet::sites().gerrant;
        return vec![Action::Travel(Goal::near(0, g[0], g[1], 3)),
            Action::Shop { npc: crate::fleet::NPC_GERRANT, sell: vec![], buy: Some((FLY_ROD, GERRANT_ROD_SLOT)), until: Cond::Has(FLY_ROD), timeout: 60 }];
    }
    if !w.has(FEATHER) {
        let due = FEATHER_ASKED.lock().unwrap().get(name).is_none_or(|t| t.elapsed() >= FEATHER_EVERY);
        if !chatmarket::wanting(name) && due {
            FEATHER_ASKED.lock().unwrap().insert(name.to_string(), Instant::now());
            chatmarket::want(name, FEATHER, FEATHER_WANT);
            sh.lock().unwrap().event(format!("{name}: QSUPPLY trout Fisher: no feathers held or banked; asking the Steels for {FEATHER_WANT} by PM"));
        }
        state(sh, name, "trout Fisher: waiting for feathers (PM meet)");
        return vec![];
    }
    let (cf, cs) = { let b = BOOK.lock().unwrap(); (b.free, b.cooked + b.raw) };
    let raw = w.inv.count(RAW_TROUT);
    if w.free_slots() == 0 || hand_in(raw, w.free_slots(), cf, cs).is_some() {
        // (a full Cook: wait beside it; a Steel's trade frees its room)
        if at_desk(w) { state(sh, name, "trout Fisher: at the Cook"); return vec![]; }
        state(sh, name, "trout Fisher: to the Cook");
        return vec![Action::Travel(Goal::near(0, STAND.0, STAND.1, 2))];
    }
    state(sh, name, "trout Fisher: luring trout");
    let g = crate::task::gather::Gather { task: "fish", source: crate::task::gather::Source::Spot { ntype: SPOT_NPC, at: SPOTS.to_vec(), op: 1 }, full: crate::task::gather::Full::Caller };
    crate::task::gather::step(&g, name, w, &mut crate::task::gather::State::default(), &mut crate::claims::Claims::default())
}

/// fleet status → "quest_supply"
pub fn status() -> serde_json::Value {
    let b = BOOK.lock().unwrap();
    serde_json::json!({ "cook": b.cook, "fisher": b.fisher, "online": b.seen.is_some_and(|t| t.elapsed() < FRESH), "cooked": b.cooked, "raw": b.raw, "free": b.free,
        "baker": b.baker, "bread": b.bread, "bread_served": b.bserved, "bread_given": b.bbread,
        "served": b.served, "trout": b.trout, "handins": b.handins, "raw_in": b.raw_in, "answers": b.answers, "nos": b.nos, "fallbacks": b.fell,
        "steels_waiting": WANTS.lock().unwrap().keys().cloned().collect::<Vec<_>>() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_proto::chat::{pack, unpack};

    fn world(inv: &[(u16, u32)]) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        for (i, (o, n)) in inv.iter().enumerate() { w.inv.slots[i] = Some((*o, *n)); }
        w
    }

    #[test]
    fn the_market_speaks_trout_and_bread() {
        for (text, want) in [
            (chatmarket::render_ask(true, "trout", 10), chatmarket::Msg::Ask { buy: true, item: "trout".into(), n: 10 }),
            (chatmarket::render_no("Ned Steel", "trout"), chatmarket::Msg::No { who: "ned steel".into(), item: "trout".into() }),
            (chatmarket::render_ask(true, "bread", 10), chatmarket::Msg::Ask { buy: true, item: "bread".into(), n: 10 }),
        ] {
            let heard = unpack(&pack(&text));
            assert_eq!(chatmarket::parse(&heard), Some(want), "{text} -> {heard}");
        }
        assert_eq!(chatmarket::item_id("Trout"), Some(TROUT));
        assert_eq!(chatmarket::item_name(TROUT), Some("trout"));
        assert_eq!(chatmarket::item_id("bread"), Some(crate::quest::death::BREAD));
    }

    #[test]
    fn the_cook_answers_steels_for_trout_only() {
        assert_eq!(answer(true, true, TROUT, TROUT, 10, 14), Some(true));
        assert_eq!(answer(true, true, TROUT, TROUT, 10, 9), Some(false), "short: no trout");
        assert_eq!(answer(false, true, TROUT, TROUT, 10, 14), None, "not a Steel");
        assert_eq!(answer(true, false, TROUT, TROUT, 10, 14), None, "a wts isn't ours");
        assert_eq!(answer(true, true, TROUT, 379, 10, 14), None, "lobsters are the lobster desk's");
        assert_eq!(answer(true, true, TROUT, BREAD, 10, 14), None, "bread is the Baker's");
        assert_eq!(serve_load(TROUT, 14, 10), Some(vec![(TROUT, 10)]));
        assert_eq!(serve_load(TROUT, 9, 10), None);
    }

    #[test]
    fn the_baker_answers_for_bread_and_serves_it() {
        assert_eq!(answer(true, true, BREAD, BREAD, 10, 20), Some(true));
        assert_eq!(answer(true, true, BREAD, BREAD, 10, 4), Some(false), "short: no bread");
        assert_eq!(answer(true, true, BREAD, TROUT, 10, 20), None, "trout is the Cook's");
        assert_eq!(serve_load(BREAD, 20, 10), Some(vec![(BREAD, 10)]));
        assert!(produces(BREAD) && produces(TROUT) && !produces(FEATHER));
        assert_eq!(desk_of_item(BREAD).name, BREAD_OUT);
        assert_eq!(desk_of_item(TROUT).name, OUT);
    }

    #[test]
    fn a_steel_trades_bread_at_the_bakers_desk() {
        { let mut b = BOOK.lock().unwrap(); b.baker = Some("Qb Baker".into()); b.bseen = Some(Instant::now()); }
        let mut log = vec![];
        let mut w = world(&[(TROUT, 10)]);
        w.me.pos = Some((STAND.0, STAND.1 + 1, 0));
        assert!(matches!(trip("Qb Steel", "death", &[(BREAD, 10)], &w, &mut log), Some(Trip::Go(ref v)) if v.is_empty()), "at the desk: the session trades");
        assert_eq!(asking("Qb Steel"), Some((BREAD, 10)));
        assert!(log.iter().any(|l| l.contains("QUEST death supply: 10 bread from the bread desk at Barbarian Village (Qb Baker)")), "{log:?}");
        assert_eq!(owner_online(BREAD).as_deref(), Some("Qb Baker"));
        // no Baker online for over a minute: the Steel falls back to the baker errand
        BOOK.lock().unwrap().bseen = Some(Instant::now() - Duration::from_secs(KNOWN.as_secs() + 1));
        assert!(baker_known().is_none());
    }

    #[test]
    fn the_fisher_hands_in_a_full_pack_or_early_when_the_cook_runs_low() {
        assert_eq!(hand_in(27, 0, 28, 0), Some(27), "a full pack");
        assert_eq!(hand_in(27, 0, 8, 20), Some(8), "only what the Cook has room for");
        assert_eq!(hand_in(27, 0, 0, 28), None, "a full Cook: wait");
        assert_eq!(hand_in(12, 14, 28, 4), Some(12), "the Cook is low: 10+ go early");
        assert_eq!(hand_in(12, 14, 20, 12), None, "the Cook has a Steel's worth: fish on");
        assert_eq!(hand_in(6, 20, 28, 0), None, "too few to walk over");
        assert_eq!(hand_in(0, 0, 28, 0), None);
    }

    #[test]
    fn a_steel_falls_back_without_a_producer_or_after_ten_minutes() {
        assert_eq!(fallback(false, Duration::ZERO), None, "a reload's first seconds: the Cook may not have thought yet");
        assert_eq!(fallback(false, Duration::from_secs(61)), Some("no producer online"));
        assert_eq!(fallback(true, Duration::from_secs(60)), None);
        assert_eq!(fallback(true, SUPPLY_WAIT + Duration::from_secs(1)), Some("nothing served in 10 min"));
    }

    #[test]
    fn trip_ignores_what_no_producer_makes_and_ends_with_the_need() {
        let mut log = vec![];
        let w = world(&[(crate::ids::COINS, 500)]);
        // an item nobody makes (a feather): the spec's own
        assert!(trip("Qs Bread", "death", &[(FEATHER, 10)], &w, &mut log).is_none());
        assert!(asking("Qs Bread").is_none());
        // trout with no Cook known: a want opens (the fallback waits a minute for the Cook's first think)
        if cook_known().is_none() {
            assert!(trip("Qs Trout", "death", &[(TROUT, 10)], &w, &mut log).is_some());
            assert_eq!(asking("Qs Trout"), Some((TROUT, 10)));
            // the need gone: the want ends with it
            assert!(trip("Qs Trout", "death", &[], &w, &mut log).is_none());
            assert!(asking("Qs Trout").is_none());
        }
    }

    #[test]
    fn trip_makes_room_then_walks_to_the_desk() {
        { let mut b = BOOK.lock().unwrap(); b.cook = Some("Qs Cook".into()); b.seen = Some(Instant::now()); }
        let mut log = vec![];
        // 20 slots taken: 8 free < 10 trout
        let full: Vec<(u16, u32)> = (0..20).map(|i| (1000 + i as u16, 1)).collect();
        assert!(matches!(trip("Qs Room", "death", &[(TROUT, 10)], &world(&full), &mut log), Some(Trip::Room(10))));
        assert_eq!(asking("Qs Room"), Some((TROUT, 10)));
        let mut w = world(&[(TROUT, 3)]);
        w.me.pos = Some((3200, 3200, 0));
        let t = trip("Qs Walk", "death", &[(TROUT, 7)], &w, &mut log);
        assert!(matches!(t, Some(Trip::Go(ref v)) if matches!(v.as_slice(), [Action::Travel(_)])), "{t:?}");
        assert_eq!(asking("Qs Walk"), Some((TROUT, 10)), "the target counts what it holds");
        w.me.pos = Some((STAND.0, STAND.1 + 1, 0));
        assert!(matches!(trip("Qs Walk", "death", &[(TROUT, 7)], &w, &mut log), Some(Trip::Go(ref v)) if v.is_empty()), "at the desk: the session trades");
        assert!(log.iter().any(|l| l.contains("QUEST death supply: 7 trout from the trout desk")), "{log:?}");
    }

    /// the food request path: a Steel short of food walks to the open desk at its nearest bank and stands there for the trade;
    /// a far one (Draynor) gets a PM meet from the central courier; Burthorpe walks to the central desk; and the fallback to
    /// its own bank holds for FOOD_FELL_FOR
    #[test]
    fn food_routes_to_the_desks_then_falls_back() {
        use crate::courier::food::{self as f, Route};
        f::test_open(f::EDGEVILLE, "Jo Fisher", [0, 4724, 0]);
        f::test_open(f::CENTRAL, "Cen Courier", [200, 5000, 0]);
        let mut log = vec![];
        let mut w = world(&[(crate::ids::COINS, 50)]);
        let eb = f::booth(f::EDGEVILLE);
        w.me.pos = Some((eb.1 + 10, eb.2 + 12, 0));
        let t = trip("Qf Edge", "farm", &[(FOOD, 8)], &w, &mut log);
        assert!(matches!(t, Some(Trip::Go(ref v)) if matches!(v.as_slice(), [Action::Travel(_)])), "{t:?}");
        assert_eq!(WANTS.lock().unwrap().get("Qf Edge").and_then(|e| e.route), Some(Route::Desk(f::EDGEVILLE)));
        assert!(log.iter().any(|l| l.contains("FARM supply: 8 food from the edgeville food desk (Jo Fisher)")), "{log:?}");
        w.me.pos = Some((eb.1, eb.2 + 1, 0));
        assert!(matches!(trip("Qf Edge", "farm", &[(FOOD, 8)], &w, &mut log), Some(Trip::Go(ref v)) if v.is_empty()), "at the desk: the session trades");
        assert_eq!(asking("Qf Edge"), Some((FOOD, 8)), "the target is food pieces held + the ask");
        // Draynor: the central courier comes to the Steel's bank
        w.me.pos = Some((3092, 3245, 0));
        assert!(matches!(trip("Qf Far", "prince", &[(FOOD, 6)], &w, &mut log), Some(Trip::Go(ref v)) if v.is_empty()));
        assert_eq!(WANTS.lock().unwrap().get("Qf Far").and_then(|e| e.route), Some(Route::Meet));
        assert!(log.iter().any(|l| l.contains("QUEST prince supply: 6 food from a PM meet at draynor (Cen Courier)")), "{log:?}");
        assert_eq!(f::meet_holders(f::SWORDFISH), vec![("Cen Courier".to_string(), 200)], "the central desk serves swordfish (its best heal)");
        // Burthorpe: the central desk is its nearest bank
        let d = crate::quest::death::AT_DENULTH;
        w.me.pos = Some((d.1, d.2, 0));
        assert!(matches!(trip("Qf Troll", "troll", &[(FOOD, 12)], &w, &mut log), Some(Trip::Go(ref v)) if matches!(v.as_slice(), [Action::Travel(_)])));
        assert_eq!(WANTS.lock().unwrap().get("Qf Troll").and_then(|e| e.route), Some(Route::Desk(f::CENTRAL)));
        // fell back (10 min with nothing, or no desk known for a minute): the own bank, no trip, until the need is gone
        assert!(food_desk_ok("Qf Troll"));
        test_fell("Qf Troll");
        assert!(!food_desk_ok("Qf Troll"));
        assert!(trip("Qf Troll", "troll", &[(FOOD, 12)], &w, &mut log).is_none(), "fallen back: the spec's own fetch");
        assert!(trip("Qf Troll", "troll", &[(FOOD, 0)], &w, &mut log).is_none());
        assert!(food_desk_ok("Qf Troll"), "the need gone: the desks again next time");
        assert_eq!(fallback(true, Duration::from_secs(9 * 60)), None, "a desk known: 9 min is still waiting");
        assert_eq!(fallback(true, SUPPLY_WAIT + Duration::from_secs(1)), Some("nothing served in 10 min"));
        assert_eq!(fallback(false, Duration::from_secs(61)), Some("no producer online"));
    }

}
