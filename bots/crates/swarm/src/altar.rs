//! The rune line (W1, docs/AUDIT-2026-11-28.md F14 + M1; skill rc-army "Altar crafters"): one generic crafter for every
//! altar in `site::ALL`, so a new altar is a `Site` row and an account, never another copy of crafter2.rs.
//!
//! - **Who**: control `"altars": {"<account>": "<site>", …}` (e.g. `{"Bo Slate": "earth"}`). Each named RC-group
//!   account becomes `Job::Altar` for that site (on disk a Miner; the key re-applies within a poll of every start, like
//!   `crafter2`); an account dropped from the map goes back to mining. Runelord, the Mule, the Architect and fleet
//!   accounts are never taken. A name here wins over `"crafter2"`.
//! - **What**: a single crafter working from its **own bank** (audit M1: talisman supply, not essence, is the limit, so a
//!   new altar starts with no ferries). Bank at the site's bank: everything but the talisman goes in (the runes land in
//!   the bank Bot status.bank reports, so the steward sees them), the talisman and a pack of essence come out; web walk
//!   into the temple with the talisman, craft, portal out, repeat. One load at risk at a time (rune-training-safety).
//! - **Levels**: under the site's level, or without its talisman, it trains on **air** (every RC account holds the
//!   Rune Mysteries air talisman) and switches the moment both are there. Air 1 → 14 (fire) is ~420 essence.
//! - **Essence**: its own bank; empty, it holds the miners' desk at Edgeville for one courier trade of `CHUNK` notes
//!   (`notes_desk_tick`, shared with crafter 2) and banks them there (bank to bank).
//! - **Talismans**: one per crafter, never used up. A crafter without its site's talisman logs `ALTAR … wants a <site>
//!   talisman` and reports `want` in status `altars`; the steward planner (steward.py `talisman_moves`) hands one over from
//!   whoever banks it (the Steels' loot) by a raw `handover` (handover.rs).
//! - **Delivery**: Bot status.job "Altar" is a direct giver in steward.py (DIRECT_JOBS): it trades its runes to the
//!   Architect itself (deliver.rs runs ahead of every role tick), no hand-over to the Altar's steward in the essence mine.
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::army::{self, Job, Routes, Shared, TradeCtl};
use crate::exec::{Action, BankOp, Cond, Exec};
use crate::ids::*;
use crate::net::Out;
use crate::site::{self, Site};
use crate::world::{Region, World};

/// notes one desk trade deals a solo crafter (crafter 2's Feeders too): ~11 h of a Feeder's trips
pub const CHUNK: u32 = 8100;
/// the courier's notes: a solo crafter takes the desk only while the courier holds more than this
pub const COURIER_KEEPS: u32 = 20_000;
/// both couriers' notes together: below this no one draws (the half of the banked surplus kept for Runelord's line)
pub const STOCK_FLOOR: u32 = 1_700_000;
/// ALTAR status line period
const STATUS_EVERY: Duration = Duration::from_secs(300);

// ---------------------------------------------------------------- who crafts where (control "altars")
static ASSIGN: LazyLock<Mutex<BTreeMap<String, &'static Site>>> = LazyLock::new(Default::default);
/// `{"<account>": "<site>"}` → account → site (unknown sites skipped)
pub fn parse(v: &serde_json::Value) -> BTreeMap<String, &'static Site> {
    v.as_object().map(|o| o.iter().filter_map(|(a, s)| Some((a.clone(), site::by_name(s.as_str()?)?))).collect()).unwrap_or_default()
}
/// apply the control key; the event line when it changed
pub fn set_control(v: &serde_json::Value) -> Option<String> {
    let m = parse(v);
    let mut cur = ASSIGN.lock();
    let same = cur.len() == m.len() && cur.iter().zip(m.iter()).all(|((a, s), (b, t))| a == b && std::ptr::eq(*s, *t));
    if same { return None; }
    let line = format!("control: altars → {:?}", m.iter().map(|(a, s)| format!("{a}: {}", s.name)).collect::<Vec<_>>());
    *cur = m;
    Some(line)
}
/// the site this account crafts (control "altars")
pub fn site_of(name: &str) -> Option<&'static Site> {
    let a = ASSIGN.lock().get(name).copied();
    a.or_else(|| LINES.lock().get(name).copied())
}
/// explicit (control "altars") and order-dealt crafters
pub fn assigned() -> Vec<(String, &'static Site)> {
    let mut m = LINES.lock().clone();
    m.extend(ASSIGN.lock().iter().map(|(a, s)| (a.clone(), *s)));
    m.into_iter().collect()
}

// ---------------------------------------------------------------- the lines the orders open (iteration 4)
/// The house whose open Crafter orders (control "orders", `site_key` = the altar's site name) size the extra altar lines
pub const ORDER_HOUSE: &str = "ninth-altar";
/// an order that closed keeps its line this long (the same dwell as the fleet's order moves and the hunts)
pub const DWELL: Duration = Duration::from_secs(30 * 60);
/// the altars an order can open: the three with a talisman and no army line of their own (not air, body, nature)
pub fn line_sites() -> Vec<&'static Site> { site::ALL.iter().copied().filter(|s| matches!(s.name, "fire" | "earth" | "water")).collect() }
/// crafters a line runs now: the order's bots, never over MAX_LINE; the last order's while inside the dwell; else 0. Pure.
pub fn line_cap_with(order: Option<usize>, last: Option<(usize, Duration)>) -> usize {
    match (order, last) {
        (Some(n), _) => n.min(MAX_LINE),
        (None, Some((n, ago))) if ago < DWELL => n.min(MAX_LINE),
        _ => 0,
    }
}
/// at most this many crafters on one line (the stretch asks for 1; the talismans are one a crafter)
pub const MAX_LINE: usize = 3;
static SEEN: Mutex<Vec<(&'static str, usize, Instant)>> = Mutex::new(Vec::new());
/// the crafters the open (and `ready`: its talisman exists) order wants on this site now; remembers it for the dwell
pub fn line_cap(site: &'static Site) -> usize {
    let order = crate::fleet::order_bots_ready(ORDER_HOUSE, site.name);
    let mut seen = SEEN.lock();
    if let Some(n) = order {
        match seen.iter_mut().find(|e| e.0 == site.name) { Some(e) => { e.1 = n; e.2 = Instant::now(); } None => seen.push((site.name, n, Instant::now())) }
    }
    line_cap_with(order, seen.iter().find(|e| e.0 == site.name).map(|e| (e.1, e.2.elapsed())))
}
/// account → site for the dealt lines. `want`: crafters per site; `cur`: the lines dealt last time (kept while `valid`, so a
/// crafter is never swapped); `explicit`: control "altars" (it covers a site's crafters first); `candidates`: who may be taken, in
/// order. Pure.
pub fn deal_lines(want: &BTreeMap<&'static str, usize>, cur: &BTreeMap<String, &'static Site>, explicit: &BTreeMap<String, &'static Site>,
                  candidates: &[String], valid: &dyn Fn(&str) -> bool) -> BTreeMap<String, &'static Site> {
    let mut out: BTreeMap<String, &'static Site> = BTreeMap::new();
    for (name, n) in want {
        let site = match site::by_name(name) { Some(s) => s, None => continue };
        let covered = explicit.values().filter(|s| std::ptr::eq(**s, site)).count();
        let n = n.saturating_sub(covered);
        let mut have = 0;
        for (a, s) in cur { if have < n && std::ptr::eq(*s, site) && !explicit.contains_key(a) && valid(a) { out.insert(a.clone(), site); have += 1; } }
        for c in candidates { if have >= n { break; } if !out.contains_key(c) && !explicit.contains_key(c) && !cur.contains_key(c) { out.insert(c.clone(), site); have += 1; } }
        // (a candidate already on another line stays there)
    }
    out
}
/// The strong crafter's sites, first choice first (2026-12-02). One RC-high crafter (control "crafter2": Quartz, RC 89) is worth 3-5x
/// a low-RC Miner on every line: the multiple is the level / 35 (fire), / 26 (earth), / 19 (water), runecraft.dbrow, and the pack
/// carries 27 essence either way. Fire first (the most owed, the weakest line for a low level: 1x under 35, 3x at 89), water next,
/// earth last (a trainee's 1x there is 4,600 runes, ~3 h).
pub const STRONG_ORDER: [&str; 3] = ["fire", "water", "earth"];
/// the site the strong crafter works now. `open`: the sites with an open `ready` order right now (no dwell); `cur`: the site it works
/// now; `dwell`: it is still inside its order's dwell. It keeps `cur` while that order stands (never swapped for a better site mid
/// line, a line closes when its row is paid), else takes the first open site of STRONG_ORDER, else keeps `cur` through the dwell. Pure.
pub fn strong_site(open: &[&str], cur: Option<&'static Site>, dwell: bool) -> Option<&'static Site> {
    if let Some(c) = cur { if open.contains(&c.name) { return Some(c); } }
    if let Some(n) = STRONG_ORDER.iter().find(|n| open.contains(n)) { return site::by_name(n); }
    cur.filter(|_| dwell)
}
/// the sites with an open and `ready` order (no dwell)
pub fn open_sites() -> Vec<&'static str> { line_sites().into_iter().filter(|s| crate::fleet::order_bots_ready(ORDER_HOUSE, s.name).is_some_and(|n| n > 0)).map(|s| s.name).collect() }
/// apply the dealt lines; the event line when they changed
pub fn set_lines(m: BTreeMap<String, &'static Site>) -> Option<String> {
    let mut cur = LINES.lock();
    let same = cur.len() == m.len() && cur.iter().zip(m.iter()).all(|((a, s), (b, t))| a == b && std::ptr::eq(*s, *t));
    if same { return None; }
    let line = format!("orders: altar lines → {:?}", m.iter().map(|(a, s)| format!("{a}: {}", s.name)).collect::<Vec<_>>());
    // (kept on disk: a deploy re-dealt the trainees of every line, Barite (RC 21, earth) and Bram Iolite (water) lost their places to level 1s, 2026-12-02)
    let disk: BTreeMap<&str, &str> = m.iter().map(|(a, s)| (a.as_str(), s.name)).collect();
    let _ = std::fs::write(LINES_PATH, serde_json::to_string(&disk).unwrap_or_default());
    *cur = m;
    Some(line)
}
pub fn lines() -> BTreeMap<String, &'static Site> { LINES.lock().clone() }
/// the explicit control "altars" map
pub fn explicit() -> BTreeMap<String, &'static Site> { ASSIGN.lock().clone() }
const LINES_PATH: &str = ".tui/altar-lines.json";
static LINES: LazyLock<Mutex<BTreeMap<String, &'static Site>>> = LazyLock::new(|| {
    let m: BTreeMap<String, String> = std::fs::read_to_string(LINES_PATH).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    Mutex::new(m.into_iter().filter_map(|(a, s)| site::by_name(&s).map(|s| (a, s))).collect())
});
/// an account the key may take (Runelord, the desks and the fleet keep their jobs)
pub fn may_take(job: Job, name: &str) -> bool {
    name != "Runelord" && !job.is_fleet() && !matches!(job, Job::Crafter | Job::Mule | Job::Architect | Job::Buyer | Job::Duelist | Job::Courier)
}

// ---------------------------------------------------------------- the plan (pure)
/// the talisman is in the pack (as a note too: the bank un-notes it), or the bank holds it, or the bank is unseen (look)
fn can_get(w: &World, t: u16) -> bool { w.has(t) || w.has(t + 1) || !w.bank_seen || w.bank.count(t) > 0 }
/// What to craft now for `target`: the target at its level with its talisman; else air (training, or waiting for the
/// talisman) with an air talisman; else nothing (wait at the bank for a hand-over).
pub fn working(w: &World, target: &'static Site) -> Option<&'static Site> {
    let lvl = w.base_level(STAT_RUNECRAFT);
    if lvl >= target.level && can_get(w, target.talisman) { return Some(target); }
    if can_get(w, AIR_TALISMAN) { return Some(&site::AIR); }
    None
}
/// why the target isn't worked now (status, ALTAR lines)
pub fn waiting_for(w: &World, target: &'static Site) -> Option<String> {
    let lvl = w.base_level(STAT_RUNECRAFT);
    if lvl < target.level { return Some(format!("Runecraft {lvl}/{}", target.level)); }
    if !can_get(w, target.talisman) { return Some(format!("a {} talisman", target.name)); }
    None
}

/// web walking (or the route graph) to a tile
pub(crate) fn go(w: &World, rt: &Routes, dest: (i32, i32), r: i32, what: &str) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, dest, r, what) { return v; }
    crate::nav::plan(rt, w, dest, r).unwrap_or_else(|| vec![Action::WalkNear(dest.0, dest.1, r)])
}
pub(crate) fn to_bank(w: &World, rt: &Routes, bank: (i32, i32)) -> Vec<Action> { let mut v = go(w, rt, bank, 1, "the bank"); v.push(Action::WalkNear(bank.0, bank.1, 1)); v }
/// into a site's temple: one web walk with the talisman over the ruins, or the walk to the ruins + the talisman on them
pub(crate) fn to_altar(w: &World, rt: &Routes, s: &'static Site, r: i32) -> Vec<Action> {
    if let Some(v) = army::travel_to(w, rt, s.crafter_spot, r, "the altar") { return v; }
    let mut v = go(w, rt, s.outside, 2, "the ruins");
    v.push(site::enter(s));
    v
}
/// craft every essence held on the site's altar
pub fn craft(s: &Site) -> Action {
    Action::OpLoc { op: 1, id: s.altar.0, x: s.altar.1, z: s.altar.2, until: Cond::Lacks(ESSENCE), timeout: 20, resend: 3 }
}
/// a pack that's a load: essence in every slot the talisman leaves, or all the bank had
fn loaded(w: &World) -> bool { w.inv.count(ESSENCE) > 0 && (w.free_slots() == 0 || w.bank_lacks(ESSENCE)) }

/// An altar crafter's planner. Empty = stand (the tick runs the notes desk).
pub fn plan(name: &str, w: &World, rt: &Routes) -> Vec<Action> {
    if army::in_trade(w) { return vec![]; }
    let Some(target) = site_of(name) else { return vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }] };
    let s = working(w, target);
    // the fed stretch line (fed.rs): the strong crafter on its dealt site, with the talisman, takes its loads at the ruins' door
    if let Some(fs) = crate::fed::site_for(name).filter(|fs| s.is_some_and(|x| std::ptr::eq(x, *fs))) { return crate::fed::owner_plan(name, w, rt, fs); }
    if let Some(here) = site::of_region(w.region()) {
        let ours = s.is_some_and(|s| std::ptr::eq(here, s));
        return if ours && w.inv.count(ESSENCE) > 0 && !w.in_danger() { vec![craft(here)] } else { vec![site::exit_altar(w)] };
    }
    if let Some(v) = army::leave_underground(w) { return v; }
    if w.region() != Region::Surface { return vec![]; }
    let Some(s) = s else {
        // no talisman at all: wait at the target's bank for the hand-over (handover.rs takes the bot when it comes)
        let b = target.bank;
        return if w.dist(b.0, b.1) > 3 { to_bank(w, rt, b) } else { vec![Action::Wait { until: Cond::Msg("never"), timeout: 30 }] };
    };
    let junk = w.inv.slots.iter().flatten().any(|(o, _)| *o != ESSENCE && *o != s.talisman);
    if w.has(s.talisman) && !junk && loaded(w) { return to_altar(w, rt, s, 2); }
    // nothing banked: the courier's notes at Edgeville (the tick holds the miners' desk there for one trade)
    let notes_bank = site::site().bank;
    if w.inv.count(ESSENCE) == 0 && w.bank_lacks(ESSENCE) && !w.has(ESSENCE_NOTE) && !junk && w.has(s.talisman) {
        return if w.dist(notes_bank.0, notes_bank.1) <= 3 { vec![] } else { to_bank(w, rt, notes_bank) };
    }
    // notes from the desk are banked where they were dealt (one bank per account: bank to bank)
    let (bank, booth) = if w.has(ESSENCE_NOTE) && w.dist(notes_bank.0, notes_bank.1) <= 6 { (notes_bank, site::site().booth) } else { (s.bank, s.booth) };
    if w.dist(bank.0, bank.1) > 3 { return to_bank(w, rt, bank); }
    vec![Action::BankOps { booth, ops: bank_ops(w, s), timeout: 45 }]
}

/// The bank visit: everything but the essence and the talisman in use goes in (the runes, the other talismans, a
/// noted talisman, which the deposit un-notes); the talisman comes out if it isn't held, then a pack of essence.
pub fn bank_ops(w: &World, s: &Site) -> Vec<BankOp> {
    let mut ops: Vec<BankOp> = vec![];
    for (o, _) in w.inv.slots.iter().flatten() {
        if *o != ESSENCE && *o != s.talisman && !ops.iter().any(|op| matches!(op, BankOp::DepositAll(x) if x == o)) { ops.push(BankOp::DepositAll(*o)); }
    }
    if !w.has(s.talisman) { ops.push(BankOp::WithdrawOne(s.talisman)); }
    ops.push(BankOp::Withdraw { obj: ESSENCE, got: ESSENCE, noted: false, min: 1 });
    ops
}

// ---------------------------------------------------------------- stats (shared with crafter 2)
/// xp → essence crafted and the rates over this process, for one crafter (crafter 2 keeps its own in `.tui/crafter2.json`).
#[derive(Default, Serialize, Deserialize)]
pub struct Stats { pub name: String, pub start_xp: u32, pub start_epoch: u64, pub xp: u32, pub ess: u64,
    #[serde(skip)] pub samples: std::collections::VecDeque<(u64, u32, u64)>, #[serde(skip)] pub logged: Option<Instant> }

impl Stats {
    /// a new xp reading in `region`; returns the essence crafted since the last one (at the region's site's xp a essence)
    pub fn observe(&mut self, xp: u32, region: Region, now: u64) -> u32 {
        if self.start_epoch == 0 { self.start_xp = xp; self.start_epoch = now; self.xp = xp; }
        let mut n = 0;
        if xp > self.xp {
            n = site::of_region(region).unwrap_or(&site::AIR).ess_for_xp(xp - self.xp);
            self.ess += n as u64;
        }
        self.xp = xp;
        if self.samples.back().is_none_or(|(t, _, _)| now >= t + 30) { self.samples.push_back((now, xp, self.ess)); }
        while self.samples.front().is_some_and(|(t, _, _)| now > t + 3600) { self.samples.pop_front(); }
        n
    }
    /// xp/h since the start, xp/h and essence/h over the samples kept (≤ 60 min of this process)
    pub fn rates(&self, now: u64) -> (f64, f64, f64) {
        let total = if now > self.start_epoch + 60 { (self.xp - self.start_xp) as f64 * 3600.0 / (now - self.start_epoch) as f64 } else { 0.0 };
        let (w, e) = self.samples.front().filter(|(t, _, _)| now > t + 60)
            .map(|(t, x, e)| ((self.xp - x) as f64 * 3600.0 / (now - t) as f64, (self.ess - e) as f64 * 3600.0 / (now - t) as f64)).unwrap_or((0.0, 0.0));
        (total, w, e)
    }
}

/// Hours from `xp` to Runecraft `to` at `xph`.
pub fn hours_to(xp: u32, to: u8, xph: f64) -> f64 {
    let need = crate::world::xp_for_level(to).saturating_sub(xp) as f64;
    if xph > 0.0 { need / xph } else { f64::INFINITY }
}

// ---------------------------------------------------------------- the role loop
/// what each crafter last showed (status `altars`, read by steward.py for the talisman hand-overs)
#[derive(Clone, Default, Serialize)]
pub struct View { pub site: &'static str, pub working: &'static str, pub level: u8, pub talisman: bool, pub want: Option<String>,
    pub bank_ess: Option<u32>, pub runes_banked: Option<u32>, pub ess_h: u64, pub ess: u64,
    /// the fed owner (fed.rs) and the other altar's talisman in its pack (`fed::spare`); `spare_ok`: this line has the slot for one
    pub fed: bool, pub spare: Option<&'static str>, pub spare_ok: bool }
static VIEWS: LazyLock<Mutex<BTreeMap<String, View>>> = LazyLock::new(Default::default);
static STATS: LazyLock<Mutex<BTreeMap<String, Stats>>> = LazyLock::new(Default::default);

/// the crafter's last view said it holds (or banks) its site's talisman
pub fn holds_talisman(name: &str) -> bool { VIEWS.lock().get(name).is_some_and(|v| v.talisman && v.working == v.site) }

/// status JSON `altars`: {account: View} for the assigned crafters this pod has seen
pub fn status() -> serde_json::Value {
    let a = assigned();
    let v = VIEWS.lock();
    serde_json::json!(a.iter().map(|(n, s)| (n.clone(), v.get(n).cloned().unwrap_or(View { site: s.name, ..Default::default() }))).collect::<BTreeMap<_, _>>())
}

/// An altar crafter's role loop, every think: its view and stats, the ALTAR line, out of the temple for a hand-over, and
/// the miners' desk at Edgeville while its bank has no essence.
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl, dc: &mut crate::desk::DeskCtl) {
    let Some(target) = site_of(name) else { return };
    let xp = w.xp(STAT_RUNECRAFT);
    let level = w.base_level(STAT_RUNECRAFT);
    let now = army::epoch();
    let on = working(w, target);
    let want = waiting_for(w, target);
    let report = if xp > 0 {
        let mut g = STATS.lock();
        let st = g.entry(name.to_string()).or_insert_with(|| Stats { name: name.into(), ..Default::default() });
        st.observe(xp, w.region(), now);
        let (total, window, ess_h) = st.rates(now);
        let r = if st.logged.is_none_or(|t| t.elapsed() >= STATUS_EVERY) { st.logged = Some(Instant::now()); Some(if window > 0.0 { window } else { total }) } else { None };
        Some((st.ess, ess_h, r))
    } else { None };
    {
        let mut v = VIEWS.lock();
        let e = v.entry(name.to_string()).or_default();
        e.site = target.name; e.working = on.map(|s| s.name).unwrap_or("none"); e.level = level;
        e.talisman = w.has(target.talisman) || (w.bank_seen && w.bank.count(target.talisman) > 0);
        e.want = want.clone();
        let fs = crate::fed::site_for(name);
        e.fed = fs.is_some();
        e.spare_ok = fs.is_some_and(|s| crate::fed::food_want(s, true) == 0);
        e.spare = fs.and_then(|s| crate::fed::spare(w, s)).and_then(|t| site::ALL.iter().find(|x| x.talisman == t).map(|x| x.name));
        if w.bank_seen { e.bank_ess = Some(w.bank.count(ESSENCE) + w.bank.count(ESSENCE_NOTE)); e.runes_banked = Some(w.bank.count(target.rune) + w.inv.count(target.rune)); }
        if let Some((ess, ess_h, _)) = report { e.ess = ess; e.ess_h = ess_h.round() as u64; }
    }
    if let Some((ess, ess_h, Some(rate))) = report {
        let stock = if w.bank_seen { w.bank.count(ESSENCE).to_string() } else { "?".into() };
        let runes = if w.bank_seen { (w.bank.count(target.rune) + w.inv.count(target.rune)).to_string() } else { "?".into() };
        let per = target.runes_per_ess(level);
        sh.lock().event(format!("{name}: ALTAR {} (crafting {}), Runecraft {level} ({xp} xp, {rate:.0} xp/h), essence used {ess} ({ess_h:.0}/h, {per} {} a essence), \
            bank essence {stock}, {} runes {runes}{}", target.name, on.map(|s| s.name).unwrap_or("nothing"), target.name, target.name,
            want.as_ref().map(|wf| format!(", wants {wf}")).unwrap_or_default()));
    }
    // a hand-over waiting for us (handover.rs starts on the surface): out of the temple
    if crate::handover::pending(name) && site::in_altar(w) && !army::in_trade(w) && !exec.busy() { exec.set(vec![site::exit_altar(w)]); return; }
    if let Some(fs) = crate::fed::site_for(name).filter(|fs| on.is_some_and(|x| std::ptr::eq(x, *fs))) { crate::fed::owner_tick(name, fs, w, out, exec, sh, dc); return; }
    notes_desk_tick(name, "ALTAR", w, out, exec, sh, tc);
}

// ---------------------------------------------------------------- the notes desk (shared with crafter 2)
fn couriers_notes(s: &Shared) -> u32 {
    s.roster.iter().filter(|m| m.job == Job::Courier).filter_map(|m| s.live.get(&m.name))
        .map(|l| l.inv.iter().filter(|(o, _)| *o == ESSENCE_NOTE).map(|(_, n)| *n).sum::<u32>()).sum()
}
/// both couriers' notes (status `split`)
pub fn courier_notes(s: &Shared) -> u32 { couriers_notes(s) }

/// The miners' desk at the ferries' bank (Edgeville), for one trade while our bank is empty and the couriers are flush;
/// released the moment the notes land (the planner banks them). `tag` names the line in the events (CRAFTER2, ALTAR).
pub fn notes_desk_tick(name: &str, tag: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, tc: &mut TradeCtl) {
    let b = site::site().bank;
    let at_bank = w.region() == Region::Surface && w.dist(b.0, b.1) <= 4;
    let recent = army::in_trade(w) || tc.seen.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let mut s = sh.lock();
    let mine = s.bank_owner.as_deref() == Some(name);
    if mine && release_desk(w, at_bank, recent) {
        let partner = s.bank_q.current.take();
        s.bank_owner = None;
        s.event(format!("{name}: {tag} desk released ({} notes, partner {partner:?})", w.inv.count(ESSENCE_NOTE)));
        return;
    }
    let need = at_bank && !exec.busy() && w.bank_lacks(ESSENCE) && w.inv.count(ESSENCE) == 0 && !w.has(ESSENCE_NOTE) && w.free_slots() >= 1;
    if !mine && need && s.bank_owner.is_none() && couriers_notes(&s) > STOCK_FLOOR {
        let flush = s.fal_courier.as_ref().and_then(|c| s.live.get(c)).is_some_and(|l| l.online
            && l.inv.iter().filter(|(o, _)| *o == ESSENCE_NOTE).map(|(_, n)| *n).sum::<u32>() > COURIER_KEEPS
            && l.pos.is_some_and(|(x, z, _)| (x - b.0).abs().max((z - b.1).abs()) <= 4));
        if flush { s.bank_owner = Some(name.into()); s.event(format!("{name}: {tag} bank empty; holding the miners' desk for {CHUNK} notes")); }
    }
    let mine = s.bank_owner.as_deref() == Some(name);
    drop(s);
    if mine && (need || army::in_trade(w)) { army::desk_tick_pub(w, out, sh, tc, army::Desk::Bank); }
}

/// Give the miners' desk up: the moment the notes are in the pack with no window open (one trade only: the courier still
/// holds notes and re-queues at once, so waiting out the 3 s after a window dealt it 8,100 six times, 2026-11-26), or
/// once off the bank and out of a trade.
pub fn release_desk(w: &World, at_bank: bool, recent: bool) -> bool {
    !army::in_trade(w) && (w.has(ESSENCE_NOTE) || (!at_bank && !recent))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// ASSIGN is process-wide: the tests that set it take turns
    static SERIAL: Mutex<()> = Mutex::new(());
    fn world(rc_xp: u32, at: (i32, i32)) -> World {
        let mut w = World::default();
        w.inv.slots = vec![None; 28];
        w.stats.insert(STAT_RUNECRAFT, (rc_xp, crate::world::level_for_xp(rc_xp)));
        w.me.pos = Some((at.0, at.1, 0));
        w
    }
    fn fill(w: &mut World, obj: u16, n: usize) { let mut k = 0; for s in w.inv.slots.iter_mut() { if s.is_none() && k < n { *s = Some((obj, 1)); k += 1; } } }
    fn bank(w: &mut World, items: &[(u16, u32)]) { w.bank_seen = true; w.bank.slots = items.iter().map(|i| Some(*i)).collect(); }
    fn assign(name: &str, site: &str) { set_control(&serde_json::json!({ name: site })); }
    fn into_temple(v: &[Action]) -> bool { matches!(v.last(), Some(Action::UseOnLoc { .. }) | Some(Action::Travel(_))) }
    const FIRE_14: u32 = 2107; // Runecraft 14
    const RC_77: u32 = 1_617_160; // Quartz

    #[test]
    fn control_parses_sites_and_reports_changes() {
        let _g = SERIAL.lock();
        let m = parse(&serde_json::json!({"Bo Slate": "earth", "Quartz": "FIRE", "X": "nonsense", "Y": 3}));
        assert_eq!(m.len(), 2, "unknown sites skipped");
        assert_eq!(m["Quartz"].name, "fire");
        assert!(set_control(&serde_json::json!({"Bo Slate": "earth"})).is_some());
        assert!(set_control(&serde_json::json!({"Bo Slate": "earth"})).is_none(), "no change, no line");
        assert_eq!(site_of("Bo Slate").unwrap().name, "earth");
        assert!(set_control(&serde_json::json!({})).is_some());
        assert!(site_of("Bo Slate").is_none());
    }

    #[test]
    fn the_strong_crafter_takes_fire_first_keeps_its_line_and_moves_on_when_it_closes() {
        let fire = site::by_name("fire"); let earth = site::by_name("earth"); let water = site::by_name("water");
        assert_eq!(strong_site(&["earth", "water", "fire"], None, false).map(|s| s.name), Some(fire.unwrap().name), "fire first");
        assert_eq!(strong_site(&["earth", "water"], None, false).map(|s| s.name), Some(water.unwrap().name));
        assert_eq!(strong_site(&["earth", "water", "fire"], earth, false).map(|s| s.name), Some(earth.unwrap().name), "never swapped mid line");
        assert_eq!(strong_site(&["earth", "water"], fire, false).map(|s| s.name), Some(water.unwrap().name), "fire is paid: the next one");
        assert_eq!(strong_site(&[], fire, true).map(|s| s.name), Some(fire.unwrap().name), "the dwell keeps the line");
        assert_eq!(strong_site(&[], fire, false).map(|s| s.name), None, "no order: back to air");
    }

    #[test]
    fn takes_no_desk_or_fleet_account() {
        assert!(may_take(Job::Miner, "Bo Slate"));
        assert!(may_take(Job::BankFerry, "Pebble"));
        assert!(may_take(Job::Crafter2, "Quartz"), "crafter 2 may move to an altar");
        assert!(!may_take(Job::Crafter, "Runelord"));
        assert!(!may_take(Job::Miner, "Runelord"));
        for j in [Job::Mule, Job::Architect, Job::Duelist, Job::Courier, Job::Smith, Job::Woodcutter] { assert!(!may_take(j, "A"), "{j:?}"); }
    }

    /// the level and the talisman decide the site: under it (or without its talisman) the crafter trains on air
    #[test]
    fn working_site_follows_level_and_talisman() {
        let mut w = world(0, site::FIRE.bank);
        bank(&mut w, &[(AIR_TALISMAN, 1), (ESSENCE, 500)]);
        assert_eq!(working(&w, &site::FIRE).unwrap().name, "air", "Runecraft 1: air");
        assert_eq!(waiting_for(&w, &site::FIRE).as_deref(), Some("Runecraft 1/14"));
        let mut w = world(FIRE_14, site::FIRE.bank);
        bank(&mut w, &[(AIR_TALISMAN, 1), (ESSENCE, 500)]);
        assert_eq!(working(&w, &site::FIRE).unwrap().name, "air", "no fire talisman: air meanwhile");
        assert_eq!(waiting_for(&w, &site::FIRE).as_deref(), Some("a fire talisman"));
        bank(&mut w, &[(AIR_TALISMAN, 1), (FIRE_TALISMAN, 1), (ESSENCE, 500)]);
        assert_eq!(working(&w, &site::FIRE).unwrap().name, "fire");
        assert_eq!(waiting_for(&w, &site::FIRE), None);
        // a noted talisman from a hand-over counts (the bank un-notes it)
        bank(&mut w, &[(ESSENCE, 500)]);
        fill(&mut w, FIRE_TALISMAN + 1, 1);
        assert_eq!(working(&w, &site::FIRE).unwrap().name, "fire");
        // nothing at all: wait
        let mut w = world(FIRE_14, site::FIRE.bank);
        bank(&mut w, &[(ESSENCE, 500)]);
        assert!(working(&w, &site::FIRE).is_none());
        // the bank unseen: go and look
        let w = world(FIRE_14, site::FIRE.bank);
        assert_eq!(working(&w, &site::FIRE).unwrap().name, "fire");
    }

    /// the solo cycle at the fire altar: bank (runes in, talisman and essence out) → temple → craft → out
    #[test]
    fn solo_cycle_at_fire() {
        let _g = SERIAL.lock();
        assign("Ada Fire", "fire");
        let rt = Routes::new();
        // at the bank with runes and a stray talisman: deposit them, withdraw the fire talisman and essence
        let mut w = world(RC_77, site::FIRE.bank);
        bank(&mut w, &[(FIRE_TALISMAN, 1), (ESSENCE, 5000)]);
        fill(&mut w, FIRE_RUNE, 1); fill(&mut w, AIR_TALISMAN, 1);
        match plan("Ada Fire", &w, &rt).as_slice() {
            [Action::BankOps { booth, ops, .. }] => {
                assert_eq!(*booth, site::FIRE.booth);
                assert!(ops.contains(&BankOp::DepositAll(FIRE_RUNE)) && ops.contains(&BankOp::DepositAll(AIR_TALISMAN)));
                assert!(ops.contains(&BankOp::WithdrawOne(FIRE_TALISMAN)));
                assert!(matches!(ops.last(), Some(BankOp::Withdraw { obj: ESSENCE, noted: false, .. })));
            }
            p => panic!("bank visit expected, got {p:?}"),
        }
        // loaded: into the temple
        let mut w = world(RC_77, site::FIRE.bank);
        bank(&mut w, &[(ESSENCE, 5000)]);
        fill(&mut w, FIRE_TALISMAN, 1); fill(&mut w, ESSENCE, 27);
        assert!(into_temple(&plan("Ada Fire", &w, &rt)), "a full load goes in");
        // in the temple with essence: craft on the fire altar
        let mut w = world(RC_77, site::FIRE.crafter_spot);
        fill(&mut w, FIRE_TALISMAN, 1); fill(&mut w, ESSENCE, 27);
        assert!(matches!(plan("Ada Fire", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::FIRE.altar.0));
        // crafted: out by the fire portal
        let mut w = world(RC_77, site::FIRE.crafter_spot);
        fill(&mut w, FIRE_TALISMAN, 1); fill(&mut w, FIRE_RUNE, 1);
        assert!(matches!(plan("Ada Fire", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::FIRE.portal.0));
        // in another temple (the air one, left over): out
        let mut w = world(RC_77, site::AIR.crafter_spot);
        fill(&mut w, FIRE_TALISMAN, 1); fill(&mut w, ESSENCE, 27);
        assert!(matches!(plan("Ada Fire", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.portal.0));
        // poisoned or low in the temple: out with the load (one load at risk, never more)
        let mut w = world(RC_77, site::FIRE.crafter_spot);
        fill(&mut w, FIRE_TALISMAN, 1); fill(&mut w, ESSENCE, 27);
        w.stats.insert(3, (1154, 3));
        assert!(matches!(plan("Ada Fire", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::FIRE.portal.0));
    }

    /// a trainee crafts air at the Falador bank's altar; a crafter with no talisman at all waits at the target's bank
    #[test]
    fn trainee_and_waiting() {
        let _g = SERIAL.lock();
        assign("Bo Slate", "earth");
        let rt = Routes::new();
        let mut w = world(0, site::AIR.bank);
        bank(&mut w, &[(ESSENCE, 2000)]);
        fill(&mut w, AIR_TALISMAN, 1); fill(&mut w, ESSENCE, 27);
        assert!(into_temple(&plan("Bo Slate", &w, &rt)), "air training goes in");
        let mut w = world(0, site::AIR.crafter_spot);
        fill(&mut w, AIR_TALISMAN, 1); fill(&mut w, ESSENCE, 27);
        assert!(matches!(plan("Bo Slate", &w, &rt).as_slice(), [Action::OpLoc { id, .. }] if *id == site::AIR.altar.0));
        let mut w = world(5000, site::EARTH.bank);
        bank(&mut w, &[(ESSENCE, 2000)]);
        assert!(matches!(plan("Bo Slate", &w, &rt).as_slice(), [Action::Wait { .. }]), "no talisman anywhere: wait for the hand-over");
    }

    /// an empty bank sends the crafter for the courier's notes at Edgeville, and the notes are banked there
    #[test]
    fn empty_bank_takes_notes_at_edgeville() {
        let _g = SERIAL.lock();
        assign("Ada Fire", "fire");
        let rt = Routes::new();
        let mut w = world(RC_77, site::site().bank);
        bank(&mut w, &[(COINS, 5)]);
        fill(&mut w, FIRE_TALISMAN, 1);
        assert!(plan("Ada Fire", &w, &rt).is_empty(), "at the notes bank: stand for the desk");
        fill(&mut w, ESSENCE_NOTE, 1);
        match plan("Ada Fire", &w, &rt).as_slice() {
            [Action::BankOps { booth, ops, .. }] => { assert_eq!(*booth, site::site().booth); assert!(ops.contains(&BankOp::DepositAll(ESSENCE_NOTE))); }
            p => panic!("notes banked where dealt, got {p:?}"),
        }
        assert!(release_desk(&w, true, false), "notes in the pack: desk released");
    }

    #[test]
    fn stats_count_essence_by_site() {
        let mut s = Stats::default();
        assert_eq!(s.observe(1000, Region::FireAltar, 100), 0);
        assert_eq!(s.observe(1189, Region::FireAltar, 110), 27, "27 fire: 189 xp");
        assert_eq!(s.observe(1459, Region::WaterAltar, 120), 45, "45 water: 270 xp");
        assert_eq!(s.observe(1719, Region::EarthAltar, 130), 40, "40 earth: 260 xp");
        assert_eq!(s.ess, 112);
    }

    #[test]
    fn an_order_sizes_its_line_with_a_dwell() {
        let m = Duration::from_secs(60);
        assert_eq!(line_cap_with(Some(1), None), 1);
        assert_eq!(line_cap_with(Some(9), None), MAX_LINE, "never over the cap");
        assert_eq!(line_cap_with(None, Some((1, 10 * m))), 1, "closed 10 min ago: the line stays");
        assert_eq!(line_cap_with(None, Some((1, 31 * m))), 0, "past the dwell: released");
        assert_eq!(line_cap_with(None, None), 0);
    }
    #[test]
    fn lines_are_dealt_once_and_kept() {
        let names = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let want: BTreeMap<&'static str, usize> = [("fire", 1), ("earth", 2)].into_iter().collect();
        let none = BTreeMap::new();
        let cands = names(&["Ann", "Bob", "Cy", "Di"]);
        let d = deal_lines(&want, &none, &none, &cands, &|_| true);
        assert_eq!(d.len(), 3);
        assert_eq!(d["Ann"].name, "earth");
        assert_eq!(d["Bob"].name, "earth");
        assert_eq!(d["Cy"].name, "fire");
        // next poll: other candidates come first, the dealt crafters stay where they are
        let d2 = deal_lines(&want, &d, &none, &names(&["Aa", "Ann", "Bob", "Cy"]), &|_| true);
        let nm = |m: &BTreeMap<String, &'static Site>| m.iter().map(|(a, s)| format!("{a}:{}", s.name)).collect::<Vec<_>>();
        assert_eq!(nm(&d2), nm(&d));
        // the order closes (earth gone): its crafters are released, fire stays
        let w1: BTreeMap<&'static str, usize> = [("fire", 1)].into_iter().collect();
        let d3 = deal_lines(&w1, &d, &none, &cands, &|_| true);
        assert_eq!(d3.keys().collect::<Vec<_>>(), vec!["Cy"]);
        // a crafter that went away is replaced; an explicit "altars" entry covers its site first
        let d4 = deal_lines(&want, &d, &none, &cands, &|a| a != "Cy");
        assert_eq!(d4.values().filter(|s| s.name == "fire").count(), 1);
        assert!(!d4.contains_key("Cy"));
        let ex: BTreeMap<String, &'static Site> = [("Zed".to_string(), site::by_name("fire").unwrap())].into_iter().collect();
        assert!(deal_lines(&want, &none, &ex, &cands, &|_| true).values().all(|s| s.name == "earth"));
    }
}
