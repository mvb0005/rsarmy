//! The pantry at the Fishing Guild (user, 2026-11-25: "Should we have a desk for banking the food and doling it out to the
//! chefs?" … "Can we make it use chat as well"). One system: the chat market (chatmarket.rs) in front of two desk.rs desks.
//! - **Owner**: the guild Cook first by name among those online (stateless, like the Rimmington food desk's owner). It stands
//!   on the bank tile south of the guild booth and never cooks or fishes: it takes Fishers' loads in, banks them, and hands
//!   loads out to the Cooks, straight from its pack when it holds raw fish (no bank round trip), else withdrawn first.
//! - **Fishers**: a full pack walks to the booth and says `wts raw lobster <n>` (or tuna/swordfish: the kind it holds most);
//!   the owner says `<name> trade me` and queues it on `pantry_in` (ToOwner, every raw kind it holds). Fishers never wait for
//!   a Cook, and never drop or bank their own catch.
//! - **Cooks**: one back from the range says `wts lobster <n>` and hands the cooked fish in (the fleet's food stock, in the owner's
//!   bank; scope addition 2026-11-25: one place for a courier to fetch from, `cooked_stock`). One with an empty pack says `wtb raw lobster 27` (the kind the pantry
//!   holds most); the owner says `<name> trade me` and queues it on `pantry_out` (ToPartner), or `<name> no raw lobster`
//!   when it holds none: the Cook waits NO_WAIT and asks again. A Cook's own bank is drawn first (a former owner's stock).
//! - **Fallback**: no answer in chatmarket::ASK_WAIT and the asker joins the desk's queue itself (desk::partner_tick).
//! - **Logs**: `CHAT ask` / `PANTRY answer` per request and reply, `PANTRY banked` / `withdrew` per bank visit, RATE lines from
//!   desk.rs per trade, and a `PANTRY <owner> stock …` line every STATUS_EVERY (a rising stock means more Cooks are needed).
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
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
/// a change of the raw stock bigger than one load between two status lines is a trend
const LOAD: i64 = 27;
/// a window up within this long: no bank op, no pick (the gap between the trade screens)
/// (desk.rs's own pick guard: 1.5 s; 2.5 s cost the owner a second per load at ~8 loads a minute)
const WINDOW_GAP: Duration = Duration::from_millis(1500);

/// the site runs a pantry: a fishing site whose Cooks bank, with its own raw fish (the guild; Rimmington has no bank)
pub fn is_pantry(site: &Site) -> bool { site.banks_fish() && !site.raw.is_empty() }
/// the guild booth [loc, x, z]
pub fn booth(site: &Site) -> (u16, i32, i32) { let b = site.bank.unwrap_or_default(); (b[0] as u16, b[1], b[2]) }
/// where the owner stands: the tile south of the booth (the guild Cooks' bank tile since fish_tiers)
pub fn stand(site: &Site) -> (i32, i32) { let b = booth(site); (b.1, b.2 - 2) }
pub fn in_desk(site: &Site) -> DeskSpec { DeskSpec { name: IN, flow: Flow::ToOwner, at: stand(site), level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::IfHolding } }
pub fn out_desk(site: &Site) -> DeskSpec { DeskSpec { name: OUT, flow: Flow::ToPartner, at: stand(site), level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::Always } }

/// the owner: the first online Cook of this desk by name (a hot reload picks the same one; an owner that goes offline hands
/// over, and its banked stock is cooked by it as a Cook later: Cooks draw their own bank first)
pub fn owner(s: &Shared, site: &Site) -> Option<String> {
    s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && s.live.get(&m.name).is_some_and(|l| l.online)
        && crate::fleet::desk_site_of(s, &m.name).is_some_and(|d| d.name == site.name)).map(|m| m.name.clone()).min()
}

#[derive(Default)]
struct Book {
    owner: Option<String>,
    /// the owner's raw fish by obj: in its bank (as last seen) and in its pack
    bank: HashMap<u16, u32>,
    pack: HashMap<u16, u32>,
    /// the last think's (pack, bank) totals outside a trade: a deposit or a withdrawal is booked from their change
    last: Option<(u32, u32)>,
    /// Cook → (raw obj, n) it asked for
    wants: HashMap<String, (u16, u32)>,
    /// the last status line: (when, raw stock, cooked banked, in done, in moved, out done, out moved)
    line: Option<(Instant, u32, u32, u64, u64, u64, u64)>,
}
static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);

/// the raw kind a Cook asks for: the one the pantry holds most of (bank + pack), else the site's first (lobster)
pub fn ask_kind(site: &Site) -> u16 {
    let b = BOOK.lock().unwrap();
    let raw = site.raw_ids();
    raw.iter().copied().max_by_key(|o| (b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0), std::cmp::Reverse(raw.iter().position(|x| x == o))))
        .filter(|o| b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0) > 0).unwrap_or(raw[0])
}
/// The pantry's cooked fish (the Cooks' output, handed in): obj → the owner's bank (as last seen) + pack. The food stock a
/// courier leg can fetch from (status: `fleet.pantry.cooked`).
pub fn cooked_stock(site: &Site) -> HashMap<u16, u32> {
    let b = BOOK.lock().unwrap();
    site.cooked.iter().map(|o| (*o, b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0))).collect()
}

/// The owner's answer to a heard ask, pure: a Fisher's `wts <raw>` is always taken (the owner banks to make room); a Cook's
/// `wtb <raw>` is served when the pantry holds any of it (pack + bank), else `no`. None: not the pantry's business.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply { Take, Give, No }
pub fn decide(job: Job, ours: bool, buy: bool, obj: u16, raw: &[u16], cooked: &[u16], stock: u32) -> Option<Reply> {
    if !ours { return None; }
    match (job, buy) {
        (Job::Fisher, false) if raw.contains(&obj) => Some(Reply::Take),
        (Job::Cook, false) if cooked.contains(&obj) => Some(Reply::Take),
        (Job::Cook, true) if raw.contains(&obj) => Some(if stock > 0 { Reply::Give } else { Reply::No }),
        _ => None,
    }
}

/// What the owner does this think when no trade is up, pure: `cook` = the first Cook waiting (its want: obj, n), `fisher` = the
/// first Fisher waiting (its raw count), `pack`/`bank` = the owner's raw fish by obj, `free` = its free slots.
#[derive(Debug, Clone, PartialEq)]
pub enum Step { /** look at the bank once (the stock) */ Look, /** deposit these */ Deposit(Vec<u16>), /** withdraw n of obj */ Withdraw(u16, u32), /** pick from the desks, in this order */ Serve(&'static str, &'static str), Idle }
pub fn owner_step(bank_seen: bool, cook: Option<(u16, u32)>, fisher: Option<u32>, pack: &[(u16, u32)], bank: &[(u16, u32)], other: &[u16], free: u32) -> Step {
    if !bank_seen { return Step::Look; }
    let raw_held: Vec<u16> = pack.iter().filter(|(_, n)| *n > 0).map(|(o, _)| *o).collect();
    let held: Vec<u16> = raw_held.iter().chain(other).copied().collect();
    // a Cook waiting and raw fish in the pack: straight over (a Fisher's load cross-docked, no bank round trip)
    if cook.is_some() && !raw_held.is_empty() { return Step::Serve(OUT, IN); }
    if let Some(n) = fisher { return if free < n { Step::Deposit(held) } else { Step::Serve(IN, OUT) }; }
    if let Some((want, n)) = cook {
        // the asked kind while it fills the load, else the kind banked most (any raw fish serves a Cook: live, a Cook asking
        // lobster got the 4 banked while 24 tuna sat beside them)
        let have = |o: u16| bank.iter().find(|(x, _)| *x == o).map_or(0, |(_, c)| *c);
        let obj = if have(want) >= n.max(1) { Some(want) } else { bank.iter().filter(|(_, c)| *c > 0).max_by_key(|(_, c)| *c).map(|(o, _)| *o) };
        // (the cooked fish handed in go into the bank in the same visit: room for the whole load; live, a Cook got 4 of its 28)
        return match obj { Some(o) => Step::Withdraw(o, n.max(1)), None => Step::Idle };
    }
    if !held.is_empty() { return Step::Deposit(held); }
    Step::Idle
}

/// The PANTRY status line, pure. `stock` by name, `prev` = the raw total at the last line. A raw stock rising by more than a
/// load says the Cooks can't keep up.
#[allow(clippy::too_many_arguments)]
pub fn status_line(owner: &str, stock: &[(&str, u32)], prev: Option<u32>, fishers: usize, cooks_waiting: usize, cooks: usize,
                   in_: (u64, u64), out_: (u64, u64), cooked: u32, cooked_prev: Option<u32>, mins: u64) -> String {
    let total: u32 = stock.iter().map(|(_, n)| *n).sum();
    let d = prev.map(|p| total as i64 - p as i64);
    // (givers queueing at the booth: the owner, one trade and one bank visit per load, is the limit)
    let busy = if fishers >= 5 { format!("; the owner is the limit ({fishers} givers waiting)") } else { String::new() };
    let verdict = match d {
        // (Cooks waiting while it rises: the owner, not the Cooks, is the limit)
        Some(d) if d > LOAD && cooks_waiting > 0 => "rising while Cooks wait: the owner is the limit",
        Some(d) if d > LOAD => "rising: the Cooks can't keep up, need more Cooks",
        Some(d) if d < -LOAD => "falling: the Cooks draw it down",
        _ if total == 0 && cooks_waiting > 0 => "empty: the Cooks wait on the Fishers",
        Some(_) => "steady",
        None => "first look",
    };
    let kinds: Vec<String> = stock.iter().map(|(k, n)| format!("{k} {n}")).collect();
    format!("PANTRY {owner} stock {total} raw ({}; {} in {mins} min) · waiting {fishers} givers, {cooks_waiting} Cooks · in {} loads {} fish, out {} loads {} fish · {cooks} Cooks, cooked stock {cooked} ({}) · {verdict}",
        kinds.join(", "), d.map_or("?".into(), |d| format!("{d:+}")), in_.0, in_.1, out_.0, out_.1, cooked_prev.map_or("?".into(), |p| format!("{:+}", cooked as i64 - p as i64))) + &busy
}

fn waiting(s: &Shared, spec: &DeskSpec, near: (i32, i32)) -> Vec<String> {
    s.desks.get(spec.name).map(|d| d.queue.iter().filter(|n| s.live.get(*n).and_then(|l| l.pos).is_some_and(|(x, z, lv)| lv == 0 && (x - near.0).abs().max((z - near.1).abs()) <= spec.radius)).cloned().collect()).unwrap_or_default()
}
fn raw_of(s: &Shared, name: &str, raw: &[u16]) -> Vec<(u16, u32)> {
    let mut v: Vec<(u16, u32)> = vec![];
    for (o, c) in s.live.get(name).map(|l| l.inv.clone()).unwrap_or_default() { if raw.contains(&o) { match v.iter_mut().find(|(x, _)| *x == o) { Some(e) => e.1 += c, None => v.push((o, c)) } } }
    v
}

/// One think of the owner at its booth (fleet::think, at_desk): chat, bank, the two desks.
#[allow(clippy::too_many_arguments)]
pub fn owner_tick(name: &str, site: &'static Site, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let (pin, pout) = (in_desk(site), out_desk(site));
    let raw: Vec<u16> = site.raw_ids().to_vec();
    // every kind the pantry takes in: the raw catch and the Cooks' cooked fish
    let all: Vec<u16> = raw.iter().chain(&site.cooked).copied().collect();
    let pack_all: Vec<(u16, u32)> = all.iter().map(|o| (*o, w.inv.count(*o))).collect();
    let bank_all: Vec<(u16, u32)> = all.iter().map(|o| (*o, if w.bank_seen { w.bank.count(*o) } else { 0 })).collect();
    let pack: Vec<(u16, u32)> = pack_all.iter().filter(|(o, _)| raw.contains(o)).copied().collect();
    let bank: Vec<(u16, u32)> = bank_all.iter().filter(|(o, _)| raw.contains(o)).copied().collect();
    let other: Vec<u16> = pack_all.iter().filter(|(o, n)| *n > 0 && !raw.contains(o)).map(|(o, _)| *o).collect();
    let window = in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < WINDOW_GAP);
    let mut events: Vec<String> = vec![];
    {
        let mut b = BOOK.lock().unwrap();
        b.owner = Some(name.to_string());
        b.pack = pack_all.iter().copied().collect();
        if w.bank_seen { b.bank = bank_all.iter().copied().collect(); }
        // a bank visit: the pack's fish went into the bank, or came out of it
        let now = (pack_all.iter().map(|(_, n)| n).sum::<u32>(), bank_all.iter().map(|(_, n)| n).sum::<u32>());
        if !window && w.bank_seen {
            if let Some((p0, b0)) = b.last {
                if now.0 < p0 && now.1 > b0 { events.push(format!("{name}: PANTRY banked {} fish (stock {b0} → {})", p0 - now.0, now.1)); }
                if now.0 > p0 && now.1 < b0 { events.push(format!("{name}: PANTRY withdrew {} raw for a Cook (stock {b0} → {})", now.0 - p0, now.1)); }
            }
            b.last = Some(now);
        }
    }
    let stock = |o: u16| pack_all.iter().chain(&bank_all).filter(|(x, _)| *x == o).map(|(_, n)| *n).sum::<u32>();
    // the asks heard: answer and queue (Shared held; BOOK after it, never the other way)
    chatmarket::owner_listen(name, 0, &[IN, OUT], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
        let job = s.roster.iter().find(|m| m.name == h.who).map(|m| m.job)?;
        let ours = h.who != name && crate::fleet::desk_site_of(s, h.who).is_some_and(|d| d.name == site.name);
        let r = decide(job, ours, h.buy, h.obj, &raw, &site.cooked, stock(h.obj))?;
        let ask = chatmarket::render_ask(h.buy, h.item, h.n);
        Some(match r {
            Reply::Take => { crate::desk::enqueue(s, &pin, h.who); (chatmarket::render_trade(h.who), format!("{name}: PANTRY answer {} {ask}: trade me", h.who)) }
            Reply::Give => {
                crate::desk::enqueue(s, &pout, h.who);
                BOOK.lock().unwrap().wants.insert(h.who.to_string(), (h.obj, h.n));
                (chatmarket::render_trade(h.who), format!("{name}: PANTRY answer {} {ask}: trade me (stock {})", h.who, stock(h.obj)))
            }
            Reply::No => (chatmarket::render_no(h.who, h.item), format!("{name}: PANTRY answer {} {ask}: no {} (stock 0)", h.who, h.item)),
        })
    });
    // the status line
    status_tick(name, site, sh, &mut events);
    if !events.is_empty() { let mut s = sh.lock().unwrap(); for e in events.drain(..) { s.event(e); } }
    let wants: HashMap<String, (u16, u32)> = BOOK.lock().unwrap().wants.clone();
    let free = w.free_slots() as u32;
    let load_for = |s: &Shared, sp: &DeskSpec, p: &str| -> Option<Load> {
        if sp.name == IN {
            // every raw kind the Fisher holds, all of each (a ToOwner count of 0 needs each listed obj to arrive); only with room
            // (a Fisher's raw catch or a Cook's cooked fish)
            let v = raw_of(s, p, &all);
            let n: u32 = v.iter().map(|(_, c)| *c).sum();
            if v.is_empty() || free < n { return None; }
            Some(v.into_iter().map(|(o, _)| (o, 0)).collect())
        } else {
            // the asked kind first, then every other raw kind held, up to the Cook's room and its ask (any raw fish serves a Cook;
            // one kind a trade gave loads of 9-12 from a mixed pack, each a 30-tile round trip for the Cook)
            let (k, n) = wants.get(p).copied().unwrap_or((0, 28));
            let room = 28u32.saturating_sub(s.live.get(p).map_or(28, |l| l.inv.len() as u32));
            let mut left = n.min(room);
            let mut kinds: Vec<(u16, u32)> = pack.iter().filter(|(_, c)| *c > 0).copied().collect();
            kinds.sort_by_key(|(o, c)| (*o != k, std::cmp::Reverse(*c)));
            let mut v: Load = vec![];
            for (o, c) in kinds { if left == 0 { break; } let g = c.min(left); v.push((o, g)); left -= g; }
            (!v.is_empty()).then_some(v)
        }
    };
    let busy_desk = { let s = sh.lock().unwrap(); [IN, OUT].iter().any(|d| s.desks.get(d).is_some_and(|d| d.current.is_some())) };
    if window || busy_desk {
        if !exec.busy() { crate::desk::owner_tick(name, &[&pin, &pout], w, out, sh, ctl, &load_for); }
        return;
    }
    if exec.busy() { return; }
    let (cook, fisher) = {
        let s = sh.lock().unwrap();
        let at = stand(site);
        let cook = waiting(&s, &pout, at).first().map(|c| wants.get(c).copied().unwrap_or_else(|| (raw[0], 28u32.saturating_sub(s.live.get(c).map_or(28, |l| l.inv.len() as u32)))));
        let fisher = waiting(&s, &pin, at).first().map(|f| raw_of(&s, f, &all).iter().map(|(_, c)| *c).sum::<u32>());
        (cook, fisher)
    };
    match owner_step(w.bank_seen, cook, fisher, &pack, &bank, &other, free) {
        Step::Look => exec.set(vec![Action::BankOps { booth: booth(site), ops: vec![], timeout: 30 }]),
        // (everything it carries, coins too: a Cook's 28 cooked fish need all 28 slots, and a deposit of only the fish it didn't
        // hold looped on an empty bank visit, live 2026-11-25)
        Step::Deposit(objs) => {
            let mut all: Vec<u16> = objs.into_iter().chain(w.inv.slots.iter().flatten().map(|(o, _)| *o)).collect();
            all.sort(); all.dedup();
            exec.set(vec![Action::BankOps { booth: booth(site), ops: all.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }])
        }
        Step::Withdraw(obj, n) => exec.set(vec![Action::BankOps { booth: booth(site), ops: other.iter().map(|o| BankOp::DepositAll(*o)).chain([BankOp::WithdrawN { obj, n }]).collect(), timeout: 45 }]),
        Step::Serve(a, _) => {
            let order: [&DeskSpec; 2] = if a == OUT { [&pout, &pin] } else { [&pin, &pout] };
            crate::desk::owner_tick(name, &order, w, out, sh, ctl, &load_for);
        }
        Step::Idle => {}
    }
}

fn status_tick(name: &str, site: &Site, sh: &Arc<Mutex<Shared>>, events: &mut Vec<String>) {
    let due = BOOK.lock().unwrap().line.is_none_or(|l| l.0.elapsed() >= STATUS_EVERY);
    if !due { return; }
    let (fq, cq, cooks, din, dout) = {
        let s = sh.lock().unwrap();
        let at = stand(site);
        let d = |k: &str| s.desks.get(k).map_or((0, 0), |d| (d.done, d.moved));
        (waiting(&s, &in_desk(site), at).len(), waiting(&s, &out_desk(site), at).len(),
         s.roster.iter().filter(|m| m.job == Job::Cook && !m.retired && m.site.as_deref() == Some(site.name.as_str())).count().saturating_sub(1), d(IN), d(OUT))
    };
    let mut b = BOOK.lock().unwrap();
    let names: Vec<(&str, u32)> = site.raw_ids().iter().map(|o| (chatmarket::item_name(*o).unwrap_or("raw"), b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0))).collect();
    let total: u32 = names.iter().map(|(_, n)| *n).sum();
    let cooked: u32 = site.cooked.iter().map(|o| b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0)).sum();
    let prev = b.line;
    let mins = prev.map_or(0, |p| p.0.elapsed().as_secs() / 60);
    let line = status_line(name, &names, prev.map(|p| p.1), fq, cq, cooks,
        (din.0.saturating_sub(prev.map_or(0, |p| p.3)), din.1.saturating_sub(prev.map_or(0, |p| p.4))),
        (dout.0.saturating_sub(prev.map_or(0, |p| p.5)), dout.1.saturating_sub(prev.map_or(0, |p| p.6))), cooked, prev.map(|p| p.2), mins);
    b.line = Some((Instant::now(), total, cooked, din.0, din.1, dout.0, dout.1));
    events.push(line);
}

/// A Fisher with its catch (`buy` false) or a Cook ready for a load (`buy` true) near the booth: ask in chat, then the desk's
/// partner side once answered (or after ASK_WAIT: the fallback).
#[allow(clippy::too_many_arguments)]
pub fn partner_tick(name: &str, site: &Site, owner: &str, buy: bool, w: &World, out: &mut Out, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
    let raw = site.raw_ids();
    let (spec, obj, n, load, on_no) = if buy {
        (out_desk(site), ask_kind(site), w.free_slots() as u32, vec![], OnNo::Wait(NO_WAIT))
    } else {
        // a Fisher's raw catch, or a Cook's cooked fish
        let held: Vec<(u16, u32)> = raw.iter().chain(&site.cooked).map(|o| (*o, w.inv.count(*o))).filter(|(_, c)| *c > 0).collect();
        let most = held.iter().max_by_key(|(_, c)| *c).map_or(raw[0], |(o, _)| *o);
        (in_desk(site), most, held.iter().map(|(_, c)| c).sum(), held.iter().map(|(o, _)| (*o, 0)).collect::<Load>(), OnNo::Fall)
    };
    let window = in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < WINDOW_GAP);
    if window || chatmarket::asker_tick(name, owner, spec.name, spec.at, buy, obj, n, on_no, w, out, sh) {
        crate::desk::partner_tick(name, owner, &spec, &load, w, out, sh, ctl);
    }
}

/// The load traded (a Fisher's catch went, a Cook's raw fish came) or the role ended: the next ask starts afresh
pub fn done(name: &str, site: &Site, sh: &Arc<Mutex<Shared>>) {
    if !chatmarket::asking(name) { return; }
    chatmarket::clear(name);
    crate::desk::leave_paid(sh, &in_desk(site), name);
    crate::desk::leave_paid(sh, &out_desk(site), name);
    BOOK.lock().unwrap().wants.remove(name);
}

/// fleet status → "pantry"
pub fn status(s: &Shared, site: &Site) -> serde_json::Value {
    let at = stand(site);
    let (fq, cq) = (waiting(s, &in_desk(site), at).len(), waiting(s, &out_desk(site), at).len());
    let b = BOOK.lock().unwrap();
    let stock: HashMap<&str, u32> = site.raw_ids().iter().map(|o| (chatmarket::item_name(*o).unwrap_or("raw"), b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0))).collect();
    let cooked: HashMap<&str, u32> = site.cooked.iter().map(|o| (chatmarket::item_name(*o).unwrap_or("cooked"), b.bank.get(o).copied().unwrap_or(0) + b.pack.get(o).copied().unwrap_or(0))).collect();
    serde_json::json!({ "owner": b.owner, "stock": stock, "cooked": cooked, "givers_waiting": fq, "cooks_waiting": cq,
        "in": crate::desk::status(s, &in_desk(site)), "out": crate::desk::status(s, &out_desk(site)) })
}

/// freeze diagnostics (locks.rs): this module's static mutex
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) { crate::held!(v, BOOK); }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chatmarket::{ask_step, parse, render_ask, render_no, render_trade, Ask, AskDo, Msg, ASK_WAIT};
    use rs_proto::chat::{pack, unpack};
    const RAW: [u16; 3] = [377, 359, 371];
    const COOKED: [u16; 3] = [379, 361, 373];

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

    /// the owner takes every Fisher's catch, gives Cooks raw fish while it holds any, says no when it holds none, and ignores
    /// asks that aren't the pantry's
    #[test]
    fn owner_answers_trade_or_no() {
        assert_eq!(decide(Job::Fisher, true, false, 377, &RAW, &COOKED, 0), Some(Reply::Take), "a Fisher's catch is always taken");
        assert_eq!(decide(Job::Cook, true, false, 379, &RAW, &COOKED, 0), Some(Reply::Take), "a Cook's cooked fish is taken in");
        assert_eq!(decide(Job::Cook, true, false, 377, &RAW, &COOKED, 0), None, "a Cook doesn't sell raw fish");
        assert_eq!(decide(Job::Cook, true, true, 377, &RAW, &COOKED, 120), Some(Reply::Give));
        assert_eq!(decide(Job::Cook, true, true, 371, &RAW, &COOKED, 0), Some(Reply::No));
        assert_eq!(decide(Job::Cook, true, true, 379, &RAW, &COOKED, 50), None, "cooked fish don't go back out to Cooks");
        assert_eq!(decide(Job::Cook, false, true, 377, &RAW, &COOKED, 120), None, "another desk's Cook");
        assert_eq!(decide(Job::Fisher, true, true, 377, &RAW, &COOKED, 120), None, "a Fisher doesn't buy raw fish here");
        assert_eq!(decide(Job::Cook, true, true, 995, &RAW, &COOKED, 120), None, "coins are the treasury's");
    }

    /// what the owner does between trades: cross-dock a held load to a waiting Cook, bank to make room for a Fisher, withdraw
    /// for a Cook when the pack is empty, bank the pack when idle
    #[test]
    fn owner_steps() {
        let none = [(377, 0), (359, 0), (371, 0)];
        let bank = [(377, 100), (359, 0), (371, 5)];
        let full = [(377, 24), (359, 0), (371, 0)];
        assert_eq!(owner_step(false, None, None, &none, &bank, &[], 27), Step::Look);
        assert_eq!(owner_step(true, Some((377, 27)), Some(20), &full, &bank, &[], 3), Step::Serve(OUT, IN), "held raw goes straight to the Cook");
        assert_eq!(owner_step(true, None, Some(20), &full, &bank, &[], 3), Step::Deposit(vec![377]), "no room for the Fisher: bank first");
        assert_eq!(owner_step(true, None, Some(20), &none, &bank, &[], 27), Step::Serve(IN, OUT));
        assert_eq!(owner_step(true, Some((377, 27)), None, &none, &bank, &[], 27), Step::Withdraw(377, 27));
        assert_eq!(owner_step(true, Some((359, 27)), None, &none, &bank, &[], 27), Step::Withdraw(377, 27), "out of tuna: the kind it has");
        assert_eq!(owner_step(true, Some((371, 27)), None, &none, &bank, &[], 27), Step::Withdraw(377, 27), "5 swordfish don't fill the load: the kind banked most");
        assert_eq!(owner_step(true, Some((377, 27)), None, &none, &none, &[], 27), Step::Idle, "nothing anywhere: the Cook waits");
        assert_eq!(owner_step(true, None, None, &full, &bank, &[], 3), Step::Deposit(vec![377]), "idle: bank the pack");
        assert_eq!(owner_step(true, None, None, &none, &bank, &[], 27), Step::Idle);
        // cooked fish handed in: banked when idle, never cross-docked to a Cook that wants raw fish
        assert_eq!(owner_step(true, None, None, &none, &bank, &[379], 3), Step::Deposit(vec![379]));
        assert_eq!(owner_step(true, Some((377, 27)), None, &none, &bank, &[379], 3), Step::Withdraw(377, 27), "the cooked go in on the same visit");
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
        let l = status_line("Nia Thatch", &[("raw lobster", 140), ("raw tuna", 10), ("raw swordfish", 0)], Some(60), 2, 0, 9, (6, 150), (2, 54), 900, Some(850), 5);
        assert!(l.starts_with("PANTRY Nia Thatch stock 150 raw (raw lobster 140, raw tuna 10, raw swordfish 0; +90 in 5 min)"), "{l}");
        assert!(l.contains("need more Cooks") && l.contains("cooked stock 900 (+50)"), "{l}");
        assert!(status_line("N", &[("raw lobster", 0)], Some(0), 0, 3, 9, (0, 0), (0, 0), 0, None, 5).contains("Cooks wait on the Fishers"));
        assert!(status_line("N", &[("raw lobster", 140)], Some(60), 0, 3, 9, (0, 0), (0, 0), 0, None, 5).contains("the owner is the limit"));
        assert!(status_line("N", &[("raw lobster", 50)], Some(40), 0, 0, 9, (0, 0), (0, 0), 0, None, 5).ends_with("steady"));
        assert!(status_line("N", &[("raw lobster", 50)], Some(40), 8, 0, 9, (0, 0), (0, 0), 0, None, 5).ends_with("the owner is the limit (8 givers waiting)"));
    }

    /// the owner is the first online guild Cook by name; Rimmington's Cooks and offline ones never own it
    #[test]
    fn owner_is_the_first_online_guild_cook() {
        let _ = crate::fleet::load_sites(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/fleet-sites.json"));
        let g = crate::fleet::sites().site("fish_guild").unwrap();
        assert!(is_pantry(g) && !is_pantry(crate::fleet::sites().site("fish_rimmington").unwrap()));
        assert_eq!(stand(g), (2585, 3417));
        let mut s = Shared::default();
        let mem = |n: &str, job: Job, site: &str| crate::army::Member { name: n.into(), job, stage: 0, retired: false, site: Some(site.into()), anvil: None };
        s.roster = vec![mem("Ada Cook", Job::Cook, "fish_rimmington"), mem("Bo Cook", Job::Cook, "fish_guild"), mem("Cy Cook", Job::Cook, "fish_guild"), mem("Al Fisher", Job::Fisher, "fish_guild")];
        for n in ["Ada Cook", "Cy Cook", "Al Fisher"] { s.live.insert(n.into(), crate::army::Live { online: true, ..Default::default() }); }
        assert_eq!(owner(&s, g).as_deref(), Some("Cy Cook"), "Bo is offline");
        s.live.insert("Bo Cook".into(), crate::army::Live { online: true, ..Default::default() });
        assert_eq!(owner(&s, g).as_deref(), Some("Bo Cook"));
    }
}
