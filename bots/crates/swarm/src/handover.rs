//! Cross-pod hand-overs (BACKLOG 9/10, 2026-11-26): one account gives `n` of an item to an account that another rcarmy
//! process runs (a Steel in `swarm` gives a nature talisman to crafter 2 in `swarm-rc`). The desk engine (desk.rs) and
//! the PM meet (chatmarket.rs) keep their queues in one process's `Shared`, so neither can trade across pods. This one
//! needs nothing shared: the same control entry goes into both pods' control files, and each side acts alone on what its
//! own World shows.
//!
//!   `"handover": [{"from": "Gus Steel", "to": "Quartz", "obj": 1462, "n": 1, "bank": "edgeville"}]`
//!
//! - **Giver** (`from`, in its pod): at a safe moment it travels to the bank, withdraws `n`, and once `to` is in view
//!   (PLAYER_INFO names, `w.others`) requests the trade every 4 s with nothing open, offers exactly `n`, and accepts.
//! - **Receiver** (`to`): travels to the bank and waits. It answers the giver's request once (one op per side: a second op
//!   after the window opened closes it), accepts when the giver's offer shows the load and ours is empty.
//! - `"noted": true` moves a bank stack as notes (food, BACKLOG 12: the food desk's lobsters to crafter 2's line). Banks
//!   hold items unnoted (a deposited note is un-noted), so the giver counts the stack as bank + pack (both forms), withdraws
//!   it as notes and offers `n` notes; the receiver counts the notes landing (`Entry::give`).
//! - `"tag": "r2"` is part of the key: the same giver, receiver, item and n run again under a new tag (a repeating route, the
//!   woodcutters' arrow shafts to a fletching Steel: stackable, so no `noted`).
//! - Done when the giver's pack + bank fell by `n` (giver) or our pack rose by `n` (receiver). A finished entry is kept in
//!   `.tui/handover.json` (the volume survives deploys), so a re-read control file never runs it twice. A side with
//!   nothing to give (pack + bank < n) ends at once. MAX_TIME without a trade: abandoned, retried after RETRY.
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use rs_proto::chat::norm_name;

use crate::exec::{Action, BankOp, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::world::{Region, World};

#[derive(Debug, Clone, PartialEq)]
pub struct Entry { pub from: String, pub to: String, pub obj: u16, pub n: u32, pub bank: usize, pub noted: bool, pub tag: String }
impl Entry {
    pub fn key(&self) -> String { format!("{}>{}:{}:{}{}{}", self.from, self.to, self.obj, self.n, if self.noted { ":noted" } else { "" }, if self.tag.is_empty() { String::new() } else { format!("#{}", self.tag) }) }
    /// the obj that changes hands: the note (obj + 1, the cert of every food in survive::FOOD) of a noted entry
    pub fn give(&self) -> u16 { if self.noted { self.obj + 1 } else { self.obj } }
    /// the retry wait's key: the bank too (a planner that moves the meeting elsewhere starts it again at once). Not key(): the
    /// done set on disk is keyed without the bank.
    fn wait_key(&self) -> String { format!("{}@{}", self.key(), self.bank) }
}

/// a hand-over abandoned after this long without its trade
pub const MAX_TIME: Duration = Duration::from_secs(20 * 60);
/// an abandoned entry starts again after this
pub const RETRY: Duration = Duration::from_secs(10 * 60);
/// a side whose trip to the meeting bank web walking refuses (no safe path) waits this long: the path won't change by itself,
/// the planner's next bank (or coins for the boats) will. Ned Smith logged the same refusal 23,665 times (2026-11-28).
pub const REFUSED_RETRY: Duration = Duration::from_secs(60 * 60);
const DONE_PATH: &str = ".tui/handover.json";
/// every errand's outcome, one JSON line each, on the volume (survives deploys and the log's rotation): bots/tools/logistics.py reads it
const LOG_PATH: &str = ".tui/handover-log.jsonl";
const LOG_MAX: u64 = 2 * 1024 * 1024;

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static DONE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(|| {
    Mutex::new(std::fs::read_to_string(DONE_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
});
static ACTIVE: LazyLock<Mutex<HashMap<String, Hand>>> = LazyLock::new(Default::default);
static NOT_SAFE: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// wait_key → when the entry may start again
static ABANDONED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

/// parse the control key (bad rows are skipped); returns the entries
pub fn parse(v: &serde_json::Value) -> Vec<Entry> {
    v.as_array().map(|a| a.iter().filter_map(|e| Some(Entry {
        from: e["from"].as_str()?.to_string(), to: e["to"].as_str()?.to_string(),
        obj: e["obj"].as_u64()? as u16, n: e["n"].as_u64().unwrap_or(1) as u32,
        bank: crate::chatmarket::bank_index(e["bank"].as_str().unwrap_or("edgeville"))?,
        noted: e["noted"].as_bool().unwrap_or(false),
        tag: e["tag"].as_str().unwrap_or("").to_string(),
    })).collect()).unwrap_or_default()
}
/// Control `"food_auto"`: template entries, one per line member that wants what the template gives, so a Feeder drafted
/// later is fed (and paid its fare) without hand-written entries (BACKLOG 9 follow-up, 2026-11-27). One object or a list:
///
///   `"food_auto": [{"from": "Ada Chandl", "obj": 379, "n": 100, "bank": "falador west", "noted": true, "peers": ["swarm-rc-status:9300"]},
///                  {"want": "fare", "from": "Ula Pumice", "obj": 995, "n": 600, "bank": "falador west"}]`
///
/// The same value goes into both pods' control files. Who wants what is the receivers' pod's word: its status's
/// `split.<want>_want` (`want` "food", the default: crafter2::food_want, online line members under FOOD_LOW; "fare":
/// crafter2::fare_want, under one round trip's coins; nature line only). That pod reads it locally (`want_local`); the
/// giver's pod fetches it from `peers` (`want_remote`, rcarmy's poll; any template's peers serve all). An auto entry's key
/// is the hand-written one's (`from>to:obj:n:noted`), so a member served by hand is never served twice.
#[derive(Debug, Clone, PartialEq)]
pub struct Auto { pub want: String, pub from: String, pub obj: u16, pub n: u32, pub bank: usize, pub noted: bool, pub peers: Vec<String> }
/// the wants a template can name (status `split.<want>_want`)
pub const WANTS: [&str; 2] = ["food", "fare"];
impl Auto {
    pub fn entry(&self, to: &str) -> Entry { Entry { from: self.from.clone(), to: to.to_string(), obj: self.obj, n: self.n, bank: self.bank, noted: self.noted, tag: String::new() } }
    fn made(&self, e: &Entry) -> bool { e.from == self.from && e.obj == self.obj && e.n == self.n && e.bank == self.bank && e.noted == self.noted }
}
static AUTO: Mutex<Vec<Auto>> = Mutex::new(Vec::new());
type Wants = std::collections::BTreeMap<String, Vec<String>>;
static WANT_LOCAL: LazyLock<Mutex<Wants>> = LazyLock::new(Default::default);
static WANT_REMOTE: LazyLock<Mutex<Wants>> = LazyLock::new(Default::default);
/// one template object or a list of them (bad ones skipped)
pub fn parse_autos(v: &serde_json::Value) -> Vec<Auto> {
    match v.as_array() { Some(a) => a.iter().filter_map(parse_auto).collect(), None => parse_auto(v).into_iter().collect() }
}
pub fn parse_auto(v: &serde_json::Value) -> Option<Auto> {
    let want = v["want"].as_str().unwrap_or("food").to_string();
    if !WANTS.contains(&want.as_str()) { return None; }
    Some(Auto {
        want,
        from: v["from"].as_str()?.to_string(), obj: v["obj"].as_u64()? as u16, n: v["n"].as_u64().unwrap_or(1) as u32,
        bank: crate::chatmarket::bank_index(v["bank"].as_str().unwrap_or("edgeville"))?, noted: v["noted"].as_bool().unwrap_or(false),
        peers: v["peers"].as_array().map(|a| a.iter().filter_map(|p| p.as_str().map(String::from)).collect()).unwrap_or_default(),
    })
}
pub fn set_control(v: &serde_json::Value, auto: &serde_json::Value) { *ENTRIES.lock() = parse(v); *AUTO.lock() = parse_autos(auto); }
/// the `deliver` entries with a `to` (deliver::to_handovers: the steward planner's consolidation), replaced every control poll
static DELIVERS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
pub fn set_deliveries(v: Vec<Entry>) { *DELIVERS.lock() = v; }
/// this pod's own line members that want `want` (every status tick)
pub fn want_local(want: &str, names: Vec<String>) { WANT_LOCAL.lock().insert(want.to_string(), names); }
/// the peers' `split.<want>_want` (rcarmy's poll; a failed poll keeps the last answer)
pub fn want_remote(want: &str, names: Vec<String>) { WANT_REMOTE.lock().insert(want.to_string(), names); }
/// where the templates read the wanted names from ("host:port", GET /status), every template's
pub fn peers() -> Vec<String> {
    let mut p: Vec<String> = vec![];
    for a in AUTO.lock().iter() { for x in &a.peers { if !p.contains(x) { p.push(x.clone()); } } }
    p
}
/// the hand-written entries, then per template one auto entry per wanted name (local first) that no other entry covers
fn entries() -> Vec<Entry> {
    let mut v = ENTRIES.lock().clone();
    for e in DELIVERS.lock().iter() { if !v.iter().any(|x| x.key() == e.key()) { v.push(e.clone()); } }
    let autos = AUTO.lock().clone();
    if autos.is_empty() { return v; }
    let (l, r) = (WANT_LOCAL.lock().clone(), WANT_REMOTE.lock().clone());
    for a in &autos {
        for n in l.get(&a.want).into_iter().flatten().chain(r.get(&a.want).into_iter().flatten()) {
            let e = a.entry(n);
            if !v.iter().any(|x| x.key() == e.key()) { v.push(e); }
        }
    }
    v
}
/// an errand from a current template: it runs to done or abandoned, whatever the wanted list does meanwhile (a member
/// that ate up to FOOD_LOW, or one poll that missed it, must not cancel a trade in progress)
fn from_auto(e: &Entry) -> bool { AUTO.lock().iter().any(|a| a.made(e)) }

/// One outcome line: `ev` is start | done | dropped_done (the other side finished it: a success) | dropped_parked | cancelled |
/// abandoned | refused | lost | retired. `ok` marks the ones that count as delivered. `secs`: the errand's age. `first`: when the entry
/// first reached this pod's control file (epoch), the latency's start for entries with no steward-side time.
pub fn outcome_line(name: &str, e: &Entry, giver: bool, ev: &str, secs: u64, why: &str, now_epoch: u64) -> String {
    let ok = matches!(ev, "done" | "dropped_done") && !why.starts_with("nothing to give");
    serde_json::json!({"t": now_epoch, "who": name, "side": if giver { "giver" } else { "receiver" }, "ev": ev, "ok": ok, "key": e.key(), "tag": e.tag,
        "from": e.from, "to": e.to, "obj": e.obj, "n": e.n, "bank": crate::chatmarket::BANK_NAMES[e.bank], "secs": secs, "why": why.chars().take(160).collect::<String>()}).to_string()
}
fn log_outcome(name: &str, h: &Hand, ev: &str, why: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    append_log(&outcome_line(name, &h.e, h.giver, ev, h.since.elapsed().as_secs(), why, now));
}
/// one line onto the durable outcome log (deliver.rs writes its own lines here too)
pub fn append_log(line: &str) {
    use std::io::Write;
    if std::fs::metadata(LOG_PATH).is_ok_and(|m| m.len() > LOG_MAX) { let _ = std::fs::rename(LOG_PATH, format!("{LOG_PATH}.1")); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(LOG_PATH) { let _ = writeln!(f, "{line}"); }
}

fn done(key: &str) -> bool { DONE.lock().contains(key) }
fn mark_done(key: &str) {
    let mut d = DONE.lock();
    d.insert(key.to_string());
    if let Ok(t) = serde_json::to_string(&*d) { let _ = std::fs::write(DONE_PATH, t); }
}

/// the next entry this bot has a side in (not done, not inside its retry wait)
fn next_for(name: &str) -> Option<(Entry, bool)> {
    let ab = ABANDONED.lock();
    let now = Instant::now();
    entries().into_iter().filter(|e| !done(&e.key()) && ab.get(&e.wait_key()).is_none_or(|t| now >= *t))
        .find_map(|e| if e.from.eq_ignore_ascii_case(name) { Some((e, true)) } else if e.to.eq_ignore_ascii_case(name) { Some((e, false)) } else { None })
}

/// the receiver's other pending entry whose giver is the window's partner (not the active entry's own giver)
fn other_entry_in_window(name: &str, cur: &Entry, partner: Option<&str>) -> Option<Entry> {
    let p = norm_name(partner?);
    if norm_name(&cur.from) == p { return None; }
    let ab = ABANDONED.lock();
    let now = Instant::now();
    entries().into_iter().find(|e| e.to.eq_ignore_ascii_case(name) && norm_name(&e.from) == p && !done(&e.key()) && ab.get(&e.wait_key()).is_none_or(|t| now >= *t))
}

/// a hand-over is waiting for this bot (the role leaves an altar for it: tick starts only on the surface)
pub fn pending(name: &str) -> bool { next_for(name).is_some() }
/// on a hand-over errand: the bot's own plan, fights and role desks wait
pub fn busy(name: &str) -> bool { ACTIVE.lock().contains_key(name) }

#[derive(Debug, Clone)]
pub struct Hand {
    pub e: Entry,
    pub giver: bool,
    pub since: Instant,
    /// giver: pack + bank once the load is out (the trade takes `n` off it); receiver: the pack when we started
    pub base: Option<u32>,
    pub requested: Option<Instant>,
    /// the request we answered (receiver): its message index, so each is answered once
    pub answered: Option<u64>,
    pub seen: Option<Instant>,
    pub acc: Option<Instant>,
    pub conf: Option<Instant>,
    pub offered: Option<Instant>,
    /// offer-X sent: (the count-dialog counter then, the count to answer)
    pub x: Option<(u64, u32)>,
    /// whom the last trade window was with
    pub last_partner: Option<String>,
    /// why the last think waited (logged every WHY_EVERY)
    pub why: &'static str,
    pub dumped: Option<Instant>,
    pub since_win: Option<Instant>,
    pub why_logged: Option<Instant>,
    /// the giver opened its bank in this errand: only then is "nothing to give" believed (Talc's resumed bank view read 0
    /// coins of its 200k and three coin hand-overs were marked done unrun, 2026-11-27)
    pub checked: bool,
}
const WHY_EVERY: Duration = Duration::from_secs(300);
/// a heard trade request is answered while it is this fresh (the giver repeats it every 4 s)
const REQ_FRESH: Duration = Duration::from_secs(6);
impl Hand { pub fn new(e: Entry, giver: bool, now: Instant) -> Self { Hand { e, giver, since: now, base: None, requested: None, answered: None, seen: None, acc: None, conf: None, offered: None, x: None, last_partner: None, why: "", dumped: None, since_win: None, why_logged: None, checked: false } } }

/// what one think does
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    Travel(i32, i32),
    Bank(Vec<BankOp>),
    Request(u16),
    /// offer-all
    Offer(usize),
    OfferOne(usize),
    /// offer-X (the count dialog follows)
    OfferX(usize),
    Count(u32),
    Accept(u16),
    Wait,
    Done(String),
    /// the load left us, but not in a trade with the receiver
    Lost(String),
    Abandon(String),
    /// web walking refuses our trip to the meeting bank: end the errand now, once, for REFUSED_RETRY
    Refused(String),
}

/// A Travel whose trip web walking has already refused (`failed`: its Lookup::Failed text) becomes Refused, pure. The first
/// try of a trip not rendered yet still travels: its one failure is cached, and the next think ends the errand here.
pub fn refuse(d: Do, failed: Option<String>) -> Do {
    match (d, failed) { (Do::Travel(..), Some(why)) => Do::Refused(why), (d, _) => d }
}

fn at_bank(w: &World, b: (u16, i32, i32)) -> bool { w.pos().is_some_and(|p| p.2 == 0) && w.dist(b.1, b.2) <= 4 }
/// the pid of a player in view by name (names outlive the view and a relog changes the pid: only pids listed now)
fn pid_of(w: &World, who: &str) -> Option<u16> {
    let n = norm_name(who);
    w.others.names.iter().find(|(p, v)| **v == n && (w.others.order.is_empty() || w.others.order.contains(p))).map(|(p, _)| *p)
}
fn total(w: &World, obj: u16) -> Option<u32> { w.bank_seen.then(|| w.bank.count(obj) + w.inv.count(obj)) }
/// a giver's whole stock of an entry: bank + pack, and for a noted entry the notes in the pack too (the bank holds them unnoted)
fn stock(w: &World, e: &Entry) -> Option<u32> { total(w, e.obj).map(|t| t + if e.noted { w.inv.count(e.give()) } else { 0 }) }

/// the item kind filling the most pack slots, other than `keep`
fn bulkiest(w: &World, keep: u16) -> Option<u16> {
    let mut n: HashMap<u16, usize> = HashMap::new();
    for (o, _) in w.inv.slots.iter().flatten() { if *o != keep { *n.entry(*o).or_default() += 1; } }
    n.into_iter().max_by_key(|(o, k)| (*k, *o)).map(|(o, _)| o)
}

/// One step of either side, pure: `reqs` are the trade requests heard this think (names).
pub fn step(h: &mut Hand, w: &World, now: Instant, reqs: &[String], busy_exec: bool) -> Do {
    let (obj, n) = (h.e.give(), h.e.n);
    let b = crate::chatmarket::bank_booth(h.e.bank);
    let trading = crate::army::in_trade(w);
    if trading { h.seen = Some(now); }
    if trading { if let Some(p) = crate::desk::window_partner(w) { h.last_partner = Some(p); } }
    let partner = if h.giver { &h.e.to } else { &h.e.from };
    // finished?
    if !trading && h.seen.is_none_or(|t| now.duration_since(t) > Duration::from_millis(1200)) {
        if h.giver {
            if let Some(base) = h.base { let t = stock(w, &h.e).unwrap_or(w.inv.count(obj)); if t + n <= base {
                // only a trade with the receiver counts (Gus Steel's second talisman ended with Fen Steel and read as given, 2026-11-26)
                return match h.last_partner.as_deref() {
                    Some(p) if norm_name(p) == norm_name(partner) => Do::Done(format!("gave {n} to {partner} (pack + bank {base} → {t})")),
                    other => Do::Lost(format!("pack + bank {base} → {t}, last window with {}", other.unwrap_or("nobody"))),
                };
            } }
        } else if let Some(base) = h.base { if w.inv.count(obj) >= base + n { return Do::Done(format!("got {n} from {partner} (pack {base} → {})", w.inv.count(obj))); } }
    }
    if !trading && now.duration_since(h.since) > MAX_TIME { return Do::Abandon(format!("no trade with {partner} in {} min", MAX_TIME.as_secs() / 60)); }
    if !h.giver && h.base.is_none() { h.base = Some(w.inv.count(obj)); }
    // a window with anyone else (a desk of the bot's own job): never ours to offer into (Gus Steel offered his talisman
    // into the Buyer's supply trade, 2026-11-26)
    if trading && crate::desk::window_partner(w).is_some_and(|p| norm_name(&p) != norm_name(partner)) { return Do::Wait; }
    match w.main_if {
        Some(IF_TRADEMAIN) => {
            if h.giver && w.trade_mine.count(obj) < n {
                // offer-X's count dialog is up: answer it with what's still to offer
                if let Some((seq, k)) = h.x { if w.count_dialog_seq > seq { h.x = None; h.offered = Some(now); return Do::Count(k); } return Do::Wait; }
                if h.offered.is_some_and(|t| now.duration_since(t) < Duration::from_millis(900)) { return Do::Wait; }
                let need = n - w.trade_mine.count(obj);
                let Some(slot) = w.inv.first_slot(obj) else { return Do::Wait };
                h.offered = Some(now);
                // exactly the load: all when that's what we hold, one, or offer-X (a stack bigger than the load)
                return if need >= w.inv.count(obj) { Do::Offer(slot) } else if need == 1 { Do::OfferOne(slot) } else { h.x = Some((w.count_dialog_seq, need)); Do::OfferX(slot) };
            }
            let ready = if h.giver { w.trade_mine.count(obj) >= n } else { w.trade_other.count(obj) >= n && w.trade_mine.used() == 0 };
            if ready && h.acc.is_none_or(|t| now.duration_since(t) > Duration::from_secs(3)) { h.acc = Some(now); h.conf = None; return Do::Accept(COM_TRADEMAIN_ACCEPT); }
            return Do::Wait;
        }
        Some(IF_TRADECONFIRM) => {
            if h.conf.is_none_or(|t| now.duration_since(t) > Duration::from_secs(3)) { h.conf = Some(now); return Do::Accept(COM_TRADECONFIRM_ACCEPT); }
            return Do::Wait;
        }
        _ => { h.acc = None; h.conf = None; }
    }
    if busy_exec { h.why = "exec busy"; return Do::Wait; }
    if !at_bank(w, b) { return Do::Travel(b.1, b.2); }
    // the window gap: no op within 1.5 s of a window
    let gap = h.seen.is_some_and(|t| now.duration_since(t) < Duration::from_millis(1500));
    if h.giver {
        // the load went into a trade: the done check above closes it once the inventory settles
        if h.base.is_some() && w.inv.count(obj) < n {
            // still ours (pack + bank unchanged): something else banked it, withdraw again
            if w.bank_seen && stock(w, &h.e) == h.base { h.base = None; } else { h.why = "the load is in a trade"; return Do::Wait; }
        }
        if h.base.is_some() && w.inv.count(obj) < n { return Do::Wait; }
        if w.inv.count(obj) < n {
            if h.checked && stock(w, &h.e).is_some_and(|t| t < n) { return Do::Done(format!("nothing to give: pack + bank hold {} < {n}", stock(w, &h.e).unwrap_or(0))); }
            // a full pack takes nothing: the kind filling the most slots goes in first (Quartz came with 25 essence)
            if w.free_slots() == 0 && !w.has(obj) { if let Some(o) = bulkiest(w, obj) { return Do::Bank(vec![BankOp::DepositAll(o)]); } }
            // notes: the whole stack comes out as notes (a noted withdraw ends once any note is held, so a short stack of
            // notes goes back in first, and loose ones too: they'd be offered as the wrong obj)
            if h.e.noted {
                let mut ops = vec![];
                if w.has(obj) { ops.push(BankOp::DepositAll(obj)); }
                if w.has(h.e.obj) { ops.push(BankOp::DepositAll(h.e.obj)); }
                ops.push(BankOp::Withdraw { obj: h.e.obj, got: obj, noted: true, min: n });
                h.checked = true;
                return Do::Bank(ops);
            }
            // a big stack (coins): the whole stack in one click (WithdrawN takes ten a tick: 100 ticks per 1000); offer-X gives n
            h.checked = true;
            // (min 1: a stale view must not skip the withdraw that refreshes it)
            if n >= 100 { return Do::Bank(vec![BankOp::Withdraw { obj, got: obj, noted: false, min: 1 }]); }
            return Do::Bank(vec![BankOp::WithdrawN { obj, n }]); // n is the pack's target count, not a delta (a delta of 3 with 22 held ended at once: Bram Forger looped 15+ min, 2026-12-02)
        }
        if h.base.is_none() { h.base = Some(stock(w, &h.e).unwrap_or(w.inv.count(obj))); }
        let Some(pid) = pid_of(w, partner) else { h.why = "the receiver is not in view"; return Do::Wait };
        if w.chat.is_some() { h.why = "a chat box is open"; }
        if !gap && w.chat.is_none() && h.requested.is_none_or(|t| now.duration_since(t) > Duration::from_secs(4)) { h.requested = Some(now); return Do::Request(pid); }
        return Do::Wait;
    }
    // receiver: a free slot for a non-stacking item, then answer the giver's request once
    if w.free_slots() == 0 && !w.has(obj) { if let Some(o) = bulkiest(w, obj) { return Do::Bank(vec![BankOp::DepositAll(o)]); } }
    let np = norm_name(partner);
    if !gap && reqs.iter().any(|r| norm_name(r) == np) && h.requested.is_none_or(|t| now.duration_since(t) > Duration::from_millis(1200)) {
        if let Some(pid) = pid_of(w, partner) { h.requested = Some(now); return Do::Request(pid); }
    }
    // (never ask the giver ourselves: one giver serves its receivers in turn, and a dozen receivers asking a crafter-2
    // giver at once kept its bank visit from finishing, 2026-11-26)
    if pid_of(w, partner).is_none() { h.why = "the giver is not in view"; }
    Do::Wait
}

/// Every think, any job: start our next hand-over at a `safe` moment (no fight, no quest step, no trade), and run it.
/// true while one runs (the caller skips the bot's own plan and role loop).
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &std::sync::Arc<Mutex<crate::army::Shared>>, safe: bool) -> bool {
    let mut active = ACTIVE.lock();
    if !active.contains_key(name) {
        let Some((e, giver)) = next_for(name) else { return false };
        // a receiver the roster retired is offline: Ula Pumice waited 20 min at Falador for Sam Talc and tried again every 10 (2026-11-28)
        let gone = if giver { e.to.clone() } else { e.from.clone() };
        drop(active); // lock order: never Shared under a module static (bots/tools/lock-order.py)
        let retired = sh.lock().roster.iter().any(|m| m.retired && m.name.eq_ignore_ascii_case(&gone));
        if retired {
            ABANDONED.lock().insert(e.wait_key(), Instant::now() + REFUSED_RETRY);
            log_outcome(name, &Hand::new(e.clone(), giver, Instant::now()), "retired", &gone);
            sh.lock().event(format!("{name}: HANDOVER {} → {}: skipped ({gone} is retired); again in {} min", e.from, e.to, REFUSED_RETRY.as_secs() / 60));
            return false;
        }
        active = ACTIVE.lock();
        // a dungeon pen counts as ground we can walk out of (Eli Steel fought hill giants under Edgeville for 40 min with an
        // entry pending, 2026-12-11); altars, the mine and the event rooms have their own regions and still wait
        let ground = w.region() == Region::Surface || (w.region() == Region::Elsewhere && w.pos().is_some_and(|p| p.1 >= 6400 && p.2 == 0));
        if !safe || !ground || crate::army::in_trade(w) {
            let mut n = NOT_SAFE.lock();
            if n.get(name).is_none_or(|t| t.elapsed() > WHY_EVERY) {
                n.insert(name.to_string(), Instant::now()); drop(n); drop(active);
                sh.lock().event(format!("{name}: HANDOVER {} → {} pending: not now (safe {safe}, region {:?}, trading {})", e.from, e.to, w.region(), crate::army::in_trade(w)));
            }
            return false;
        }
        let line = format!("HANDOVER {} → {} {} x{} at {}: {} starts", e.from, e.to, e.obj, e.n, crate::chatmarket::BANK_NAMES[e.bank], if giver { "giver" } else { "receiver" });
        let hand = Hand::new(e, giver, Instant::now());
        log_outcome(name, &hand, "start", "");
        active.insert(name.to_string(), hand);
        drop(active);
        exec.set(vec![]);
        sh.lock().event(format!("{name}: {line}"));
        active = ACTIVE.lock();
    }
    // the other side (this process runs both) finished the entry: a giver with nothing to give marks it done and the receiver
    // waited out MAX_TIME for it (Tuff 5 min after Gwen Miller's "nothing to give", 2026-11-30)
    if active.get(name).is_some_and(|h| done(&h.e.key()) && !crate::army::in_trade(w)) {
        let h = active.remove(name).unwrap(); drop(active);
        log_outcome(name, &h, "dropped_done", "");
        exec.set(vec![]);
        sh.lock().event(format!("{name}: HANDOVER {} → {} {} x{}: dropped (the other side finished it)", h.e.from, h.e.to, h.e.obj, h.e.n));
        return false;
    }
    // the entry left the control file (or changed, a new bank): drop the errand
    if active.get(name).is_some_and(|h| !from_auto(&h.e) && !entries().contains(&h.e)) {
        let h = active.remove(name).unwrap(); drop(active);
        log_outcome(name, &h, "cancelled", "");
        exec.set(vec![]);
        sh.lock().event(format!("{name}: HANDOVER {} → {} {} x{}: cancelled (no longer in the control file as it was)", h.e.from, h.e.to, h.e.obj, h.e.n));
        return false;
    }
    // the other side was refused (no way to the bank) and parked the entry: a giver waiting for it would hold the bot's plan
    // and desk for MAX_TIME, then again every RETRY (Ned Smith, the pantry owner, went silent for Cooks 2026-11-30)
    if active.get(name).is_some_and(|h| ABANDONED.lock().get(&h.e.wait_key()).is_some_and(|t| Instant::now() < *t)) {
        let h = active.remove(name).unwrap(); drop(active);
        log_outcome(name, &h, "dropped_parked", "");
        exec.set(vec![]);
        sh.lock().event(format!("{name}: HANDOVER {} → {} {} x{}: dropped (the other side parked it: refused or abandoned)", h.e.from, h.e.to, h.e.obj, h.e.n));
        return false;
    }
    let Some(h) = active.get_mut(name) else { return false };
    // a receiver with several givers: a window opened by another giver of ours is that entry's trade, not a stranger's (Ora Steel's chaos
    // window blocked Ivo Steel's law talisman for 15 min: step waited for Ivo, the 20 s watchdog closed it, repeat; 2026-12-03)
    if !h.giver && crate::army::in_trade(w) {
        if let Some(e2) = other_entry_in_window(name, &h.e, crate::desk::window_partner(w).as_deref()) { *h = Hand::new(e2, false, Instant::now()); }
    }
    // the requests come from `w.trade_reqs`, which no job's think drains (the receivers lost them twice to a messages.clear: 74b652e4,
    // 7253ba90); a request is answered once (`answered`) and only while fresh (the giver asks every 4 s)
    let heard = w.trade_reqs_since(h.answered, REQ_FRESH);
    let reqs: Vec<String> = heard.iter().map(|(_, n)| n.clone()).collect();
    let busy_exec = exec.busy() && !exec.traveling() || exec.traveling() && !at_bank(w, crate::chatmarket::bank_booth(h.e.bank));
    let d = step(h, w, Instant::now(), &reqs, busy_exec);
    if !h.giver && matches!(d, Do::Request(_)) { h.answered = heard.iter().map(|(s, _)| *s).max().or(h.answered); }
    // (fleet::ww takes only the webwalk service's own locks, never Shared)
    let d = match d { Do::Travel(x, z) if !exec.traveling() => refuse(d, crate::fleet::refused(w, &crate::webwalk::render::Goal::near(0, x, z, 3))), d => d };
    let tag = format!("HANDOVER {} → {} {} x{}", h.e.from, h.e.to, h.e.obj, h.e.n);
    let mut waiting: Option<String> = None;
    // one line a few seconds into any window of ours: what the step decided and what it saw (the giver never offered, 2026-12-03)
    if crate::army::in_trade(w) && h.since_win.is_none_or(|t| t.elapsed() > Duration::from_secs(8)) {
        h.since_win = Some(Instant::now());
        waiting = Some(format!("{name}: {tag}: IN WINDOW {} main_if {:?} decided {:?} mine {} other {} pack {} slot {:?} x {:?} offered {:?}ms window {:?}", if h.giver { "giver" } else { "receiver" }, w.main_if, d,
            w.trade_mine.count(h.e.give()), w.trade_other.count(h.e.give()), w.inv.count(h.e.give()), w.inv.first_slot(h.e.give()), h.x, h.offered.map(|t| t.elapsed().as_millis()), crate::desk::window_partner(w)));
    }
    // one state line a minute whatever the step says: a stall with no `why` was silent for 15 min (Pip Steel → Fen Weaver, 2026-12-02)
    if h.dumped.is_none_or(|t| t.elapsed() > WHY_EVERY) {
        h.dumped = Some(Instant::now());
        let partner = if h.giver { &h.e.to } else { &h.e.from };
        waiting = Some(format!("{name}: {tag}: state {} step {} pack {} base {:?} checked {} stock {:?} partner pid {:?} reqs {:?} requested {:?}s ago busy {} traveling {} trading {} main_if {:?} window {:?} named {:?} at {:?} bank {} age {}s",
            if h.giver { "giver" } else { "receiver" }, match &d { Do::Wait => "wait", Do::Travel(..) => "travel", Do::Bank(_) => "bank", Do::Request(_) => "request", Do::Offer(_) | Do::OfferOne(_) | Do::OfferX(_) | Do::Count(_) => "offer", Do::Accept(_) => "accept", _ => "end" },
            w.inv.count(h.e.give()), h.base, h.checked, stock(w, &h.e), pid_of(w, partner), reqs, h.requested.map(|t| t.elapsed().as_secs()), exec.busy(), exec.traveling(), crate::army::in_trade(w), w.main_if, crate::desk::window_partner(w),
            w.others.names.iter().filter(|(_, v)| **v == norm_name(partner)).map(|(p, _)| (*p, w.others.order.contains(p))).collect::<Vec<_>>(),
            w.pos(), at_bank(w, crate::chatmarket::bank_booth(h.e.bank)), h.since.elapsed().as_secs()));
    }
    match d {
        Do::Travel(x, z) => { if !exec.traveling() { exec.set(vec![Action::Travel(crate::webwalk::render::Goal::near(0, x, z, 3))]); } }
        Do::Bank(ops) => { let b = crate::chatmarket::bank_booth(h.e.bank); exec.set(vec![Action::BankOps { booth: b, ops, timeout: 30 }]); }
        Do::Request(pid) => { if exec.traveling() { exec.set(vec![]); } out.op_player_trade(pid); }
        Do::Offer(slot) => out.trade_offer_all(h.e.give(), slot),
        Do::OfferOne(slot) => out.inv_button(1, h.e.give(), slot, COM_TRADESIDE_INV),
        Do::OfferX(slot) => out.inv_button(5, h.e.give(), slot, COM_TRADESIDE_INV),
        Do::Count(k) => out.resume_count(k as i32),
        Do::Accept(com) => out.if_button(com),
        Do::Wait => {
            if !h.why.is_empty() && h.why_logged.is_none_or(|t| t.elapsed() > WHY_EVERY) {
                h.why_logged = Some(Instant::now());
                waiting = Some(format!("{name}: {tag}: waiting ({}; pack {} {}, at the bank {}{})", h.why, w.inv.count(h.e.give()), h.e.give(), at_bank(w, crate::chatmarket::bank_booth(h.e.bank)),
                    if h.why.contains("not in view") { format!("; at {:?}, want '{}', names {} order {} desynced {}, seen {:?}", w.pos(), norm_name(if h.giver { &h.e.to } else { &h.e.from }), w.others.names.len(), w.others.order.len(), w.others.desynced, w.others.names.iter().take(12).map(|(p, n)| format!("{p}={n}{}", if w.others.order.contains(p) { "" } else { "(gone)" })).collect::<Vec<_>>()) } else { String::new() }));
            }
            h.why = "";
        }
        Do::Done(why) => {
            let key = h.e.key();
            let (giver, obj, b) = (h.giver, h.e.give(), crate::chatmarket::bank_booth(h.e.bank));
            let hd = active.remove(name); drop(active);
            if let Some(hd) = &hd { log_outcome(name, hd, "done", &why); }
            mark_done(&key);
            // the giver looked in its bank: the status shows it now (a stale stock made the steward re-issue what was not there)
            if giver { crate::toll::publish_bank(name, w, sh); }
            // what's left of a stack goes back after our last errand (bank non-essentials)
            if giver && w.has(obj) && at_bank(w, b) && next_for(name).is_none() { exec.set(vec![Action::BankOps { booth: b, ops: vec![BankOp::DepositAll(obj)], timeout: 30 }]); }
            sh.lock().event(format!("{name}: {tag}: done, {why}"));
            return false;
        }
        Do::Lost(why) => {
            let key = h.e.wait_key();
            let hd = active.remove(name); drop(active);
            if let Some(hd) = &hd { log_outcome(name, hd, "lost", &why); }
            ABANDONED.lock().insert(key, Instant::now() + RETRY);
            sh.lock().event(format!("{name}: {tag}: LOST, not given to the receiver ({why}); not marked done"));
            return false;
        }
        Do::Abandon(why) => {
            let key = h.e.wait_key();
            let hd = active.remove(name); drop(active);
            if let Some(hd) = &hd { log_outcome(name, hd, "abandoned", &why); }
            ABANDONED.lock().insert(key, Instant::now() + RETRY);
            exec.set(vec![]);
            sh.lock().event(format!("{name}: {tag}: abandoned ({why}); again in {} min", RETRY.as_secs() / 60));
            return false;
        }
        Do::Refused(why) => {
            let (key, bank) = (h.e.wait_key(), crate::chatmarket::BANK_NAMES[h.e.bank]);
            let hd = active.remove(name); drop(active);
            if let Some(hd) = &hd { log_outcome(name, hd, "refused", &why); }
            ABANDONED.lock().insert(key, Instant::now() + REFUSED_RETRY);
            exec.set(vec![]);
            sh.lock().event(format!("{name}: {tag}: REFUSED, no way to the {bank} bank ({why}); again in {} min or when the bank changes", REFUSED_RETRY.as_secs() / 60));
            return false;
        }
    }
    drop(active);
    if let Some(l) = waiting { sh.lock().event(l); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry() -> Entry { Entry { from: "Gus Steel".into(), to: "Quartz".into(), obj: NATURE_TALISMAN, n: 1, bank: 3, noted: false, tag: String::new() } }
    fn world(at_bank: bool) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        let b = crate::chatmarket::bank_booth(3);
        w.me.pos = Some(if at_bank { (b.1 - 1, b.2, 0) } else { (3090, 3750, 0) });
        w
    }

    /// a trip web walking refused ends the errand once (Ned Smith's 23,665 "no safe path" retries, 2026-11-28); anything else,
    /// and a trip not refused (yet), runs as it was
    #[test]
    fn a_refused_trip_ends_the_errand() {
        let mut h = Hand::new(entry(), true, Instant::now());
        let d = step(&mut h, &world(false), Instant::now(), &[], false);
        assert_eq!(d, Do::Travel(crate::chatmarket::bank_booth(3).1, crate::chatmarket::bank_booth(3).2));
        assert_eq!(refuse(d.clone(), Some("no safe path to 0,3095,3489~3".into())), Do::Refused("no safe path to 0,3095,3489~3".into()));
        assert_eq!(refuse(d.clone(), None), d, "rendering or ready: travel");
        assert_eq!(refuse(Do::Wait, Some("x".into())), Do::Wait, "only a trip is refused");
        // the retry wait knows the bank: a new meeting bank from the planner starts at once
        let mut moved = entry(); moved.bank = 6;
        assert_eq!(moved.key(), entry().key(), "the done set is keyed without the bank");
        assert_ne!(moved.wait_key(), entry().wait_key());
    }

    #[test]
    fn parses_the_control_key() {
        let v = serde_json::json!([{"from": "Gus Steel", "to": "Quartz", "obj": 1462, "n": 1, "bank": "edgeville"}, {"from": "x"}, {"from": "a", "to": "b", "obj": 1, "bank": "nowhere"}]);
        assert_eq!(parse(&v), vec![entry()]);
        assert_eq!(entry().key(), "Gus Steel>Quartz:1462:1");
    }

    /// a repeating route (woodcutter shafts to a fletching Steel): a new tag is a new key, so it runs again
    #[test]
    fn a_tag_makes_a_repeat_a_new_key() {
        let v = serde_json::json!([{"from": "Ann Hewer", "to": "Gus Steel", "obj": 52, "n": 20000, "bank": "varrock west", "tag": "r2"}]);
        let e = &parse(&v)[0];
        assert_eq!((e.obj, e.give(), e.tag.as_str()), (52, 52, "r2"));
        assert_eq!(e.key(), "Ann Hewer>Gus Steel:52:20000#r2");
        assert_ne!(e.key(), Entry { tag: String::new(), ..e.clone() }.key());
    }

    /// food_auto: one entry per wanted name (this pod's first, then the peers'), with the hand-written key, never twice;
    /// an errand from the template survives its name leaving the wanted list
    #[test]
    fn food_auto_feeds_wanted_members() {
        let v = serde_json::json!([{"from": "Ada Chandl", "to": "Rhea", "obj": 379, "n": 100, "bank": "falador west", "noted": true}]);
        let a = serde_json::json!({"from": "Ada Chandl", "obj": 379, "n": 100, "bank": "falador west", "noted": true, "peers": ["swarm-rc-status:9300"]});
        set_control(&v, &a);
        assert_eq!(peers(), vec!["swarm-rc-status:9300".to_string()]);
        want_local("food", vec!["Ora Grit".into(), "Rhea".into()]); want_remote("food", vec!["Wyn Marble".into(), "Ora Grit".into()]);
        let keys: Vec<String> = entries().iter().map(|e| e.key()).collect();
        assert_eq!(keys, vec!["Ada Chandl>Rhea:379:100:noted", "Ada Chandl>Ora Grit:379:100:noted", "Ada Chandl>Wyn Marble:379:100:noted"]);
        assert_eq!(next_for("Wyn Marble").map(|(e, g)| (e.to, g)), Some(("Wyn Marble".into(), false)));
        let e = parse_auto(&a).unwrap().entry("Ora Grit");
        want_local("food", vec![]); want_remote("food", vec![]);
        assert!(!entries().contains(&e) && from_auto(&e), "an errand in progress keeps its template");
        // a list: a fare template serves only the fare wants
        let both = serde_json::json!([a, {"want": "fare", "from": "Ula Pumice", "obj": 995, "n": 600, "bank": "falador west"}, {"want": "gold", "from": "x", "obj": 1}]);
        set_control(&serde_json::json!([]), &both);
        want_local("fare", vec!["Ned Mica".into()]); want_remote("food", vec!["Wyn Marble".into()]);
        let keys: Vec<String> = entries().iter().map(|e| e.key()).collect();
        assert_eq!(keys, vec!["Ada Chandl>Wyn Marble:379:100:noted", "Ula Pumice>Ned Mica:995:600"]);
        want_local("fare", vec![]); want_remote("food", vec![]);
        set_control(&serde_json::json!([]), &serde_json::Value::Null);
        assert!(entries().is_empty() && !from_auto(&e) && peers().is_empty());
    }

    /// the giver: to the bank, withdraw, request once the receiver is in view, offer, accept both screens, done when gone
    #[test]
    fn giver_walks_withdraws_requests_offers_and_finishes() {
        let t = Instant::now();
        let mut h = Hand::new(entry(), true, t);
        let mut w = world(false);
        assert!(matches!(step(&mut h, &w, t, &[], false), Do::Travel(..)));
        let mut w2 = world(true); w2.bank_seen = true; w2.bank.slots = vec![Some((NATURE_TALISMAN, 2))];
        assert_eq!(step(&mut h, &w2, t, &[], false), Do::Bank(vec![BankOp::WithdrawN { obj: NATURE_TALISMAN, n: 1 }]));
        // holding part of the load: the target stays the whole load (WithdrawN counts the pack, not a delta)
        let mut w3 = world(true); w3.bank_seen = true; w3.bank.slots = vec![Some((NATURE_TALISMAN, 5))]; w3.inv.slots[0] = Some((NATURE_TALISMAN, 1));
        let mut h3 = Hand::new(entry(), true, t); h3.e.n = 2; h3.checked = true;
        assert_eq!(step(&mut h3, &w3, t, &[], false), Do::Bank(vec![BankOp::WithdrawN { obj: NATURE_TALISMAN, n: 2 }]));
        w2.bank.slots = vec![Some((NATURE_TALISMAN, 1))]; w2.inv.slots[0] = Some((NATURE_TALISMAN, 1));
        assert_eq!(step(&mut h, &w2, t, &[], false), Do::Wait, "receiver not in view");
        w2.others.names.insert(7, "quartz".into());
        assert_eq!(step(&mut h, &w2, t, &[], false), Do::Request(7));
        assert_eq!(step(&mut h, &w2, t + Duration::from_secs(1), &[], false), Do::Wait, "one request per 4 s");
        w2.main_if = Some(IF_TRADEMAIN); w2.texts.insert(crate::desk::COM_TRADE_OTHERPLAYER, "Trading With: Quartz".into());
        assert_eq!(step(&mut h, &w2, t + Duration::from_secs(2), &[], false), Do::Offer(0));
        w2.inv.slots[0] = None; w2.trade_mine.slots = vec![Some((NATURE_TALISMAN, 1))];
        assert_eq!(step(&mut h, &w2, t + Duration::from_secs(3), &[], false), Do::Accept(COM_TRADEMAIN_ACCEPT));
        w2.main_if = Some(IF_TRADECONFIRM);
        assert_eq!(step(&mut h, &w2, t + Duration::from_secs(4), &[], false), Do::Accept(COM_TRADECONFIRM_ACCEPT));
        w2.main_if = None; w2.trade_mine.slots = vec![];
        assert_eq!(step(&mut h, &w2, t + Duration::from_secs(5), &[], false), Do::Wait, "right after the window: wait for the inventory");
        assert!(matches!(step(&mut h, &w2, t + Duration::from_secs(7), &[], false), Do::Done(_)));
        // the same drop after a window with someone else: lost, not done
        h.last_partner = Some("Fen Steel".into());
        assert!(matches!(step(&mut h, &w2, t + Duration::from_secs(8), &[], false), Do::Lost(_)));
        // nothing to give: ends once the bank was opened in this errand (a resumed view can be stale)
        let mut h = Hand::new(entry(), true, t);
        w.me.pos = w2.me.pos; w.bank_seen = true;
        assert!(matches!(step(&mut h, &w, t, &[], false), Do::Bank(_)), "first look in the bank");
        assert!(matches!(step(&mut h, &w, t, &[], false), Do::Done(s) if s.contains("nothing to give")));
    }

    /// the receiver: to the bank, answers the giver's request once, accepts only the full load with nothing of ours
    #[test]
    fn receiver_answers_once_and_accepts_the_load() {
        let t = Instant::now();
        let mut h = Hand::new(entry(), false, t);
        let mut w = world(true);
        w.inv.slots[0] = Some((SHRIMPS, 1));
        w.others.names.insert(9, "gus_steel".into());
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Wait);
        assert_eq!(step(&mut h, &w, t, &["Someone".into()], false), Do::Wait, "only the giver's request");
        assert_eq!(step(&mut h, &w, t, &["Gus Steel".into()], false), Do::Request(9));
        assert_eq!(step(&mut h, &w, t + Duration::from_millis(200), &["Gus Steel".into()], false), Do::Wait, "answered once");
        w.main_if = Some(IF_TRADEMAIN);
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(1), &[], false), Do::Wait, "no offer yet");
        w.trade_other.slots = vec![Some((NATURE_TALISMAN, 1))];
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(2), &[], false), Do::Accept(COM_TRADEMAIN_ACCEPT));
        w.main_if = None; w.trade_other.slots = vec![]; w.inv.slots[1] = Some((NATURE_TALISMAN, 1));
        assert!(matches!(step(&mut h, &w, t + Duration::from_secs(5), &[], false), Do::Done(_)));
        // a full pack: one kind goes in first
        let mut h = Hand::new(entry(), false, t);
        let mut w = world(true);
        for s in w.inv.slots.iter_mut() { *s = Some((ESSENCE, 1)); }
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Bank(vec![BankOp::DepositAll(ESSENCE)]));
    }

    /// a stack giver (crafter 2's fare coins): exactly n in the pack before it asks
    #[test]
    fn a_stack_giver_holds_exactly_n() {
        let t = Instant::now();
        let mut e = entry(); e.obj = COINS; e.n = 1000;
        let mut h = Hand::new(e, true, t);
        let mut w = world(true); w.bank_seen = true; w.bank.slots = vec![Some((COINS, 16_000))];
        for s in w.inv.slots.iter_mut() { *s = Some((ESSENCE, 1)); }
        w.inv.slots[0] = Some((NATURE_TALISMAN, 1));
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Bank(vec![BankOp::DepositAll(ESSENCE)]), "a full pack: room first");
        w.inv.slots = vec![None; 28];
        w.inv.slots[0] = Some((COINS, 300));
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Bank(vec![BankOp::Withdraw { obj: COINS, got: COINS, noted: false, min: 1 }]));
        w.inv.slots[0] = Some((COINS, 16_300)); w.bank.slots = vec![];
        w.others.names.insert(4, "quartz".into());
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Request(4));
        assert_eq!(h.base, Some(16_300));
        // the whole stack in the pack: offer-X 1000, answered on the count dialog
        w.main_if = Some(IF_TRADEMAIN);
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(1), &[], false), Do::OfferX(0));
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(2), &[], false), Do::Wait, "the dialog isn't up yet");
        w.count_dialog_seq += 1;
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(2), &[], false), Do::Count(1000));
        w.trade_mine.slots = vec![Some((COINS, 1000))]; w.inv.slots[0] = Some((COINS, 15_300));
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(3), &[], false), Do::Accept(COM_TRADEMAIN_ACCEPT));
    }

    /// a noted entry (food): the bank's unnoted stack counts, comes out as notes, and n notes are offered; the receiver
    /// counts the notes landing
    #[test]
    fn a_noted_entry_moves_notes_of_a_bank_stack() {
        let t = Instant::now();
        let v = serde_json::json!([{"from": "Ada Chandl", "to": "Quartz", "obj": 379, "n": 100, "bank": "falador west", "noted": true}]);
        let e = parse(&v).remove(0);
        assert!(e.noted && e.give() == 380 && e.key() == "Ada Chandl>Quartz:379:100:noted");
        let mut h = Hand::new(e.clone(), true, t);
        let b = crate::chatmarket::bank_booth(0);
        let mut w = World::default(); w.inv.slots = vec![None; 28]; w.me.pos = Some((b.1 - 1, b.2, 0));
        w.bank_seen = true; w.bank.slots = vec![Some((379, 17_800))];
        w.inv.slots[0] = Some((379, 1)); w.inv.slots[1] = Some((380, 5)); // the desk's loose buffer and a short note stack
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Bank(vec![BankOp::DepositAll(380), BankOp::DepositAll(379), BankOp::Withdraw { obj: 379, got: 380, noted: true, min: 100 }]));
        w.inv.slots = vec![None; 28]; w.inv.slots[0] = Some((380, 17_806)); w.bank.slots = vec![];
        w.others.names.insert(4, "quartz".into());
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Request(4));
        assert_eq!(h.base, Some(17_806));
        w.main_if = Some(IF_TRADEMAIN);
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(1), &[], false), Do::OfferX(0));
        w.count_dialog_seq += 1;
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(2), &[], false), Do::Count(100));
        w.trade_mine.slots = vec![Some((380, 100))]; w.inv.slots[0] = Some((380, 17_706));
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(3), &[], false), Do::Accept(COM_TRADEMAIN_ACCEPT));
        w.texts.insert(crate::desk::COM_TRADE_OTHERPLAYER, "Trading With: Quartz".into());
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(3), &[], false), Do::Wait);
        w.main_if = None; w.trade_mine.slots = vec![];
        assert!(matches!(step(&mut h, &w, t + Duration::from_secs(6), &[], false), Do::Done(_)));
        // nothing banked under n: done at once (only once the bank is seen)
        let mut h = Hand::new(e.clone(), true, t);
        let mut w2 = World::default(); w2.inv.slots = vec![None; 28]; w2.me.pos = w.me.pos;
        assert!(matches!(step(&mut h, &w2, t, &[], false), Do::Bank(_)), "bank unseen: open it");
        w2.bank_seen = true; w2.bank.slots = vec![Some((379, 40))];
        assert!(matches!(step(&mut h, &w2, t, &[], false), Do::Done(s) if s.contains("nothing to give")));
        // the receiver: accepts 100 notes, done when they land
        let mut h = Hand::new(e, false, t);
        let mut w = World::default(); w.inv.slots = vec![None; 28]; w.me.pos = Some((b.1 - 1, b.2, 0));
        w.others.names.insert(9, "ada_chandl".into());
        assert_eq!(step(&mut h, &w, t, &["Ada Chandl".into()], false), Do::Request(9));
        w.main_if = Some(IF_TRADEMAIN); w.trade_other.slots = vec![Some((380, 100))];
        assert_eq!(step(&mut h, &w, t + Duration::from_secs(2), &[], false), Do::Accept(COM_TRADEMAIN_ACCEPT));
        w.main_if = None; w.trade_other.slots = vec![]; w.inv.slots[0] = Some((380, 100));
        assert!(matches!(step(&mut h, &w, t + Duration::from_secs(5), &[], false), Do::Done(_)));
    }

    /// another bot's window (a supply desk) is left alone
    #[test]
    fn never_offers_into_someone_elses_window() {
        let t = Instant::now();
        let mut h = Hand::new(entry(), true, t);
        let mut w = world(true); w.bank_seen = true; w.inv.slots[0] = Some((NATURE_TALISMAN, 1));
        w.main_if = Some(IF_TRADEMAIN); w.texts.insert(crate::desk::COM_TRADE_OTHERPLAYER, "Trading With: Tia Turner".into());
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Wait);
        w.texts.insert(crate::desk::COM_TRADE_OTHERPLAYER, "Trading With: Quartz".into());
        assert_eq!(step(&mut h, &w, t, &[], false), Do::Offer(0));
    }

    #[test]
    fn abandons_after_max_time() {
        let t = Instant::now();
        let mut h = Hand::new(entry(), false, t);
        let w = world(true);
        assert!(matches!(step(&mut h, &w, t + MAX_TIME + Duration::from_secs(1), &[], false), Do::Abandon(_)));
    }

    fn heard(w: &mut World, who: &str) { let mut b = format!("{who}:tradereq:").into_bytes(); b.push(10); w.on_frame(rs_proto::prot::server::MESSAGE_GAME, &b); }

    /// THE PIN of the drain class (74b652e4, 7253ba90): whatever a job's think does to `w.messages` (clear, drain, retain), the
    /// request is still heard by the hand-over receiver, once, and only while fresh
    #[test]
    fn a_trade_request_survives_every_messages_drain() {
        let mut w = world(true);
        heard(&mut w, "Gus Steel");
        w.messages.clear();
        let got = w.trade_reqs_since(None, REQ_FRESH);
        assert_eq!(got.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>(), vec!["Gus Steel"]);
        // answered once: the same request is not heard again, a new one is
        let seq = got[0].0;
        assert!(w.trade_reqs_since(Some(seq), REQ_FRESH).is_empty());
        heard(&mut w, "Gus Steel");
        assert_eq!(w.trade_reqs_since(Some(seq), REQ_FRESH).len(), 1);
        // a request older than the window is not answered
        w.trade_reqs.iter_mut().for_each(|r| r.2 -= Duration::from_secs(30));
        assert!(w.trade_reqs_since(None, REQ_FRESH).is_empty());
        // the receiver answers the heard request (the step path): at the bank, the giver in view
        let mut w = world(true);
        w.others.names.insert(7, norm_name("Gus Steel"));
        let mut h = Hand::new(Entry { from: "Gus Steel".into(), to: "Quartz".into(), ..entry() }, false, Instant::now());
        assert_eq!(step(&mut h, &w, Instant::now(), &["Gus Steel".to_string()], false), Do::Request(7));
    }

    /// a window with another giver of the same receiver serves that entry; a stranger or the active giver changes nothing
    #[test]
    fn a_window_with_another_giver_switches_the_entry() {
        let mk = |from: &str| Entry { from: from.into(), to: "Finn Wintest".into(), obj: 1458, n: 1, bank: 0, noted: false, tag: format!("t-{from}") };
        let (ivo, ora) = (mk("Ivo Wintest"), mk("Ora Wintest"));
        { let mut en = ENTRIES.lock(); en.push(ivo.clone()); en.push(ora.clone()); }
        assert_eq!(other_entry_in_window("Finn Wintest", &ivo, Some("Ora Wintest")), Some(ora.clone()));
        assert_eq!(other_entry_in_window("Finn Wintest", &ivo, Some("Ivo Wintest")), None, "the active giver's own window");
        assert_eq!(other_entry_in_window("Finn Wintest", &ivo, Some("Nobody")), None, "a stranger");
        assert_eq!(other_entry_in_window("Finn Wintest", &ivo, None), None);
        ENTRIES.lock().retain(|e| e.to != "Finn Wintest");
    }

    /// the receiver's tick reads the undrained list, never `w.messages` (the source says so: a regression to the drained list fails here)
    #[test]
    fn the_tick_reads_trade_reqs_not_messages() {
        let src = include_str!("handover.rs");
        let body = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("w.trade_reqs_since("));
        assert!(!body.contains("w.messages"), "handover.rs must not read the drained w.messages");
    }
}
