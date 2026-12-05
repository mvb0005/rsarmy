//! Deliver items to the Architect (docs/factions/WORKS.md "Delivery"): the one reusable primitive any swarm job calls.
//!
//!   `deliver::request(Delivery { from: "Ada Steel", items: vec![("steel_bar", 5000)], work: Some("slayer"), tag: "r1" })`
//!   or the control key `"deliver": [{"from": "Ada Steel", "items": [{"item": "steel_bar", "n": 5000}], "work": "slayer", "tag": "r1"}]`
//!
//! Like `handover`, the Architect is in another pod, so nothing is shared: this side acts on what its own World shows.
//! 1. **Fetch** at the Edgeville bank (banks are per account, so the house's own bank is the Edgeville booth too: "bank
//!    to bank" costs no carrying): each item is withdrawn as notes (stackable runes as themselves), after loose copies
//!    of the same obj are deposited. A stock short of `n` delivers what exists (and says so); a stock of 0 ends it.
//! 2. **Trade**: walk to the Architect's stand, PM it `for <work words>` once if a Work is named, wait until it is in
//!    view, request the trade every 4 s with nothing open (one op per side), offer exactly `n` of each item (offer-all,
//!    one, or offer-X, one op per 900 ms), accept once every offer is complete, accept the confirm screen.
//! 3. **Done** when the pack's count of every item fell by what was offered with the trade window closed and the last
//!    window was the Architect's; leftovers go back into the bank. The Architect's tally (architect.rs) is the record.
//! A finished entry is kept in `.tui/deliver.json` (a re-read control file never runs it twice).
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use rs_proto::chat::norm_name;

use crate::architect::{give_obj, obj_of, ACCOUNT, BOOTH, STAND};
use crate::exec::{Action, BankOp, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::world::{Region, World};

#[derive(Debug, Clone, PartialEq)]
pub struct Delivery { pub from: String, pub items: Vec<(String, u32)>, pub work: Option<String>, pub tag: String }
impl Delivery {
    pub fn key(&self) -> String {
        let it: Vec<String> = self.items.iter().map(|(i, n)| format!("{i}:{n}")).collect();
        format!("{}>{}#{}", self.from, it.join(","), self.tag)
    }
}
pub const MAX_TIME: Duration = Duration::from_secs(30 * 60);
pub const RETRY: Duration = Duration::from_secs(10 * 60);
const DONE_PATH: &str = ".tui/deliver.json";

static ENTRIES: Mutex<Vec<Delivery>> = Mutex::new(Vec::new());
/// asked in code (`request`); the control key only replaces `ENTRIES`
static REQS: Mutex<Vec<Delivery>> = Mutex::new(Vec::new());
fn all() -> Vec<Delivery> { ENTRIES.lock().iter().chain(REQS.lock().iter()).cloned().collect() }
static DONE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| Mutex::new(std::fs::read_to_string(DONE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()));
static ACTIVE: LazyLock<Mutex<HashMap<String, Hand>>> = LazyLock::new(Default::default);
/// key → when the entry may start again
static ABANDONED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

/// ask for a delivery (any job, any pod: the entry only needs to reach the giver's own process)
pub fn request(d: Delivery) { let mut e = REQS.lock(); if !e.contains(&d) { e.push(d); } }
pub fn parse(v: &serde_json::Value) -> Vec<Delivery> {
    v.as_array().map(|a| a.iter().filter_map(|e| Some(Delivery {
        from: e["from"].as_str()?.to_string(),
        items: e["items"].as_array()?.iter().filter_map(|i| { let n = i["item"].as_str()?; obj_of(n)?; Some((n.to_string(), i["n"].as_u64()? as u32)) }).collect(),
        work: e["work"].as_str().map(str::to_string), tag: e["tag"].as_str().unwrap_or("").to_string(),
    }).filter(|d: &Delivery| !d.items.is_empty())).collect()).unwrap_or_default()
}
/// The control key: entries for the Architect run here; an entry with `"to": "<account>"` (not the Architect: the steward planner's
/// consolidation, docs/factions/STEWARDS.md "Control keys") becomes one hand-over per item (handover.rs: both sides, at the
/// Edgeville bank, notes for a notable item), since only handover has a receiving side for any account.
pub fn set_control(v: &serde_json::Value) {
    let (arch, to): (Vec<serde_json::Value>, Vec<serde_json::Value>) = v.as_array().cloned().unwrap_or_default().into_iter()
        .partition(|e| e["to"].as_str().is_none_or(|t| norm_name(t) == norm_name(ACCOUNT)));
    *ENTRIES.lock() = parse(&serde_json::Value::Array(arch));
    crate::handover::set_deliveries(to_handovers(&serde_json::Value::Array(to)));
}
/// `deliver` entries with a `to` → hand-over entries, pure: one per item, key `<tag>:<item>`, at the entry's `bank` (the
/// meeting bank the planner picked: steward.py writes the giver's nearest, "bank to bank"), else the Edgeville bank. An unknown
/// bank name drops the entry (as a raw handover's does).
pub fn to_handovers(v: &serde_json::Value) -> Vec<crate::handover::Entry> {
    v.as_array().into_iter().flatten().filter_map(|e| Some((e["from"].as_str()?, e["to"].as_str()?, e["tag"].as_str().unwrap_or(""), e["items"].as_array()?,
            crate::chatmarket::bank_index(e["bank"].as_str().unwrap_or("edgeville"))?)))
        .flat_map(|(from, to, tag, items, bank)| items.iter().filter_map(move |i| {
            let item = i["item"].as_str()?;
            let obj = obj_of(item)?;
            let n = i["n"].as_u64()? as u32;
            (n > 0).then(|| crate::handover::Entry { from: from.to_string(), to: to.to_string(), obj, n, bank,
                noted: give_obj(item, true).is_some_and(|g| g != obj), tag: format!("{tag}:{item}") })
        }).collect::<Vec<_>>()).collect()
}
fn done(key: &str) -> bool { DONE.lock().contains(key) }
fn mark_done(key: &str) { let mut d = DONE.lock(); d.insert(key.to_string()); if let Ok(t) = serde_json::to_string(&*d) { let _ = std::fs::write(DONE_PATH, t); } }
fn next_for(name: &str) -> Option<Delivery> {
    let ab = ABANDONED.lock();
    let now = Instant::now();
    all().iter().find(|e| e.from.eq_ignore_ascii_case(name) && !done(&e.key()) && ab.get(&e.key()).is_none_or(|t| now >= *t)).cloned()
}
pub fn busy(name: &str) -> bool { ACTIVE.lock().contains_key(name) }

#[derive(Debug, Clone, PartialEq)]
pub enum Phase { Fetch, Trade, Return }

#[derive(Debug, Clone)]
pub struct Hand {
    pub d: Delivery,
    pub phase: Phase,
    pub since: Instant,
    /// per item: (give obj, base obj, noted, n to give, pack count before the trade)
    pub rows: Vec<Row>,
    pub requested: Option<Instant>,
    pub told: bool,
    /// the message seq at our last request ("is busy at the moment" after it = ask again sooner)
    pub req_seq: u64,
    pub seen: Option<Instant>,
    pub acc: Option<Instant>,
    pub conf: Option<Instant>,
    pub offered: Option<Instant>,
    pub x: Option<(u64, u32)>,
    pub last_partner: Option<String>,
    pub why: &'static str,
    /// the bank was opened in this errand: only then is "nothing to give" believed (a resumed or old view can read 0 or the old stock)
    pub opened: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Row { pub item: String, pub base: u16, pub give: u16, pub n: u32, pub before: Option<u32> }
impl Hand {
    pub fn new(d: Delivery, now: Instant) -> Self {
        let rows = d.items.iter().filter_map(|(i, n)| { let base = obj_of(i)?; Some(Row { item: i.clone(), base, give: give_obj(i, true)?, n: *n, before: None }) }).collect();
        Hand { d, phase: Phase::Fetch, since: now, rows, requested: None, told: false, req_seq: 0, seen: None, acc: None, conf: None, offered: None, x: None, last_partner: None, why: "", opened: false }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Do { Travel(i32, i32), Bank(Vec<BankOp>), Pm(String), Request(u16), Offer(usize, u16), OfferOne(usize, u16), OfferX(usize, u16), Count(u32), Accept(u16), Wait, Done(String), Abandon(String),
    /// web walking refused the trip (tick, from a Travel): ended now, once, for handover::REFUSED_RETRY
    Refused(String) }

/// the delivery's outcome onto the durable log (handover.rs LOG_PATH; bots/tools/logistics.py): start | done | abandoned | refused | cancelled
fn log_outcome(name: &str, h: &Hand, ev: &str, why: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let items = h.d.items.iter().map(|(i, n)| format!("{i}:{n}")).collect::<Vec<_>>().join(",");
    crate::handover::append_log(&serde_json::json!({"t": now, "who": name, "side": "deliver", "ev": ev, "ok": ev == "done" && !why.starts_with("nothing to give"), "tag": h.d.tag,
        "from": h.d.from, "to": "Architect", "obj": items, "n": h.d.items.iter().map(|(_, n)| *n).sum::<u32>(), "secs": h.since.elapsed().as_secs(),
        "why": why.chars().take(160).collect::<String>()}).to_string());
}
fn pid_of(w: &World, who: &str) -> Option<u16> {
    let n = norm_name(who);
    w.others.names.iter().find(|(p, v)| **v == n && (w.others.order.is_empty() || w.others.order.contains(p))).map(|(p, _)| *p)
}
/// bank + pack, both forms
fn stock(w: &World, r: &Row) -> u32 { w.bank.count(r.base) + w.inv.count(r.base) + if r.give != r.base { w.inv.count(r.give) } else { 0 } }

/// The deposits that free a slot for every row whose give obj isn't in the pack yet (a note stack or a rune stack takes one slot),
/// pure. The row's loose unnoted copies are deposited by the withdraw ops anyway, and count as freed. Non-essentials go first;
/// the tools (quest::survive::is_keeper) only when the pack holds nothing else. Empty: room enough.
pub fn make_room(w: &World, rows: &[Row]) -> Vec<BankOp> {
    let needed = rows.iter().filter(|r| r.n > 0 && w.inv.count(r.give) == 0).count();
    let row_obj = |o: u16| rows.iter().any(|r| r.give == o || r.base == o);
    let slots_of = |o: u16| w.inv.slots.iter().flatten().filter(|(x, _)| *x == o).count();
    let freed: usize = rows.iter().filter(|r| r.give != r.base && w.inv.count(r.give) < r.n).map(|r| slots_of(r.base)).sum();
    let mut free = w.free_slots() as usize + freed;
    if free >= needed { return vec![]; }
    let mut kinds: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| !row_obj(*o)).collect();
    kinds.sort(); kinds.dedup();
    // non-essentials first, then the tools, until the rows fit
    kinds.sort_by_key(|o| crate::quest::survive::is_keeper(*o));
    let mut ops = vec![];
    for o in kinds {
        if free >= needed { break; }
        free += slots_of(o);
        ops.push(BankOp::DepositAll(o));
    }
    ops
}

/// One think, pure. `busy_exec`: the executor is on a bank or walk step we must not interrupt.
pub fn step(h: &mut Hand, w: &World, now: Instant, busy_exec: bool) -> Do {
    let trading = crate::army::in_trade(w);
    if trading { h.seen = Some(now); if let Some(p) = crate::desk::window_partner(w) { h.last_partner = Some(p); } }
    if !trading && now.duration_since(h.since) > MAX_TIME { return Do::Abandon(format!("no trade in {} min", MAX_TIME.as_secs() / 60)); }
    let at_bank = w.pos().is_some_and(|p| p.2 == 0) && w.dist(BOOTH.1, BOOTH.2) <= 4;
    let at_stand = w.pos().is_some_and(|p| p.2 == 0) && w.dist(STAND.0, STAND.1) <= 3;
    match h.phase {
        Phase::Fetch => {
            // already carrying all of it (a house job that holds the notes): no bank visit
            if h.rows.iter().all(|r| r.n > 0 && w.inv.count(r.give) >= r.n) {
                for r in h.rows.iter_mut() { r.before = Some(w.inv.count(r.give)); }
                h.phase = Phase::Trade; return Do::Wait;
            }
            if busy_exec { h.why = "exec busy"; return Do::Wait; }
            if !at_bank { return Do::Travel(BOOTH.1, BOOTH.2); }
            // the bank view is fresh once opened this errand; before that: open it (a deposit of nothing opens it)
            if !w.bank_seen || !h.opened { h.opened = true; return Do::Bank(vec![]); }
            // what we can give: capped by the stock; nothing at all ends it
            for r in h.rows.iter_mut() { r.n = r.n.min(stock(w, r)); }
            if h.rows.iter().all(|r| r.n == 0) { return Do::Done("nothing to give: no stock in the bank or pack".into()); }
            h.rows.retain(|r| r.n > 0);
            let have_all = h.rows.iter().all(|r| w.inv.count(r.give) >= r.n);
            if have_all {
                for r in h.rows.iter_mut() { r.before = Some(w.inv.count(r.give)); }
                h.phase = Phase::Trade; return Do::Wait;
            }
            // withdraw: loose unnoted copies in, then everything as notes (stackable: as itself). A full pack first banks what
            // the errand doesn't need: a withdraw with no free slot does nothing until its timeout (a 30 min loop, audit F6)
            let mut ops = make_room(w, &h.rows);
            for r in &h.rows {
                if w.inv.count(r.give) >= r.n { continue; }
                if r.give != r.base && w.inv.count(r.base) > 0 { ops.push(BankOp::DepositAll(r.base)); }
                ops.push(BankOp::Withdraw { obj: r.base, got: r.give, noted: r.give != r.base, min: 0 });
            }
            Do::Bank(ops)
        }
        Phase::Trade => {
            // a window with anyone else: never ours to offer into
            if trading && crate::desk::window_partner(w).is_some_and(|p| norm_name(&p) != norm_name(ACCOUNT)) { return Do::Wait; }
            // finished: every item's pack count fell by what we offered, window closed, and the window was the Architect's
            if !trading && h.seen.is_none_or(|t| now.duration_since(t) > Duration::from_millis(1200)) && h.rows.iter().all(|r| r.before.is_some_and(|b| w.inv.count(r.give) + r.n <= b)) {
                if h.last_partner.as_deref().is_some_and(|p| norm_name(p) == norm_name(ACCOUNT)) {
                    let line = h.rows.iter().map(|r| format!("{} {}", r.n, r.item)).collect::<Vec<_>>().join(", ");
                    h.phase = Phase::Return;
                    return Do::Done(format!("gave {line} to the Architect"));
                }
            }
            match w.main_if {
                Some(IF_TRADEMAIN) => {
                    if let Some((seq, k)) = h.x { if w.count_dialog_seq > seq { h.x = None; h.offered = Some(now); return Do::Count(k); } return Do::Wait; }
                    for r in &h.rows {
                        let off = w.trade_mine.count(r.give);
                        if off >= r.n { continue; }
                        if h.offered.is_some_and(|t| now.duration_since(t) < Duration::from_millis(900)) { return Do::Wait; }
                        let Some(slot) = w.inv.first_slot(r.give) else { return Do::Wait };
                        let need = r.n - off; h.offered = Some(now);
                        return if need >= w.inv.count(r.give) { Do::Offer(slot, r.give) } else if need == 1 { Do::OfferOne(slot, r.give) } else { h.x = Some((w.count_dialog_seq, need)); Do::OfferX(slot, r.give) };
                    }
                    if h.acc.is_none_or(|t| now.duration_since(t) > Duration::from_secs(3)) { h.acc = Some(now); h.conf = None; return Do::Accept(COM_TRADEMAIN_ACCEPT); }
                    return Do::Wait;
                }
                Some(IF_TRADECONFIRM) => {
                    if h.conf.is_none_or(|t| now.duration_since(t) > Duration::from_secs(3)) { h.conf = Some(now); return Do::Accept(COM_TRADECONFIRM_ACCEPT); }
                    return Do::Wait;
                }
                _ => { h.acc = None; h.conf = None; h.x = None; }
            }
            if busy_exec { h.why = "exec busy"; return Do::Wait; }
            if !at_stand { return Do::Travel(STAND.0, STAND.1); }
            if !h.told { h.told = true; if let Some(wk) = &h.d.work { return Do::Pm(format!("for {}", wk.replace('-', " "))); } }
            let gap = h.seen.is_some_and(|t| now.duration_since(t) < Duration::from_millis(1500));
            let Some(pid) = pid_of(w, ACCOUNT) else { h.why = "the Architect is not in view"; return Do::Wait };
            // (the pack may hold less than we think: a moved stack restarts the fetch)
            if h.rows.iter().any(|r| w.inv.count(r.give) < r.n && w.trade_mine.count(r.give) < r.n) && !trading { h.phase = Phase::Fetch; return Do::Wait; }
            let busy = w.msg_since(h.req_seq, "is busy at the moment");
            let every = if busy { Duration::from_millis(1200) } else { Duration::from_secs(4) };
            if !gap && w.chat.is_none() && !trading && h.requested.is_none_or(|t| now.duration_since(t) > every) { h.requested = Some(now); h.req_seq = w.msg_seq; return Do::Request(pid); }
            Do::Wait
        }
        Phase::Return => {
            if busy_exec { return Do::Wait; }
            let left: Vec<u16> = h.rows.iter().flat_map(|r| [r.give, r.base]).filter(|o| w.inv.count(*o) > 0).collect();
            if left.is_empty() { return Do::Done("returned".into()); }
            if !at_bank { return Do::Travel(BOOTH.1, BOOTH.2); }
            let mut l = left; l.sort(); l.dedup();
            Do::Bank(l.into_iter().map(BankOp::DepositAll).collect())
        }
    }
}

/// Every think, any job: start our next delivery at a `safe` moment, and run it. true while one runs (the caller skips
/// the bot's own plan and role loop).
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<crate::army::Shared>>, safe: bool) -> bool {
    let mut active = ACTIVE.lock();
    if !active.contains_key(name) {
        let Some(d) = next_for(name) else { return false };
        if !safe || w.region() != Region::Surface || crate::army::in_trade(w) { return false; }
        let line = format!("DELIVER {} → Architect {:?} work {:?} starts", d.from, d.items, d.work);
        let hand = Hand::new(d, Instant::now());
        log_outcome(name, &hand, "start", "");
        active.insert(name.to_string(), hand);
        drop(active);
        exec.set(vec![]);
        sh.lock().event(format!("{name}: {line}"));
        active = ACTIVE.lock();
    }
    if active.get(name).is_some_and(|h| h.phase != Phase::Return && !all().contains(&h.d)) {
        if let Some(h) = active.remove(name) { log_outcome(name, &h, "cancelled", ""); }
        drop(active);
        exec.set(vec![]);
        sh.lock().event(format!("{name}: DELIVER cancelled (no longer requested)")); return false;
    }
    let Some(h) = active.get_mut(name) else { return false };
    let busy_exec = exec.busy() && !exec.traveling();
    let d = step(h, w, Instant::now(), busy_exec);
    // a trip web walking already refused ends the delivery now, once (handover::refuse; fleet::ww never takes Shared)
    let d = match d {
        Do::Travel(x, z) if !exec.traveling() => match crate::fleet::refused(w, &crate::webwalk::render::Goal::near(0, x, z, 2)) {
            Some(why) => Do::Refused(why), None => d },
        d => d,
    };
    match d {
        Do::Travel(x, z) => { if !exec.traveling() { exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 2))]); } }
        Do::Bank(ops) => { exec.set(vec![Action::BankOps { booth: BOOTH, ops, timeout: 60 }]); }
        Do::Pm(t) => out.pm(ACCOUNT, &t),
        Do::Request(pid) => { if exec.traveling() { exec.set(vec![]); } out.op_player_trade(pid); }
        Do::Offer(slot, o) => out.trade_offer_all(o, slot),
        Do::OfferOne(slot, o) => out.inv_button(1, o, slot, COM_TRADESIDE_INV),
        Do::OfferX(slot, o) => out.inv_button(5, o, slot, COM_TRADESIDE_INV),
        Do::Count(k) => out.resume_count(k as i32),
        Do::Accept(com) => out.if_button(com),
        Do::Wait => {}
        Do::Done(why) => {
            if h.phase == Phase::Return && why == "returned" {
                let key = h.d.key(); active.remove(name);
                drop(active);
                mark_done(&key);
                sh.lock().event(format!("{name}: DELIVER done")); return false;
            }
            if h.phase == Phase::Return {
                log_outcome(name, h, "done", &why);
                drop(active);
                sh.lock().event(format!("{name}: DELIVER {why}"));
                return true;
            }
            // nothing to give from the fetch
            let key = h.d.key();
            log_outcome(name, h, "done", &why);
            active.remove(name);
            drop(active);
            mark_done(&key);
            crate::toll::publish_bank(name, w, sh);
            sh.lock().event(format!("{name}: DELIVER {why}")); return false;
        }
        Do::Abandon(why) => {
            let key = h.d.key();
            log_outcome(name, h, "abandoned", &why);
            active.remove(name);
            drop(active);
            ABANDONED.lock().insert(key, Instant::now() + RETRY); exec.set(vec![]);
            sh.lock().event(format!("{name}: DELIVER abandoned ({why})")); return false;
        }
        Do::Refused(why) => {
            let key = h.d.key();
            log_outcome(name, h, "refused", &why);
            active.remove(name);
            drop(active);
            ABANDONED.lock().insert(key, Instant::now() + crate::handover::REFUSED_RETRY); exec.set(vec![]);
            sh.lock().event(format!("{name}: DELIVER REFUSED, no way to the Architect ({why}); again in {} min", crate::handover::REFUSED_RETRY.as_secs() / 60));
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hand(items: Vec<(&str, u32)>) -> Hand { let mut h = Hand::new(Delivery { from: "G".into(), items: items.into_iter().map(|(i, n)| (i.to_string(), n)).collect(), work: Some("slayer".into()), tag: "".into() }, Instant::now()); h.opened = true; h }
    /// a view older than this errand's bank visit (a resumed session, or the last errand's) is not believed: the bank is opened first
    #[test]
    fn a_stale_bank_view_is_not_believed_before_the_bank_opens() {
        let mut h = hand(vec![("big_bones", 300)]); h.opened = false;
        let mut w = at_bank_world(); w.bank_seen = true; w.bank.slots = vec![];
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Bank(vec![]));
        assert!(h.opened);
        assert!(matches!(step(&mut h, &w, Instant::now(), false), Do::Done(s) if s.contains("nothing to give")));
    }
    fn at_bank_world() -> World { let mut w = World::default(); w.me.pos = Some((BOOTH.1, BOOTH.2 + 1, 0)); w }
    /// `to` entries (the planner's consolidation to a steward) become hand-overs, one per item; the Architect's stay here
    #[test]
    fn to_entries_become_handovers() {
        let v = serde_json::json!([
            {"from": "Bo Chandl", "to": "Tuff", "items": [{"item": "big_bones", "n": 900}, {"item": "lawrune", "n": 50}], "tag": "stw-iron-oath-00001"},
            {"from": "Tuff", "items": [{"item": "big_bones", "n": 900}], "work": "slayer", "tag": "stw-iron-oath-00002"},
            {"from": "Tuff", "to": "architect", "items": [{"item": "big_bones", "n": 5}], "tag": "x"}]);
        let to: Vec<serde_json::Value> = v.as_array().unwrap().iter().filter(|e| e["to"].as_str().is_some_and(|t| t != "architect")).cloned().collect();
        let h = to_handovers(&serde_json::Value::Array(to));
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].from.as_str(), h[0].to.as_str(), h[0].obj, h[0].n, h[0].noted, h[0].tag.as_str()), ("Bo Chandl", "Tuff", 532, 900, true, "stw-iron-oath-00001:big_bones"));
        assert_eq!(h[0].give(), 533, "as notes");
        assert!(!h[1].noted, "runes stack: no notes");
        assert_eq!(crate::chatmarket::BANK_NAMES[h[0].bank], "edgeville", "no bank: Edgeville");
        let arch = parse(&serde_json::json!([v[1], v[2]]));
        assert_eq!(arch.len(), 2, "no `to`, or `to` the Architect: a delivery");
    }
    /// the planner's meeting bank (steward.py: the giver's nearest): Ned Smith at the fishing guild gives Edda Reeve 1,900
    /// swordfish at Ardougne, not over White Wolf Mountain at Edgeville (exposed 1615 > 330, 23,665 refusals, 2026-11-28);
    /// a bank name we don't know drops the entry
    #[test]
    fn a_handover_meets_at_the_planners_bank() {
        let v = serde_json::json!([
            {"from": "Ned Smith", "to": "Edda Reeve", "items": [{"item": "swordfish", "n": 1900}], "tag": "stw-falador-charter-00007", "bank": "ardougne"},
            {"from": "Ned Smith", "to": "Edda Reeve", "items": [{"item": "swordfish", "n": 5}], "tag": "y", "bank": "catherby"}]);
        let h = to_handovers(&v);
        assert_eq!(h.len(), 1, "{h:?}");
        assert_eq!((crate::chatmarket::BANK_NAMES[h[0].bank], h[0].n, h[0].noted), ("ardougne", 1900, true));
    }
    #[test]
    fn fetch_withdraws_as_notes() {
        let mut h = hand(vec![("steel_bar", 5000)]);
        let mut w = at_bank_world(); w.bank_seen = true; w.bank.slots = vec![Some((2353, 9000))];
        match step(&mut h, &w, Instant::now(), false) { Do::Bank(ops) => assert_eq!(ops, vec![BankOp::Withdraw { obj: 2353, got: 2354, noted: true, min: 0 }]), d => panic!("{d:?}") }
        assert_eq!(h.rows[0].n, 5000);
    }
    /// a giver with a full pack banks its non-essentials before the withdraw (the withdraw did nothing for 30 min, audit F6); tools
    /// stay while anything else frees the slot
    #[test]
    fn full_pack_deposits_non_essentials_first() {
        let mut h = hand(vec![("steel_bar", 5000)]);
        let mut w = at_bank_world(); w.bank_seen = true; w.bank.slots = vec![Some((2353, 9000))];
        // 26 logs, a bronze pickaxe (1265, a tool), a tinderbox (590, a keeper)
        w.inv.slots = (0..26).map(|_| Some((1511u16, 1))).chain([Some((1265, 1)), Some((590, 1))]).collect();
        assert_eq!(w.free_slots(), 0);
        match step(&mut h, &w, Instant::now(), false) {
            Do::Bank(ops) => assert_eq!(ops, vec![BankOp::DepositAll(1511), BankOp::Withdraw { obj: 2353, got: 2354, noted: true, min: 0 }]),
            d => panic!("{d:?}"),
        }
        // only tools held: they go too (else the withdraw never lands)
        let mut h = hand(vec![("steel_bar", 5000)]);
        w.inv.slots = (0..28).map(|i| Some((if i % 2 == 0 { 1265u16 } else { 590 }, 1))).collect();
        match step(&mut h, &w, Instant::now(), false) { Do::Bank(ops) => assert_eq!(ops[0], BankOp::DepositAll(590)), d => panic!("{d:?}") }
        // a free slot, or the note stack already held: nothing deposited
        w.inv.slots = (0..27).map(|_| Some((1511u16, 1))).chain([None]).collect();
        assert!(make_room(&w, &hand(vec![("steel_bar", 5000)]).rows).is_empty());
        w.inv.slots = (0..27).map(|_| Some((1511u16, 1))).chain([Some((2354, 3))]).collect();
        assert!(make_room(&w, &hand(vec![("steel_bar", 5000)]).rows).is_empty(), "the note stack grows in its slot");
        // loose bars count as freed: their deposit makes the room
        w.inv.slots = (0..27).map(|_| Some((1511u16, 1))).chain([Some((2353, 1))]).collect();
        assert!(make_room(&w, &hand(vec![("steel_bar", 5000)]).rows).is_empty());
    }
    #[test]
    fn short_stock_delivers_what_exists_and_empty_ends() {
        let mut h = hand(vec![("steel_bar", 5000)]);
        let mut w = at_bank_world(); w.bank_seen = true; w.bank.slots = vec![Some((2353, 40))];
        step(&mut h, &w, Instant::now(), false); assert_eq!(h.rows[0].n, 40);
        let mut h = hand(vec![("steel_bar", 5000)]); w.bank.slots = vec![];
        assert!(matches!(step(&mut h, &w, Instant::now(), false), Do::Done(_)));
    }
    #[test]
    fn held_goes_to_trade_then_pm_then_request() {
        let mut h = hand(vec![("bodyrune", 700), ("big_bones", 20)]);
        let mut w = at_bank_world(); w.bank_seen = true; w.inv.slots = vec![Some((559, 900)), Some((533, 20))];
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Wait); assert_eq!(h.phase, Phase::Trade);
        w.me.pos = Some((STAND.0, STAND.1, 0));
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Pm("for slayer".into()));
        w.others.names.insert(5, norm_name(ACCOUNT)); w.others.order = vec![5];
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Request(5));
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Wait, "one ask per 4 s");
    }
    #[test]
    fn offers_exact_counts_then_accepts() {
        let mut h = hand(vec![("bodyrune", 700)]);
        let mut w = at_bank_world(); w.bank_seen = true; w.inv.slots = vec![Some((559, 900))];
        step(&mut h, &w, Instant::now(), false); w.me.pos = Some((STAND.0, STAND.1, 0));
        w.main_if = Some(IF_TRADEMAIN); w.texts.insert(crate::desk::COM_TRADE_OTHERPLAYER, "Trading With: Architect".into());
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::OfferX(0, 559));
        w.count_dialog_seq = 1; h.offered = None;
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Count(700));
        w.trade_mine.slots = vec![Some((559, 700))]; h.offered = None;
        assert_eq!(step(&mut h, &w, Instant::now(), false), Do::Accept(COM_TRADEMAIN_ACCEPT));
    }
    #[test]
    fn done_only_after_a_window_with_the_architect() {
        let mut h = hand(vec![("bodyrune", 700)]);
        let mut w = at_bank_world(); w.bank_seen = true; w.inv.slots = vec![Some((559, 900))];
        step(&mut h, &w, Instant::now(), false); w.me.pos = Some((STAND.0, STAND.1, 0));
        w.inv.slots = vec![Some((559, 200))];
        let later = Instant::now();
        assert_ne!(matches!(step(&mut h, &w, later, false), Do::Done(_)), true, "no window seen: not a delivery");
        h.last_partner = Some("Architect".into());
        assert!(matches!(step(&mut h, &w, later, false), Do::Done(_)));
    }
}
