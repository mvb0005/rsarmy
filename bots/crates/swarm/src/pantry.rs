//! The pantry at the Fishing Guild (user, 2026-11-25: "Should we have a desk for banking the food and doling it out to the
//! chefs?" … "Can we make it use chat as well" … "make it only deal in notes which are then unnoted by the chefs" … "the
//! fisher banks the fish and only trades them over when there are enough"). One system: the chat market (chatmarket.rs) in
//! front of two desk.rs desks, and every trade in or out is one banknote stack.
//! - **Owner**: the first guild Cook by name, pinned (PIN_FILE). It stands on the bank tile south of the guild booth and never
//!   cooks or fishes. It holds the whole stock as notes in its pack (one slot per kind), so it serves any size without a bank
//!   trip. A bank visit only turns loose fish or its banked stock into notes.
//! - **Fishers**: a full pack is banked by the Fisher itself at the guild booth (with its junk: everything but the tools, coins,
//!   food and the poison cure). Once its bank holds FISHER_HANDIN of a raw kind, that visit withdraws the kind as notes, and the
//!   Fisher says `wts raw lobster <n>` at the booth; the owner says `<name> trade me` and takes the stack (`pantry_in`, ToOwner).
//! - **Cooks**: one with nothing to cook and an empty bank says `wtb raw lobster COOK_ASK`; the owner says `<name> trade me` and
//!   gives a note stack (`pantry_out`, ToPartner, at least CHEF_MIN), or `<name> no raw lobster` (the Cook waits NO_WAIT).
//!   The Cook deposits the notes and withdraws a pack of raw fish per bank visit; its cooked fish go into its own bank, and at
//!   COOK_HANDIN they come out as notes and go to the owner (`wts lobster <n>`): the fleet's cooked stock in one place
//!   (`cooked_stock`, status `fleet.pantry.cooked`) for a courier leg.
//! - **Fallback**: no answer in chatmarket::ASK_WAIT and the asker joins the desk's queue itself (desk::partner_tick).
//! - **Logs**: `CHAT ask` / `PANTRY answer` per request and reply, RATE lines from desk.rs per trade (items = the stack),
//!   `PANTRY notes` per owner bank visit, and a `PANTRY <owner> stock …` line every STATUS_EVERY.
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::army::{in_trade, Job, Shared};
use crate::chatmarket::{self, Heard, OnNo};
use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
use crate::exec::{Action, BankOp, Exec};
use crate::fleet::Site;
use crate::net::Out;
use crate::world::World;

pub const IN: &str = "pantry_in";
pub const OUT: &str = "pantry_out";
/// a Cook told `no` asks again this much later
pub const NO_WAIT: Duration = Duration::from_secs(60);
/// the PANTRY status line
pub const STATUS_EVERY: Duration = Duration::from_secs(300);
/// a Fisher trades a raw kind over once its bank holds this many (a note stack: ~9 packs)
pub const FISHER_HANDIN: u32 = 200;
/// a Cook asks for this many raw notes, and the owner gives no stack under CHEF_MIN (the user: "only trade over raw fish when we
/// get enough"; a Cook asks the pantry only for a full stack)
pub const COOK_ASK: u32 = 200;
pub const CHEF_MIN: u32 = 100;
/// a guild Fisher starting a combat shift asks the pantry for this many cooked lobster (as notes: it unnotes them at the booth)
pub const SHIFT_LOBSTERS: u32 = 5;
pub const SHIFT_ASK_OBJ: u16 = 379;
/// a Cook hands its banked cooked fish in as notes at this many
pub const COOK_HANDIN: u32 = 200;
/// a change of the raw stock bigger than this between two status lines is a trend
const TREND: i64 = 100;
/// a window up within this long: no bank op, no pick (desk.rs's own pick guard)
/// fewer free slots than this with junk in the pack: bank it (the desks' loads each need a slot per note stack)
const CLUTTER_FREE: usize = 6;
const WINDOW_GAP: Duration = Duration::from_millis(1500);

/// a fish's banknote (pack/obj.pack: raw_lobster 377 → cert_raw_lobster 378, lobster 379 → cert_lobster 380; tuna and swordfish alike)
pub fn note(o: u16) -> u16 { o + 1 }
/// the site runs a pantry: a fishing site whose Cooks bank, with its own raw fish (the guild; Rimmington has no bank)
pub fn is_pantry(site: &Site) -> bool { site.banks_fish() && !site.raw.is_empty() }
/// the guild booth [loc, x, z]
pub fn booth(site: &Site) -> (u16, i32, i32) { let b = site.bank.unwrap_or_default(); (b[0] as u16, b[1], b[2]) }
/// where the owner stands: the tile south of the booth (the guild Cooks' bank tile since fish_tiers)
pub fn stand(site: &Site) -> (i32, i32) { let b = booth(site); (b.1, b.2 - 2) }
pub fn in_desk(site: &Site) -> DeskSpec { DeskSpec { name: IN, flow: Flow::ToOwner, at: stand(site), level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::IfHolding } }
pub fn out_desk(site: &Site) -> DeskSpec { DeskSpec { name: OUT, flow: Flow::ToPartner, at: stand(site), level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::Always } }
fn raw_notes(site: &Site) -> Vec<u16> { site.raw_ids().iter().map(|o| note(*o)).collect() }
fn cooked_notes(site: &Site) -> Vec<u16> { site.cooked.iter().map(|o| note(*o)).collect() }
/// the note stacks a giver offers the owner: a Cook's raw and cooked, a Fisher's only RAW (its cooked lobster notes are its shift food,
/// never stock to sell back: Eli Chandl said `wts lobster 920` after the pantry's `wtb lobster 5` loop, 2026-11-26)
pub fn sell_notes(site: &Site, fisher: bool) -> Vec<u16> {
    let mut v = raw_notes(site);
    if !fisher { v.extend(cooked_notes(site)); }
    v
}
fn held(w: &World, ids: &[u16]) -> Vec<(u16, u32)> { ids.iter().map(|o| (*o, w.inv.count(*o))).filter(|(_, c)| *c > 0).collect() }
fn banked(w: &World, o: u16) -> u32 { if w.bank_seen { w.bank.count(o) } else { 0 } }

// the pinned owner (loaded from PIN_FILE once; None inside = not loaded yet). Tests keep their own per thread.
#[cfg(not(test))]
static PINNED: LazyLock<Mutex<Option<Option<String>>>> = LazyLock::new(Default::default);
#[cfg(test)]
thread_local! { static PINNED_T: std::cell::RefCell<Option<Option<String>>> = const { std::cell::RefCell::new(None) }; }
fn with_pin<R>(f: impl FnOnce(&mut Option<Option<String>>) -> R) -> R {
    #[cfg(not(test))] { f(&mut PINNED.lock()) }
    #[cfg(test)] { PINNED_T.with(|p| f(&mut p.borrow_mut())) }
}
/// the owner survives restarts and hot reloads: its pack and bank are the stock
const PIN_FILE: &str = ".tui/pantry-owner";

/// The owner, pinned: once picked (the first guild Cook by name) it stays the owner while it is a guild Cook, online or not,
/// and the pick is saved to PIN_FILE. (User, 2026-11-25: "Ned Smith was the pantry but for some reason decided to cook". The
/// owner was "the first online guild Cook", and after each hot reload Live reads offline until a bot's first think ends, so
/// his first plan saw another owner and cooked the raw load he held. A Cook drafted with an earlier name would have taken it.)
pub fn owner(s: &Shared, site: &Site) -> Option<String> {
    let ours = |n: &str| s.roster.iter().any(|m| m.name == n && m.job == Job::Cook && !m.retired) && crate::fleet::desk_site_of(s, n).is_some_and(|d| d.name == site.name);
    with_pin(|p| {
        if p.is_none() { *p = Some(if cfg!(test) { None } else { std::fs::read_to_string(PIN_FILE).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) }); }
        if let Some(Some(n)) = p.as_ref() { if ours(n) { return Some(n.clone()); } }
        let pick = s.roster.iter().filter(|m| ours(&m.name)).map(|m| m.name.clone()).min();
        if !cfg!(test) { if let Some(n) = &pick { let _ = std::fs::write(PIN_FILE, n); } }
        *p = Some(pick.clone());
        pick
    })
}
#[cfg(test)]
fn unpin() { with_pin(|p| *p = None); }

#[derive(Default)]
struct Book {
    owner: Option<String>,
    /// the owner's fish by fish obj (raw and cooked): in its pack (notes counted as their fish) and in its bank (as last seen)
    pack: HashMap<u16, u32>,
    bank: HashMap<u16, u32>,
    /// Cook → (raw obj, n) it asked for
    wants: HashMap<String, (u16, u32)>,
    /// owner bank visits (notes made)
    visits: u64,
    /// the last status line: (when, raw stock, cooked stock, in done, in moved, out done, out moved, visits)
    line: Option<(Instant, u32, u32, u64, u64, u64, u64, u64)>,
}
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);
fn stock_of(b: &Book, o: u16) -> u32 { b.pack.get(&o).copied().unwrap_or(0) + b.bank.get(&o).copied().unwrap_or(0) }

/// the raw kind a Cook asks for: the one the pantry holds most of, else the site's first (lobster)
pub fn ask_kind(site: &Site) -> u16 {
    let b = BOOK.lock();
    let raw = site.raw_ids();
    raw.iter().copied().max_by_key(|o| (stock_of(&b, *o), std::cmp::Reverse(raw.iter().position(|x| x == o)))).filter(|o| stock_of(&b, *o) > 0).unwrap_or(raw[0])
}
/// The pantry's cooked fish (the Cooks' output, handed in as notes): fish obj → the owner's pack (notes) + bank. The food stock
/// a courier leg can fetch from, as one note stack per kind (status: `fleet.pantry.cooked`).
pub fn cooked_stock(site: &Site) -> HashMap<u16, u32> {
    let b = BOOK.lock();
    site.cooked.iter().map(|o| (*o, stock_of(&b, *o))).collect()
}

/// The owner's answer to a heard ask, pure: a Fisher's `wts <raw>` and a Cook's `wts <cooked>` (note stacks) are always taken; a
/// Cook's `wtb <raw>` is served when the pantry holds a stack (CHEF_MIN, or all it asked), else `no`. None: not the pantry's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply { Take, Give, No }
/// A heard ask the owner leaves alone, pure: a Fisher's cooked want (`wtb`) off a combat shift. Its raw SELL is always answered
/// (the guard once ignored every Fisher off shift, so each hand-in waited the full ASK_WAIT and a hot reload, which restarts
/// the asks, made them all time out together: backlog 39, 2026-12-12).
pub fn unserved(job: Job, buy: bool, on_shift: bool) -> bool { job == Job::Fisher && buy && !on_shift }
pub fn decide(job: Job, ours: bool, buy: bool, obj: u16, raw: &[u16], cooked: &[u16], stock: u32, n: u32) -> Option<Reply> {
    if !ours { return None; }
    match (job, buy) {
        (Job::Fisher, false) if raw.contains(&obj) => Some(Reply::Take),
        (Job::Cook, false) if cooked.contains(&obj) || raw.contains(&obj) => Some(Reply::Take),
        (Job::Cook, true) if raw.contains(&obj) => Some(if stock >= CHEF_MIN.min(n.max(1)) { Reply::Give } else { Reply::No }),
        // a Fisher on a combat shift (the caller checks): a few cooked notes for the pen, never a Cook's
        (Job::Fisher, true) if cooked.contains(&obj) => Some(if stock >= SHIFT_LOBSTERS.min(n.max(1)) { Reply::Give } else { Reply::No }),
        _ => None,
    }
}

/// The roster tag (Member.site) of the lobster courier (courier::lobster on its branch): the one bot the cooked stock goes out
/// to, as note stacks (cooked fish never go to Cooks)
pub const COOKED_TAKER_SITE: &str = "lobster";
/// a cooked-stock taker: the lobster courier (courier::lobster::is_lobster_name's equivalent)
/// (both food couriers: courier::food::DESKS)
pub fn is_cooked_taker(s: &Shared, name: &str) -> bool { crate::courier::food::is_courier_name(s, name) }
/// cooked fish the pantry never gives a food courier: the combat shifts' food (they ask lobster, SHIFT_ASK_OBJ), and a little
/// of every other kind, plus what the house owes the Architect (the toll reserve, toll.rs, audit F3: the swordfish toll)
pub fn reserve(o: u16) -> u32 { reserve_with(o, crate::toll::reserve(o)) }
pub fn reserve_with(o: u16, toll: u32) -> u32 { (if o == SHIFT_ASK_OBJ { 5000 } else { 1000 }) + toll }
/// The owner's answer to a cooked taker's ask, pure: `wtb <cooked> <n>` is served with a cooked note stack while the pantry holds
/// one (CHEF_MIN), else `no`; anything else isn't its business (courier::lobster::pantry_reply's equivalent)
pub fn courier_reply(buy: bool, obj: u16, cooked: &[u16], stock: u32) -> Option<Reply> {
    (buy && cooked.contains(&obj)).then(|| if stock >= reserve(obj) + CHEF_MIN { Reply::Give } else { Reply::No })
}

/// The load for a shift Fisher's cooked want, pure: at most SHIFT_LOBSTERS notes of `k`, none when the owner holds fewer than asked
pub fn shift_load(held: u32, k: u16, n: u32) -> Option<Load> {
    let g = n.clamp(1, SHIFT_LOBSTERS);
    (held >= g).then(|| vec![(note(k), g)])
}

/// The load for a cooked want, pure: `held` notes of cooked `k`, the ask `n`
pub fn cooked_load(held: u32, k: u16, n: u32) -> Option<Load> {
    let avail = held.saturating_sub(reserve(k));
    (avail >= CHEF_MIN).then(|| vec![(note(k), n.max(CHEF_MIN).min(avail))])
}

/// What the owner does when no trade is up, pure: `loose` = it holds fish that aren't notes (a stray load), `banked` = its
/// bank holds fish (as last seen). Either way one bank visit turns them into notes; otherwise it serves (Cooks first).
#[derive(Debug, Clone, PartialEq)]
pub enum Step { /** look at the bank once (the stock) */ Look, /** deposit everything, withdraw every kind as notes */ Notes, /** pick from the desks, Cooks first */ Serve }
/// `clutter`: a nearly full pack holding things that are no fish or fish note (gems, runes, coal from random events and
/// trades): every desk load needs free slots for its note stacks, so a full pack served nobody for 10 h (Ned Smith, 2026-12-12)
pub fn owner_step(bank_seen: bool, loose: bool, banked: bool, clutter: bool) -> Step {
    if !bank_seen { Step::Look } else if loose || banked || clutter { Step::Notes } else { Step::Serve }
}

/// A guild Fisher's bank visit, pure (None: no visit): when its pack is full, deposit the raw catch and the junk, and once its
/// bank then holds FISHER_HANDIN raw fish in all, withdraw every raw kind as notes (one stack each, traded in one trade). A Fisher with a few fish and
/// free slots keeps fishing.
pub fn fisher_visit(raw: &[u16], pack_raw: &[(u16, u32)], free: u32, junk: &[u16], bank: &dyn Fn(u16) -> u32) -> Option<Vec<BankOp>> {
    let have = |o: u16| pack_raw.iter().find(|(x, _)| *x == o).map_or(0, |(_, c)| *c);
    if free > 0 || (pack_raw.is_empty() && junk.is_empty()) { return None; }
    let mut ops: Vec<BankOp> = pack_raw.iter().map(|(o, _)| BankOp::DepositAll(*o)).chain(junk.iter().map(|o| BankOp::DepositAll(*o))).collect();
    // (a total over the raw kinds: a harpoon Fisher splits its catch between tuna and swordfish, and 200 of one kind took it ~2 h)
    let total: u32 = raw.iter().map(|o| bank(*o) + have(*o)).sum();
    if total >= FISHER_HANDIN { for o in raw { if bank(*o) + have(*o) > 0 { ops.push(BankOp::Withdraw { obj: *o, got: note(*o), noted: true, min: 1 }); } } }
    Some(ops)
}

/// A pantry Cook's bank visit at the booth, pure (None: no visit). It holds raw notes (a stack from the owner), loose cooked
/// fish, or nothing to cook with raw fish banked: deposit the notes and the cooked fish, withdraw a pack of raw fish (the kind
/// banked most, the notes just deposited counted in), and the cooked fish as notes once COOK_HANDIN are banked.
pub fn cook_visit(site: &Site, notes: &[(u16, u32)], cooked: &[(u16, u32)], raw_held: bool, cooked_notes_held: bool, bank: &dyn Fn(u16) -> u32) -> Option<Vec<BankOp>> {
    if raw_held { return None; }
    let raw_banked = |o: u16| bank(o) + notes.iter().find(|(x, _)| *x == note(o)).map_or(0, |(_, c)| *c);
    let any_raw = site.raw_ids().iter().any(|o| raw_banked(*o) > 0);
    if notes.is_empty() && cooked.is_empty() && !any_raw { return None; }
    let mut ops: Vec<BankOp> = notes.iter().chain(cooked).map(|(o, _)| BankOp::DepositAll(*o)).collect();
    // (the cooked note stacks before the raw pack: the pack fills every slot, and a stack withdrawn after it found no room and
    // timed the visit out, Ned Smith 2026-11-25)
    if !cooked_notes_held {
        for o in &site.cooked {
            if bank(*o) + cooked.iter().find(|(x, _)| x == o).map_or(0, |(_, c)| *c) >= COOK_HANDIN { ops.push(BankOp::Withdraw { obj: *o, got: note(*o), noted: true, min: 1 }); }
        }
    }
    if let Some(k) = site.raw_ids().iter().copied().filter(|o| raw_banked(*o) > 0).max_by_key(|o| raw_banked(*o)) {
        ops.push(BankOp::Withdraw { obj: k, got: k, noted: false, min: 0 });
    }
    Some(ops)
}

/// Cooks fishing for the pantry while it is short of raw fish (they keep Job::Cook)
static FISHING: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);
pub fn fishing(name: &str) -> bool { FISHING.lock().contains(name) }
/// A pantry Cook's activity, pure, with hysteresis: it starts fishing when the pantry's raw stock is under one stack (CHEF_MIN)
/// and it has nothing raw of its own to cook (no raw fish or raw notes held, none in its bank); it goes back to cooking once the
/// stock reaches two stacks (it may then cook its own banked catch first). In between it keeps what it does.
/// A toolless Cook wants to fish too: retool buys it a pot, the coins from the Treasurer, never by pickpocketing (six Cooks pickpocketed
/// at Yanille for the price and stood there hurt, live 2026-11-25; see `no_pickpocket`).
pub fn fish_switch(was: bool, stock: u32, raw_work: bool) -> bool {
    if was { stock < 2 * CHEF_MIN } else { stock < CHEF_MIN && !raw_work }
}
/// Every think of a pantry Cook (not the owner): switch its activity; Some(log line) on a switch
pub fn note_mode(name: &str, site: &Site, w: &World) -> Option<String> {
    let stock: u32 = { let b = BOOK.lock(); if b.owner.is_none() { return None; } site.raw_ids().iter().map(|o| stock_of(&b, *o)).sum() };
    // (loose cooked fish too: food a Fisher never banks, so a pack of it would leave no room to fish; the Cook banks it first)
    let raw_work = site.raw_ids().iter().any(|o| w.has(*o) || w.has(note(*o)) || banked(w, *o) > 0) || site.cooked.iter().any(|o| w.has(*o)) || !w.bank_seen;
    let mut f = FISHING.lock();
    let was = f.contains(name);
    let now = fish_switch(was, stock, raw_work);
    if now == was { return None; }
    if now { f.insert(name.to_string()); Some(format!("{name}: COOK→fish: pantry stock {stock} (under a stack, {CHEF_MIN})")) }
    else { f.remove(name); Some(format!("{name}: fish→COOK: pantry stock {stock}")) }
}

/// The PANTRY status line, pure. `stock` by name, `prev` = the raw total at the last line.
#[allow(clippy::too_many_arguments)]
pub fn status_line(owner: &str, stock: &[(&str, u32)], prev: Option<u32>, givers: usize, cooks_waiting: usize, cooks: usize,
                   in_: (u64, u64), out_: (u64, u64), cooked: u32, cooked_prev: Option<u32>, visits: u64, mins: u64) -> String {
    let total: u32 = stock.iter().map(|(_, n)| *n).sum();
    let d = prev.map(|p| total as i64 - p as i64);
    let busy = if givers >= 5 { format!("; the owner is the limit ({givers} givers waiting)") } else { String::new() };
    let verdict = match d {
        // (Cooks waiting while it rises: the owner, not the Cooks, is the limit)
        Some(d) if d > TREND && cooks_waiting > 0 => "rising while Cooks wait: the owner is the limit",
        Some(d) if d > TREND => "rising: the Cooks can't keep up, need more Cooks",
        Some(d) if d < -TREND => "falling: the Cooks draw it down",
        _ if total < CHEF_MIN && cooks_waiting > 0 => "empty: the Cooks wait on the Fishers",
        Some(_) => "steady",
        None => "first look",
    };
    let kinds: Vec<String> = stock.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let avg = |(n, f): (u64, u64)| if n > 0 { f / n } else { 0 };
    format!("PANTRY {owner} stock {total} raw ({}; {} in {mins} min) · waiting {givers} givers, {cooks_waiting} Cooks · in {} stacks {} fish (avg {}), out {} stacks {} fish (avg {}) · {visits} bank visits · {cooks} Cooks, cooked stock {cooked} ({}) · {verdict}",
        kinds.join(", "), d.map_or("?".into(), |d| format!("{d:+}")), in_.0, in_.1, avg(in_), out_.0, out_.1, avg(out_),
        cooked_prev.map_or("?".into(), |p| format!("{:+}", cooked as i64 - p as i64))) + &busy
}

fn waiting(s: &Shared, spec: &DeskSpec, near: (i32, i32)) -> Vec<String> {
    s.desks.get(spec.name).map(|d| d.queue.iter().filter(|n| s.live.get(*n).and_then(|l| l.pos).is_some_and(|(x, z, lv)| lv == 0 && (x - near.0).abs().max((z - near.1).abs()) <= spec.radius)).cloned().collect()).unwrap_or_default()
}
/// the note stacks the IN desk asks a giver for: what that giver offers (`sell_notes`)
fn in_ids(site: &Site, fisher: bool, all: &[u16]) -> Vec<u16> {
    let sells = sell_notes(site, fisher);
    all.iter().copied().filter(|o| sells.contains(o)).collect()
}
fn live_held(s: &Shared, name: &str, ids: &[u16]) -> Vec<(u16, u32)> {
    let mut v: Vec<(u16, u32)> = vec![];
    for (o, c) in s.live.get(name).map(|l| l.inv.clone()).unwrap_or_default() { if ids.contains(&o) { match v.iter_mut().find(|(x, _)| *x == o) { Some(e) => e.1 += c, None => v.push((o, c)) } } }
    v
}

/// One think of the owner at its booth (fleet::think, at_desk): chat, the notes bank visit, the two desks.
#[allow(clippy::too_many_arguments)]
pub fn owner_tick(name: &str, site: &'static Site, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let (pin, pout) = (in_desk(site), out_desk(site));
    let raw: Vec<u16> = site.raw_ids().to_vec();
    let fish: Vec<u16> = raw.iter().chain(&site.cooked).copied().collect();
    let notes_in: Vec<u16> = raw_notes(site).into_iter().chain(cooked_notes(site)).collect();
    let window = in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < WINDOW_GAP);
    let mut events: Vec<String> = vec![];
    {
        let mut b = BOOK.lock();
        b.owner = Some(name.to_string());
        if !window {
            b.pack = fish.iter().map(|o| (*o, w.inv.count(*o) + w.inv.count(note(*o)))).collect();
            if w.bank_seen { b.bank = fish.iter().map(|o| (*o, w.bank.count(*o))).collect(); }
        }
    }
    let stock = |o: u16| { let b = BOOK.lock(); stock_of(&b, o) };
    // the asks heard: answer and queue (Shared held; BOOK after it, never the other way)
    chatmarket::owner_listen(name, 0, &[IN, OUT], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
        let job = s.roster.iter().find(|m| m.name == h.who).map(|m| m.job)?;
        let st = stock(h.obj);
        // the lobster courier takes cooked note stacks out (to the Steels); everyone else trades by decide's rules
        let r = if is_cooked_taker(s, h.who) { courier_reply(h.buy, h.obj, &site.cooked, st)? } else {
            let ours = h.who != name && crate::fleet::desk_site_of(s, h.who).is_some_and(|d| d.name == site.name);
            if unserved(job, h.buy, crate::farm::on_shift(h.who)) { return None; }
            decide(job, ours, h.buy, h.obj, &raw, &site.cooked, st, h.n)?
        };
        let ask = chatmarket::render_ask(h.buy, h.item, h.n);
        Some(match r {
            Reply::Take => { crate::desk::enqueue(s, &pin, h.who); (chatmarket::render_trade(h.who), format!("{name}: PANTRY answer {} {ask}: trade me", h.who)) }
            Reply::Give => {
                crate::desk::enqueue(s, &pout, h.who);
                BOOK.lock().wants.insert(h.who.to_string(), (h.obj, h.n));
                (chatmarket::render_trade(h.who), format!("{name}: PANTRY answer {} {ask}: trade me (stock {st})", h.who))
            }
            Reply::No => (chatmarket::render_no(h.who, h.item), format!("{name}: PANTRY answer {} {ask}: no {} (stock {st}, a stack is {CHEF_MIN})", h.who, h.item)),
        })
    });
    status_tick(name, site, sh, &mut events);
    if !events.is_empty() { let mut s = sh.lock(); for e in events.drain(..) { s.event(e); } }
    let wants: HashMap<String, (u16, u32)> = BOOK.lock().wants.clone();
    let raw_held: Vec<(u16, u32)> = raw.iter().map(|o| (note(*o), w.inv.count(note(*o)))).filter(|(_, c)| *c > 0).collect();
    let load_for = |s: &Shared, sp: &DeskSpec, p: &str| -> Option<Load> {
        if sp.name == IN {
            // the giver's note stacks (a Fisher's raw, a Cook's cooked), all of each: a stack takes at most one slot each
            // (a Fisher offers raw notes only, partner_tick's sell_notes: asking for the cooked stack it also holds (3800 swordfish notes,
            // Ivo Potter) left the owner waiting for it, and the window sat 20 s to the watchdog, 3 in a row, 2026-12-01)
            let fisher = s.roster.iter().any(|m| m.name == p && m.job == Job::Fisher);
            let v = live_held(s, p, &in_ids(site, fisher, &notes_in));
            let slots = v.iter().filter(|(o, _)| w.inv.count(*o) == 0).count() as usize;
            if v.is_empty() || w.free_slots() < slots { return None; }
            Some(v.into_iter().map(|(o, _)| (o, 0)).collect())
        } else {
            let (k, n) = wants.get(p).copied().unwrap_or((0, COOK_ASK));
            // a cooked want (the lobster courier's): that cooked note stack, capped at the ask, never under CHEF_MIN
            if site.cooked.contains(&k) {
                if s.roster.iter().any(|m| m.name == p && m.job == Job::Fisher) { return shift_load(w.inv.count(note(k)), k, n); }
                return cooked_load(w.inv.count(note(k)), k, n);
            }
            // raw notes: the asked kind first, then the others, up to the ask; never under a stack (CHEF_MIN, or all it asked)
            let total: u32 = raw_held.iter().map(|(_, c)| *c).sum();
            if total < CHEF_MIN.min(n.max(1)) { return None; }
            let mut left = n.max(1);
            let mut kinds = raw_held.clone();
            kinds.sort_by_key(|(o, c)| (*o != note(k), std::cmp::Reverse(*c)));
            let mut v: Load = vec![];
            for (o, c) in kinds { if left == 0 { break; } let g = c.min(left); v.push((o, g)); left -= g; }
            Some(v)
        }
    };
    let busy_desk = { let s = sh.lock(); [IN, OUT].iter().any(|d| s.desks.get(d).is_some_and(|d| d.current.is_some())) };
    if window || busy_desk {
        if !exec.busy() { crate::desk::owner_tick(name, &[&pout, &pin], w, out, sh, ctl, &load_for); }
        return;
    }
    if exec.busy() { return; }
    let loose = fish.iter().any(|o| w.has(*o));
    let banked = w.bank_seen && fish.iter().any(|o| w.bank.count(*o) > 0);
    let clutter = w.free_slots() < CLUTTER_FREE && w.inv.slots.iter().flatten().any(|(o, _)| !fish.contains(o) && !notes_in.contains(o));
    match owner_step(w.bank_seen, loose, banked, clutter) {
        Step::Look => exec.set(vec![Action::BankOps { booth: booth(site), ops: vec![], timeout: 30 }]),
        Step::Notes => {
            // everything it carries goes in (a held note stack must go in too: withdraw-as-notes stops at once while one is
            // held), then every kind comes out as one note stack
            let mut dep: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).collect();
            dep.sort(); dep.dedup();
            let ops: Vec<BankOp> = dep.into_iter().map(BankOp::DepositAll).chain(fish.iter().map(|o| BankOp::Withdraw { obj: *o, got: note(*o), noted: true, min: 1 })).collect();
            let n = { let mut b = BOOK.lock(); b.visits += 1; b.visits };
            sh.lock().event(format!("{name}: PANTRY notes: bank visit {n} ({} loose fish, {} banked)", fish.iter().map(|o| w.inv.count(*o)).sum::<u32>(), fish.iter().map(|o| banked_of(w, *o)).sum::<u32>()));
            exec.set(vec![Action::BankOps { booth: booth(site), ops, timeout: 60 }]);
        }
        Step::Serve => { crate::desk::owner_tick(name, &[&pout, &pin], w, out, sh, ctl, &load_for); }
    }
}
fn banked_of(w: &World, o: u16) -> u32 { banked(w, o) }

fn status_tick(name: &str, site: &Site, sh: &Arc<Mutex<Shared>>, events: &mut Vec<String>) {
    let due = BOOK.lock().line.is_none_or(|l| l.0.elapsed() >= STATUS_EVERY);
    if !due { return; }
    let (fq, cq, cooks, din, dout) = {
        let s = sh.lock();
        let at = stand(site);
        let d = |k: &str| s.desks.get(k).map_or((0, 0), |d| (d.done, d.moved));
        (waiting(&s, &in_desk(site), at).len(), waiting(&s, &out_desk(site), at).len(),
         s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && m.site.as_deref() == Some(site.name.as_str())).count().saturating_sub(1), d(IN), d(OUT))
    };
    let mut b = BOOK.lock();
    let names: Vec<(&str, u32)> = site.raw_ids().iter().map(|o| (chatmarket::item_name(*o).unwrap_or("raw"), stock_of(&b, *o))).collect();
    let total: u32 = names.iter().map(|(_, n)| *n).sum();
    let cooked: u32 = site.cooked.iter().map(|o| stock_of(&b, *o)).sum();
    let prev = b.line;
    let mins = prev.map_or(0, |p| p.0.elapsed().as_secs() / 60);
    let line = status_line(name, &names, prev.map(|p| p.1), fq, cq, cooks,
        (din.0.saturating_sub(prev.map_or(0, |p| p.3)), din.1.saturating_sub(prev.map_or(0, |p| p.4))),
        (dout.0.saturating_sub(prev.map_or(0, |p| p.5)), dout.1.saturating_sub(prev.map_or(0, |p| p.6))), cooked, prev.map(|p| p.2),
        b.visits.saturating_sub(prev.map_or(0, |p| p.7)), mins);
    b.line = Some((Instant::now(), total, cooked, din.0, din.1, dout.0, dout.1, b.visits));
    events.push(line);
}

/// A giver holding note stacks (`buy` false: a Fisher's raw, a Cook's cooked) or a Cook asking for raw notes (`buy` true) near the
/// booth: ask in chat, then the desk's partner side once answered (or after ASK_WAIT: the fallback).
#[allow(clippy::too_many_arguments)]
pub fn partner_tick(name: &str, site: &Site, owner: &str, buy: bool, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let (spec, obj, n, load, on_no) = if buy && crate::farm::on_shift(name) {
        // a shift Fisher's food: a few cooked lobster notes (the owner answers `trade me`, or `no lobster`)
        (out_desk(site), SHIFT_ASK_OBJ, SHIFT_LOBSTERS, vec![], OnNo::Wait(NO_WAIT))
    } else if buy {
        (out_desk(site), ask_kind(site), COOK_ASK, vec![], OnNo::Wait(NO_WAIT))
    } else {
        let fisher = sh.lock().roster.iter().any(|m| m.name == name && m.job == Job::Fisher);
        let h = held(w, &sell_notes(site, fisher));
        // (spoken as the fish: `wts raw lobster 200`, the note's obj less one)
        let most = h.iter().max_by_key(|(_, c)| *c).map_or(site.raw_ids()[0], |(o, _)| *o - 1);
        (in_desk(site), most, h.iter().map(|(_, c)| c).sum(), h.iter().map(|(o, _)| (*o, 0)).collect::<Load>(), OnNo::Fall)
    };
    let window = in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < WINDOW_GAP);
    if window || chatmarket::asker_tick(name, owner, spec.name, spec.at, buy, obj, n, on_no, w, out, sh) {
        crate::desk::partner_tick(name, owner, &spec, &load, w, out, sh, ctl);
    }
}

/// a pantry Fisher's or Cook's note stack to hand in: it holds one (fleet::think's role)
pub fn has_stack(w: &World, site: &Site, cook: bool) -> bool {
    let ids = if cook { cooked_notes(site) } else { raw_notes(site) };
    ids.iter().any(|o| w.has(*o))
}
/// what a pantry Cook does at the booth (fleet::plan): its bank visit (pure: cook_visit) from its pack and bank
pub fn cook_bank_ops(w: &World, site: &Site) -> Option<Vec<BankOp>> {
    let notes = held(w, &raw_notes(site));
    let cooked = held(w, &site.cooked);
    let raw_held = site.raw_ids().iter().any(|o| w.has(*o));
    cook_visit(site, &notes, &cooked, raw_held, has_stack(w, site, true), &|o| banked(w, o))
}
/// what a pantry Fisher does with a full pack (fleet::plan): its bank visit (pure: fisher_visit)
pub fn fisher_bank_ops(w: &World, site: &Site, junk: &[u16]) -> Option<Vec<BankOp>> {
    fisher_visit(site.raw_ids(), &held(w, site.raw_ids()), w.free_slots() as u32, junk, &|o| banked(w, o))
}

/// The stack traded or the role ended: the next ask starts afresh
pub fn done(name: &str, site: &Site, sh: &Arc<Mutex<Shared>>) {
    if !chatmarket::asking(name) { return; }
    chatmarket::clear(name);
    crate::desk::leave_paid(sh, &in_desk(site), name);
    crate::desk::leave_paid(sh, &out_desk(site), name);
    BOOK.lock().wants.remove(name);
}

/// fleet status → "pantry"
pub fn status(s: &Shared, site: &Site) -> serde_json::Value {
    let at = stand(site);
    let (fq, cq) = (waiting(s, &in_desk(site), at).len(), waiting(s, &out_desk(site), at).len());
    let b = BOOK.lock();
    let stock: HashMap<&str, u32> = site.raw_ids().iter().map(|o| (chatmarket::item_name(*o).unwrap_or("raw"), stock_of(&b, *o))).collect();
    let cooked: HashMap<&str, u32> = site.cooked.iter().map(|o| (chatmarket::item_name(*o).unwrap_or("cooked"), stock_of(&b, *o))).collect();
    let cooks_fishing = FISHING.lock().len();
    serde_json::json!({ "owner": b.owner, "stock": stock, "cooked": cooked, "givers_waiting": fq, "cooks_waiting": cq, "bank_visits": b.visits, "cooks_fishing": cooks_fishing,
        "in": crate::desk::status(s, &in_desk(site)), "out": crate::desk::status(s, &out_desk(site)) })
}

/// freeze diagnostics (locks.rs): this module's static mutexes
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, BOOK);
    crate::held!(v, FISHING);
    #[cfg(not(test))] crate::held!(v, PINNED);
}

#[cfg(test)]
mod tests {
    /// backlog 39: a Fisher off shift selling raw is answered; only its cooked want is left alone
    #[test]
    fn fisher_raw_sell_is_served_off_shift() {
        assert!(!unserved(Job::Fisher, false, false));
        assert!(unserved(Job::Fisher, true, false));
        assert!(!unserved(Job::Fisher, true, true));
        assert!(!unserved(Job::Cook, false, false));
    }
    use super::*;
    use crate::chatmarket::{ask_step, parse, render_ask, render_no, render_trade, Ask, AskDo, Msg, ASK_WAIT};
    use rs_proto::chat::{pack, unpack};
    const RAW: [u16; 3] = [377, 359, 371];
    const COOKED: [u16; 3] = [379, 361, 373];

    /// the IN desk asks a Fisher for raw notes only (it offers raw only: Ivo Potter's 3800 cooked swordfish notes held the window open
    /// to the watchdog), a Cook for raw and cooked
    #[test]
    fn in_desk_asks_a_fisher_only_for_raw_notes() {
        let g = crate::fleet::sites().site("fish_guild").unwrap();
        let all: Vec<u16> = raw_notes(g).into_iter().chain(cooked_notes(g)).collect();
        assert_eq!(in_ids(g, true, &all), raw_notes(g));
        assert_eq!(in_ids(g, true, &all), sell_notes(g, true));
        assert_eq!(in_ids(g, false, &all).len(), all.len());
    }

    /// the raw fish speak the market's grammar, through WordPack and the engine's sentence case
    #[test]
    fn raw_fish_grammar_round_trips() {
        for (text, want) in [
            (render_ask(false, "raw lobster", 24), Msg::Ask { buy: false, item: "raw lobster".into(), n: 24 }),
            (render_ask(true, "raw swordfish", 27), Msg::Ask { buy: true, item: "raw swordfish".into(), n: 27 }),
            (render_ask(true, "raw tuna", 27), Msg::Ask { buy: true, item: "raw tuna".into(), n: 27 }),
            (render_trade("Ned Smith"), Msg::Trade { who: "ned smith".into() }),
            (render_no("Nia Thatch", "raw lobster"), Msg::No { who: "nia thatch".into(), item: "raw lobster".into() }),
            (render_ask(false, "lobster", 26), Msg::Ask { buy: false, item: "lobster".into(), n: 26 }),
            (render_no("Nia Thatch", "lobster"), Msg::No { who: "nia thatch".into(), item: "lobster".into() }),
        ] {
            let heard = unpack(&pack(&text));
            assert_eq!(parse(&heard), Some(want), "{text} -> {heard}");
        }
        assert_eq!((chatmarket::item_id("Raw lobster"), chatmarket::item_id("raw tuna"), chatmarket::item_id("raw swordfish")), (Some(377), Some(359), Some(371)));
        assert_eq!(chatmarket::item_name(371), Some("raw swordfish"));
    }

    /// note stacks in are always taken; a Cook gets raw notes only as a stack (CHEF_MIN), else no
    #[test]
    fn owner_answers_trade_or_no() {
        assert_eq!(decide(Job::Fisher, true, false, 377, &RAW, &COOKED, 0, 200), Some(Reply::Take), "a Fisher's stack is always taken");
        assert_eq!(decide(Job::Cook, true, false, 379, &RAW, &COOKED, 0, 200), Some(Reply::Take), "a Cook's cooked stack is taken in");
        assert_eq!(decide(Job::Cook, true, false, 377, &RAW, &COOKED, 0, 200), Some(Reply::Take), "a Cook fishing for the pantry sells its raw stack");
        assert_eq!(decide(Job::Cook, true, true, 377, &RAW, &COOKED, 1200, 200), Some(Reply::Give));
        assert_eq!(decide(Job::Cook, true, true, 377, &RAW, &COOKED, 60, 200), Some(Reply::No), "under a stack: no");
        assert_eq!(decide(Job::Cook, true, true, 371, &RAW, &COOKED, 0, 200), Some(Reply::No));
        assert_eq!(decide(Job::Cook, true, true, 379, &RAW, &COOKED, 50, 200), None, "cooked fish don't go back out to Cooks");
        assert_eq!(decide(Job::Fisher, true, true, 379, &RAW, &COOKED, 5000, 5), Some(Reply::Give), "a shift Fisher gets its lobsters");
        assert_eq!(decide(Job::Fisher, true, true, 379, &RAW, &COOKED, 3, 5), Some(Reply::No));
        assert_eq!(decide(Job::Fisher, true, true, 377, &RAW, &COOKED, 5000, 5), None, "raw fish are not sold to Fishers");
        assert_eq!(shift_load(5000, 379, 5), Some(vec![(380, 5)]));
        assert_eq!(shift_load(5000, 379, 200), Some(vec![(380, 5)]), "capped at 5");
        assert_eq!(shift_load(4, 379, 5), None);
        assert_eq!(decide(Job::Cook, false, true, 377, &RAW, &COOKED, 1200, 200), None, "another desk's Cook");
        assert_eq!(decide(Job::Fisher, true, true, 377, &RAW, &COOKED, 1200, 200), None, "a Fisher doesn't buy raw fish here");
        assert_eq!(decide(Job::Cook, true, true, 995, &RAW, &COOKED, 1200, 200), None, "coins are the treasury's");
        assert_eq!((note(377), note(379), note(359), note(373)), (378, 380, 360, 374), "pack/obj.pack certs");
    }

    /// the food couriers get cooked note stacks (capped at the ask and the surplus over the shifts' reserve, never under
    /// CHEF_MIN); nobody else takes cooked fish out
    #[test]
    fn courier_takes_cooked_stacks() {
        assert_eq!(courier_reply(true, 379, &COOKED, 45_844), Some(Reply::Give));
        assert_eq!(courier_reply(true, 379, &COOKED, 5050), Some(Reply::No), "the shifts' lobster reserve stays");
        assert_eq!(courier_reply(true, 373, &COOKED, 1100), Some(Reply::Give), "a smaller reserve for the other kinds");
        assert_eq!(courier_reply(true, 377, &COOKED, 2751), None, "raw fish aren't the courier's");
        assert_eq!(courier_reply(false, 379, &COOKED, 2751), None);
        assert_eq!(reserve_with(373, 8200), 9200, "the swordfish toll on top of the kind's own 1000");
        assert_eq!(reserve_with(379, 0), 5000);
        assert_eq!(cooked_load(45_844, 379, 10_000), Some(vec![(380, 10_000)]));
        assert_eq!(cooked_load(8000, 379, 10_000), Some(vec![(380, 3000)]), "capped at the surplus over the reserve");
        assert_eq!(cooked_load(45_844, 379, 20), Some(vec![(380, CHEF_MIN)]), "never under a stack");
        assert_eq!(cooked_load(5060, 379, 500), None);
        let mut s = Shared::default();
        s.roster.push(crate::army::Member { name: "Lob Courier".into(), job: Job::Carrier, stage: 0, retired: false, site: Some(COOKED_TAKER_SITE.into()), anvil: None });
        s.roster.push(crate::army::Member { name: "Plain Carrier".into(), job: Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
        s.roster.push(crate::army::Member { name: "Central Courier".into(), job: Job::Carrier, stage: 0, retired: false, site: Some(crate::courier::food::CENTRAL_TAG.into()), anvil: None });
        assert!(is_cooked_taker(&s, "Lob Courier") && is_cooked_taker(&s, "Central Courier") && !is_cooked_taker(&s, "Plain Carrier"));
        assert_eq!(decide(Job::Cook, true, true, 379, &RAW, &COOKED, 2751, 200), None, "a Cook never gets cooked fish");
    }

    /// a Cook fishes while the pantry is under a stack (with nothing raw of its own) and cooks again only at two stacks
    #[test]
    fn cooks_fish_with_hysteresis() {
        assert!(fish_switch(false, 0, false), "empty pantry, nothing to cook: fish");
        assert!(!fish_switch(false, 0, true), "its own raw fish first");
        assert!(!fish_switch(false, CHEF_MIN, false), "a stack to serve: cook");
        assert!(fish_switch(true, CHEF_MIN, false), "fishing, one stack: keeps fishing (no flapping)");
        assert!(fish_switch(true, 2 * CHEF_MIN - 1, true), "its own catch doesn't end the fishing");
        assert!(!fish_switch(true, 2 * CHEF_MIN, false), "two stacks: back to cooking");
        assert!(!fish_switch(false, 150, false), "cooking between the thresholds: keeps cooking");
    }

    /// the owner holds notes: a bank visit only when it has loose fish or banked fish, else it serves
    #[test]
    fn owner_steps() {
        assert_eq!(owner_step(false, false, false, false), Step::Look);
        assert_eq!(owner_step(true, true, false, false), Step::Notes, "a stray load: into notes");
        assert_eq!(owner_step(true, false, true, false), Step::Notes, "its bank's old stock: into notes");
        assert_eq!(owner_step(true, false, false, true), Step::Notes, "a pack full of junk: banked");
        assert_eq!(owner_step(true, false, false, false), Step::Serve);
    }

    /// a Fisher banks its own full packs and trades only a stack: 6 fish and free slots don't offer or bank; a full pack with 120
    /// banked banks without notes; with 200 it withdraws the kind as notes (and those notes are what it offers)
    #[test]
    fn fisher_banks_packs_and_trades_stacks() {
        let none = |_: u16| 0u32;
        assert_eq!(fisher_visit(&RAW, &[(377, 6)], 15, &[], &none).map(|v| v.len()), None, "6 fish and room: keep fishing");
        let at = |n: u32| move |o: u16| if o == 377 { n } else { 0 };
        let ops = fisher_visit(&RAW, &[(377, 22)], 0, &[946], &at(100)).unwrap();
        assert!(ops.iter().any(|o| matches!(o, BankOp::DepositAll(377))) && ops.iter().any(|o| matches!(o, BankOp::DepositAll(946))));
        assert!(!ops.iter().any(|o| matches!(o, BankOp::Withdraw { .. })), "120 in all: no stack yet");
        let ops = fisher_visit(&RAW, &[(377, 22)], 0, &[], &at(178)).unwrap();
        assert!(ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 377, got: 378, noted: true, .. })), "200: the stack comes out as notes");
        assert!(!ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 359, .. })), "no tuna banked: no tuna stack");
        // a harpoon Fisher: 90 tuna + 85 swordfish banked + 25 in the pack = 200 in all: both kinds come out
        let ops = fisher_visit(&RAW, &[(359, 25)], 0, &[], &|o| if o == 359 { 90 } else if o == 371 { 85 } else { 0 }).unwrap();
        assert!(ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 359, got: 360, .. })) && ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 371, got: 372, .. })), "{ops:?}");
        // what it offers is the note stack, never loose fish
        let mut w = World::default();
        w.inv.slots = vec![Some((377, 1)); 6];
        let _ = crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let g = crate::fleet::sites().site("fish_guild").unwrap();
        assert!(!has_stack(&w, g, false), "6 loose fish are no stack");
        w.inv.slots.push(Some((378, 200)));
        assert!(has_stack(&w, g, false));
    }

    /// a Cook deposits its raw notes and draws a pack in the same visit; its cooked fish go to its own bank and come out as notes at COOK_HANDIN
    #[test]
    fn cook_visits() {
        let _ = crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let g = crate::fleet::sites().site("fish_guild").unwrap();
        let none = |_: u16| 0u32;
        let ops = cook_visit(g, &[(378, 200)], &[], false, false, &none).unwrap();
        assert!(matches!(ops[0], BankOp::DepositAll(378)) && ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 377, got: 377, noted: false, .. })), "{ops:?}");
        let ops = cook_visit(g, &[], &[(379, 26)], false, false, &|o| if o == 379 { 100 } else if o == 377 { 50 } else { 0 }).unwrap();
        assert!(ops.iter().any(|o| matches!(o, BankOp::DepositAll(379))) && ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 377, .. })));
        assert!(!ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 379, .. })), "126 cooked: not yet a stack");
        let ops = cook_visit(g, &[], &[(379, 26)], false, false, &|o| if o == 379 { 180 } else { 0 }).unwrap();
        assert!(ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: 379, got: 380, noted: true, .. })), "206 cooked: the stack");
        let ops = cook_visit(g, &[], &[(379, 26)], false, false, &|o| if o == 379 { 180 } else if o == 377 { 50 } else { 0 }).unwrap();
        let (st, pk) = (ops.iter().position(|o| matches!(o, BankOp::Withdraw { obj: 379, .. })), ops.iter().position(|o| matches!(o, BankOp::Withdraw { obj: 377, .. })));
        assert!(st < pk, "the stack comes out before the pack fills the slots: {ops:?}");
        assert_eq!(cook_visit(g, &[], &[], false, false, &none).map(|v| v.len()), None, "nothing to bank or draw: ask the pantry");
        assert_eq!(cook_visit(g, &[(378, 200)], &[], true, false, &none).map(|v| v.len()), None, "raw fish in hand: cook first");
    }

    /// a Fisher asks once in earshot, re-asks every ASK_EVERY, is served on `<me> trade me` (only its own name), and falls back to
    /// the desk queue when no answer comes in ASK_WAIT
    #[test]
    fn fisher_ask_answered_or_falls_back() {
        let t0 = Instant::now();
        let mut st = Ask::new(t0, 100);
        assert_eq!(ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0, 100, &[], false, true).0, AskDo::Walk);
        let (d, log) = ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0, 101, &[], false, false);
        assert_eq!(d, AskDo::Say("wts raw lobster 24".into()));
        assert!(log.unwrap().contains("CHAT ask Eli Wright wts raw lobster 24"));
        assert_eq!(ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0 + Duration::from_secs(5), 110, &[], false, false).0, AskDo::Wait);
        // another Fisher's answer is not ours
        let other = unpack(&pack(&render_trade("Bram Forger")));
        assert_eq!(ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0 + Duration::from_secs(6), 111, &[other], false, false).0, AskDo::Wait);
        let ours = unpack(&pack(&render_trade("Eli Wright")));
        assert_eq!(ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0 + Duration::from_secs(7), 112, &[ours], false, false).0, AskDo::Serve);
        // the fallback: silence for ASK_WAIT
        let mut st = Ask::new(t0, 0);
        ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0, 0, &[], false, false);
        assert_eq!(ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0 + ASK_WAIT - Duration::from_secs(1), 190, &[], false, false).0, AskDo::Say("wts raw lobster 24".into()), "re-asked every ASK_EVERY until then");
        let (d, log) = ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0 + ASK_WAIT + Duration::from_secs(1), 210, &[], false, false);
        assert_eq!(d, AskDo::Serve);
        assert!(log.unwrap().contains("fallback"));
        // queued by the owner (its line unheard) counts as the answer
        let mut st = Ask::new(t0, 0);
        assert_eq!(ask_step("Eli Wright", "raw lobster", false, 24, OnNo::Fall, &mut st, t0, 0, &[], true, false).0, AskDo::Serve);
    }

    /// a Cook told `no` waits NO_WAIT (no fallback to the queue: it couldn't serve either), then asks afresh
    #[test]
    fn cook_told_no_waits_then_asks_again() {
        let t0 = Instant::now();
        let mut st = Ask::new(t0, 0);
        assert!(matches!(ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0, 1, &[], false, false).0, AskDo::Say(_)));
        let no = unpack(&pack(&render_no("Nia Thatch", "raw lobster")));
        assert_eq!(ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0 + Duration::from_secs(2), 4, &[no.clone()], false, false).0, AskDo::Wait);
        assert_eq!(ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0 + Duration::from_secs(40), 70, &[no], false, false).0, AskDo::Wait);
        // the wait is over: a fresh ask (the old `no` is before its frame)
        assert_eq!(ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0 + NO_WAIT + Duration::from_secs(3), 110, &[], false, false).0, AskDo::Say("wtb raw lobster 27".into()));
        // no fallback while told no, even past ASK_WAIT from the first ask
        let mut st = Ask::new(t0, 0);
        ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0, 1, &[], false, false);
        ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0 + ASK_WAIT - Duration::from_secs(5), 190, &["Nia thatch no raw lobster".into()], false, false);
        assert_eq!(ask_step("Nia Thatch", "raw lobster", true, 27, OnNo::Wait(NO_WAIT), &mut st, t0 + ASK_WAIT + Duration::from_secs(5), 205, &[], false, false).0, AskDo::Wait);
    }

    /// the status line says when the Cooks can't keep up
    #[test]
    fn status_line_flags_a_rising_stock() {
        let l = status_line("Nia Thatch", &[("raw lobster", 340), ("raw tuna", 10), ("raw swordfish", 0)], Some(60), 2, 0, 9, (3, 600), (2, 400), 900, Some(850), 4, 5);
        assert!(l.starts_with("PANTRY Nia Thatch stock 350 raw (raw lobster 340, raw tuna 10, raw swordfish 0; +290 in 5 min)"), "{l}");
        assert!(l.contains("in 3 stacks 600 fish (avg 200), out 2 stacks 400 fish (avg 200) · 4 bank visits"), "{l}");
        assert!(l.contains("need more Cooks") && l.contains("cooked stock 900 (+50)"), "{l}");
        assert!(status_line("N", &[("raw lobster", 0)], Some(0), 0, 3, 9, (0, 0), (0, 0), 0, None, 0, 5).contains("Cooks wait on the Fishers"));
        assert!(status_line("N", &[("raw lobster", 340)], Some(60), 0, 3, 9, (0, 0), (0, 0), 0, None, 0, 5).contains("the owner is the limit"));
        assert!(status_line("N", &[("raw lobster", 150)], Some(140), 0, 0, 9, (0, 0), (0, 0), 0, None, 0, 5).ends_with("steady"));
        assert!(status_line("N", &[("raw lobster", 150)], Some(140), 8, 0, 9, (0, 0), (0, 0), 0, None, 0, 5).ends_with("the owner is the limit (8 givers waiting)"));
    }

    /// (b) a Fisher offers only RAW note stacks to the owner; its cooked lobster notes are food, a Cook's cooked stack is stock
    #[test]
    fn fisher_never_sells_cooked_notes() {
        let _ = crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let g = crate::fleet::sites().site("fish_guild").unwrap();
        let f = sell_notes(g, true);
        assert!(f.contains(&378) && !f.contains(&380), "{f:?}");
        let c = sell_notes(g, false);
        assert!(c.contains(&378) && c.contains(&380), "{c:?}");
        let mut w = World::default();
        w.inv.slots = vec![Some((380, 920))];
        assert!(held(&w, &sell_notes(g, true)).is_empty(), "920 cooked notes: nothing to sell");
    }

    /// the owner is the first guild Cook by name, pinned: a hot reload's offline Live, or a Cook drafted with an earlier name,
    /// doesn't move it; only its leaving the guild's Cooks does. Rimmington's Cooks never own it
    #[test]
    fn owner_is_pinned() {
        unpin();
        let _ = crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let g = crate::fleet::sites().site("fish_guild").unwrap();
        assert!(is_pantry(g) && !is_pantry(crate::fleet::sites().site("fish_rimmington").unwrap()));
        assert_eq!(stand(g), (2585, 3417));
        let mut s = Shared::default();
        let mem = |n: &str, job: Job, site: &str| crate::army::Member { name: n.into(), job, stage: 0, retired: false, site: Some(site.into()), anvil: None };
        s.roster = vec![mem("Ada Cook", Job::Cook, "fish_rimmington"), mem("Bo Cook", Job::Cook, "fish_guild"), mem("Cy Cook", Job::Cook, "fish_guild"), mem("Al Fisher", Job::Fisher, "fish_guild")];
        for n in ["Ada Cook", "Cy Cook", "Al Fisher"] { s.live.insert(n.into(), crate::army::Live { online: true, ..Default::default() }); }
        assert_eq!(owner(&s, g).as_deref(), Some("Bo Cook"), "offline (a reload's first think) still owns it");
        s.roster.push(mem("Abe Cook", Job::Cook, "fish_guild"));
        assert_eq!(owner(&s, g).as_deref(), Some("Bo Cook"), "a Cook drafted with an earlier name doesn't take it");
        s.roster.iter_mut().find(|m| m.name == "Bo Cook").unwrap().job = Job::Fisher;
        assert_eq!(owner(&s, g).as_deref(), Some("Abe Cook"), "the owner left the Cooks: the next pick");
        assert_eq!(owner(&s, g).as_deref(), Some("Abe Cook"));
        unpin();
    }
}
